# 983 修复 try_msg_ring 双唤醒并打通跨核统一 MSG_RING 唤醒
优先级: P1
批次: R4, R8, R9
前置依赖: 980, 981

## 现象
- `kernel/uring/src/wake.rs:235-275` 中 `try_msg_ring` 每次跨核唤醒都会立即调用 `inner.ring.submit_and_wait(0, Some(Duration::ZERO))`，在合作式任务批内提前触发 `io_uring_enter` 系统调用并打断 SQE 凑批。
- 当 `push_sqe(OP_MSG_RING)` 已成功入队，但随后 `submit_and_wait` 返回瞬态错误或 `sq_pending() != 0` 时，`try_msg_ring` 返回 `false`，调用方 `wake_from_core` 随之再写一次 `eventfd`，造成同一唤醒事件的双唤醒与多余内核开销。
- 当前全仓只有 `hio_mesh::WakeMatrix` 调用了 `wake_from_core`，而 `hio_exec` 跨核 waker 与 `hio_chan` 通道唤醒仍全部走 `wake()`（`eventfd`），未能充分发挥 `io_uring` `IORING_OP_MSG_RING` 零描述符核间直投的优势。

## 目标
- 消除 `try_msg_ring` 的批内多余同步提交与双唤醒缺陷。
- 让 `hio_exec`、`hio_chan` 与 `hio_mesh` 在同进程多核 Linux 环境下统一优先走 `IORING_OP_MSG_RING` 核间直投。

## 改法
- 改造 `try_msg_ring` 为即时语义与批尾合并双路径设计，避免单纯延迟提交导致长计算突发（如分析扫描）或同步等待对端响应时对端核长期饥饿甚至死锁：
  - `wake_from_core`（即时语义）：仅在当前线程无源驱动、任一端不支持 `msg_ring` 或 `push_sqe` 失败（如 SQ 已满且零超时 flush 后仍满）时返回 `false` 回退 `eventfd`；`push_sqe(OP_MSG_RING)` 成功后，在 `SQPOLL` 模式下仅发布 `sq_tail` 零系统调用，在非 `SQPOLL` 模式下立即提交并仅对 `EINTR` 重试，绝不再因瞬态错误回退双写 `eventfd`（彻底根治双唤醒）。
  - 新增批尾合并接口（如 `wake_from_core_deferred` 与事件循环微批次 `flush_wakes`）：由调度器在每轮合作式微批次（如每 16–32 个任务或驱动批边界）用单次 `io_uring_enter` 将积累的跨核 `OP_MSG_RING` 与网络/磁盘 SQE 合并提交，兼顾凑批吞吐与及时唤醒。
- 在 `hio_exec` TLS 保存当前核的 `CoreId`（`Option<CoreId>`，由 `CoreCtx` 或运行时启动时登记），跨核 waker 与 `hio_chan` 唤醒路径在存在 `src_core` 时优先走 `wake_from_core`（批内投递走 `wake_from_core_deferred`）。
- 确保 `msg_ring` 源端完成 `UDATA_MSG_RING_SRC` 无副作用，并保留 `eventfd` 作为跨普通线程或内核不支持 `MSG_RING` 时的唯一回退。

## 验收
- 在 Linux 真机运行 `hio_uring`、`hio_linux`、`hio_mesh`、`hio_chan` 全部测试。
- 新增验证用例确认跨核任务唤醒与跨核通道唤醒命中 `msg_wake_cnt > 0`，且单次唤醒不同时触发 `msg_wake_cnt` 与 `event_wake_cnt` 双计数。
- 执行 `./sh/clippy.sh` 与 `bun tool/sliceCheck.js`。

标签: uring, wake, msg-ring, mesh, perf
