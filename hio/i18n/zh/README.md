# hio

每核单线程的异步运行时门面。应用只依赖这一个 crate，平台后端在编译期静态选定：Linux 用 io_uring 或 epoll，macOS 用 kqueue，Windows 用 IOCP，裸机用板卡提供的完成环。

包名与库名均为 `hio`。调度组、通道种类标签与 kTLS 转换等接线符号标为 `#[doc(hidden)]`；`DriverCfg`、`PollMode` 等后端契约改由 `hio::r#trait` 暴露，公开面以下述模块为准。

各层按需启用：网络（TCP/UDP/UDS）、文件、DNS、TLS、HTTP 客户端、信号、定时器、跨核调度与通道。没有全局工作窃取，也没有跨核共享状态；每个核拥有自己的驱动、缓冲池与任务队列，跨核只通过消息与唤醒协作。

## 核心特点

- 单依赖：应用只写 `use hio::...`，后端与领域包由特性静态装配，平台选择不落到每次调用。
- 每核独占：一个 `Runtime` 驱动一个核，任务不要求 `Send`，驱动、缓冲池与队列都不跨线程。
- 静态平台别名：`PlatPlatform`、`PlatDriver` 与 `PlatTopo` 在编译期绑定目标系统，业务代码据此单态化；`PlatWake` 是 `local_wake` 返回的唤醒句柄。
- 硬件档位：`RuntimeBuilder` 按预设与硬件探测推导环深、等待方式与阻塞池上限，`Runtime::profile` 报告实际生效值。
- 双模入口：`Runtime::block_on` 手工驱动，`#[hio::main]` 与 `#[hio::test]` 在编译期装配单核或对称多核入口。
- 正交特性：网络、文件、DNS、TLS、HTTP、信号、通道、跨核网格各自门控，未启用的层不进入依赖图。
- 裸机门面：`target_os = "none"` 下以 `#![no_std]` + `alloc` 编译，保留领域类型，去掉宿主专用的 `Runtime`。

## 使用与接口

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // 构建单核运行时，事件循环绑定当前线程。
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // 任务无需 Send，可以捕获 Rc 与 RefCell 等单线程状态。
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### 单核运行时

`Runtime::new` 以默认配置构建；需要指定后端、档位或绑核时用 `RuntimeBuilder`。

- `RuntimeBuilder::new`：默认 `Backend::Auto`、`ProfilePreset::Balanced`，不绑核。
- `backend`：`Auto`、`IoUring`、`Epoll`、`Kqueue` 与 `Iocp`；指定当前平台不支持的循环时 `build` 返回 `Unsupported`。
- `preset` / `profile`：选择档位，或直接安装推导好的 `HardwareProfile`。
- `pin_cpu` / `pin_li` / `numa_local`：绑定单个逻辑核、一组核或就近 NUMA 节点。
- `tick_ns`、`sq_cap`、`cq_mult`、`fixed_fd_cap`、`submit_all`：时间轮刻度与环几何。
- `build`：创建 `Runtime`；内核拒绝的轮询或注册会回退，并由 `profile` 如实报告。

`Runtime` 提供：

- `block_on`：在当前线程驱动一个 future，进入期间安装活动驱动上下文。
- `spawn` / `spawn_in`：把 `!Send` 任务排入本核调度组，返回可等待的 `JoinHandle`；调度组与份额调优件从 `hio::rt::tuning` 取用。
- `spawn_blocking`：把阻塞闭包交给本核懒启动的工作线程池。
- `set_group_share` / `group_share`：调整调度组的公平份额。
- `driver`、`cap`、`profile`、`backend`、`pinned_cpu`、`local_wake`、`core_state`：读取本核的驱动、能力、档位与唤醒句柄。
- `current_driver` / `try_current_driver`：在运行时内部取回当前核驱动。

### 信号与 Ctrl+C

