# 730 补齐 DriverGuard 单元测试的 mesh 特性门控

优先级: P2
批次: R14
前置依赖: 无

## 现象
- 位置：
  - `hio/src/rt/mod.rs:210-211`（`DriverGuard::enter_scoped` 门控为 `#[cfg(feature = "mesh")]`）
  - `hio/src/rt/mod.rs:329-331`（`#[cfg(all(test, feature = "net", not(miri)))] #[path = "../../tests/unit/driver_guard.rs"] mod tests;`）
  - `hio/tests/unit/driver_guard.rs:7-26`（`scoped_guard_releases_driver_cache_on_drop` 无条件调用 `DriverGuard::enter_scoped`）
- 证据：
  - `DriverGuard::enter_scoped` 与 `DriverGuard::release` 字段均在 `feature = "mesh"` 下才存在（`hio/src/rt/mod.rs:169,210`），以保证未启用 `mesh` 的切片不携带死代码。
  - 然而 `hio/src/rt/mod.rs:329` 仅以 `all(test, feature = "net", not(miri))` 挂载 `hio/tests/unit/driver_guard.rs`，且 `scoped_guard_releases_driver_cache_on_drop` 未加 `#[cfg(feature = "mesh")]`。
  - `tool/sliceCheck.js` 仅运行 `cargo clippy --lib`，而 #660（`cfb7015`）验收仅覆盖了 `--all-features` 与 `mesh,net`，未覆盖“启用 `net` 但未启用 `mesh`”的测试编译路径。
- 影响：
  - 在任何启用 `net`（如 `net`、`tcp`、`udp`、`uds`、`dns`、`srv`、`req`）但未启用 `mesh` 的切片上运行 `cargo test -p hio --lib --no-default-features --features <slice>`（或 `./test.sh -p hio --no-default-features --features srv`）时，`hio/tests/unit/driver_guard.rs:11` 因找不到 `DriverGuard::enter_scoped` 而编译失败。

## 目标
- `hio` 在任意启用 `net` 而未启用 `mesh` 的特性切片下均可正常编译并运行单元测试，`top_level_guard_keeps_driver_cache_for_reuse` 继续在 `net` 切片下执行，`scoped_guard_releases_driver_cache_on_drop` 在 `all(feature = "net", feature = "mesh")` 下执行。

## 改法
- 在 `hio/tests/unit/driver_guard.rs:7` 的 `scoped_guard_releases_driver_cache_on_drop` 上补充 `#[cfg(feature = "mesh")]`。

## 验收
- `./test.sh -p hio --no-default-features --features net`（Linux 下配 `uring,net`）编译并通过 `top_level_guard_keeps_driver_cache_for_reuse`
- `./test.sh -p hio --no-default-features --features srv`（Linux 下配 `uring,srv`）与 `--features req`（Linux 下配 `uring,req`）单元测试编译通过
- `./test.sh -p hio` 与 `./test.sh -p hio --no-default-features --features mesh,net`（Linux 下配 `uring,mesh,net`）继续通过两个 `driver_guard` 用例
- `cargo +nightly clippy -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: facade, test, feature-gate, driver-cache, r14

## 甄别结论

**成立（P2）**。已核对 `hio/src/rt/mod.rs:328-331` 的模块门控只有 `all(test, feature = "net", not(miri))`，而 `DriverGuard::enter_scoped` 在 `#[cfg(feature = "mesh")]` 下；`hio/tests/unit/driver_guard.rs` 的 `scoped_guard_releases_driver_cache_on_drop` 无条件调用它，任何 `net` 开 `mesh` 关的切片都会测试编译失败。`tool/sliceCheck.js` 只跑 `--lib` clippy，覆盖不到。

改法补充：给该测试函数加 `#[cfg(feature = "mesh")]`（模块门控保持不变，`top_level_guard_keeps_driver_cache_for_reuse` 继续在纯 `net` 切片运行）；另可在 `tool/sliceCheck.js` 增加一个 `hio --no-default-features --features net --all-targets` 的测试编译切片，防止同类漂移再现。

## 完成情况

- `hio/tests/unit/driver_guard.rs`：`scoped_guard_releases_driver_cache_on_drop` 补 `#[cfg(feature = "mesh")]`（`DriverGuard::enter_scoped` 本身就在该特性下）；模块门控保持 `all(test, feature = "net", not(miri))`，`top_level_guard_keeps_driver_cache_for_reuse` 继续在纯 `net` 切片运行。
- 验证：
  - `cargo test -p hio --no-default-features --features net --lib`：1 项通过（仅顶层守卫用例）。
  - `cargo test -p hio --no-default-features --features mesh,net --lib`：2 项通过。
  - `cargo +nightly clippy -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 无告警。
