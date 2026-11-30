[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio の DNS 解決レイヤ。単核非同期ランタイム内でドメイン名クエリを完了し、`getaddrinfo` のような同期ブロッキング呼び出しをスレッドプールに投げることなく処理する。ソケットは [hio_net](https://docs.rs/hio_net)、収発駆動契約は [hio_trait](https://docs.rs/hio_trait) を由来とする。

クエリパケットは固定のスタックバッファに書き込まれ、応答は元パケット上でパースされる。パース結果は TTL ごとにコア内でキャッシュされ、同名の並行クエリはネットワークパケットを一度だけ送信する。デュアルスタックのドメイン名は RFC 8305 に基づき `A` と `AAAA` を並行解決し、交互排列されたアドレスリストで接続レースを行う。

## コア機能

- ヒープ結合なしの符号化・復号化：`encode_query` はクエリを 512 バイトのスタック配列に書き込み、`decode_reply` はインプレースで応答を読み取る。圧縮ポインタは厳密に後方ジャンプのみを許可し、ジャンプ回数・対象境界・名称長にすべて上限が設定される。悪意のあるループポインタには `PointerLoop` または `MalformedPkt` が返される。
- コンパクトな TTL キャッシュ：固定上限の doubly-linked LRU で、スロットは空きリンクリストから再利用され、キャッシュが上限に達した後は増加しない。各エントリは絶対期限時刻を記録し、1 Hz 回収フックが期限切れエントリを削除する。
- 進行中クエリマージ：同一 `(ドメイン名, 種別)` の並行クエリは一つの `Notify` を共有し、最初の呼び出し元のみがネットワークにアクセスし、残りの呼び出し元はウェイクアップ後に同一の結果を読み取る。リーダーがキャンセルされた際もタイムアウト結果が公開され、後続の呼び出し元は永久に停止しない。
- デュアルスタックレース：まず `AAAA` と `A` を同時にクエリし、成功したファミリを即座に使用する。`A` が先に成功した場合、もう一方のファミリは 50 ミリ秒のキャッチアップ猶予を得る。一方のファミリが失敗または空の場合、もう一方のファミリは自身のクエリタイムアウトまで待ち、単一ファミリの失敗で早期に諦めない。接続時は IPv6・IPv4 を交互に並び替え、250 ミリ秒間隔で試行を開始。唯一の進行中試行が失敗すると即座に次のアドレスを開始し、最初の成功接続は全敗北タスクをキャンセルしてそのソケットを回収する。
- UDP と TCP の 2 経路：通常応答は UDP を通る。`tcp` 機能を有効化かつドライバが `TcpDriver` を実装している場合、切り詰めフラグ付きの応答は 2 バイト長プレフィックスの TCP クエリに自動切替される。
- システム設定：`load_system_cfg` は `/etc/resolv.conf` と `/etc/hosts` を読み込む。ファイルが欠如する場合、`127.0.0.1:53` と空ホストテーブルにフォールバックし、サンドボックス環境と Miri 環境で挙動が一致する。

## モジュール構成

- `src/codec.rs`：`QType`、`encode_query`、`decode_reply`、`DnsReply` と圧縮ポインタ防御。
- `src/conf.rs`：`DnsCfg`、`parse_resolv_conf`、`parse_host_file` と `load_system_cfg`。
- `src/cache.rs`：`DnsCache`、`QueryKey`、LRU スロットテーブルと進行中クエリマージ。
- `src/resolver.rs`：`Resolver`。ホストテーブル、キャッシュ、UDP クエリ、TCP フォールバックを担当。
- `src/eyeball.rs`：アドレスの交互配置、デュアルスタック解決レースと接続レース。
- `examples/dns_resolve.rs`：解決、アドレスの交互配置、レースの完全デモ。

## 使用例

以下の完全実行可能な例は `examples/dns_resolve.rs` に対応する：

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## 解決インターフェース

`Resolver::resolve` はホストテーブル、TTL キャッシュ、進行中マージ、UDP クエリの順で値を取得し、要求種別に応じたアドレスリストを返す。ドメイン名は統一して小文字化され末尾のピリオドが除去される。IP リテラルはそのまま自身を返す。

`Resolver::resolve_auto` は `tcp` 機能を有効化時に利用可能。まず同じ UDP 経路を通過し、切り詰めフラグを受け取った後 TCP クエリに自動切替し、完全な結果を同一キャッシュに書き込む。

`connect_happy` も `Resolver::resolve_auto` 経由でデュアルスタックアドレスを解決するため、切り詰められた UDP 応答はまず TCP を経由して補完し、その後接続レースに入る。

`Resolver::new` はシステムクロックとデフォルトキャッシュを使用。`Resolver::with_cache` はカスタムキャッシュを受け取り、テストや既存結果の共有を容易にする。

## 符号化・復号化インターフェース

`QType` は `A` または `AAAA` を表す。`encode_query` は呼び出し元の 512 バイト配列に 1 つの再帰クエリを書き込み長を返す。`decode_reply` はトランザクション ID、応答ビット、圧縮ポインタを検証し、切り詰めフラグ、最小 TTL、アドレスレコードを抽出する。

## 設定インターフェース

`DnsCfg` はネームサーバーリスト、ホストテーブル、単回タイムアウト、リトライラウンド数を保持する。デフォルトタイムアウトは 250 ミリ秒、リトライは 2 ラウンド。

`parse_resolv_conf` と `parse_host_file` は純粋なテキストパーサーで、ファイルシステムにアクセスしない。`load_system_cfg` はプラットフォームファイルを読み込み設定に埋め込む。ファイルが存在しない場合、ループバックサーバーと空ホストテーブルを維持する。

## キャッシュインターフェース

`DnsCache` は `QueryKey` をキーにアドレスリストを保持する。`insert` は秒単位 TTL で書き込み、`get` は読み取りつつ LRU 順序をリフレッシュ、`evict_expired` は期限切れエントリを即座に削除する。キャッシュ生成時に既にコアコンテキスト内にある場合、1 Hz 回収フックが自動登録される。

## レースインターフェース

`interleave_addr_li` は IPv6・IPv4 を交互にターゲットアドレスリストを生成する。

`race_resolve` は 2 ファミリのアドレスを並行解決し、先に到着したファミリを即座に使用し、もう一方は 50 ミリ秒のキャッチアップ猶予を得る。

`race_connect` は指定間隔で接続試行を 1 つずつ開始し、最初の成功結果が返された後残りのタスクをキャンセルする。

`connect_happy` は `tcp` 機能を有効化時に利用可能。解決、アドレスの交互配置、接続レースを 1 回の呼び出しに統合し、勝利したストリームと対側アドレスを返す。
