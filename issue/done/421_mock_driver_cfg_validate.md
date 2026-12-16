# 421 MockDriver::build 未校验 DriverCfg，sq_cap 为零时队列永久停滞

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/driver/mod.rs:474-534`（`MockDriver::new`、`with_chaos`、`with_cap`、`build`）
  - `kernel/mock/src/driver/inner.rs:117-130`（`MockInner::flush`）
  - `kernel/trait/src/driver.rs:302-320`（`DriverCfg::validate`）
- 证据：
  - 仓内其余全部后端均在构造入口校验 `DriverCfg` 并拒绝非法配置：`kernel/bare/src/driver/core.rs:109-111`、`kernel/mac/src/kqueue/driver.rs:89-91`、`kernel/uring/src/uring/mod.rs:309-311`、`kernel/linux/src/select/mod.rs:509-511`、`kernel/win/src/iocp/mod.rs:521-523`。
  - `MockDriver::build` 未调用 `cfg.validate()`，直接注册 `driver_id` 并构造 `MockDriver`。
  - 当传入 `DriverCfg::new().with_sq_cap(0).with_submit_all(false)` 时，`MockInner::flush` 计算 `cap = self.cfg.sq_cap as usize` 得到 `0`，`staged_sq` 中的任何描述符都无法移入 `in_flight_li`。
- 影响：`MockDriver` 违背 `DriverCfg::validate` 跨后端一致契约；在 `sq_cap == 0` 且关闭 `submit_all` 时构建不会返回 `InvalidInput`，而是令后续所有异步操作永久挂起，也无法用于测试非法配置拒绝路径。已核查仓内测试及下游 `../hio_api`、`/Users/z/rs/any/anydb`，均只向 `MockDriver` 传入合法 `DriverCfg`。

## 目标
- `MockDriver::new`、`with_chaos` 与 `with_cap` 在分配线程局部注册表前校验 `DriverCfg`，对非法配置返回 `ErrorKind::InvalidInput`，与其余平台后端保持一致。

## 改法
- 在 `kernel/mock/src/driver/mod.rs` 的 `MockDriver::build` 顶部（`next_driver_id()` 与 `register(driver_id)` 之前）增加：
  ```rust
  cfg
    .validate()
    .map_err(|_| IoError::invalid_input("invalid driver configuration"))?;
  ```

## 验收
- 在 `kernel/mock/tests/driver.rs` 补充回归测试，验证 `DriverCfg::new().with_sq_cap(0)`、`with_cq_mult(0)` 传入 `MockDriver::new` / `with_chaos` / `with_cap` 均返回 `ErrorKind::InvalidInput` 且不遗留线程局部 wake 注册。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, driver, config

## 甄别结论

核对成立：`MockDriver::build` 未调用 `cfg.validate()`；`sq_cap == 0` 且 `submit_all == false` 时 `flush` 的 `cap` 为 0。

## 完成情况

- `kernel/mock/src/driver/mod.rs::MockDriver::build` 顶部新增 `cfg.validate()`，在 `next_driver_id()` 与 `register()` 之前拒绝非法配置，返回 `ErrorKind::InvalidInput`；`new`、`with_chaos`、`with_cap` 共用该路径。
- `kernel/mock/tests/driver.rs` 新增 `driver_rejects_invalid_cfg`：`sq_cap == 0` 与 `cq_mult == 0` 分别经三个构造入口均返回 `InvalidInput`，随后合法配置仍可正常构建且端点表为空。
- 文档补充：`kernel/mock/i18n/en/README.md` 与 `i18n/zh/README.md` 说明非法 `DriverCfg` 在注册驱动状态前被拒。
- 验证：`cargo test -p hio_mock --all-features` 全部通过；`cargo +nightly clippy -p hio_mock --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警。
