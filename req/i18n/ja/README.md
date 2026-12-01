[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio のスレッドローカル HTTP クライアント。

URL とコネクションプール、HTTP/1.1 メッセージ、HTTP/2 マルチプレクシング、HPACK、DNS、TLS、JSON を同一レイヤーに統合するが、各コンポーネントは相互に独立している：各コネクションは単一のコアにのみ属し、状態は `Rc`、`RefCell`、`Cell` で管理され、ホットパスにはロックも原子操作もない。

上位レイヤーでは一般的なクライアントと同様に `get`、`post`、`.await` を記述でき、下位レイヤーでは単一コア接続プールとマルチプレクシング接続を再利用する；ミドルウェアは Rust 2024 の `AsyncFn` で組合せられ、チェーン全体がコンパイル期にモノモルフィズム化され、`Box<dyn ...>` は生成されない。

## 主な特徴

- 単一コア・ロックフリー：コネクションプール、ストリームテーブル、フローウィンドウすべてスレッド所有権に基づいてモデル化され、コアをまたいで共有されない。
- 接続再利用：HTTP/1.1 のアイドル接続はサイトごとにリサイクルされ、`keep-alive` 応答が完全に読み取られた後自動的にプールの元に戻る；HTTP/2 の接続はサイトごとに常駐し再利用される。
- プロトコルの自動ネゴシエーション：TLS は `AlpnPolicy` に基づいて `h2` と `http/1.1` を提供し、ハンドシェイク後に `alpn_protocol` でマルチプレクシング接続かメッセージベース接続を選択する；プレーンテキストでは HTTP/2 の先行知識（Prior Knowledge）を直接使用できる。
- ゼロコピーアップロード：`.body_file(file, offset, len)` はプレーンテキストまたはカーネルオフロードされた接続上で `send_file` を通す；ユーザーランドの TLS では暗号化読み書きに自動的にフォールバックし、レコード保護をバイパスすることはない。
- ゼロコピー受信：HTTP/2 の `chunk_managed` はプールのフレームブロックをそのまま返す；HTTP/1.1 は接続の読み取りウィンドウから 1 枚コピーした後にすぐウィンドウを返却する。
- モノモルフィズム化ミドルウェア：`AsyncFn`、`Next`、`pipe`、`Middleware` で箱詰めなしのパイプラインを構成し、リトライ、タイムアウト、認証ヘッダーはすべてコンパイル期内インされる。
- 厳格なメッセージ保護：競合する `Content-Length`、`Transfer-Encoding` と `Content-Length` の併用、obs-fold 等のリクエストスミッシングリスクはすべて拒否される。
- オプション JSON：`json` フィーチャーを有効にした場合のみ `sonic-rs` を導入し、デフォルトビルドには JSON 依存がない。

## クイックスタート

以下の例は `examples/req_basic.rs` に対応し、決定論的なシミュレーションバックエンド上でキープアライブサーバーを起動し、リトライミドルウェア、認証ヘッダーミドルウェア、スレッドローカル `get`/`post`、`into_buf` を順にデモンストレーションする。

```rust
//! 決定論的なシミュレーションバックエンド上で動作する HTTP/1.1 のデモ。
//!
//! プログラムはまずプロセス内でキープアライブサーバーを起動し、最初の応答を意図的に切断してリトライミドルウェアに処理を任せる、
//! 続いて、型付きクライアントとスレッドローカルな簡便関数のそれぞれからリクエストを送信する。
//! 本番のソケットには一切触れず、そのためどのプラットフォームでも即座に実行完了する。

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// デモサーバーが 1 回の読み取りで受け取る最大バイト数。
const READ_CHUNK: usize = 4096;

/// 接続が確立された後、サーバーが返す応答本文。
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // 最初のリクエストは切断された応答に遭遇し、リトライミドルウェアが別接続を開いて成功する。
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // ヘッダーミドルウェアが通常のリクエストにフィールドを 1 つ注入する。
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // 簡便パスではスレッドローカル既定クライアントを使用する。
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // ミドルウェアの構造関数はただの値；この行はクライアントを持たなくてもヘッダー補助値を構築できることを示すだけ。
    let _mid = header_mid("x-example", "value");
  });
}

/// さらにバイトを読み続けて `buf` に書き込み、入力が尽きた場合は `false` を返す。
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// リクエストヘッダーを 1 つ読み取り、その長さを返す。
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// キープアライブリクエストをサービス；最初の応答は意図的に切断する。
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## フィーチャースイッチ

デフォルトでは任意のオプション依存を有効にしない。

- `json`：`sonic-rs` の符号化・復号を有効にし、`.json_body()`、`Response::json()`、`DefaultResponse::json()` を追加する。
- `tls`：`hio_tls` と `rustls` を有効にし、HTTPS、ALPN 交渉、`ClientBuilder::with_tls_cfg` を追加する。
- `ktls`：`tls` の上に TLS レコード層を Linux カーネルに移行し、ハンドシェイク後接続はユーザーランド TLS 状態を占有しない；カーネルに `tls` モジュールがロードされていない場合は自動的にユーザーランドにフォールバックする。

`Cargo.toml` の依存関係で必要に応じて有効化する。例：JSON と TLS を同時に有効化する：`features = ["json", "tls"]`。

## クライアント

`ClientBuilder::new(driver)` はドライバを受け取り、構築後にクローン可能な `Client` が得られる。クローンは参照カウントを 1 回増やすのみで、すべてのハンドルはコネクションプール、パーサー、TLS 設定を共有する。

よく使われる設定：

- `with_timeout(Duration)`：リクエスト全体の既定期限。`.timeout()` でリクエストごとに上書き可能。
- `with_pool_cfg(PoolCfg)`：サイトごとおよびグローバルなアイドル接続上限、アイドル生存時間。
- `with_alpn(AlpnPolicy)`：`Http1Only`、`Auto`、または `H2PriorKnowledge`。
- `with_default_header(name, value)`：リクエストにそのフィールドがない場合に注入する。
- `with_max_redirect(u32)`：既定 5；0 に設定するとリダイレクトに従わない。
- `with_resolver(Resolver)`：既定の DNS レゾルバーを置き換える。
- `with_clock(Rc<dyn Clock>)`：アイドルタイムスタンプで使用する時計を置き換える。決定論テストではシミュレーションドライバを渡す。
- `with_tls_cfg(ClientConfig)`：呼び出し側が構築した rustls 設定を使用；構築時に `alpn_protocols` を上書きし、トラフィック鍵抽出を有効化する。
- `with_root_cert(der)`：既定設定に DER 形式の信頼アンカーを 1 つ追加する。

既定の TLS 設定ではルート証明書セットが空であり、HTTPS では信頼アンカーまたは完全な設定を明示的に提供しなければならない。さもなければサーバー証明書の検証不能によりハンドシェイクが失敗する。

```rust
// system_root_li() がプラットフォームの証明書ストアを読み、CertificateDer のリストを返す。
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) のみ呼び出して単一の信頼アンカーを追加することもできる。
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` は `get`、`post`、`put`、`delete`、`head`、`request(method, url)` を提供する。`RequestBuilder` のメソッドはすべてチェーン可能：

- `header(name, value)`：フィールドを追加し、名称はすべて小文字に統一される。
- `body_buf(impl IoBuf)`：可視プレフィックスをコピーしてメモリ本体とする。
- `body_local(LocalBuf)`：メモリ本体をそのまま引き渡し、コピーしない。
- `body_file(file, offset, len)`：ファイル区間をリクエストボディとする。
- `timeout(Duration)`：今回のリクエスト期限を上書きする。
- `json_body(&T)`：JSON 本体にシリアライズし、コンテンツタイプを設定する。
- `send()`：既定パイプライン経由で送信する。
- `send_with(mid)`：`Client::execute` の外側にさらに 1 層ミドルウェアをラップする。
- `into_request()`：URL のみパーシングして `Request` を返し、カスタムサービスの組合せを容易にする。

`Response` が公開するメソッド：

- `status()`：`StatusCode` を返し、`is_success()`、`is_redirection()`、`is_client_error()`、`is_server_error()`、`is_informational()` を伴う。
- `header(name)`：名称で最初のフィールドを検索し、大文字小文字を区別しない。
- `header_li()`：ライン順に全フィールドのビューを返す。
- `chunk_managed()`：次の `LocalBuf` チャンクを返し、終了時は `None` を返す。
- `into_buf()`：残りの応答本体を 1 つの `LocalBuf` に集約する。
- `json::<T>()`：残りの応答本体を JSON にデコードする。

リクエストボディ、メソッド、状態コード、ヘッダーペアの型はそれぞれ `Body`、`Method`、`StatusCode`、`HeaderPair`；`Method::custom` は RFC 9110 のトークン文法でカスタムメソッドを検証する。

## ミドルウェア

ミドルウェアは `AsyncFn` に基づく：サービスは任意の `AsyncFn(Request) -> Result<Response>`、ミドルウェアは `AsyncFn(Request, Next<&S>) -> Result<Response>`。`pipe` が両者を組合せ、`Middleware` が組合せ結果をさらにラップし、チェーン全体に動的ディスパッチはない。

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

設定の保存が必要なミドルウェアは `Mid` で実装する：その `run` メソッドは内部サービスをジェネリックパラメータとして受け取り、ヘルパー関数は具体的なサービス型を命名する必要がなく、完全なモノモルフィズムを維持する。

- `retry_mid(RetryCfg)`：冪等メソッドのみリトライ；既定で 2 回リトライ。`RetryCfg` は `with_max_retry`、`with_delay`、`with_backoff`、`with_retry_if` をサポートし、組み込み判定は `UnexpectedEof`、接続リセット、パイプ破裂、タイムアウトをカバーする。応答ボディを再生成できないリクエスト（開いたファイルなど）はリトライされない。
- `timeout_mid(Duration)`：1 回の試行の期限、超過時は `ReqError::Timeout` を返す。
- `header_mid(name, value)`：そのフィールドがない場合に注入する。
- `bearer_auth_mid(token)`：`authorization: Bearer <token>` を注入する。

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` は生の `AsyncFn` ミドルウェアを受け、`Middleware::with_mid` は `Mid` 構造関数を受け、両者は交互にチェーン可能。

