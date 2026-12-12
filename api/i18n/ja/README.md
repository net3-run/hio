# hio_api

hio スレッドローカル並行ランタイムと [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) の列形式バイナリ符号化・復号化に基づく、統一 HTTP（HTTP/1.1、HTTP/2、HTTP/3）、動的証明書キャッシュおよびストリーミングバッチ処理フレームワーク。

RPC リクエストは一律 PUT を採用し、入力・出力・業務エラーすべてに icode エンコーディングを使用する。単一リクエストで複数経路の並行呼び出しとサーバーサイドのストリーミングプッシュに対応し、純粋な規約ベースのゼロマクロ走査により増分列挙型とブラウザエンド呼び出しモジュールを自動生成する。

## 設計目標

- マルチプロトコルサーバーの統一：デフォルトで HTTP/1.1 を提供し、feature により TLS、HTTP/2、独自開発の QUIC、HTTP/3 を必要に応じて有効化し、対外に一貫したルーティングとストリーミングレスポンスの抽象を公開する。
- スレッドローカル・ロックフリーアーキテクチャ：hio の各コア専用イベントループモデルを継承し、ホットパスにはコア間ロック、アトミック操作、動的ディスパッチによるボックス化を導入しない。ミドルウェアチェーンはコンパイル時に単一態化される。
- グループ化バッチ処理とマルチストリーム：ルーティングに独立ミドルウェアをマウントでき、同一ルーティングの並行呼び出しを 1 回の PUT 送信にまとめる。サーバー側は並行実行し、完了順に明示的なフレーム分割でストリーミング書き戻しを行う。また単一呼び出しにおけるサーバーからの継続プッシュにも対応する。
- ヘッダー書き込みバリア機構：コードジェネレータはコンパイル時にインターフェースのシグネチャに SetCookie または SetHeader が含まれるかをスキャンし、RpcHandler::writes_head を生成する。サーバー側はすべてのヘッダー書き込み呼び出しが終了するまでレスポンスヘッダーの送信を保留し、すべてが準備完了した時点でヘッダーをまとめて送信してストリーム出力を再開する。
- シングルコア・ロックフリー・動的証明書キャッシュ：SNI ごとに必要に応じてロードし並行リクエストを統合する。ワイルドカード共有と期限切れコールバックに対応し、同一キャッシュインスタンスから ALPN ごとに TCP と QUIC のサーバー設定をそれぞれ出力する。
- 純粋な規約ベース・ゼロマクロ・コード生成：Rust の構文解析を用いて規約ディレクトリと公開非同期関数をスキャンし、番号が決して再利用されない関数 enum とディスパッチャをインクリメンタルに維持する。さらに [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) に準拠して、必要に応じたツリーシェイキング対応の JS モジュールと完全な型宣言を生成する。
- 透過的な自動バッチングと CAPTCHA 再試行：ブラウザランタイムはルーティングごとにマイクロタスクとして自動バッチングを実行し、サーバーサイドのストリーミング呼び出しは独立送信されキャンセルにも対応する。CAPTCHA ステータスコードがトリガーされた場合、ポップアップを統合せず、呼び出しごとに独立して再送信し、リクエストヘッダーを通じて認証情報を返す。
- ゼロダウンタイム再起動とグレースフルシャットダウン：ShutdownFlag シグナルによるシャットダウン排空を統合し、Linux 向けに systemd と連携するパケットロスゼロのホットリスタートフローを提供する。TCP 移行と DCID 符号化に基づく QUIC カーネルルーティングをカバーする。

## モジュール構成

api ディレクトリには上位レイヤーの RPC スイートのみを保持する：

- api/core（hio_api_core）：icode ベースのストリーミングバッチ処理カーネル。明示的なレスポンスフレーム分割、State ステータスコード、Ctx リクエストコンテキストとプロパティ読み取り、同一バッチの抽出器キャッシュ、RpcHandler::writes_head ヘッダー書き込みバリア、StreamTx を定義する。
- api/cookie（hio_api_cookie）：デバイス Cookie ミドルウェアと DeviceId 抽出器。1 つの i Cookie が固定長の識別子と発行日を保持する。
- api/captcha（hio_api_captcha）：CAPTCHA 再試行の認証情報抽出器。c ヘッダー内のパディングなし base64url をデコードする。
- api/gen（hio_api_gen / hio-api-gen）：Rust 構文スキャンとコード生成のコマンドラインツール。clap_args でパラメータを解析し、インクリメンタルに安定した Func enum、サーバー側ディスパッチャ、フロントエンドのエンコード/デコードモジュール、型宣言を出力する。
- api/js：ブラウザ側ランタイムの _.js。マイクロタスク自動バッチングキュー、ストリーミングフレーム解析、CAPTCHA 独立再試行、ステータスコードフックを提供する。