`hio::signal` 暴露信号流、一次性等待、重载与关闭闩锁，以及隐式绑定当前运行时的 Ctrl+C 入口。`ShutdownFlag` 把 Ctrl+C（`watch_ctrl_c_shutdown` 还包含 Unix 的 `SIGTERM`）记录到可跨核共享的闩锁，无法等待的帧循环只需在各帧之间轮询 `hit`。

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // 在运行时外调用返回错误，不再折叠成 false。
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // 恢复终端、打印摘要，然后退出。
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`：创建闩锁、轮询、读取信号种类、手工置位与复位。
- `watch_ctrl_c` / `watch_ctrl_c_shutdown` / `watch_shutdown_all`：在当前运行时上分别监听 Ctrl+C、`SIGTERM` 与 `SIGHUP` 关闭信号，把投递记入已有闩锁并返回后端 `SignalWatch`；运行外调用返回错误。
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with` / `watch_ctrl_c_shutdown_all_with`：首次投递时执行一次回调，任务仍归属当前运行时。

`SignalWatch` 被丢弃时只解除句柄，监听任务仍随运行时存活；需要取消时调用它的 `abort`。

### 固定缓冲区

`hio::fs` 暴露后端已经实现的注册缓冲区读写，调用方不需要命名 `io_uring` 类型：

- `fixed_buf`：当前驱动是否固定注册缓冲区；`epoll`、`kqueue` 与 IOCP 返回 `false`，裸机不提供这组门面。
- `register_buf_li` / `unregister_buf_li`：把一段连续内存注册为固定缓冲区，注册期间这段内存不得释放或重分配。

注册之后，普通的 `read_at` / `write_at` 会在缓冲区整体落在某个注册槽内时自动改用 `READ_FIXED` / `WRITE_FIXED`，落在外面的缓冲区继续走普通路径。固定传输仍然携带缓冲区所有权，future 被取消时驱动把缓冲区保留到完成，因此不需要额外的裸指针接口。注册失败的常见原因是内核的 locked-memory 限额，此时 `fixed_buf` 仍为 `true`，调用方应按 `register_buf_li` 的返回值决定是否继续注册。`unregister_buf_li` 是 `unsafe`：必须等所有固定传输完成后才能解注册。

### 多核与宏入口

`run_each` 为每个核建立绑定的 `Runtime`，在同一份闭包上对称运行，最后按核序收集结果。

```rust
use hio_trait::Placement;

// 4 个核各返回自己的下标。
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` 与 `#[hio::test]` 由 [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) 在 `macro` 特性下重导出。默认 `mode = "master"`；`mode = "each"` 时每个核各跑一份，返回 0 号核的值。

```rust
use std::io;

// 编译期装配单核入口。
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP 服务端

启用 `srv` 特性后，`hio::srv` 把 `hio_srv` 固定到当前平台驱动，并提供隐式取当前运行时的 `Server::bind` 与 `with_ctrl_c`：

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // 监听地址在运行时核心上绑定，Ctrl+C 闩锁随之安装。
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`：绑定当前运行时核心、显式网络核心或已监听套接字。
- `with_ctrl_c`：安装仅由 `serve` 启用一次的 Ctrl+C / `SIGTERM` 监视，等价于传入 `ShutdownFlag::new()`。
- `as_inner` / `into_inner`：取回驱动参数显式的 `hio_srv::Server`。
- `with_tls` 与 `serve_h3` 分别由 `srv-tls`、`srv-h3` 特性引入。

### 硬件档位

`ProfilePreset` 有 `Balanced`、`Latency`、`Throughput` 与 `LowMemory`。`Runtime::profile` 返回驱动实际接受的环深、`poll_mode`、`napi`、`page_byte` 等；被内核拒绝的请求以回退值出现，不把请求值写成事实。

