# 032 Linux 后端通过隐藏的二次导出调用 POSIX 进程信号接口

优先级: P2
批次: R3
前置依赖: 无

## 甄别结论
- 成立：`kernel/posix/src/proc.rs` 定义公开的 `proc_kill`，`kernel/linux_sys/src/proc.rs` 以 `#[doc(hidden)] pub use hio_posix::proc::proc_kill;` 供宏 `proc_spawn_driver_impl!` 的 `$crate::proc::proc_kill` 使用。
- 成立：`kernel/uring/src/proc.rs`、`kernel/epoll/src/proc.rs` 只展开该宏；`kernel/linux/src/select/ext.rs` 与 `kernel/linux_sys/tests/proc.rs` 直接导入隐藏路径。
- 更正：`proc_spawn` 由 `hio_linux_sys` 自己定义，继续保留原路径，只有 `proc_kill` 是隐藏再导出。
- 约束：`$crate` 指宏的定义 crate `hio_linux_sys`，删除再导出后宏必须写 `::hio_posix::proc::proc_kill`。展开宏的后端 crate 必须直接依赖 `hio_posix`，`hio_uring`、`hio_epoll`、`hio_linux` 当前都已满足，需在宏文档中写明。

## 目标
- `hio_posix::proc::proc_kill` 是唯一公开的自由函数路径。
- 所有后端的 `ProcSpawnDriver::proc_kill` 方法继续可用。
- 在仓内不再有隐藏路径引用。

## 改法
- 删除 `hio_linux_sys/src/proc.rs` 的 `#[doc(hidden)] pub use`。
- 宏 `proc_spawn_driver_impl!` 改为 `::hio_posix::proc::proc_kill(pid, sig)`，并在宏文档注明展开方需直接依赖 `hio_posix` 的 `proc` 特性。
- `kernel/linux/src/select/ext.rs` 与 `kernel/linux_sys/tests/proc.rs` 改从 `hio_posix::proc` 导入。
- 修正 `kernel/linux_sys/i18n/zh/README.md` 中把该隐藏导出列为公开能力的描述。

## 验收
- 全仓搜索确认 `hio_linux_sys::proc::proc_kill` 只出现在宏展开后的调用，不再有导入或再导出。
- 运行 `bun tool/sliceCheck.js`，并对 `hio_linux_sys`、`hio_uring`、`hio_epoll`、`hio_linux` 的 Linux 目标做 `cargo +nightly check --all-targets --all-features --target aarch64-unknown-linux-gnu` 交叉编译。
- 子进程暂停、恢复、终止测试需在 Linux 主机执行；本机未配置 Linux 主机，真机结果由 CI 或配置好的 `$LINUX_HOST` 补充。

标签: linux, posix, api