## バックエンドのエルゴノミクス

### 純粋な規約ベース・ゼロマクロ・インターフェース定義

[hpc](https://github.com/i18n-site/hpc) のディレクトリ規約を参照し、ルートディレクトリ下の公開サブモジュールをスキャンすればそれがルーティンググループに対応する。サブモジュール内の公開非同期関数は直接インターフェースとして公開され、ビジネス関数にプロシージャマクロを付与する必要はない。

ディレクトリマッピングの例は以下の通り：

- api/mod.rs の pub mod pub_api はルーティングモジュール gen::pub_api として公開される
- api/auth.rs の pub async fn signin は当該グループ配下のインターフェースとして公開される

パラメータは構文解析段階で型に基づき自動的に区別される：

- フレームワークのプリミティブとハンドル（&Ctx、SetCookie、SetHeader、StreamTx）は、フロントエンドのパラメータリストに含まれない。
- 抽出器はすべて Ext を通して統一的に宣言する。例：Ext(user): Ext<AuthUser>。ビジネス型は完全なパスで記述する（例：Ext<hio_srv_mw::Ip>、Ext<hio_api_cookie::DeviceId>）。サーバーコンテキストによって自動抽出される。
- 残りのすべてのパラメータは宣言順序に従いフロントエンド呼び出しの引数にマッピングされ、全体が icode でエンコードされて送信される。

ビジネス関数の記述例：

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// 単項呼び出し：カスタムエラー型が不要な場合は第 2 ジェネリック引数を省略
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// カスタム抽出器と強型ビジネスエラー
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// レスポンスヘッダー書き込みインターフェース：シグネチャに SetCookie または SetHeader が含まれる場合、生成コードの writes_head で true とマークされる
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // CAPTCHA ステータスコードをオプションの challenge ペイロード付きで返す
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // ビジネスエラーは ? により強型エラーフレームに自動変換される
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// サーバー側ストリーミングプッシュ：StreamTx 経由でエントリを継続的に送信
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // クライアントが切断された場合、send がエラーを返し、即座に終了して上流タスクを解放する
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### 抽出器と同一バッチキャッシュ

同一バッチの並行呼び出しはリクエストコンテキスト Ctx を共有する。カスタム抽出器が Extract を実装した後、同一バッチ内では TypeId でスレッドローカルコンテキストにキャッシュされ、複数の並行サブ呼び出しによるログイン状態やデータベースの重複クエリを回避する。

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // フレームワークステータスコードで現在のサブ呼び出しを直接中断する
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### ヘッダー書き込みバリアと並行実行

HTTP レスポンスヘッダーは最初のレスポンスボディチャンクより前に送信されなければならない。そうでなければ、サーバー側は以降 Set-Cookie を送信できなくなる。

コードジェネレータはビジネス関数のシグネチャに基づき RpcHandler::writes_head(&self, func_id: u32) -> bool を生成する。サーバー側はバッチ内にヘッダー書き込み呼び出しが含まれるかどうかに応じて出力モードを切替する：

- 通常バッチにヘッダー書き込みインターフェースが含まれない場合、外層ミドルウェアはヘッダー書き込み後すぐに HTTP レスポンスヘッダーを送信し、サブ呼び出しは並行実行されて完了順にフレームが書き戻される。
- バッチに書き込みヘッダーインターフェースが含まれる場合、すべてのサブ呼び出しは引き続き同時に並行して開始されますが、すべての書き込みヘッダーインターフェースが終了するまで HTTP レスポンスヘッダーの送出は一時保留されます。先に完了した通常の呼び出しフレームはメモリバッファに一時的に保存され、最後の書き込みヘッダーインターフェースが完了するか、または早期に終了した時点でレスポンスヘッダーが統合・即時送信されます。その後、バッファが空にされ、ストリーム出力が直接送信される状態に復元されます。

### ルーティング、ミドルウェア、および起動

ルーティングはチェーン式のジェネリック組み立てを採用し、通常の HTTP ルーティングとグループ化されたバッチ処理ルーティングの共存をサポートします。すべてのルーティングとミドルウェアはコンパイル時に単一状態で組み合わされ、動的なディスパッチオーバーヘッドは発生しません。レイヤーは登録順に内側から外側へとラップされ、後から登録されたレイヤーが外側に位置し、最初にリクエストを受信します。

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // 公開グループ：デバイス識別クッキーミドルウェアをマウント
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // 認証グループ：必要に応じて独立したミドルウェアをマウントした後、メインルーティングに統合可能
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // 通常の HTTP ルーティング
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // 共通の外部レイヤーミドルウェア
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // デバイスクッキーのクロスオリジンには資格情報の明示的な有効化が必要
        .with_credential(true)
        // CAPTCHA 再試行ヘッダーは明示的に許可する必要がある
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

基盤となる hio_srv::Server は、明示的な起動エントリとして Server::on(core, addr) と Server::with_listener(listener) を提供します。h3 機能を使用すると、with_alt_svc と serve_h3(app, h3_cfg) を介して、同じポートで HTTP/1.1、HTTP/2、HTTP/3 を同時にサービスでき、同一のルーティング、ミドルウェア、および停止フラグを共有できます。

### ミドルウェアとリクエストツール

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) と [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) を参照し、スレッドローカルミドルウェアと抽出器として抽出・実装します。デバイスクッキーは `hio_api_cookie` によって提供され、汎用 HTTP ミドルウェアは `hio_srv_mw` によって提供され、CAPTCHA 資格情報は `hio_api_captcha` によって提供されます。