### 模块重导出

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` 与 `hio::tty` 按特性暴露对应 crate 的类型。`hio::rt` 提供 `Runtime`、`CoreCtx`、`run_each` 与静态平台别名（含 `PlatWake`），其 `tuning` 子模块暴露调度组、抢占与核状态调优；`hio::r#trait` 提供 `DriverCfg`、`PollMode` 与 `SetupTier` 等后端契约。`hio::time` 提供 `sleep`、`timeout`、`interval`、`TimerSlot` 与墙钟读取；`hio::slab` 补充重导出侵入式链表、`WakerSlot`、`WeakHookList` 与延后队列；`hio::buf` 补充重导出 `ManagedBuf` 与池化拷贝原语；`hio::sync` 包含 `AbortGuard` 与 `watch` 广播通道；`hio::topo` 提供拓扑探测、可用核列表与绑核。`hio::tcp` 另提供 `listen`、`listen_reused`、`connect` 与 `connect_host`；`hio::idle` 在 `idle` 特性下提供 `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` 与 `idle_set_on`；`hio::dns` 暴露解析编解码（含 `encode_txt_query`、`RCODE_NXDOMAIN`）、系统配置读取与竞速辅助，并在 `tcp` 特性下重导出 `connect_happy` 与 `connect_happy_with`；`hio::tls` 重导出 `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` 与 `ktls_compiled`；`hio::cert` 在 `cert` 特性下聚合重导出 `hio_cert`（含 `client`）与 `hio_cert_trait`；`hio::http::h1` 另暴露 `HeadScan`、`HeadLine`、`Framing`、`Recv` 与 `parse_chunk_size`；`hio::srv` 在 `srv` 与 `srv-mw` 特性下导出 `HeaderLi` 与 `DurFmt`；`hio::signal` 另提供 `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload`、`watch_shutdown_all` 与 `watch_ctrl_c*`。线程上下文访问器与唤醒后钩子统一从 crate 根取用：`current_driver`、`current_net_core`、`current_resolver`（及其 `try_` 形式）与 `register_wake_hook` / `unregister_wake_hook`。

## 特性门控

| 特性       | 连带开启                        | 新增能力                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| 默认       | `macro`、`epoll`、`uring`       | `Runtime`、平台别名、宏入口与默认事件循环            |
| `macro`    | 无                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | 无                              | `hio::sync` 单核同步原语                             |
| `mesh`     | 无                              | `hio::mesh` 跨核调度                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` 阻塞与异步通道                           |
| `net`      | 后端 `net`                      | `hio::net` 套接字底座                                |
| `tcp`      | `net`                           | `hio::tcp` TCP 流与监听                              |
| `idle`    | `tcp`、`hio_tcp/idle`           | `hio::idle` 高密度空闲 TCP 批量监听（零正常热路径开销） |
| `udp`      | `net`                           | `hio::udp` 数据报与批量收发                          |
| `uds`      | `net`                           | `hio::uds` Unix 域套接字                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` 解析器                                    |
| `fs`       | 后端 `fs`                       | `hio::fs` 异步文件                                   |
| `tls`      | `hio_tls`、`hio_req?/tls`       | `hio::tls` 用户态 TLS 流                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | `hio::cert` 单核动态证书缓存与加载契约               |
| `ktls`     | `tls`、`hio_tls/ktls`、`hio_linux/ktls` | 握手后可选的内核 TLS 卸载                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP 客户端                               |
| `req-json` | `req`                           | JSON 请求体                                          |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` HTTP 服务端                              |
| `srv-mw`   | `srv`                          | `hio::srv` 通用 HTTP 中间件                          |
| `srv-tls`  | `srv`、`tls`                   | 服务端 TLS 握手                                      |
| `srv-h2`   | `srv`                           | HTTP/2 服务端                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 服务端                                        |
| `srv-cert` | `srv-tls`、`cert`              | 按 SNI 动态解析证书的 TLS 服务端                      |
| `signal`   | `hio_signal`、后端 `signal`     | `hio::signal` 信号流                                 |
| `shm`      | `hio_queue`                     | `hio::shm` 共享内存                                  |
| `watch`    | 后端 `watch`                    | `hio::watch` 目录与挂载监听                          |
| `proc`     | 后端 `proc`                     | `hio::proc` 子进程                                   |
| `tty`      | 后端 `tty`                      | `hio::tty` 终端信息                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` 文件系统扩展便捷函数                    |
| `bare`     | `hio_bare`                      | 裸机后端                                             |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | 含 `srv-h2`/`srv-h3`/`srv-cert`，不含 `mock` 与 `bare` |

`target_os = "none"` 上可编译 `bare`、`net`、`fs`、`watch`、`proc`、`tty` 与 `shm` 切片；宿主专用的 `Runtime`，以及 `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` 等宿主层不可用，启用后无法编译（`unresolved import` 或 `std` 缺失）。
