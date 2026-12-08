# hio_idle

hio 的高密度閒置 TCP 連線批次監聽層，將海量長連線的閒置等待從「每連線一個非同步任務」收斂為單套分頁表與 OS 批次多工複用。

正常繁忙連線的 `TcpStream` 熱路徑完全不引入任何特性門控或額外位元組；只有把靜默連線移入 `IdleTcpSet<D, T>` 後，才按頁打包儲存原生套接字與可選內聯中繼資料 `T`，並支援不解泊、零任務分配的 `try_recv` / `try_send` / `rearm` 短封包快路徑。

## 記憶體實測對比

使用獨立隔離行程套件 [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)（含 `CountingAlloc` 全域堆統計與 OS RSS 取樣，全部執行時校驗相同雙向回顯異或摘要）：

Linux x86_64（`sea` Ubuntu，20,000 條閒置連線，8 監聽埠）：

| 執行時模型 | 閒置堆增量 (KiB) | 峰值堆增量 (KiB) | 每連線堆佔用 (B) | 閒置 RSS 增量 (KiB) | 全部關閉堆回收 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf`（每連線任務 + 4 KiB 緩衝） | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable`（每連線無緩衝 `readable`） | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable`（每連線無緩衝任務） | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle`（`IdleTcpSet`，無每連線任務）** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64（本機，2,000 條閒置連線，8 監聽埠）：

| 執行時模型 | 閒置堆增量 (KiB) | 峰值堆增量 (KiB) | 每連線堆佔用 (B) | 閒置 RSS 增量 (KiB) | 全部關閉堆回收 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

在 20,000 連線規模下，`hio-idle` 的使用者態閒置堆僅為 `tokio-buf` 的 1/305、為 `tokio-readable` 的 1/48，峰值洪峰回落到靜態閒置後釋放了超過 98% 的瞬時堆記憶體。

## 核心設計

- 緊湊槽儲存：`ParkedUnix<()>` 固定 8 位元組，`ParkedWin<()>` 不超 40 位元組；依托 `PagedGenSlab<T>` 的無辨式 `[MaybeUninit<T>; 64]` 與 `hole_li` $O(1)$ 空洞重用，連線批次停泊後不保留任務幀或接收緩衝。
- Linux（`epoll_ctl_mod`）：使用內嵌 `epoll` 描述子配合 `EPOLLONESHOT`，`clear_read_ready` 僅在確實清除了快取就緒位時觸發二次排空；正常連線 `io_uring` 與 `epoll` 主路徑零改動、零判斷。
- macOS（`EV_ONESHOT` 捎帶重裝）：內嵌 `kqueue` 註冊為一次觸發，事件觸發即在核心自動摘除，`rearm` 變更排入批次在下一輪 `kevent64` 擷取時一次性捎帶提交，`close` 時直接關 fd 省去 `EV_DELETE` 系統呼叫。
- Windows（512 位元組對齊 `WakePage` + 零位元組探活）：利用 IOCP 無緩衝零位元組 `WSARecv`（`ZeroRecvArm` / `ZeroRecvOwner`），不鎖定非分頁記憶體池；每 64 個槽共享一塊 512 位元組對齊 `WakePage`，`RawWaker` 按嚴格指標溯源屏蔽低 9 位直達頁基址並檢驗代際，杜絕 `Waker` 懸垂與 ABA。
- 內聯快路徑：`try_recv`、`try_send`、`rearm` 直接在停泊槽上執行非阻塞收發與原地重裝，短請求回包不觸發解泊、重採與重新註冊。
- 頁級歸還：`close` 或 `unpark` 騰空整頁後，呼叫 `reclaim_idle()` 同步釋放全空 `Slab` 頁與 Windows `WakePageHandle` 到分配器。

## 特性門控

- 預設構建：僅編譯當前宿主機平台與 `PagedGenSlab` 支撐。
- `mock`：啟用確定性記憶體後端 `MockIdleSet`，供跨平台無核心測試與範例使用。

## 檔案佈局

- `src/lib.rs`：`IdleKey`、`IdleEvent`、`IdlePollDriver` 契約與統一入口 `IdleTcpSet<D, T>`。
- `src/unix.rs`：Linux 與 macOS 共用的 8 位元組 `ParkedUnix<T>`、狀態位與 `UnixPoller` 主迴圈。
- `src/linux.rs`：基於巢狀 `epoll` 的 `LinuxIdleSet<T>`。
- `src/macos.rs`：基於 `EV_ONESHOT` 與批次捎帶佇列的 `MacIdleSet<T>`。
- `src/windows.rs`：512B 對齊 `WakePage`、`ZeroRecvOwner` 取消守護與 `WinIdleSet<T>`。
- `src/mock.rs`：`mock` 特性下的 `MockIdleSet<T>`。
- `examples/basic.rs`：停泊、等待就緒、解泊讀取與頁回收的完整可執行範例。

## 使用與介面

以下完整可執行範例對應 `examples/basic.rs`：

```rust
//! 將閒置 TCP 連線停泊到 `IdleTcpSet` 的最小範例。

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
