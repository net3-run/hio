# 981 消除 hio_exec 驱动错误吞没与互斥锁中毒静默恢复
优先级: P0
批次: R8
前置依赖: 无

## 现象
- `kernel/exec/src/exec.rs:791-795` 在 `driver.submit_wait(timeout)` 返回非 `ErrorKind::Interrupted` 错误（如 `EBADF`、`ENOMEM`、`EFAULT`）时静默执行 `yield_off_core()` 并继续死循环，永久掩盖致命内核错误。
- `kernel/exec/src/exec.rs:672, 725, 769, 786, 834` 多处使用 `let _ =` 吞掉 `submit_wait` 与 `flush_submit` 的返回值，导致提交失败不可见且状态继续推进。
- `kernel/exec/src/cold_mutex.rs:63` 与 `kernel/exec/src/blocking_job.rs:32` 使用 `.unwrap_or_else(|poison| poison.into_inner())` 静默吞掉互斥锁中毒状态，违反禁止吞错与不吞锁中毒原则。
- `kernel/exec/src/queue/ctx.rs:146` 中 `system_epoch_us` 使用 `.unwrap_or(Duration::ZERO)` 静默将系统时间倒退异常兜底为零，可能污染墙钟锚点与计费窗口。
- `kernel/exec/src/queue/ctx.rs:197` 中 `tls::with_state(ExecTlsState::next_ctx_id).unwrap_or(0)` 在 TLS 已析构时静默退化为无效 `ctx_id = 0`（注释称其为退化上下文契约），掩盖跨析构误用。

## 目标
- 彻底清除 `hio_exec` 核心调度循环中的错误吞没、死循环空转与锁中毒静默恢复。
- 确保不可恢复的驱动故障能够快速失败并保留清晰诊断信息。

## 改法
- 为 `Executor` 新增 `try_block_on` 返回 `IoResult<F::Output>`；在 `submit_wait` 与 `flush_submit` 路径仅重试 `ErrorKind::Interrupted`，遇到其余驱动错误立即向上传播；现有 `block_on` 直接调用 `try_block_on` 并在致命错误时显式中止暴露故障，不再静默 `yield_off_core()` 或 `let _ =`。
- `ColdMutex::lock` 与 `blocking_job` 消除 `.unwrap_or_else(|poison| poison.into_inner())`，直接传播锁中毒或统一改为无中毒语义的 `parking_lot::Mutex`（避免 `std::sync::Mutex` 中毒吞错）。
- 移除 `system_epoch_us` 对 `duration_since(UNIX_EPOCH)` 的静默归零兜底，按明确契约处理或显式报错，同时核查 `u64::try_from(...).unwrap_or(u64::MAX)` 饱和边界注释是否与契约一致。
- 明确拒绝在 TLS 已析构后构造 `CoreContext`（显式报错或中止），删除 `next_ctx_id` 静默归零的退化上下文分支。

## 验收
- 基于 `MockDriver` 新增故障注入测试，注入非 `Interrupted` 错误时断言 `try_block_on` 立即返回对应 `Err` 而非死循环。
- 核对 `kernel/exec/src/` 不再存在对 `submit_wait`/`flush_submit` 的 `let _ =` 吞错及锁中毒静默恢复。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_exec`、`bun tool/miriTest.js -p hio_exec`、`bun tool/auditAtomic.js`。

标签: exec, error-handling, fail-fast, reliability
