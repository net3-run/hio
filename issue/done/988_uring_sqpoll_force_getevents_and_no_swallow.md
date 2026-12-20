# 988 修复 hio_uring SQPOLL force_getevents 与吞错问题
优先级: P0
批次: R4
前置依赖: 981

## 现象
- `kernel/uring/src/uring/ring/enter.rs:295` 在 SQPOLL 分支漏掉 `&& !force_getevents`，导致 `submit_and_get_events()` 在 SQPOLL 模式下直接跳过 `io_uring_enter(IORING_ENTER_GETEVENTS)`。
- `kernel/uring/src/uring/reap/wait.rs:94-101` 与 `queue.rs:44-49` 在 SQPOLL 返回 `Ok(0)` 且 `sq_head` 尚未在几纳秒内推进时提前 `break`，中断批量 `cancel_li` / `timeout_remove_li` 排空。
- `kernel/uring/src/uring/mod.rs:448,638,674`、`reap/wait.rs:212`、`cancel/mod.rs:402,573,614` 多处用 `let _ =` 吞掉 `io_uring_enter` 与注册错误，可能掩盖 `EBADF`/`ENOMEM` 等致命故障。

## 目标
- 修复 SQPOLL 事件拉取与取消/超时排空丢失问题。
- 彻底清理 `hio_uring` 核心提交与取消路径的错误吞没。

## 改法
- `enter.rs:295` 补充 `&& !force_getevents`。
- 在 SQPOLL 排空 `cancel_li`/`timeout_remove_li` 时区分“SQ 仍满但内核线程正在消费”与真正失败，短退避等待 `sq_head` 推进或带 `IORING_ENTER_SQ_WAKEUP` 提交。
- `arm_wake_poll` 与 `timeout_update` 改为返回 `IoResult<()>`（仅重试 `EINTR`）；`OpFuture::poll_with` 遇致命错误直接 `op.fail(err)` 而非伪装为 `WouldBlock`；`register_napi` 仅对 `EOPNOTSUPP`/`EINVAL` 退回中断模式。

## 验收
- 在 Linux 真机通过 `hio_uring` 与 `hio_linux` 全部测试，新增故障传播与 SQPOLL 条件检查测试。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_uring -p hio_linux`。

标签: uring, sqpoll, error-handling, fail-fast
