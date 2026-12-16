# hio

每核單執行緒的非同步執行時期門面。應用只依賴這一個 crate，平台後端在編譯期靜態選定：Linux 用 io_uring 或 epoll，macOS 用 kqueue，Windows 用 IOCP，裸機用板卡提供的完成環。

包名與庫名均為 `hio`。排程組、通道種類標籤與 kTLS 轉換等接線符號標為 `#[doc(hidden)]`；`DriverCfg`、`PollMode` 等後端契約改由 `hio::r#trait` 暴露，公開面以下述模組為準。

各層按需啟用：網路（TCP/UDP/UDS）、檔案、DNS、TLS、HTTP 客戶端、訊號、計時器、跨核心排程與通道。沒有全域工作窃取，也沒有跨核心共享狀態；每個核心擁有自己的驅動、緩衝池與任務佇列，跨核心只透過訊息與喚醒協作。

## 核心特點

- 單依賴：應用只寫 `use hio::...`，後端與領域包由特性靜態裝配，平台選擇不落於每次調用。
- 每核心獨佔：一個 `Runtime` 驅動一個核心，任務不要求 `Send`，驅動、緩衝池與佇列都不跨執行緒。
- 靜態平台別名：`PlatPlatform`、`PlatDriver` 與 `PlatTopo` 在編譯期綁定目標系統，業務程式碼據此單態化；`PlatWake` 是 `local_wake` 回傳的喚起句柄。
- 硬體檔位：`RuntimeBuilder` 依預設與硬體偵測推導環深、等待方式與阻塞池上限，`Runtime::profile` 回報實際生效值。
- 雙模入口：`Runtime::block_on` 手動驅動，`#[hio::main]` 與 `#[hio::test]` 在編譯期裝配單核或對稱多核入口。
- 正交特性：網路、檔案、DNS、TLS、HTTP、訊號、通道、跨核心網格各自門控，未啟用的層不進入依賴圖。
- 裸機介面：`target_os = "none"` 下以 `#![no_std]` + `alloc` 編譯，保留領域型別，去除宿主專用的 `Runtime`。

## 使用與介面

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // 組建單核心執行時，事件迴圈綁定目前執行緒。
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // 任務無需 Send，可以捕獲 Rc 與 RefCell 等單執行緒狀態。
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### 單核心執行時

`Runtime::new` 以預設配置組建；需要指定後端、檔位或綁核時用 `RuntimeBuilder`。

- `RuntimeBuilder::new`：預設 `Backend::Auto`、`ProfilePreset::Balanced`，不綁核。
- `backend`：`Auto`、`IoUring`、`Epoll`、`Kqueue` 與 `Iocp`；指定目前平台不支援的迴圈時 `build` 回傳 `Unsupported`。
- `preset` / `profile`：選擇檔位，或直接安裝推導好的 `HardwareProfile`。
- `pin_cpu` / `pin_li` / `numa_local`：綁定單一邏輯核心、一組核心或就近 NUMA 節點。
- `tick_ns`、`sq_cap`、`cq_mult`、`fixed_fd_cap`、`submit_all`：時間輪刻度與環幾何。
- `build`：建立 `Runtime`；核心拒絕的輪詢或註冊會回退，並由 `profile` 如實回報。

`Runtime` 提供：

- `block_on`：在目前執行緒驅動一個 future，進入期間安裝活動驅動上下文。
- `spawn` / `spawn_in`：把 `!Send` 工作排入本核排程組，回傳可等待的 `JoinHandle`；排程組與份額調優件從 `hio::rt::tuning` 取用。
- `spawn_blocking`：把阻塞閉包交給本核心延遲啟動的工作執行緒池。
- `set_group_share` / `group_share`：調整排程組的公平份額。
- `driver`、`cap`、`profile`、`backend`、`pinned_cpu`、`local_wake`、`core_state`：讀取本核心的驅動、能力、檔位與喚醒句柄。
- `current_driver` / `try_current_driver`：在執行時內部取回目前核心驅動。

### 訊號與 Ctrl+C