## スレッドローカル既定クライアント

`install_default_client(client)` は具体的なクライアントを現在のスレッドにインストールし、`clear_default_client()` でクリアする。以降はフリー関数を直接呼び出せ、クライアントを明示的に保持する必要がない：

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

フリー関数は `get`、`post`、`put`、`delete`、`head`、`request(method, url)` を含み、`DefaultRequestBuilder` を返し、送信後に `DefaultResponse` が得られる。既定スロットは `thread_local! { LazyCell<RefCell<Option<...>>> }` で保持され、未使用時はアロケーションされない。

この簡便パスは具体的なドライバ型を型消去する必要があるため、呼び出しごとにローカル future を箱詰めする；型付き `Client` とミドルウェアパイプライン全体は箱詰めなしを維持する。クライアントがインストールされていない状態で送信すると `ReqError::NoDefaultClient` を返す。

## 接続再利用とプロトコル交渉

HTTP/1.1 の接続はサイトごとに `ConnPool` に入る。応答ボディが完全に読み取られ `keep-alive` が有効な場合、リースは `mark_reusable` でプールに戻る；早期丢弃、プロトコルエラー、タイムアウトの接続は即座に閉じる。エグゼキューター上の 1 Hz リサイクルフックが期限切れのアイドル接続をクリーンアップし、`Client::idle_conn_cnt()`、`idle_site_cnt()` でプールの状態を観察できる。

