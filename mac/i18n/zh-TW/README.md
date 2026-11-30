[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio 執行時的 macOS 後端，直接基於 `kqueue` 的 `kevent64` 介面實現，向單核執行循環提供拓撲與服務品質管理、跨執行緒喚醒、套接字就緒快取、TCP、UDP、Unix 域套接字及按需啟動的檔案池。

macOS 沒有 `eventfd`，也不能對套接字發起非同步提交。`hio_mac` 以一個 `kqueue` 描述字承載循環，提交、收割與喚醒都收斂到同一條路徑；常規檔案無法由 `kqueue` 驅動，交給按需啟動的檔案池執行緒。

## 核心特點

- 單描述元事件循環：提交、收割與喚醒共用一個 `kqueue`；變更按 128 條分批交給核心並讀取 `EV_ERROR` 回執，事件批次上限同為 128。
- 邊緣觸發就緒：首次收養時暫存 `EVFILT_READ` 與 `EVFILT_WRITE`（`EV_CLEAR`），隨下一輪 `submit_wait` 批次提交註冊，穩態收發不再提交變更；每個套接字直連 `Rc<SockReady>` 單核快取，熱路徑無鎖。
- 跨執行緒喚醒：`MacWake` 持有共享清醒標誌和已註冊的 `EVFILT_USER`；目標循環執行時只改標誌，目標休眠或即將休眠時才以 `NOTE_TRIGGER` 進入核心。
- 服務品質放置：`MacTopo` 從 `hw.perflevel*` 解析效能核與效率核，放置時設定 `pthread` 服務品質類別，並附加 Mach 快取親和提示。
- 可選磁碟池：`FsPool` 在首次檔案操作時啟動，工作執行緒以 `QOS_CLASS_USER_INITIATED` 駐留效能核，避免同步突發支付跨叢喚醒延遲；核心與工作執行緒透過兩條 128 位元組對齊的單生產者單消費者環通訊，環槽限制在單快取行（`FsOp` ≤ 48 位元組、`SubJob` 與 `DoneJob` ≤ 64 位元組），閒置的 `OpenPath` 與 `IovSet` 盒回池複用。
- 同步析構：`MacFile` 與 `MacSock` 的 `Drop` 直接經預設 `file_drop` / `sock_drop` 在呼叫執行緒釋放描述字與就緒登記，不分配任務，也不依賴循環執行。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs` 各自門控，按需引入對應原始語。

## 特性門控

| 特性名     | 連帶開啟 | 新增能力                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| 預設空特性 | 無       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | 無       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、套接字就緒表                                |
| `tcp`      | `net`    | `TcpDriver` 實作、`connectx` 建連、向量收發、按 `kevent64_s::data` 提示的託管收包                    |
| `udp`      | `net`    | `UdpDriver` 實作、64 包批收發、ECN 收發、連線套接字目的地校驗                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` 多句柄原子傳遞）                                    |
| `fs`       | 無       | `MacFile`、`FsOp`、`FsPool`、全套非同步檔案與 `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | 無       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/管道）與 `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | 無       | `ShmDriver` 與 `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | 無       | `ProcSpawnDriver`（`posix_spawnp` 白名單繼承、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | 無       | `TtyDriver` 與 `MacRawGuard`                                                                         |
| `signal`   | 無       | `SignalDriver` 與 `MacSignal`（`EVFILT_SIGNAL`）                                                     |

同時開啟 `fs` 與 `tcp` 時，`MacDriver` 額外實現 `SendFileDriver`，透過 Darwin `sendfile` 把檔案區間送入套件埠。

## 檔案佈局

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/error.rs`：`MacError` 與到 `io::Error` 的轉換。
- `src/topo.rs`：`MacTopo` 拓撲解析與服務品質放置、`MacClock`、`mono_now_ns`。
- `src/wake.rs`：共享清醒標誌與 `EVFILT_USER` 喚醒實現 `MacWake`。
- `src/kqueue.rs`：`MacPlatform`、`MacDriver`、`AuxDrain` 與 `kevent64` 事件循環。
- `src/net.rs`：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、套件埠位址編碼與就緒等待。
- `src/tcp.rs`：`TcpDriver`、`connectx` 建連、向量收發、託管收包與 `sendfile`。
- `src/udp.rs`：`UdpDriver`、`MsghdrX`、`recvmsg_x`/`sendmsg_x` 批處理與逐包回退。
- `src/uds.rs`：`UdsDriver`、Unix 域位址編碼與陳舊路徑回收。
- `src/fs_pool.rs`：`FsPool`、單一生產者單一消費者環、`FsOp`、`FsFuture`、`FsOutcome`。
- `src/fs.rs`：`MacFile`、`FsDriver` 與 `SendFileDriver`。
- `examples/wake_cancel.rs`：跨執行緒喚醒、輔助排空、暫存提交與閒置回收演示。

## 使用與介面

以下完整可執行範例對應 `examples/wake_cancel.rs`：

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### 基礎驅動與跨執行緒喚醒

- `MacPlatform` 實現 `Platform`，`probe_topo` 回傳 `MacTopo`，`new_driver` 建立綁定當前執行緒的 `Rc<MacDriver>` 與可跨執行緒傳遞的 `MacWake`。`MacDriver::new` 等效可用。
- `MacDriver` 實現 `IoDriver`，提供 `flush_submit`、`submit_wait`、`reclaim_idle` 與 `local_wake`。`submit_wait(None)` 等到完成、喚醒或訊號，`Some(d)` 限定等待時長；超過 `i32::MAX` 秒的逾時會被截斷。
- `MacDriver` 另有 `cfg`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt` 與 `register_aux_drain`。開啟 `net` 後提供 `ready_live_cnt`、`ready_seg_cnt`；開啟 `fs` 後提供 `fs_pool_started` 與 `fs_pool`。
- `AuxDrain::drain` 回傳本輪處理的條目數。`submit_wait` 在休眠前與回傳後各排空一次已註冊來源，所以核心執行緒推入的條目無需等待計時器，其他執行緒推入的條目隨喚醒一起到達。
- `MacWake` 實現 `RemoteWake`，`wake` 可在任意執行緒呼叫。句柄關閉後呼叫變成空操作；目標循環正在執行時只設定共享標誌，目標處於閒置時才觸發 `EVFILT_USER`。

### 拓撲探測與時鐘

- `MacTopo` 實現 `Topology`，讀取 `hw.nperflevels` 以及 `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu`，把等級零標為效能核、其餘標為效率核；缺少該樹時回退到 `hw.logicalcpu`、`hw.ncpu` 與 `hw.physicalcpu`。
- `pin_current` 按核心類型設定 `QOS_CLASS_USER_INTERACTIVE` 或 `QOS_CLASS_UTILITY`，並以 `thread_affinity_policy` 寫入快取親和標籤；`pin_verify` 讀回親和策略，核心不支援查詢時改用本執行緒的服務品質提示。
- `MacClock` 實現 `Clock`，`now_ns` 與 `mono_now_ns` 都讀取 `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。該時鐘由 commpage 提供，取樣不進入系統呼叫，並在程序生命週期內保持單調。
- `platform` 模組僅在 macOS 建置中存在，`IS_NATIVE` 恆為真。

### 通用套件埠與緩衝區

需開啟 `net` 特性。

- `UnboundSock` 封裝尚未歸屬某個循環的描述元，實現 `AsRawFd` 與 `AsFd`，可用 `domain`、`sock_type` 查看協定族與類型，並在核心間按值遷移。
- `MacSock` 是已被循環收養的套件埠，提供 `raw_fd`、`domain`、`sock_type` 與 `AsRawFd`。該類型不可跨執行緒，解構時歸還就緒槽位。
- `MacBufPool` 提供 `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt` 與 `mapped_byte_cnt`；`MacManagedBuf` 提供 `len`、`cap`、`is_empty`、`class`、`as_slice`，並實現 `Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` 與 `SetLen`。
- `MacDriver` 實現 `NetDriver`，提供 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` 與預設的 `sock_drop`。新建描述字統一設為非封鎖、`FD_CLOEXEC` 與 `SO_NOSIGPIPE`，並依 `SockCfg` 套用位址重用、`TCP_NODELAY`、收發緩衝與 `IPV6_V6ONLY`。
- 位址編碼寫入 `sin_len` 或 `sin6_len`；解碼時先校驗長度足以涵蓋協定族與對應變體，再讀取欄位。

### TCP 傳輸與發送檔案

- 開啟 `tcp` 特性後，`MacDriver` 實現 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- `tcp_connect_with` 優先呼叫 `connectx` 並把首包隨 SYN 送出；核心拒絕該呼叫時退回普通 `connect` 加發送。非同步建連完成後以 `SO_ERROR` 區分成功與拒絕。
- 向量收發使用 `readv` 與 `writev`；16 個以內 `iovec` 放在堆疊上，超出後移到堆並受 `IOV_MAX` 限制。`tcp_send_zc` 在 Darwin 上沒有零複製路徑，與 `tcp_send` 相同。
- `tcp_recv_managed` 讀取就緒事件攜帶的位元組提示，必要時用 `FIONREAD` 與一次 `MSG_PEEK` 覆核，再按提示借用最小尺寸的池塊；提示落空時歸還池塊並重新休眠。
- 同時開啟 `fs` 與 `tcp` 時，`MacDriver::send_file_fd` 與 `SendFileDriver::send_file_raw` 使用 `sendfile` 搬運檔案區間。核心在 `EAGAIN` 或訊號中斷時也會寫出已推進的位元組數，循環據此推進偏移；零長度請求在呼叫前直接回傳。

### UDP 批處理與 ECN

需開啟 `udp` 特性。

- `MacDriver` 實現 `UdpDriver`，包含同步設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同步單包與批收發（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻塞快路徑（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 單批上限為 64 個資料報。`recvmsg_x` 與 `sendmsg_x` 透過 `dlsym(RTLD_DEFAULT, ...)` 在首次使用時解析並按程序快取；符號缺失或回傳 `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP` 時逐包回退 `recvmsg` 與 `sendmsg`。除錯建置設定 `HIO_MAC_UDP_NO_MSG_X` 可強制走回退路徑。
- `MsghdrX` 按 XNU 的 `struct msghdr_x` 聲明，編譯期斷言把公開 `msghdr` 的每個欄位偏移與整體的尺寸、對齊釘到該結構上。
- 接收端透過 `IP_RECVTOS` 或 `IPV6_RECVTCLASS` 讀取每包流量類別，取低兩位作為 ECN 碼點；`set_tos_ecn` 分別寫入 `IP_TOS` 與 `IPV6_TCLASS`。
- 已連接套件埠的批量發送先以 `getpeername` 讀出對端並逐包比對，不匹配時報告 `EISCONN`，避免 `sendmsg_x` 在連接快路徑上靜默忽略目的地位址。
- `set_gro` 接受請求但不執行合併，`gso_max_seg` 回傳 1；`udp_send_gso` 把每段作為獨立資料報交給批量呼叫。

### Unix 域套件埠

需開啟 `uds` 特性。

- `MacDriver` 實現 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`。
- 路徑必須為非空的檔案系統路徑：首位元組為 NUL 的抽象名稱被拒絕，內部 NUL 與路徑連同結尾 NUL 放不進 `sun_path` 的長度同樣報錯；編碼時寫入 `sun_len`，長度涵蓋協定族、路徑與結尾 NUL。
- `uds_bind` 遇到 `EADDRINUSE` 時先用資料報探針連接該路徑：只有仍為套件埠檔案且回傳 `ECONNREFUSED` 的陳舊項目會被刪除後重試，活動監聽者、普通檔案、目錄與符號連結保持原樣。

### 檔案操作與磁碟池

需開啟 `fs` 特性。

- `MacFile` 提供 `raw_fd`、`AsRawFd` 與 `Debug`。描述元以 `Rc<OwnedFd>` 保存，在途操作持有自己的克隆，取消 future 並丟棄句柄後仍由最後一個持有者關閉。
- `FsPool` 由 `MacDriver::fs_pool` 按需啟動。`submit` 回傳 `FsFuture`，`submit_batch` 回傳按輸入順序排列的 `Vec<FsFuture<R>>`，其輸出均為 `(FsOutcome, R)`；`live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt` 與 `worker_qos` 用於觀測。
- `FsOp` 提供 `nop`、`callback`，以及要求呼叫方保證描述元與緩衝區存活的不安全建構器 `read_at`、`write_at`。future 被提前丟棄時按環槽取消標誌短路，被放棄的載負停靠槽位旁，由核心執行緒在排空完成事件時釋放。
- 核心與工作執行緒之間是兩條 256 槽單一生產者單一消費者環，兩個索引各佔一條 128 位元組快取行；工作執行緒進入休眠前與核心執行緒敲門鈴前都執行 `SeqCst` 柵欄，避免 ARM64 上儲存與載入的重排遺失喚醒。工作執行緒捕獲操作 panic 並發布錯誤完成，避免環槽永久遺失。
- `MacDriver` 實現 `FsDriver`：`direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、預設的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Darwin 沒有 `O_DIRECT`，`direct_supported` 回傳真，開啟時以 `F_NOCACHE` 關掉該描述元的統一緩衝快取，拒絕該提示會讓開啟失敗；`no_cache` 只盡力關閉快取。普通讀寫分別以 `pread` 與 `pwrite` 交給工作執行緒，單次長度不超過 `i32::MAX`；帶 `O_APPEND` 的句柄改用 `write`，因為 XNU 會在 `pwrite` 上丟棄附加語義。
- `file_sync` 的 `SyncMode::Data` 與 `SyncMode::Barrier` 走 `F_BARRIERFSYNC`，`SyncMode::Full` 走 `F_FULLFSYNC`；捲不支援對應命令時回退到 `fsync`。`fs_sync_dir` 以 `O_DIRECTORY` 開啟目錄後執行 `F_FULLFSYNC`。
- `file_alloc` 用 `F_PREALLOCATE` 與 `F_PEOFPOSMODE` 預留到目標末尾，先要求連續，失敗後去掉連續性再試；`file_advise` 用 `F_RDAHEAD` 開關順序預讀，`Advise::DontNeed` 直接回傳。

### 非 macOS 交叉建置

非 macOS 目標下不編譯驅動、網路與檔案模組，僅匯出 `MacError` 及 `From<MacError> for io::Error`，`platform` 模組也不存在。上層工作區因此可以在 Linux、Windows 等環境完成跨平台編譯與檢查。