`hio::signal` 提供訊號流、一次性等待、載入與關閉閂鎖，以及隱式綁定目前執行環境的 Ctrl+C 入口。`ShutdownFlag` 將 Ctrl+C（`watch_ctrl_c_shutdown` 還包含 Unix 的 `SIGTERM`）記錄到可在多核心間共享的閂鎖，無法等待的框架迴圈只需在各框架間輪詢 `hit`。

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // 在執行環境外部呼叫會傳回錯誤，不再折疊成 false。
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // 恢復終端、印出摘要，然後結束。
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`：建立閂鎖、輪詢、讀取訊號種類，以及手動置位與重設。
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`：在目前執行環境上分別監聽 Ctrl+C 與關閉訊號，將遞送記錄到現有閂鎖並傳回後端 `SignalWatch`；在執行環境外部呼叫會傳回錯誤。
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`：首次遞送時執行一次回呼，任務仍歸屬於目前執行環境。

`SignalWatch` 被捨棄時僅解除句柄，監聽任務仍隨執行環境存活；需要取消時請呼叫它的 `abort`。

### 固定緩衝區

`hio::fs` 暴露後端已實作的註冊緩衝區讀寫，呼叫方不需要指名 `io_uring` 型別：

- `fixed_buf`：目前驅動是否固定註冊緩衝區；`epoll`、`kqueue` 與 IOCP 回傳 `false`，裸機不提供這組門面。
- `register_buf_li` / `unregister_buf_li`：把一段連續記憶體註冊為固定緩衝區，註冊期間這段記憶體不得釋放或重新分配。

註冊之後，普通的 `read_at` / `write_at` 會在緩衝區整體落在某個註冊槽內時自動改用 `READ_FIXED` / `WRITE_FIXED`，落在外面的緩衝區繼續走普通路徑。固定傳輸仍然攜帶緩衝區所有權，future 被取消時驅動把緩衝區保留到完成，因此不需要額外的裸指標介面。註冊失敗的常見原因是內核的 locked-memory 限額，此時 `fixed_buf` 仍為 `true`，呼叫方應依 `register_buf_li` 的回傳值決定是否繼續註冊。`unregister_buf_li` 是 `unsafe`：必須等所有固定傳輸完成後才能解除註冊。

### 多核心與巨集入口

`run_each` 為每個核心建立綁定的 `Runtime`，在同一份閉包上對稱執行，最後按核心序收集結果。

```rust
use hio_trait::Placement;

// 4 個核心各回傳自己的下標。
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` 與 `#[hio::test]` 由 [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) 在 `macro` 特性下重匯出。預設 `mode = "master"`；`mode = "each"` 時每個核各跑一份，返回 0 號核的值。

```rust
use std::io;

// 編譯期組裝單核心入口。
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP 伺服器端

啟用 `srv` 特性後，`hio::srv` 會將 `hio_srv` 固定到目前平台的驅動，並提供隱式取得目前執行環境的 `Server::bind` 與 `with_ctrl_c`：

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // 監聽位址會綁定到執行環境核心，Ctrl+C 閂鎖隨之安裝。
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`：綁定目前執行環境核心、顯式網路核心或已監聽的 socket。
- `with_ctrl_c`：安裝僅由 `serve` 啟用一次的 Ctrl+C / `SIGTERM` 監聽，等價於傳入 `ShutdownFlag::new()`。
- `as_inner` / `into_inner`：取得驅動參數顯式的 `hio_srv::Server`。
- `with_tls` 與 `serve_h3` 分別由 `srv-tls`、`srv-h3` 特性引入。

### 硬體檔位

`ProfilePreset` 有 `Balanced`、`Latency`、`Throughput` 與 `LowMemory`。`Runtime::profile` 回傳驅動實際接受的環深、`poll_mode`、`napi`、`page_byte` 等；被核心拒絕的請求以回退值出現，不把請求值寫成事實。