HTTP/2 の接続はサイトごとに単一コアのマップに保存され、同一接続上の複数のリクエストはそれぞれ独立した `H2Stream` を保持する。接続が `GOAWAY` を受信、転送失敗、または閉じられた後、次の検索でその接続を削除し必要に応じて新規作成する；マップにはサイト上限があり、超過時はまず使用不能な接続を退避する。

プロトコル選択時：

- プレーンテキスト＋ `H2PriorKnowledge`：`TcpStream` をそのまま分割し、HTTP/2 先行知識（Prior Knowledge）で送信する。
- プレーンテキスト＋その他のポリシー：HTTP/1.1 を使用する。
- TLS：ハンドシェイク後に ALPN を読み取り；`h2` が交渉されたら TLS ストリームを分割して HTTP/2 に移行、そうでなければ HTTP/1.1 を使用する。

URL のホストが IPv4 または IPv6 のリテラルの場合は直接接続し、DNS 照会を行わない；その他のホストは RFC 8305 の Happy Eyeballs v2 に従って処理する：AAAA と A を並行照会し、ファミリ単位で交互にソートし、250 ミリ秒ごとに次の接続を发起し、最初成功したものが勝って残りの試行を取り消す。どちらかのファミリの照会失敗または空でも、もう一方のファミリの処理は遅延しない。

