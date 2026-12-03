[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio 的執行緒局部 HTTP 客戶端。

它把 URL 與連線池、HTTP/1.1 報文、HTTP/2 多路複用、HPACK、DNS、TLS 與 JSON 放在同一層，但每個部件彼此獨立：每條連線只屬於一個核，狀態由 `Rc`、`RefCell`、`Cell` 管理，熱路徑沒有鎖和原子操作。

上層可以像常見客戶端一樣寫 `get`、`post` 與 `.await`，底層仍然複用單核連線池和多路複用連線；中介軟體用 Rust 2024 的 `AsyncFn` 組合，整條鏈在編譯期單態化，不產生 `Box<dyn ...>`。

## 核心特點

- 單核無鎖：連線池、流表、流量視窗都依執行緒所有權建模，不跨核共享。
- 連線複用：HTTP/1.1 閒置連線依站點回收，`keep-alive` 回應排空後自動回池；HTTP/2 連線依站點常駐並複用。
- 協議自動協商：TLS 依 `AlpnPolicy` 提供 `h2` 與 `http/1.1`，握手後依 `alpn_protocol` 選擇多路複用或報文連線；明文可直接使用 HTTP/2 前置知識。
- 零複製上傳：`.body_file(file, offset, len)` 在明文或核心轉卸的連線上走 `send_file`；使用者態 TLS 上自動退回加密讀寫，絕不繞過記錄保護。
- 零複製接收：HTTP/2 的 `chunk_managed` 直接回傳池化框架區塊；HTTP/1.1 從連線讀取視窗複製一份後立即歸還視窗。
- 單態化中介軟體：`AsyncFn`、`Next`、`pipe` 與 `Middleware` 組成零裝箱管線，重試、逾時與驗證標頭都在編譯期內聯。
- 嚴格報文防護：衝突的 `Content-Length`、`Transfer-Encoding` 與 `Content-Length` 並存、obs-fold 等請求走私風險都會被拒絕。
- 可選 JSON：只在啟用 `json` 特性時引入 `sonic-rs`，預設建置沒有 JSON 相依。

## 快速開始

以下範例對應 `examples/req_basic.rs`，在確定性模擬後端上啟動保活伺服器端，依序演示重試中介軟體、驗證標頭中介軟體、執行緒局部 `get`/`post` 與 `into_buf`。

```rust
//! 在確定性模擬後端上運行的 HTTP/1.1 演示。
//!
//! 程式先在程序內啟動保活伺服器端，故意截斷第一個回應讓重試中介軟體有活可幹，
//! 然後分別透過帶型別的客戶端和執行緒局部便捷函數傳送請求。
//! 全程不觸碰真實通訊端，因此在任何平台都能立即跑完。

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

/// 演示伺服器端單次讀取的最大位元組數。
const READ_CHUNK: usize = 4096;

/// 連線正常後伺服器端回傳的回應體。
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

    // 第一個請求遇到被截斷的回應，重試中介軟體另開一條連線後成功。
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

    // 標頭中介軟體向一般請求注入一個欄位。
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // 便捷路徑使用執行緒局部預設客戶端。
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

    // 中介軟體建構函式只是普通值；這一行只演示不持有客戶端也能建構標頭輔助值。
    let _mid = header_mid("x-example", "value");
  });
}

/// 繼續讀取更多位元組寫入 `buf`，輸入結束時回傳 `false`。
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

/// 讀取一個請求標頭並回傳其長度。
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

/// 服務保活請求；第一個回應故意截斷。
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

## 特性開關

預設不啟用任何可選相依。

- `json`：啟用 `sonic-rs` 編解碼，增加 `.json_body()`、`Response::json()` 與 `DefaultResponse::json()`。
- `tls`：啟用 `hio_tls` 與 `rustls`，增加 HTTPS、ALPN 協商與 `ClientBuilder::with_tls_cfg`。
- `ktls`：在 `tls` 之上把 TLS 記錄層交給 Linux 核心，握手後連線不再占用使用者態 TLS 狀態；核心未載入 `tls` 模組時自動退回使用者態。

在 `Cargo.toml` 的相依項裡依需求開啟，例如同時啟用 JSON 與 TLS：`features = ["json", "tls"]`。

## 客戶端

`ClientBuilder::new(driver)` 接收一個驅動，建置後得到可複製的 `Client`。複製只增加一次引用計數，所有句柄共享連線池、解析器與 TLS 設定。

常用設定：

- `with_timeout(Duration)`：整次請求的預定期限，`.timeout()` 可依請求覆蓋。
- `with_pool_cfg(PoolCfg)`：每個站點與全域的閒置連線上限、閒置存活時間。
- `with_alpn(AlpnPolicy)`：`Http1Only`、`Auto` 或 `H2PriorKnowledge`。
- `with_default_header(name, value)`：請求缺少該欄位時注入。
- `with_max_redirect(u32)`：預設 5；設為 0 時不跟隨重定向。
- `with_resolver(Resolver)`：替換預設 DNS 解析器。
- `with_clock(Rc<dyn Clock>)`：替換閒置時間戳使用的時鐘，確定性測試中傳入模擬驅動。
- `with_tls_cfg(ClientConfig)`：使用呼叫方建置的 rustls 設定；建置時仍會覆蓋 `alpn_protocols` 並開啟流量金鑰提取。
- `with_root_cert(der)`：向預設設定追加一個 DER 信任錨。

預設 TLS 設定的根憑證集為空，HTTPS 必須明確提供信任錨或完整設定，否則握手會因無法驗證伺服器端憑證而失敗。

```rust
// system_root_li() 讀取平台憑證庫，回傳 CertificateDer 列表。
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// 也可以只呼叫 .with_root_cert(der) 追加單一信任錨。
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

`Client` 提供 `get`、`post`、`put`、`delete`、`head` 與 `request(method, url)`。`RequestBuilder` 的方法都是鏈式的：

- `header(name, value)`：追加欄位，名稱統一轉為小寫。
- `body_buf(impl IoBuf)`：複製可見前綴為記憶體體。
- `body_local(LocalBuf)`：直接移交記憶體體，不再複製。
- `body_file(file, offset, len)`：以檔案區間作為請求體。
- `timeout(Duration)`：覆蓋本次請求期限。
- `json_body(&T)`：序列化為 JSON 體並設定內容類型。
- `send()`：走預設管線傳送。
- `send_with(mid)`：在 `Client::execute` 外面再包一層中介軟體。
- `into_request()`：只解析 URL 並回傳 `Request`，便於自訂服務組合。

`Response` 公開：

- `status()`：`StatusCode`，帶 `is_success()`、`is_redirection()`、`is_client_error()`、`is_server_error()` 與 `is_informational()`。
- `header(name)`：依名稱查找到第一個欄位，大小寫不敏感。
- `header_li()`：依線序回傳全部欄位檢視。
- `chunk_managed()`：回傳下一個 `LocalBuf` 分片，結束時回傳 `None`。
- `into_buf()`：把剩餘回應體聚合到一個 `LocalBuf`。
- `json::<T>()`：把剩餘回應體解碼為 JSON。

請求體與狀態碼型別分別是 `Body`、`Method`、`StatusCode` 與 `HeaderPair`；`Method::custom` 會依 RFC 9110 的 token 語法校驗自訂方法。

## 中介軟體

中介軟體基於 `AsyncFn`：服務是任意 `AsyncFn(Request) -> Result<Response>`，中介軟體是 `AsyncFn(Request, Next<&S>) -> Result<Response>`。`pipe` 組合兩者，`Middleware` 把組合結果繼續包裝，整條鏈沒有動態分派。

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

需要保存設定的中介軟體用 `Mid` 實作：它的 `run` 方法把內部服務作為泛型參數，因此輔助函數不必命名具體服務型別，仍然完全單態化。

- `retry_mid(RetryCfg)`：只重試冪等方法；預設重試兩次。`RetryCfg` 支援 `with_max_retry`、`with_delay`、`with_backoff` 與 `with_retry_if`，內建判定覆蓋 `UnexpectedEof`、連線重置、斷管與逾時。回應體不可重放的請求（如開啟的檔案）不會重試。
- `timeout_mid(Duration)`：單次嘗試的期限，逾時回傳 `ReqError::Timeout`。
- `header_mid(name, value)`：缺少該欄位時注入。
- `bearer_auth_mid(token)`：注入 `authorization: Bearer <token>`。

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` 接入原始 `AsyncFn` 中介軟體，`Middleware::with_mid` 接入 `Mid` 建構函式，兩者可以交替鏈式組合。

## 執行緒局部預設客戶端

`install_default_client(client)` 把一個具體客戶端安裝到當前執行緒，`clear_default_client()` 清除。之後可以直接呼叫自由函數，不必明確持有客戶端：

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

自由函數包括 `get`、`post`、`put`、`delete`、`head` 與 `request(method, url)`，回傳 `DefaultRequestBuilder`，傳送後得到 `DefaultResponse`。預設槽位用 `thread_local! { LazyCell<RefCell<Option<...>>> }` 保存，未使用時不分配。

這條便捷路徑需要擦除具體驅動型別，因此每次呼叫裝箱一個本地 future；帶型別的 `Client` 與整個中介軟體管線保持零裝箱。未安裝客戶端時傳送回傳 `ReqError::NoDefaultClient`。

## 連線複用與協議協商

HTTP/1.1 連線依站點放入 `ConnPool`。回應體完全排空且 `keep-alive` 有效時，租約用 `mark_reusable` 回池；提前捨棄、協議錯誤或逾時的連線直接關閉。執行器上的 1 Hz 回收鉤子會清理過期閒置連線，`Client::idle_conn_cnt()`、`idle_site_cnt()` 可以觀察池狀態。

HTTP/2 連線依站點保存在單核對應表裡，同一連線上的多個請求各自持有獨立的 `H2Stream`。連線收到 `GOAWAY`、傳輸失敗或關閉後，下一次查找會將其移除並依需求新建；對應表設有站點上限，超過時先淘汰不可用連線。

選擇協議時：

- 明文加 `H2PriorKnowledge`：直接拆分 `TcpStream`，傳送 HTTP/2 前置知識。
- 明文加其他策略：使用 HTTP/1.1。
- TLS：握手後讀取 ALPN；協商出 `h2` 就拆分 TLS 流進入 HTTP/2，否則使用 HTTP/1.1。

URL 主機是 IPv4 或 IPv6 字面量時直接連線，不發起 DNS 查詢；其他主機依 RFC 8305 的 Happy Eyeballs v2 處理：並行查詢 AAAA 與 A，依族交錯排序，每隔 250 毫秒發起下一個連線，首個成功者勝出並取消其餘嘗試。某一族查詢失敗或為空都不會拖住另一族。

重定向預設最多 5 跳，支援 301、302、303、307、308。303 與 301/302 的非冪等請求會轉為 `GET` 並捨棄請求體，同時刪掉描述該請求體的欄位；307/308 保留方法與可重放的請求體，無法重放時原樣回傳回應。相對 `Location` 依 RFC 3986 合併，`#fragment` 這類僅片段引用保留當前路徑與查詢串，跨來源跳轉會刪除 `authorization`、`cookie`、`proxy-authorization` 與舊 `host` 欄位。跳數用盡時回傳 `ReqError::TooManyRedirect`；把 `with_max_redirect` 設為 0 則不跟隨，直接回傳 `3xx` 回應。

## 模組結構

- `src/client.rs`：客戶端、建置器、請求與回應、預設客戶端與協議分派。
- `src/mid.rs`：`AsyncFn` 中介軟體、`Next`、`pipe`、`Middleware` 與重試、逾時、標頭注入。
- `src/auth.rs`：URL 解析與 24 位元組內聯 authority。
- `src/pool.rs`：依站點和總量控制的閒置連線池與回收鉤子。
- `src/h1.rs`：HTTP/1.1 報文掃描、標頭解析、分塊解碼與請求編碼。
- `src/hpack.rs`：RFC 7541 靜態表、規範 Huffman 編解碼與 4 KB 動態表。
- `src/h2.rs`：RFC 9113 框架編解碼、雙向流量控制、流狀態機與連線入口。
- `src/error.rs`：統一的 `ReqError`，相依錯誤透明轉發。
- `tests/client.rs`：HTTP/1.1、HTTP/2、檔案上傳、重定向、JSON、中介軟體、預設客戶端與 TLS 端到端用例。
- `tests/h2.rs`：HPACK 編解碼、框架狀態機、流量控制、取消與喚醒迴歸用例。
- `tests/miri_mem.rs`：取消、半包重試、百流取消、回收歸零與千連線密度審計。

## 測試

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` 的模擬部分在 Miri 的 Tree Borrows 與嚴格來源檢查下運行；真實回環部分在 Linux 與 macOS 上建立一千條保活連線，印出 `ktls_cnt`、`user_tls_size`、`rss_delta_kb` 與 `kb_per_conn`，並校驗描述子數量回到起點。Linux 啟用 `ktls` 且核心已載入 `tls` 模組時，`ktls_cnt` 應為 1000、`user_tls_size` 應為 0；否則退回使用者態 TLS，每連線占用低於 2 KB。
