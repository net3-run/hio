# 987 消除 hio_uring 显式模式静默降级与 SQE 提交错误吞没
优先级: P0
批次: R4
前置依赖: 981

## 现象
- `kernel/uring/src/uring/ring/setup.rs:108-136` 在调用方显式指定 `PollMode::SqPoll` 或 `PollMode::IoPoll` 时，若内核或权限拒绝，静默吞掉错误并降级为 `Interrupt`。
- `kernel/uring/src/uring/mod.rs:448` 在显式配置 `cfg.napi = true` 时通过 `let _ = driver.register_napi(busy_poll_to)` 静默吞掉注册失败。
- `kernel/uring/src/uring/reap/wait.rs:212`（`arm_wake_poll`）以及 `cancel/mod.rs:402, 573, 614`、`uring/mod.rs:638, 674`、`multishot.rs:742`、`deadline.rs:83, 175` 多处使用 `let _ =` 吞掉 `submit_and_wait` / `flush_staged` 错误；其中 `arm_wake_poll` 若 `flush_staged` 失败且 `sq_free() == 0` 会静默返回并留下 `wake_armed == false`，埋下阻塞丢唤醒隐患。

## 目标
- 严格区分「`SetupTier::Auto` 合法内核版本探测」与「显式模式请求 / 运行期提交失败」。
- 所有显式请求失败与运行期 SQE 提交失败一律向上传播，零静默降级与吞错。

## 改法
- `kernel/uring/src/uring/ring/setup.rs`：当调用方显式指定 `PollMode::SqPoll`、`PollMode::IoPoll` 或非 `SetupTier::Auto` 阶梯时，内核或权限拒绝必须立即返回原始 `IoError`，不再静默退回 `Interrupt`；仅 `SetupTier::Auto` 保留面向内核版本的特性探测。
- `kernel/uring/src/uring/mod.rs:448`：当 `cfg.napi` 被显式启用时传播 `register_napi` 的错误；若仅为默认探测策略，须通过显式配置枚举区分「强制启用」与「按支持启用」。
- `kernel/uring/src/uring/reap/wait.rs:212`：将 `arm_wake_poll` 改为返回 `IoResult<()>`，遇到 `flush_staged` 或 `push_sqe` 失败立即向上传播至 `submit_wait`，绝不留下 `wake_armed == false` 的假就绪状态。
- 逐一清理 `cancel/mod.rs`、`uring/mod.rs`、`multishot.rs`、`deadline.rs` 中运行期对 `submit_and_wait` / `flush_staged` 的 `let _ =` 吞错（析构期确实无法返回错误的路径须改为显式诊断记录并保留合理契约注释）。

## 验收
- 新增单测验证显式请求不被内核/权限支持时返回错误而非静默降级，以及 `arm_wake_poll` 正确传播提交失败。
- 执行 `./sh/clippy.sh` 与 Linux 真机 `hio_uring` 全量测试。

标签: uring, error-handling, fail-fast, reliability
