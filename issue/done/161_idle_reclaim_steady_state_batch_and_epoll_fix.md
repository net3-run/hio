# 161 空闲连接池回收稳态判定、批量操作与 epoll 注销修复

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：`kernel/trait/src/{ewma.rs,idle.rs}`、`kernel/slab/src/{paged_gen.rs,idle.rs}`、`kernel/{mac,epoll,linux,win,mock}`、`network/tcp/src/idle.rs`
- 证据：`EwmaWatermark` 稳态窗口计算在低空闲率下容易触发 1 Hz 无效震荡回收；`IdleTcpSet` 缺少只读 `has_reclaimable()` 门控与批量重挂/批量关闭接口；`kernel/epoll/src/net.rs:198-202` 在关闭已停放连接时忽略 `registered` 状态仍发 `EPOLL_CTL_DEL` 触发无谓 `ENOENT`。
- 影响：百万级闲置连接场景下无法做到零开销判空与批量缩容关闭，且 `epoll` 关闭停放句柄会产生无效系统调用。

## 目标
- 修正 `EwmaWatermark::steady_target` 与 `PagedGenSlab::has_reclaimable`，补齐全后端与 `IdleTcpSet` 的批量重挂/批量关闭原语，并修复 `epoll` 已注销句柄重复 `EPOLL_CTL_DEL` 问题。

## 改法
- 在 `kernel/trait/src/ewma.rs` 新增 `EwmaWatermark::steady_target`，并在 `kernel/slab/src/paged_gen.rs` 实现 `has_reclaimable()`（页数超稳态目标且存在空页）及页数组缩容时的位图清理。
- 在 `kernel/trait/src/idle.rs`、`kernel/slab/src/idle.rs` 与 `network/tcp/src/idle.rs` 新增 `has_reclaimable`、`rearm_batch`、`close_batch_with`、`close_batch`；在 `kernel/mac` 用一次 `kevent` 提交批量重挂与单次 `retain` 取消队列，在 `kernel/win` 将事件唤醒收敛为批尾单次 `waiter.wake()`。
- 修复 `kernel/epoll/src/net.rs:198-202`，尊重 `registered` 标志跳过已从 epoll 实例摘除句柄的冗余 `EPOLL_CTL_DEL`。

## 验收
- `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_slab -p hio_tcp` 与 `bun tool/miriTest.js -p hio_slab` 通过，验证 1 Hz 稳态无空转及批量操作全覆盖错误处理。

标签: perf, idle, slab