- CookieI：i クッキーを1つのみ使用し、その値は16バイトのデバイス識別子と固定長の4文字の発行日で構成されます。存在しないか不正な場合は、ランダムバイトを生成して base64url でエンコードし、HttpOnly、Secure、Path=/、Partitioned の属性で配信します。有効期限は上限の400日に設定されます。
- 自動更新：発行日がデフォルトの約12日の更新間隔を超えているか、未来の日付である場合、同じ i を再送信して発行日を更新します。間隔内のリクエストではレスポンスヘッダーは書き込まれません。エッジプロキシは最初の22文字を安定したルーティングキーとして使用します。
- ドメインポリシー：デフォルトでは CookieDomain::AUTO_TLD を使用し、リクエストの Host から末尾のトップレベルドメインタグを抽出します（with_tld_level でタグ数を調整可能）。また、CookieDomain::fixed で固定ドメインを指定したり、CookieDomain::HOST_ONLY で現在の Host のみに適用したりすることもサポートします。
- RealIp：デフォルトではプロキシのリクエストヘッダーを信頼しません。trusted() を呼び出すと、CF-Connecting-IP、X-Real-IP、X-Forwarded-For の優先順位に従ってクライアントの真のアドレスを解析します。一致しないか、信頼が有効でない場合は、接続のピアアドレスにフォールバックします。
- CaptchaToken：再試行リクエストヘッダー c に含まれる base64url 形式の CAPTCHA 資格情報を読み取り、コンテキストに注入してインターフェースによる検証に供します。
- Cors：CorsOrigin::Any、CorsOrigin::Echo、CorsOrigin::Fixed をサポートし、OPTIONS プリフライトリクエストを自動的にインターセプトして 204 を返します。デフォルトでは content-type のみを許可し、CAPTCHA ヘッダーは allow_header(hio_api_captcha::CAPTCHA_HEADER) を介して追加されます。
- BodyLimit：ミドルウェア段階でリクエストボディのバイト長上限を検証し、超過した場合は 413 Payload Too Large を返します。
- TraceLog：対応する Info ログターゲットが有効な場合、各リクエストのメソッド、パス、ステータスコード、ピアアドレス、およびマイクロ秒単位の処理時間を記録します。

## ワイヤプロトコルとステータスコード

### リクエストとレスポンスのフレーム分割

リクエストメソッドは PUT に固定され、リクエストボディは単一の icode でエンコードされた CallLi となります。

- id_li：呼び出しシーケンス番号のリスト。同一バッチ内ではシーケンス番号は重複しません。
- func_li：関数列挙型番号のリスト。
- arg_li：対応する入力パラメータの icode エンコード済みバイトリスト。

レスポンスは HTTP 200 を返し、HTTP/1.1 の Transfer-Encoding: chunked または HTTP/2、HTTP/3 の DATA ストリーム内では明示的な長さによるフレーム分割を使用します。解析は転送層のパケット境界から独立しています。

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

