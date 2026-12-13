# 162 LinuxParked 与 Windows ParkedWin 紧凑布局压缩

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：`kernel/reactor/src/net.rs`、`kernel/linux/src/select/net.rs`、`kernel/win/src/{idle.rs,tcp/probe.rs}`
- 证据：`uring + poll` 双特征下的 `LinuxParked` 枚举占 24 字节，Windows 下 `ParkedWin` 内联完整 24 字节 `ZeroRecvProbe` 导致单个闲置槽位达 56 字节。若采用堆装箱会破坏 `idle_alloc` 的零堆分配约束。
- 影响：百万级闲置连接下的每连接内存占用高出不必要的一倍，且在 `uring + poll` 共存构建时造成显存/L3 缓存行浪费。

## 目标
- 在零堆分配前提下将 `LinuxParked` 压至 16 字节、将 `ParkedWin<()>` 压至 32 字节（降幅 43%）。

## 改法
- 在 `kernel/reactor/src/net.rs` 提供 `Sock::into_raw_parts` 与 `unsafe fn Sock::from_raw_parts`。
- 在 `kernel/linux/src/select/net.rs` 将 `uring + poll` 双特征下的 `LinuxParked` 重构为 16 字节 `#[repr(C)]` 结构（利用 `NonNull<SockReady>` 空指针判别区分 `Uring` 与 `Epoll`），保持零堆分配与完整所有权 Drop。
- 在 `kernel/win/src/idle.rs` 将 `ParkedWin` 中的 `probe: Option<ZeroRecvProbe>` 替换为 8 字节 `probe_slot: Option<SlotKey>`，按需复用 `self.sock` 的句柄与上下文驱动零字节读探测释放。

## 验收
- `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `network/tcp/tests/idle_alloc.rs` 零堆分配断言及大小静态断言在 macOS / Linux / Windows 全部通过。

标签: perf, memory, idle
