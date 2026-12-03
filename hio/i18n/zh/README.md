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

### 硬件档位

`ProfilePreset` 有 `Balanced`、`Latency`、`Throughput` 与 `LowMemory`。`Runtime::profile` 返回驱动实际接受的环深、`poll_mode`、`napi`、`page_byte` 等；被内核拒绝的请求以回退值出现，不把请求值写成事实。

### 模块重导出

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` 与 `hio::tty` 按特性暴露对应 crate 的类型。`hio::rt` 提供 `Runtime`、`CoreCtx`、`run_each` 与静态平台别名，其 `tuning` 子模块暴露调度组、抢占与核状态调优；`hio::r#trait` 提供 `DriverCfg`、`PollMode` 与 `SetupTier` 等后端契约。`hio::time` 提供 `sleep`、`timeout` 与 `interval`；`hio::topo` 提供拓扑探测、可用核列表与绑核。`hio::tcp` 另提供 `listen`、`listen_reused`、`connect` 与 `connect_host`；`hio::idle` 在 `idle-poll` 特性下提供 `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` 与 `idle_set_on`；`hio::dns` 在 `tcp` 特性下重导出 `connect_happy` 与 `connect_happy_with`；`hio::tls` 重导出 `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` 与 `ktls_compiled`。

## 特性门控

| 特性       | 连带开启                        | 新增能力                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| 默认       | `macro`                         | `Runtime`、平台别名与宏入口                          |
| `macro`    | 无                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | 无                              | `hio::sync` 单核同步原语                             |
| `mesh`     | 无                              | `hio::mesh` 跨核调度                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` 阻塞与异步通道                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | 后端 `net`                      | `hio::net` 套接字底座                                |
| `tcp`      | `net`                           | `hio::tcp` TCP 流与监听                              |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` 高密度空闲 TCP 批量监听（零正常热路径开销） |
| `udp`      | `net`                           | `hio::udp` 数据报与批量收发                          |
| `uds`      | `net`                           | `hio::uds` Unix 域套接字                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` 解析器                                    |
| `fs`       | 后端 `fs`                       | `hio::fs` 异步文件                                   |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` TLS 流                                    |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP 客户端                               |
| `req-json` | `req`                           | JSON 请求体                                          |
| `signal`   | `hio_signal`、后端 `signal`     | `hio::signal` 信号流                                 |
| `shm`      | `chan`                          | `hio::shm` 共享内存                                  |
| `watch`    | 后端 `watch`                    | `hio::watch` 目录与挂载监听                          |
| `proc`     | 后端 `proc`                     | `hio::proc` 子进程                                   |
| `tty`      | 后端 `tty`                      | `hio::tty` 终端信息                                  |
| `ext`      | `fs`、`net` 扩展                | 扩展文件与套接字选项                                 |
| `pass`     | `uds`                           | Unix 域描述符传递                                    |
| `bare`     | `hio_bare`                      | 裸机后端                                             |
| `full`     | 全部                            | 完整装配                                             |

`target_os = "none"` 只允许 `bare`、`net`、`fs` 与 `watch` 切片：宿主专用的 `Runtime`、`chan`、`dns`、`mesh`、`signal`、`tls` 与 `mock` 在裸机上不可用，启用时以 `compile_error!` 给出明确诊断。
