[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio 執行時的 Linux 後端，直接基於 `io_uring` 原始核心介面實現，向單核心執行迴圈提供拓撲探測、混合喚醒、固定檔案槽位、TCP、核心 TLS、UDP 批次處理與分段聚合、Unix 域套接字及檔案非同步原語。

完成型核心請求在回傳前一直持有緩衝區與描述狀態，普通系統執行緒又不隸屬任何環。`hio_linux` 將環執行個體、在途槽與緩衝池固定於單個工作核心，僅跨執行緒共享喚醒句柄 `LinuxWake`；喚醒優先走共享原子清醒標誌，同行程工作核心可直接透過訊息環投递完成事件。

## 核心特點

- 零包裝核心介面：提交佇列項、完成佇列項與共享環頭依核心 ABI 逐位元組映射，由編譯期尺寸與偏移斷言校驗，不經第三方包裝函式庫。
- 漸進特性協商：環初始化依核心版本支援程度回退 `EINVAL` 標誌，操作碼探測與環描述符註冊均盡力啟用並在缺失時退回通用路徑。
- 混合跨核心喚醒：`LinuxWake` 持有清醒標誌、`eventfd` 與目標環描述符；目標核心未休眠時不觸發系統呼叫，跨工作核心優先走 `IORING_OP_MSG_RING` 零句柄投递，普通執行緒回退 `eventfd`。
- 非同步取消與孤兒回收：`OpFuture` 在在途狀態被丟棄時移交緩衝所有權至槽上下文並排隊非同步取消，核心延遲回傳後再釋放緩衝區、緩衝環借塊或新接收描述符。
- 單次提交等待：喚醒輪詢與暫存提交隨同一個 `submit_and_wait(1, ...)` 進入核心，等待輪次不再為提交多付一次系統呼叫。
- 重用臨時緩衝：短路徑開啟與小型分散聚集共用驅動內的 `ScratchPool`，路徑緩衝與 `iovec` 表隨輪次重用，閒置時按保留上限節流回收。
- 單次槽位查找：完成事件用一次 `get_checked_mut` 同時驗證世代並取得槽位，已釋放或過期的完成直接丟棄，不重複查表。
- 同步析構：`LinuxFile` 與 `LinuxSock` 共用單核 `Rc<OwnedFd>`，在途操作各持克隆；`Drop` 經預設 `file_drop` / `sock_drop` 於呼叫執行緒取消安全地釋放，不排隊任務。
- 條件化閒置回收：`has_dirty_reclaim` 只在 slab 出現可回收頁、註冊了回收掛鉤或暫存緩衝超出保留上限時置真，空轉循環因此可以無限阻塞而不空轉。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls` 各自獨立門控編譯；非 Linux 目標仍可正常編譯，僅匯出 `LinuxError`。

## 特性門控

| 特性名     | 連帶開啟           | 新增能力                                                                             |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| 預設空特性 | 無                 | `LinuxPlatform`、`LinuxDriver`、`LinuxWake`、`LinuxTopo`、`LinuxClock`、`LinuxError` |
| `net`      | 無                 | 稀疏固定檔案槽位表、`UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`    |
| `tcp`      | `net`              | `TcpDriver` 實現、緩衝環託管收包（含 `ENOBUFS` 重補）與 `SEND_ZC` 零複製寫回退       |
| `ktls`     | 無（需同開 `tcp`） | `SOL_TLS` / `TCP_ULP` 金鑰安裝與 `AsKtlsFd`                                          |
| `udp`      | `net`              | `UdpDriver` 實現、64 包批次收發、GSO/GRO 分段聚合與非阻斷突發快路徑                  |
| `uds`      | `net`              | `UdsDriver` 實現、`AF_UNIX` 路徑與抽象套接字非同步建連收發                           |
| `fs`       | 無                 | `LinuxFile`、`FsDriver` 定點讀寫、`O_DIRECT`、`fsync`/`fdatasync`、預分配與目錄管理  |

同時開啟 `fs` 與 `tcp` 時，`LinuxDriver` 額外實現 `SendFileDriver`，借助管線池透過 `splice` 完成檔案到套接字的零複製傳輸。

## 檔案佈局

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/error.rs`：`LinuxError` 與到 `io::Error` 的轉換。
- `src/topo.rs`：`LinuxTopo` 拓撲解析（遵循 cgroup/cpuset 配額）與 `LinuxClock`。
- `src/uring/abi.rs`：`io_uring` 核心結構體、常數、`op_code` 與系統呼叫包裝。
- `src/uring/ring.rs`：環記憶體映射、提交與完成游標推進。
- `src/uring/mod.rs`：`LinuxPlatform` 與 `LinuxDriver` 事件迴圈實現。
- `src/wake.rs`：原子清醒標誌、`eventfd` 與訊息環喚醒實現 `LinuxWake`。
- `src/cancel.rs`：`UringOp`、`OpFuture` 取消回收狀態機與逾時原語。
- `src/net.rs`：稀疏固定檔案槽位、`LinuxSock`、`UnboundSock`、`LinuxBufPool` 與 `NetDriver`。
- `src/bufring.rs`：核心註冊緩衝環 `PbufRing` 及槽位回收。
- `src/tcp.rs`：`TcpDriver`、向量收發與 `MSG_FASTOPEN` 建連。
- `src/tcp_zc.rs`：託管收包、緩衝環 `ENOBUFS` 自愈與 `SEND_ZC` 零複製發送。
- `src/ktls.rs`：`SOL_TLS` 金鑰結構體與 `install_ktls_key`。
- `src/udp.rs`：`UdpDriver`、GSO/GRO 控制訊息編解碼與不可用核心自動回退。
- `src/uds.rs`：`UdsDriver` 與孤兒連線接收描述符回收。
- `src/fs.rs`：`LinuxFile` 與 `FsDriver` 全套非同步檔案、目錄與同步原語。
- `src/splice.rs`：管線池化管理與 `SendFileDriver`。
- `examples/wake_cancel.rs`：跨執行緒喚醒、非同步空操作與逾時緩衝歸還演示。

## 使用與介面

以下完整可執行範例對應 `examples/wake_cancel.rs`：

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 基礎驅動與跨核心喚醒

- `LinuxPlatform` 實現 `Platform`，透過 `new_driver` 建立綁定目前執行緒的 `Rc<LinuxDriver>` 與可跨執行緒傳遞的 `LinuxWake`。
- `LinuxDriver` 實作 `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`），並提供 `nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res` 以及狀態觀測方法（`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_slot_cnt`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）。
- `LinuxWake` 實現 `RemoteWake`，`wake` 供普通執行緒使用，`wake_from_core` 在呼叫執行緒持有驅動時優先走訊息環直投。
- `op_code` 揭露內部探針使用的 `io_uring` 操作碼常數。

### 拓撲探測與時鐘

- `LinuxTopo` 實現 `Topology`，讀取系統 CPU、NUMA 節點、超執行緒組與 cpuset/cgroup 限制並提供核心親和性綁定。
- `LinuxClock` 實現 `Clock`，`mono_now_ns` 回傳單調奈秒時間戳。
- `platform::IS_NATIVE` 標明目前建置是否面向 Linux 平台。

### 通用套接字與固定檔案表

需開啟 `net` 特性。

- `UnboundSock` 包裝未綁定到具體 `io_uring` 環的底層套接字描述符（實現 `AsRawFd` 與 `AsFd`，`domain` / `sock_type` 查看協定族與類型），可透過 `sock_adopt` 遷移至目標核心。
- `LinuxSock` 掛載了可選的固定檔案槽位索引（`fixed_idx`、`raw_fd`、`detach_fd`、`domain`、`sock_type`），隨所有權析構自動註銷槽位並關閉描述符。
- `LinuxBufPool` 與 `LinuxManagedBuf` 提供按頁面競技場管理的接收緩衝；支援核心緩衝環註冊（`pbuf_active`、`enobuf_cnt`、`alloc`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`、`buf_cap`、`buf_len`）。
- `LinuxDriver` 實作 `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、預設的 `sock_drop`），並提供固定檔案表觀測與輪詢介面（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`、`submit_poll_sock`）。

### TCP 傳輸與核心加密

- 開啟 `tcp` 特性後，`LinuxDriver` 實現 `TcpDriver`，涵蓋 `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`（支援 TFO 建連）、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- 同時開啟 `tcp` 與 `ktls` 時，匯出 `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` 常數與 `TlsCryptoInfo` 系列結構，`LinuxSock` 提供可用 `AsKtlsFd` 實現向核心注入收發金鑰。

### UDP 批次處理與分段聚合

需開啟 `udp` 特性。

- `LinuxDriver` 實現 `UdpDriver`，包含同步設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同步單包與批次收發（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻斷快路徑（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 單批上限為 64 個資料包，GSO 單包負載上限依協定族收斂至 IPv4 65507 位元組 / 原生 IPv6 65487 位元組（`gso_max_seg` 探針失敗或降級後回傳 1）；核心不支援 `UDP_SEGMENT` 或超限報錯時自動切分或切換 `sendmmsg` 路徑發送。

### Unix 域套接字

需開啟 `uds` 特性。

- `LinuxDriver` 實現 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`，支援路徑與抽象命名空間套接字。

### 檔案操作與零複製發送

- 開啟 `fs` 特性後匯出 `LinuxFile`（`raw_fd` 與 `AsRawFd`），`LinuxDriver` 實作 `FsDriver`，提供 `direct_supported` 探測、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`SyncMode::Data` 與 `SyncMode::Barrier` 走 `IORING_FSYNC_DATASYNC`）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、預設的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- 同時開啟 `fs` 與 `tcp` 時，`LinuxDriver` 實現 `SendFileDriver::send_file_raw`，快取核心內成對管線並透過 `splice` 非同步搬運檔案區間至串流套接字。

### 非 Linux 交叉組建

非 Linux 目標下不匯出驅動、網路與檔案類型，僅保留 `LinuxError` 與 `From<LinuxError> for io::Error`，確保上層工作區可在 macOS、Windows 等環境完成跨平台編譯與檢查。
