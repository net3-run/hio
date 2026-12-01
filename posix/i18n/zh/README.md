# hio_posix

hio 运行时的 POSIX 公共底座，收纳 Linux 与 macOS 后端共享的普通 Unix 能力：系统调用重试、套接字地址与选项、Unix 域套接字、文件系统调用与信号映射。Linux 专属的拓扑探测、信号引擎、批量目录扫描、进程派生与文件监听由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 提供，共享内存映射与子进程环境编码的可移植部分留在这里；阻塞文件池与通用文件契约由 [hio_fsblock](https://docs.rs/hio_fsblock) 提供。

两个系统后端的就绪循环不同，但底层系统调用几乎一致。把这些代码放在一处，后端只保留各自的完成机制，内核适配的差异由 `cfg` 分支集中表达。

## 核心特点

- 一次编码套接字地址：`SockAddrBuf` 同时支持 Linux 的定长地址与 Darwin 的 `sin_len` 前缀，bind、connect、accept 与名称查询共用。
- 消除三份 Unix 域套接字副本：`SockAddrUn`、`bind_fd`、`reclaim_stale` 统一处理文件路径、Linux 抽象命名空间与残留套接字探测。
- 统一信号映射：POSIX 信号编号与 `SignalKind` 的转换只维护一份。Linux 的 `sigaction` 处理器、唤醒描述符槽位与进程级注册表由 hio_linux_sys 承载；macOS `kqueue` 保留自己的安装与传递机制。
- 可移植共享内存：`PosixShm` 统一 `MAP_SHARED` 映射、后备对象长度校验、描述符收编与释放，创建方式仍由各后端提供。
- 子进程底座：`encode_env_pair` / `build_envp` 在 fork 或 `posix_spawn` 前完成环境编码，`proc_kill` 统一投递标准信号。
- 弱钩子注册表：`AuxList` 用 [hio_slab](https://docs.rs/hio_slab) 的 `WeakHookList` 存放排空钩子，每轮把存活钩子升级成 `Rc` 交给调用方；回调在借用结束后运行、可重入循环，已死钩子随同一次排空剪除。

## 特性门控

| 特性名       | 连带开启 | 新增能力                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| 默认空特性   | 无       | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`        |
| `net`        | 无       | `SockAddrBuf`、`sock_name`、整数套接字选项、非阻塞配置、监听辅助与显式 `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` 与 `class_for_hint`                                              |
| `udp`        | `net`    | 数据报流量类别接收选项                                                     |
| `uds`        | `net`    | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`                      |
| `fs`         | 无       | POSIX 打开/同步/预分配/建议/范围锁/链接辅助                                |
| `signal`     | 无       | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`                            |
| `shm`        | 无       | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`             |
| `proc`       | 无       | `encode_env_pair`、`build_envp`、`proc_kill`                               |

非 Unix 目标不编译任何模块，crate 仍可正常构建，便于全工作区切片检查。

## 文件布局

- `src/lib.rs`：模块组织与特性门控。
- `src/err.rs`：错误捕获、信号中断重试与无效参数构造。
- `src/aux.rs`：辅助完成钩子注册表 `AuxList`（底层为 `hio_slab::WeakHookList`）与唤醒列表回收。
- `src/guard.rs`：原始描述符辅助 `check_raw_fd` 与 `set_cloexec`。
- `src/net.rs`：套接字地址、名称查询、整数选项与收发尺寸分级。
- `src/uds.rs`：Unix 域套接字地址、打开、绑定与残留文件回收。
- `src/fs.rs`：POSIX 文件与目录系统调用辅助。
- `src/signal.rs`：POSIX 信号编号与信号种类映射，供各后端与 hio_linux_sys 共用。
- `src/shm.rs`：`MAP_SHARED` 映射与共享内存描述符收编。
- `src/proc.rs`：子进程环境编码与信号投递。

## 使用与接口

以下示例需开启 `net` 特性：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // 一次编码 IPv4 与 IPv6 地址，bind、connect、accept 共用同一缓冲。
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 系统调用被信号打断时重试，其他错误原样返回。
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 拒绝已关闭的描述符，避免把 -1 交给内核。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 套接字地址

`SockAddrBuf` 同时容纳 Linux 的定长地址与 Darwin 的 `sin_len` 前缀，`from_addr`、`as_ptr`、`addr_len` 与 `to_addr` 覆盖 bind、connect、accept 与名称查询。

### 系统调用重试

`retry_eintr` 在返回 `EINTR` 时重跑闭包，`retry_eintr_size` 处理返回 `isize` 的系统调用；其他错误立即以 `IoError` 返回，`interrupted` 与 `would_block` 用于区分重试与就绪。

### 描述符辅助

`check_raw_fd` 在交给内核前拒绝已关闭的描述符，`set_cloexec` 把描述符标记为关闭即释放。

### 弱钩子注册表

`AuxList` 用 `Weak<dyn AuxDrain>` 登记排空钩子，`register` 加入，`reclaim_idle` 按容量剪除已死项，`has_idle_capacity` 供事件循环判断是否需要排空。
