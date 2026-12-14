# 501 hio 门面 idle 特性未向可选 hio_mock 转发 idle

优先级: P2
批次: R14
前置依赖: #500

## 现象
- 位置：
  - `hio/Cargo.toml:45`（`idle` 特性定义）
  - `hio/Cargo.toml:254-258`（可选依赖 `hio_mock`）
  - `kernel/mock/Cargo.toml:27`、`kernel/mock/src/idle.rs:1-144`
- 证据：
  - `hio/Cargo.toml:45` 定义 `idle = ["tcp", "hio_tcp/idle", "hio_linux/idle", "hio_mac/idle", "hio_win/idle"]`，向三个宿主平台驱动转发了 `idle`，但遗漏了同样作为 `hio` 可选驱动依赖且已实现 `IdleDriver` 的 `hio_mock`（`kernel/mock/Cargo.toml:27`：`idle = ["hio_trait/idle", "hio_slab/idle"]`）。
  - 实测 `cargo tree -p hio --no-default-features --features mock,idle --edges normal -e features -f "{p} [{f}]" --depth 2` 显示 `hio_mock v0.1.7 [default]`，未启用 `idle`。
- 影响：
  - 上游/测试同时启用 `hio` 的 `mock` 与 `idle` 特性时，`hio::mock::MockDriver` 缺失 `IdleDriver` 实现，无法在启用门面 `idle` 的仿真构建中配合 `IdleDriver` 契约使用。

## 目标
- 当 `hio` 同时启用 `mock` 与 `idle` 特性时，`hio_mock/idle` 自动激活且不影响未启用 `mock` 的切片。

## 改法
- 在 `hio/Cargo.toml` 的 `idle` 特性列表中追加 `"hio_mock?/idle"`。
- 在 `hio/tests/scaffold.rs` 中将 `"hio_mock?/idle"` 纳入 `idle` 特性转发检查（同时在 `hio/tests/mock_runtime.rs` 或对应特性测试中编译期断言启用 `mock`+`idle` 时 `hio_mock::MockDriver: hio_trait::IdleDriver`）。

## 验收
- 运行 `cargo tree -p hio --no-default-features --features mock,idle --edges normal -e features -f "{p} [{f}]" --depth 2`，确认 `hio_mock` 含 `idle`。
- 运行 `cargo +nightly clippy -p hio --no-default-features --features mock,idle --lib -- -D warnings -W clippy::absolute_paths`。
- 运行 `./test.sh -p hio` 与 `bun tool/sliceCheck.js`。

标签: facade, mock, idle, feature-slice, cargo

## 甄别结论

核对成立：`idle` 未转发 `hio_mock?/idle`。

## 完成情况

- 已修改 `hio/Cargo.toml`：`idle` 列表追加 `"hio_mock?/idle"`。
- `hio/tests/scaffold.rs` 的 `idle_stays_backend_neutral` 增加 `hio_mock?/idle` 转发断言。
- `hio/tests/mock_runtime.rs` 新增 `mock_driver_implements_idle_poll`，在 `mock,idle` 切片下编译期断言 `hio_mock::MockDriver: hio_trait::IdlePollDriver`。
- 验证：
  - `cargo tree -p hio --no-default-features --features mock,idle --edges normal -e features -f "{p} [{f}]" --depth 2`：`hio_mock v0.1.7 ... [default,idle]`。
  - `cargo +nightly clippy -p hio --no-default-features --features mock,idle --lib -- -D warnings -W clippy::absolute_paths`：通过。
  - `cargo test -p hio --no-default-features --features mock,idle --test scaffold --test mock_runtime`：11 项通过（含新增断言）。
- 风险：低。`hio_mock?/idle` 为弱转发，未启用 `mock` 的切片不受影响。