同一バッチ内の異なる call_id は、実際の完了順に書き戻されます。サーバー側のストリームインターフェースは、同一の call_id に対して複数の StreamItem フレームを連続して送信し、最後に StreamEnd またはエラーフレームを送信します。call_id が 0 の場合、バッチ全体のデコード失敗、件数またはサイズの上限超過など、バッチレベルのフレームワークエラーを示します。

### ステータスコードの定義

基盤では u8 を使用して単一の呼び出しステータスを表し、フレームワークは以下の意味を保持します。

- Ok：単一呼び出しが成功。ペイロードは戻り値の icode バイト。
- StreamItem：ストリームによる単一データのプッシュ。ペイロードはエントリタイプの icode バイト。
- StreamEnd：ストリームプッシュの正常な終了。ペイロードは空。
- Err：ビジネス層からエラーが返された。ペイロードはインターフェースエラータイプの icode バイト。
- Captcha：人間確認（CAPTCHA）が必要。ペイロードは任意の CAPTCHA チャレンジデータ。
- NeedSignin：ログインしていないか、ログイン状態が無効。
- NoPermission：権限が不足。
- RateLimit：レート制限に抵触。
- MissFunc：関数番号が存在しないか、非公開化済み。
- ArgsInvalid：リクエストボディ、入力パラメータ、または CAPTCHA リクエストヘッダーのデコードに失敗。
- BatchLimit：単一バッチの呼び出し件数またはペイロードサイズが上限を超え。
- Internal：サーバー側の予期せぬ内部エラー。
- MiddlewareErr：ミドルウェアによる拒否または実行失敗。

### CAPTCHA 再試行メカニズム

複数の並行サブ呼び出しが同時に CAPTCHA をトリガーした場合、フロントエンドは CAPTCHA ポップアップを統合せず、各 call_id ごとにユーザーが登録した非同期 CAPTCHA 関数を独立してトリガーします。資格情報を取得した後、PUT リクエストを個別に再送信し、HTTP リクエストヘッダー c を介して base64url 形式の資格情報をサーバーに直接送信します。

## コード生成と増分進化

### スキャンとコマンド引数

コマンドラインツールは clap_args をベースに引数を解析し、指定されたソースコードディレクトリ内の公開モジュールと関数をスキャンします。

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- 位置引数：Rust API のソースコードディレクトリパス（mod.rs または lib.rs を含む）。
- --rs：生成される Rust の列挙型、ルーティングバインド、およびディストリビュータの出力ディレクトリ。
- --js：生成されたフロントエンドのエンコード/デコード、インターフェース関数、型宣言の出力ディレクトリ
- --runtime：生成コード内でフロントエンドランタイムをインポートするパス。デフォルトは ./_.js
- --icode-pkg：生成コード内で icode の基本ランタイムパッケージ名をインポート。デフォルトは @i18n.site/icode
- --bigint-type：指定された型エイリアスを BigInt のエンコード/デコード（u64n または i64n）にマッピング。カンマ区切りまたは複数回の指定に対応

### 増分安定化された列挙型と入力パラメータ構造の生成

スキャンのたびに既存の生成ファイルを読み込み、関数の完全名に基づいて元の番号と照合します。新規関数には順次番号を割り当て、削除された関数はコメントとして番号プレースホルダーを保持し二度と再利用しません。後日同名の関数が復元された場合も元の番号を引き続き使用するため、グレーリリースやホットリスタート時の前後バージョン間のプロトコル互換性が確保されます：

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

業務関数のフレームワークパラメータ以外の入力パラメータについては、以下のルールで自動処理します：

- 業務パラメータがゼロの場合は空のペイロードを直接送信し、追加の構造体は生成しません。
- 唯一の業務パラメータ自体がカスタム構造体である場合、その構造体を直接再利用します。
- 単一のスカラー、コンテナ、列挙型入力、および複数パラメータの関数については、生成ファイル内に隠し入力構造体を自動合成し、icode のメタデータ末尾注を付加します。これにより、後日末尾にオプションパラメータを追加しても旧クライアントとの互換性が損なわれません。
- 業務関数が &str または &[u8] でパラメータを受け取る場合、生成される入力構造体にはライフタイムパラメータが自動で付与され、リクエストバッファからゼロコピーで借用デコードされます。末尾に連続する Option パラメータには icode のデフォルト値マーカーが自動で付加されます。

### 型の到達可能性の追跡と検証

