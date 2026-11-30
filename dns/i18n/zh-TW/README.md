[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio 的 DNS 解析層。它在單核非同步執行時中完成網域查詢，不再把 `getaddrinfo` 這種同步阻塞呼叫丟進執行緒池。套接字來自 [hio_net](https://docs.rs/hio_net)，收發驅動契約來自 [hio_trait](https://docs.rs/hio_trait)。

查詢封包寫入固定的堆疊緩衝區，回應在原封包上解析；解析結果依 TTL 快取於核心內，同名稱之並行查詢僅發送一次網路封包。雙棧網域依 RFC 8305 並行解析 `A` 與 `AAAA`，再以交錯的地址清單競速建連。

## 核心特點

- 免堆疊拼接的編解碼：`encode_query` 把問題寫入 512 位元組堆疊陣列，`decode_reply` 原地讀取回應。壓縮指標僅允許嚴格向後跳轉，跳轉次數、目標邊界與名稱長度皆有上限，惡意循環指標將回傳 `PointerLoop` 或 `MalformedPkt`。
- 緊湊 TTL 快取：固定上限的雙向鏈結 LRU，槽位自閒置鏈結串列重用，快取達上限後不再增長。每個項目記錄絕對過期時刻，1 Hz 回收鉤子會清除過期項目。
- 在途查詢合併：同一 `(網域, 類型)` 的並行查詢共享一個 `Notify`，只有第一個呼叫者存取網路，其餘呼叫者在喚醒後讀取同一結果。領跑者被取消時也會發布逾時結果，後續者不會永久掛起。
- 雙棧競速：先同時查詢 `AAAA` 與 `A`，成功的一組立即使用；`A` 先成功時另一組獲得 50 毫秒追趕時間，一組失敗或為空時另一組繼續等到自身查詢逾時，不會因單組失敗而提前放棄。建連時按 IPv6、IPv4 交錯排序，以 250 毫秒間隔啟動嘗試；唯一在途嘗試失敗時立即啟動下一個地址，首個成功連線會取消全部落敗任務並回收其套接字。
- UDP 與 TCP 兩條路徑：一般回應走 UDP；開啟 `tcp` 特性且驅動實作 `TcpDriver` 時，帶截斷旗標的回應自動改為兩位元組長度前綴的 TCP 查詢。
- 系統設定：`load_system_cfg` 讀取 `/etc/resolv.conf` 與 `/etc/hosts`。檔案不存在時回落到 `127.0.0.1:53` 與空主機表，沙箱與 Miri 環境下行為保持一致。

## 模組結構

- `src/codec.rs`：`QType`、`encode_query`、`decode_reply`、`DnsReply` 與壓縮指標防護。
- `src/conf.rs`：`DnsCfg`、`parse_resolv_conf`、`parse_host_file` 與 `load_system_cfg`。
- `src/cache.rs`：`DnsCache`、`QueryKey`、LRU 槽位表與在途查詢合併。
- `src/resolver.rs`：`Resolver`，負責主機表、快取、UDP 查詢與 TCP 回退。
- `src/eyeball.rs`：地址交錯、雙棧解析競速與建連競速。
- `examples/dns_resolve.rs`：完整示範解析、地址交錯與競速。

## 使用範例

以下完整可執行範例對應 `examples/dns_resolve.rs`：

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

## 解析介面

`Resolver::resolve` 依主機表、TTL 快取、在途合併、UDP 查詢的順序取值，回傳請求類型的地址清單。網域會統一轉為小寫並去掉結尾句點；IP 字面值直接回傳自身。

`Resolver::resolve_auto` 在開啟 `tcp` 特性時可用。它先走同一條 UDP 路徑，收到截斷旗標後自動改用 TCP 查詢，並將完整結果寫入同一個快取。

`connect_happy` 同樣經由 `Resolver::resolve_auto` 解析雙棧地址，因此截斷的 UDP 回應會先補走 TCP，再進入建連競速。

`Resolver::new` 使用系統時鐘和預設快取；`Resolver::with_cache` 接受自訂快取，便於測試或共享既有結果。

## 編解碼介面

`QType` 表示 `A` 或 `AAAA`。`encode_query` 在呼叫者的 512 位元組陣列中寫出一則遞迴查詢並回傳長度；`decode_reply` 校驗交易編號、回應位與壓縮指標，擷取截斷旗標、最小 TTL 與地址記錄。

## 設定介面

`DnsCfg` 儲存名稱伺服器清單、主機表、單次逾時與重試輪數。預設逾時 250 毫秒，重試兩輪。

`parse_resolv_conf` 與 `parse_host_file` 是純文字解析函式，不存取檔案系統。`load_system_cfg` 讀取平台檔案並填入設定；檔案不存在時保留環回伺服器與空主機表。

## 快取介面

`DnsCache` 以 `QueryKey` 為鍵儲存地址清單。`insert` 依秒級 TTL 寫入，`get` 讀取並刷新 LRU 次序，`evict_expired` 立即清除過期項目。快取建立時若已進入核心內容，會自動註冊 1 Hz 回收鉤子。

## 競速介面

`interleave_addr_li` 依 IPv6、IPv4 交錯產生目標地址清單。

`race_resolve` 並行解析兩組地址，先到的一組立即使用，另一組獲得 50 毫秒追趕時間。

`race_connect` 依指定間隔逐個啟動連線嘗試，首個成功結果回傳後取消其餘任務。

`connect_happy` 在開啟 `tcp` 特性時可用，將解析、地址交錯與建連競速合成一次呼叫，回傳獲勝的串流與對端地址。
