# 413 EpollDriver::new 缺少 DriverCfg 校验与归一化且 CAP.ktls 未随 ktls 特性置位
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/epoll/src/epoll/mod.rs:323,359`（`EpollDriver::new` 未调用 `cfg.validate()` 且直接保存 `cfg: *cfg`）
  - `kernel/epoll/src/epoll/lifecycle.rs:31-40`（`EpollDriver::CAP` 构造链未调用 `.with_ktls(...)`）
  - 对照：`kernel/mac/src/kqueue/driver.rs:89-91,118`、`kernel/mac/src/kqueue/platform.rs:33-41`、`kernel/uring/src/uring/mod.rs:309-331`、`kernel/uring/src/uring/lifecycle.rs:131`、`kernel/linux/src/select/mod.rs:782,792`
- 证据：
  1. 全仓其余后端（`MacDriver::new_with_tick`、`UringDriver::new`、`WinDriver::new`、`BareDriver::new`）均在构造入口调用 `cfg.validate()` 拒绝非法参数（如 `sq_cap == 0`、`cq_mult == 0`、`BusyPoll { us: 0 }`、`SqPoll { idle_us: 0 }`、`IoPoll + napi`），并将不支持的 `PollMode` / `napi` 改写为实际生效值后再由 `driver.cfg()` 暴露；唯有 `EpollDriver::new` 跳过 `cfg.validate()` 并原样保留 `PollMode::SqPoll` / `PollMode::IoPoll` / `napi: true`。
  2. `kernel/epoll/Cargo.toml:45` 暴露 `ktls = ["hio_linux_sys/ktls"]`，`kernel/epoll/src/net.rs:181` 通过 `hio_linux_sys::ktls_fd_impl!(EpollSock, raw_fd, sock_type)` 为 `EpollSock` 实现 `AsKtlsFd`，且 `kernel/epoll/i18n/zh/README.md:118` 文档明确声明开启 `ktls` 时能力位为真、未开启时为假；但 `EpollDriver::CAP`（`kernel/epoll/src/epoll/lifecycle.rs:31-40`）遗漏了 `.with_ktls(cfg!(all(feature = "tcp", feature = "ktls")))`（`hio_linux` 不得不自己在 `select/mod.rs:782,792` 额外补位）。
- 影响：直接经 `EpollPlatform::new_driver` 构造 `EpollDriver` 时会接收无效配置并错误回报未启用的 `SqPoll`/`IoPoll`/`napi`，且在启用 `tcp + ktls` 特性时 `EpollDriver::CAP.ktls` 恒为 `false`，破坏与 `UringDriver`、`MacDriver` 及文档的契约一致性。

## 目标
- `EpollDriver::new` 与其余后端保持一致的 `DriverCfg` 校验与生效值归一化语义，且 `EpollDriver::CAP.ktls` 准确反映 `all(feature = "tcp", feature = "ktls")` 编译切片。

## 改法
- 在 `kernel/epoll/src/epoll/mod.rs` 新增 `effective_cfg(cfg: &DriverCfg) -> DriverCfg`，将 `PollMode::SqPoll { .. } | PollMode::IoPoll` 降级为 `PollMode::Interrupt`、置 `eff.napi = false`（保留 `EpollDriver` 支持的 `BusyPoll`、`net_busy_poll_us` 及 `setup_tier`）；在 `EpollDriver::new` 开头调用 `cfg.validate().map_err(|_| IoError::invalid_input("invalid driver configuration"))?;` 并存储 `effective_cfg(cfg)`。
- 在 `kernel/epoll/src/epoll/lifecycle.rs:31-40` 的 `EpollDriver::CAP` 链补齐 `.with_ktls(cfg!(all(feature = "tcp", feature = "ktls")))`。
- 在 `kernel/epoll/tests/unit/epoll.rs` 增加 `DriverCfg::validate` 拒绝用例、`SqPoll`/`IoPoll`/`napi` 归一化断言以及 `EpollDriver::CAP.ktls` 断言。

## 验收
- 验证 `EpollPlatform::new_driver(&DriverCfg::new().with_sq_cap(0))` 等非法配置返回 `InvalidInput`，`SqPoll`/`IoPoll`/`napi: true` 经 `driver.cfg()` 返回 `Interrupt`/`napi: false`（同时 `net_busy_poll_us` 与 `setup_tier` 保持不变），且 `EpollDriver::CAP.ktls == cfg!(all(feature = "tcp", feature = "ktls"))`。
- 执行验收命令（需在 Linux 主机运行；macOS 上 `hio_epoll` 编译为空库）：
  - `bun tool/sliceCheck.js`
  - `bun tool/testRun.js -H <linux_host> -p hio_epoll -p hio_linux --all-features`

标签: epoll, linux, cap, ktls, driver_cfg

## 甄别结论

核对成立：`EpollDriver::new` 未 `validate`、未归一化 `SqPoll`/`IoPoll`/`napi`，`EpollDriver::CAP` 链无 `with_ktls`（`hio_linux` 在外部补位掩盖了问题）。

## 完成情况

已修复。

- `kernel/epoll/src/epoll/mod.rs`
  - 新增 `effective_cfg(cfg: &DriverCfg) -> DriverCfg`：`PollMode::SqPoll { .. } | PollMode::IoPoll` 降级为 `PollMode::Interrupt`，`napi` 置假，保留 `BusyPoll`、`net_busy_poll_us` 与 `setup_tier`。
  - `EpollDriver::new` 开头调用 `cfg.validate().map_err(|_| IoError::invalid_input("invalid driver configuration"))?`，并存储 `effective_cfg(cfg)`。
- `kernel/epoll/src/epoll/lifecycle.rs`：`EpollDriver::CAP` 链补 `.with_ktls(cfg!(all(feature = "tcp", feature = "ktls")))`，同步更新文档注释。
- `kernel/epoll/tests/unit/epoll.rs`
  - `invalid_configuration_is_rejected`：五种非法配置经 `EpollPlatform::new_driver` 返回 `InvalidInput`。
  - `unsupported_poll_modes_fall_back_to_interrupt`：`SqPoll`/`IoPoll`（含 `napi`）归一化为 `Interrupt`/`napi=false`，忙轮询预算与 `setup_tier` 不变。
  - `supported_busy_poll_survives_normalization`：`BusyPoll` 与预算原样保留。
  - `capability_reports_ktls_with_the_stream_feature`：`EpollDriver::CAP.ktls == cfg!(all(feature = "tcp", feature = "ktls"))`。
- `kernel/epoll/i18n/zh/README.md` 更新 `cfg()` 与 `ktls` 能力位说明。

验证（macOS 交叉编译到 Linux）：

- `cargo +nightly clippy -p hio_epoll --all-features --tests --all-targets --target x86_64-unknown-linux-gnu -- -D warnings -W clippy::absolute_paths` 通过。
- `cargo check -p hio_epoll --all-features --tests --all-targets --target x86_64-unknown-linux-gnu` 通过。
- 单元测试需在 Linux 主机执行（macOS 上 `hio_epoll` 为空库），由协调者运行。