スキャナーは各ルートで公開されているインターフェースのルート型から出発し、入力パラメータ、戻り値、StreamTx エントリ、業務エラーをたどって、モジュールやワークスペースをまたいで参照されるカスタム構造体、列挙型、型エイリアスを追跡します：

- インターフェースから実際に到達可能な型のみを生成し、内部のプライベートなデータ構造はフロントエンドに公開されません。
- ジェネリック構造体はインターフェースの実引数に基づいて単一化・展開され、type エイリアスは自動的に透過的にマッピングされます。
- フィールドに付与された skip および定数 default 属性を同期します。デフォルト値に静的側で評価できない複雑な式が含まれる場合、スキャン時にエラーとなります。
- 完全な64ビット精度が必要な整数型については、--bigint-type を使用して指定されたエイリアスを BigInt のエンコード/デコードにマッピングし、ブラウザの倍精度浮動小数点による精度損失を回避できます。
- 到達可能なカスタム型に icode の Encode または Decode の派生が欠けている場合、スキャン段階で直接ファイルパスを特定してエラーを報告します。

### JS 生成物の構造とコメントの透過伝達

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) の静的コンパイルスタイルを参考に、純粋な Rust でフロントエンドコードを生成します。ホストとなる Node や Bun のランタイム依存は不要です：

- 構造体とタプルはコンパクトな位置配列表現を引き続き使用し、コンパイル時に再利用されるネイティブコンバイナを共有の _e.js と _d.js に抽出します。同一シグネチャの型は自動で再エクスポートされ再利用され、バンドラと組み合わせて必要に応じてツリーシェイキングが行われます。
- 構造体用にフィールドインデックス定数オブジェクトも同期生成します。これにより、配列のデストラクチャリングだけでなく、インデックス定数による名前でのフィールドアクセスも可能になり、オブジェクトラップのオーバーヘッドをゼロに保ちます。
- ペイロードなしの列挙型は名前付き整数定数オブジェクトとして生成され、ペイロード付きの列挙型は識別可能なタプル共用体として生成されます。業務エラーの列挙型と構造体は、対応する呼び出しのエラーデコーダに自動でバインドされます。
- 各インターフェースファイルは ./_.js から基本呼び出しプリミティブをインポートし、関数番号、入力パラメータエンコーダ、出力パラメータデコーダ、エラーデコーダを自動でバインドします。
- 完全な .d.ts 宣言ファイルも同時に生成し、TypeScript の名前付きタプルを利用して、すべてのフィールド名、フィールドインデックス定数型、列挙型バリアントの定義を保持します。
- Rust ソースコード内のドキュメントコメントを抽出し、生成された .js と .d.ts の関数、パラメータ、構造体、フィールド、列挙型バリアントに自動で透過伝達します。

## フロントエンドの人間工学

### ランタイム設定

フロントエンドランタイム ./_.js は、State、StatusError、および以下の環境設定フックをエクスポートします：

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// インターフェースのベースアドレスまたはルートプレフィックスを設定
setBase('/api')

// オプション：一括処理の上限を調整（デフォルトは1バッチあたり最大64件、256 KiB）
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// 非同期認証コードポップアップのロジックを登録。トリガーされるたびに個別に呼び出され、マージされません
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// グローバルステータスコードフックを登録。戻り値は購読解除に使用可能
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### 業務呼び出しと自動一括処理

生成されたフロントエンド関数は通常の非同期関数と同じです。ランタイムはルートごとに送信待ちキューを維持し、末尾のオプションパラメータで signal と headers を渡すことができます：

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// 同じイベントループ内で同一ルートに送信される呼び出しは、マイクロタスクを介して自動的に1回の PUT にマージされます
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// デストラクチャリングまたは構造体のインデックス定数でフィールドにアクセスでき、追加のラップオブジェクトは不要です
const [uid, name] = user
console.log(uid, name, user[User.name])

// 強型付けされた業務エラーは自動的にデコードされた後、スローされます
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('パスワードが間違っています')
  }
}

