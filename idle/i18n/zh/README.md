# hio_idle

hio 的高密度空闲 TCP 连接批量监听层，将海量长连接的空闲等待从“每连接一个异步任务”收敛为单套分页表与 OS 批量多路复用。

正常繁忙连接的 `TcpStream` 热路径完全不引入任何特性门控或额外字节；只有把静默连接移入 `IdleTcpSet<D, T>` 后，才按页打包存储原生套接字与可选内联元数据 `T`，并支持不解泊、零任务分配的 `try_recv` / `try_send` / `rearm` 短帧快路径。

## 内存实测对比

使用独立隔离进程套件 [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)（含 `CountingAlloc` 全局堆统计与 OS RSS 采样，全部运行时校验相同双向回显异或摘要）：

Linux x86_64（`sea` Ubuntu，20,000 条空闲连接，8 监听端口）：

| 运行时模型 | 空闲堆增量 (KiB) | 峰值堆增量 (KiB) | 每连接堆占用 (B) | 空闲 RSS 增量 (KiB) | 全部关闭堆回收 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf`（每连接任务 + 4 KiB 缓冲） | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable`（每连接无缓冲 `readable`） | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable`（每连接无缓冲任务） | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle`（`IdleTcpSet`，无每连接任务）** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64（本机，2,000 条空闲连接，8 监听端口）：

| 运行时模型 | 空闲堆增量 (KiB) | 峰值堆增量 (KiB) | 每连接堆占用 (B) | 空闲 RSS 增量 (KiB) | 全部关闭堆回收 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

在 20,000 连接规模下，`hio-idle` 的用户态空闲堆仅为 `tokio-buf` 的 1/305、为 `tokio-readable` 的 1/48，峰值洪峰回落到静态空闲后释放了超过 98% 的瞬时堆内存。

## 核心设计

- 紧凑槽存储：`ParkedUnix<()>` 固定 8 字节，`ParkedWin<()>` 不超 40 字节；依托 `PagedGenSlab<T>` 的无判别式 `[MaybeUninit<T>; 64]` 与 `hole_li` $O(1)$ 空洞复用，连接批量停泊后不保留任务帧或接收缓冲。
- Linux（`epoll_ctl_mod`）：使用内嵌 `epoll` 描述符配合 `EPOLLONESHOT`，`clear_read_ready` 仅在确实清除了缓存就绪位时触发二次排空；正常连接 `io_uring` 与 `epoll` 主路径零改动、零判断。
- macOS（`EV_ONESHOT` 捎带重装）：内嵌 `kqueue` 注册为一次触发，事件触发即在内核自动摘除，`rearm` 变更排入批次在下一轮 `kevent64` 拉取时一次性捎带提交，`close` 时直接关 fd 省去 `EV_DELETE` 系统调用。
- Windows（512 字节对齐 `WakePage` + 零字节探活）：利用 IOCP 无缓冲零字节 `WSARecv`（`ZeroRecvArm` / `ZeroRecvOwner`），不锁定非分页内存池；每 64 个槽共享一块 512 字节对齐 `WakePage`，`RawWaker` 按严格指针溯源屏蔽低 9 位直达页基址并检验代际，杜绝 `Waker` 悬垂与 ABA。
- 内联快路径：`try_recv`、`try_send`、`rearm` 直接在停泊槽上执行非阻塞收发与原地重装，短请求回包不触发解泊、重采与重新注册。
- 页级归还：`close` 或 `unpark` 腾空整页后，调用 `reclaim_idle()` 同步释放全空 `Slab` 页与 Windows `WakePageHandle` 到分配器。

## 特性门控

- 默认构建：仅编译当前宿主机平台与 `PagedGenSlab` 支撑。
- `mock`：启用确定性内存后端 `MockIdleSet`，供跨平台无内核测试与示例使用。

## 文件布局

- `src/lib.rs`：`IdleKey`、`IdleEvent`、`IdlePollDriver` 契约与统一入口 `IdleTcpSet<D, T>`。
- `src/unix.rs`：Linux 与 macOS 共用的 8 字节 `ParkedUnix<T>`、状态位与 `UnixPoller` 主循环。
- `src/linux.rs`：基于嵌套 `epoll` 的 `LinuxIdleSet<T>`。
- `src/macos.rs`：基于 `EV_ONESHOT` 与批量捎带队列的 `MacIdleSet<T>`。
- `src/windows.rs`：512B 对齐 `WakePage`、`ZeroRecvOwner` 取消守卫与 `WinIdleSet<T>`。
- `src/mock.rs`：`mock` 特性下的 `MockIdleSet<T>`。
- `examples/basic.rs`：停泊、等待就绪、解泊读取与页回收的完整可运行示例。

## 使用与接口

以下完整可运行示例对应 `examples/basic.rs`：

```rust
//! 将空闲 TCP 连接停泊到 `IdleTcpSet` 的最小示例。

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