### 模組重新匯出

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` 與 `hio::tty` 依據特性公開對應 crate 的類型。`hio::rt` 提供 `Runtime`、`CoreCtx`、`run_each` 與靜態平台別名（包含 `PlatWake`），其 `tuning` 子模組公開調度組、搶佔與核心狀態調校；`hio::r#trait` 提供 `DriverCfg`、`PollMode` 與 `SetupTier` 等後端契約。`hio::time` 提供 `sleep`、`timeout`、`interval`、`TimerSlot` 與牆鐘讀取；`hio::slab` 補充重新匯出侵入式連結串列、`WakerSlot`、`WeakHookList` 與延後佇列；`hio::buf` 補充重新匯出 `ManagedBuf` 與池化複製原語；`hio::sync` 包含 `watch` 廣播通道；`hio::topo` 提供拓撲偵測、可用核心清單與綁定核心。`hio::tcp` 另提供 `listen`、`listen_reused`、`connect` 與 `connect_host`；`hio::idle` 在 `idle` 特性下提供 `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` 與 `idle_set_on`；`hio::dns` 在 `tcp` 特性下重新匯出 `connect_happy` 與 `connect_happy_with`；`hio::tls` 重新匯出 `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` 與 `ktls_compiled`；`hio::cert` 在 `cert` 特性下聚合重新匯出 `hio_cert` 與 `hio_cert_trait`；`hio::signal` 另提供 `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` 與 `watch_ctrl_c*`。執行緒情境存取器與喚醒後掛鉤統一從 crate 根取得：`current_driver`、`current_net_core`、`current_resolver`（及其 `try_` 形式）與 `register_wake_hook` / `unregister_wake_hook`。

## 特性門控

| 特性       | 連帶開啟                        | 新增能力                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| 預設       | `macro`、`epoll`、`uring`       | `Runtime`、平台別名、宏入口與預設事件迴圈            |
| `macro`    | 無                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | 無                              | `hio::sync` 單核同步原語                             |
| `mesh`     | 無                              | `hio::mesh` 跨核排程                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` 阻塞與非同步通道                           |
| `net`      | 後端 `net`                      | `hio::net` 套接字底座                                |
| `tcp`      | `net`                           | `hio::tcp` TCP 流與監聽                              |
| `idle`    | `tcp`、`hio_tcp/idle`           | `hio::idle` 高密度閒置 TCP 批量監聽（零正常熱路徑開銷） |
| `udp`      | `net`                           | `hio::udp` 資料報與批次收發                          |
| `uds`      | `net`                           | `hio::uds` Unix 域套接字                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` 解析器                                    |
| `fs`       | 後端 `fs`                       | `hio::fs` 非同步檔案                                   |
| `tls`      | `hio_tls`、`hio_req?/tls`       | `hio::tls` 使用者層 TLS 流                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | `hio::cert` 單核心動態憑證快取與載入契約               |
| `ktls`     | `tls`、`hio_tls/ktls`、`hio_linux/ktls` | 握手後可選的內核 TLS 卸載                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP 用戶端                               |
| `req-json` | `req`                           | JSON 請求體                                          |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` HTTP 伺服器端                              |
| `srv-mw`   | `srv`                          | `hio::srv` 通用 HTTP 中間件                          |
| `srv-tls`  | `srv`、`tls`                   | 伺服端 TLS 握手                                      |
| `srv-h2`   | `srv`                           | HTTP/2 伺服端                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 伺服端                                        |
| `srv-cert` | `srv-tls`、`cert`              | 依據 SNI 動態解析憑證的 TLS 伺服器                      |
| `signal`   | `hio_signal`、後端 `signal`     | `hio::signal` 信號流                                 |
| `shm`      | `hio_queue`                     | `hio::shm` 共享記憶體                                  |
| `watch`    | 後端 `watch`                    | `hio::watch` 目錄與掛載監聽                          |
| `proc`     | 後端 `proc`                     | `hio::proc` 子程序                                   |
| `tty`      | 後端 `tty`                      | `hio::tty` 終端資訊                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` 檔案系統擴充便捷函式                    |
| `bare`     | `hio_bare`                      | 裸機後端                                             |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | 包含 `srv-h2`/`srv-h3`/`srv-cert`，不含 `mock` 與 `bare` |

`target_os = "none"` 上可編譯 `bare`、`net`、`fs`、`watch`、`proc`、`tty` 與 `shm` 切片；宿主機專用的 `Runtime`，以及 `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` 等宿主層不可用，啟用後無法編譯（`unresolved import` 或 `std` 缺失）。