// サーバーからのストリーミングプッシュは AsyncIterable を返し、AbortSignal による能動的な中断をサポートします
const ac = new AbortController()
for await (const chunk of complete('こんにちは', { signal: ac.signal })) {
  processChunk(chunk)
}
```

一括処理と直接送信のルール：

- 同一ルートの単一呼び出しはキューに入れられ、最初のエントリが追加された時点でマイクロタスクをスケジュールして一括でフラッシュします。キューのエントリ数またはエンコードバイト数が上限に達した場合、直ちに前倒しで送信します。
- 認証コードリクエストヘッダー c を伴う再試行呼び出し、1バッチのバイト閾値を超える超大規模ペイロード、およびサーバーからのストリーミング呼び出しは、一括処理キューを自動的にバイパスし、独立して PUT リクエストを送信します。これにより、フロントエンドでストリーミングリクエストがキャンセルされても、同一バッチの短い呼び出しが誤って中断されるのを防ぎます。

## 動的証明書キャッシュ

複数ドメインの TLS および QUIC シナリオ向けに、証明書ロード契約とシングルコア・ロックフリーキャッシュを提供します：

- ストレージの分離と適応：hio_cert_trait::CertLoader は Send 制約を要求せず、内部でスレッドローカルの接続プールを直接保持できます。load はオプションの SNI を受け取り（SNI なしの場合は CertScope::Default を返すことができ）、Exact と Wildcard の範囲をサポートします。
- 並行処理時のマージと淘汰：hio_cert::CertStore はシングルコアの Rc で共有され、並行して到着した同一ドメインの冷たいロードは1回の外部参照にマージされ、タイムアウト制御を受けます。S3-FIFO と LRU の淘汰戦略、空結果とエラーのネガティブキャッシュ、およびバックグラウンドの定期クリーンアップをサポートします。
- 期限切れ時の安全な削除：証明書の期限切れが検出された場合、葉証明書の SHA-256 フィンガープリントを含む ExpiredCert を CertLoader::remove に渡します。これにより、並行して再発行が行われるシナリオで新しい証明書を誤って削除するのを防ぎます。
- プロトコルをまたいだ再利用：同一の CertStore は、resolve_tcp と resolve_quic を介して、それぞれ設定済みの ALPN リストに従って TCP と QUIC のサーバー構成を生成・キャッシュし、SniResolve インターフェースを実装して TLS ハンドシェイクに直接接続します。

## 優雅なシャットダウンと中断なしの再起動

### シャットダウンシグナルと接続の排空

サーバー側は hio_signal::ShutdownFlag（Server::with_shutdown_flag またはファサードの Server::with_ctrl_c）を介して中断・終了シグナルを監視します：

- シグナルを受信すると直ちに新規接続の受け入れを停止し、アイドル状態の長寿命接続を呼び出してクローズします。同時に、アクティブな HTTP/2 および HTTP/3 接続に GOAWAY フレームを送信し、クライアントへの移行を通知します。
- 保留中のリクエストとアクティブなストリームが drain_timeout 時間内に自然に完了するのを待ち、タイムアウト後は残りの接続を順次回収してプロセスを終了します。

### Linux のホットリスタートと systemd の連携

Linux のコアごとに独立したイベントループアーキテクチャを対象とし、hio_restart と hio_quic_dcid が連携してパケットロスゼロのホットリスタートを実現します：

- カーネルによる負荷分散と TCP 移行：各ワーカーコアは SO_REUSEPORT を介してポートをリッスンします。Linux 環境では KernelRouter が共有マッピングテーブルを作成し、BpfProg（BPF_PROG_TYPE_SK_REUSEPORT）をアタッチします。新しいインスタンスの準備が整うと active_gen の世代を切り替えて新規接続を新プロセスに割り当て、net.ipv4.tcp_migrate_req と連携してまだ accept されていないハンドシェイク接続を移行します。
- DCID に基づく QUIC ルーティング：QUIC サーバーはマジックナンバーのバージョン、世代番号、ワーカーコア番号を宛先接続識別子 DcidRoute にエンコードします。アップグレード期間中、eBPF プログラムはロングヘッダーのハンドシェイクパケットを新世代に配信し、旧世代番号が付いたショートヘッダーのパケットは旧プロセスの対応するコアに送り返します。旧プロセスは HTTP/3 の GOAWAY を発行してクライアントの移行を誘導します。
- systemd との連携フロー：サービスユニットは Type=notify モードを採用し、SdNotify を介して systemd に Ready、Reloading、Stopping の状態を報告します。また、Unix ドメインソケットを介して BPF マッピングテーブルのファイル記述子を渡した後、旧インスタンスに排空を通知します。
- 開発機および制限付き環境でのフォールバック：macOS や CAP_BPF / CAP_NET_ADMIN 権限がない環境では、Unix ドメインソケットの SCM_RIGHTS（handoff_listener）を介してリッスンファイル記述子を渡す方式に自動的にダウングレードし、GOAWAY と組み合わせて接続の排空を行います。