リダイレクトは既定で最大 5 跳とし、301、302、303、307、308 をサポートする。303 および 301/302 の非冪等リクエストは `GET` に変換されリクエストボディは破棄され、さらにそのボディを記述するフィールドも削除される；307/308 はメソッドと再生成可能なリクエストボディを保持し、再生成不能な場合は応答をそのまま返す。相対 `Location` は RFC 3986 に従ってマージし、`#fragment` のようなフラグメントみの参照は現在パスとクエリ文字列を保持する；クロスオリジン遷移時は `authorization`、`cookie`、`proxy-authorization`、旧 `host` フィールドを削除する。ホップ数が上限に達した場合は `ReqError::TooManyRedirect` を返す；`with_max_redirect` を 0 に設定するとリダイレクトに従わず `3xx` 応答を直接返す。

## モジュール構成

- `src/client.rs`：クライアント、ビルダー、リクエストとレスポンス、既定クライアントとプロトコル分派。
- `src/mid.rs`：`AsyncFn` ミドルウェア、`Next`、`pipe`、`Middleware` とリトライ、タイムアウト、ヘッダー注入。
- `src/auth.rs`：URL パーシングと 24 バイトインライン authority。
- `src/pool.rs`：サイトごと・総量制御のアイドル接続プールとリサイクルフック。
- `src/h1.rs`：HTTP/1.1 メッセージスキャン、ヘッダーパーシング、チャンクデコード、リクエストエンコード。
- `src/hpack.rs`：RFC 7541 静的テーブル、規範 Huffman 符号化・復号、4 KB 動的テーブル。
- `src/h2.rs`：RFC 9113 フレーム符号化・復号、双方向フロー制御、ストリーム状態機械、接続エントリポイント。
- `src/error.rs`：統一された `ReqError`、依存エラーの透過的転送。
- `tests/client.rs`：HTTP/1.1、HTTP/2、ファイルアップロード、リダイレクト、JSON、ミドルウェア、既定クライアント、TLS のエンドツーエンドテスト。
- `tests/h2.rs`：HPACK 符号化・復号、フレーム状態機械、フロー制御、キャンセルとウェイクアップのリグレッションテスト。
- `tests/miri_mem.rs`：キャンセル、半パケットリトライ、100 ストリームキャンセル、リサイクルゼロ化、1000 接続密度監査。

## テスト

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` のシミュレーション部分は Miri の Tree Borrows と厳格なソースチェック下で実行される；実回線部分是 Linux と macOS で 1000 本のキープアライブ接続を確立し、`ktls_cnt`、`user_tls_size`、`rss_delta_kb`、`kb_per_conn` を出力し、ディスクリプタ数が元に戻っていることを検証する。Linux で `ktls` を有効化しカーネルに `tls` モジュールがロードされている場合、`ktls_cnt` は 1000、`user_tls_size` は 0 であるべき；そうでない場合はユーザーランド TLS にフォールバックし、1 接続あたり 2 KB 未満の占有となる。
