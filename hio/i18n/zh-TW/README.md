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

### 硬體檔位

`ProfilePreset` 有 `Balanced`、`Latency`、`Throughput` 與 `LowMemory`。`Runtime::profile` 回傳驅動實際接受的環深、`poll_mode`、`napi`、`page_byte` 等；被核心拒絕的請求以回退值出現，不把請求值寫成事實。

### 模組重新匯出

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` 與 `hio::tty` 按特性暴露對應 crate 的類型。`hio::rt` 提供 `Runtime`、`CoreCtx`、`run_each` 與靜態平台別名，其 `tuning` 子模組暴露調度組、搶佔與核狀態調優；`hio::r#trait` 提供 `DriverCfg`、`PollMode` 與 `SetupTier` 等後端契約。`hio::time` 提供 `sleep`、`timeout` 與 `interval`；`hio::topo` 提供拓撲探測、可用核列表與綁核。`hio::tcp` 另提供 `listen`、`listen_reused`、`connect` 與 `connect_host`；`hio::idle` 在 `idle-poll` 特性下提供 `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` 與 `idle_set_on`；`hio::dns` 在 `tcp` 特性下重導出 `connect_happy` 與 `connect_happy_with`；`hio::tls` 重導出 `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` 與 `ktls_compiled`。

## 特性門控

| 特性       | 連帶開啟                        | 新增能力                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| 預設       | `macro`                         | `Runtime`、平台別名與巨集入口                        |
| `macro`    | 無                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | 無                              | `hio::sync` 單核同步原語                             |
| `mesh`     | 無                              | `hio::mesh` 跨核排程                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` 阻塞與非同步通道                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | 後端 `net`                      | `hio::net` 套接字底座                                |
| `tcp`      | `net`                           | `hio::tcp` TCP 流與監聽                              |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` 高密度閒置 TCP 批次監聽（零正常熱路徑開銷） |
| `udp`      | `net`                           | `hio::udp` 資料報與批次收發                          |
| `uds`      | `net`                           | `hio::uds` Unix 域套接字                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` 解析器                                    |
| `fs`       | 後端 `fs`                       | `hio::fs` 非同步檔案                                   |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` TLS 流                                    |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP 用戶端                               |
| `req-json` | `req`                           | JSON 請求體                                          |
| `signal`   | `hio_signal`、後端 `signal`     | `hio::signal` 信號流                                 |
| `shm`      | `chan`                          | `hio::shm` 共用記憶體                                  |
| `watch`    | 後端 `watch`                    | `hio::watch` 目錄與掛載監聽                          |
| `proc`     | 後端 `proc`                     | `hio::proc` 子程序                                   |
| `tty`      | 後端 `tty`                      | `hio::tty` 終端資訊                                  |
| `ext`      | `fs`、`net` 擴充                | 擴充檔案與套接字選項                                 |
| `pass`     | `uds`                           | Unix 域描述符傳遞                                    |
| `bare`     | `hio_bare`                      | 裸機後端                                             |
| `full`     | 全部                            | 完整組裝                                             |

`target_os = "none"` 只允許 `bare`、`net`、`fs` 與 `watch` 切片：宿主專用的 `Runtime`、`chan`、`dns`、`mesh`、`signal`、`tls` 與 `mock` 在裸機上不可用，啟用時以 `compile_error!` 給出明確診斷。
