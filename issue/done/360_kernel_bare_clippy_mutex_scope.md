# 360 收窄 hio_bare 的 clippy.toml 对 std::sync::Mutex 的全局豁免
优先级: P2
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `clippy.toml:4-8`
  - `kernel/bare/clippy.toml:1-12`
  - `kernel/bare/tests/bare_sim.rs:10-13,31`
  - `kernel/bare/tests/bare_ext_sim.rs:15-18,29`
  - `kernel/bare/tests/wake_semantics.rs:11`
  - `kernel/bare/tests/waker_alloc.rs:14`
- 证据：
  - 根 `clippy.toml:6-8` 声明仅在跨核边界包豁免最小原语集合，并明确写明 `` `hio_bare` (IRQ-safe atomics and Arc) ``；`kernel/bare/clippy.toml:1` 也声明 `# Bare-metal driver relies on IRQ-safe atomics and Arc while keeping the std hash map ban.`。
  - 但 `kernel/bare/clippy.toml:2-12` 的 `disallowed-types` 仅保留了 `std::sync::Weak`、`alloc::sync::Weak` 与 `std::sync::RwLock`，遗漏了 `"std::sync::Mutex"`，从而在整个 `hio_bare` crate 范围内放行 `std::sync::Mutex`。
  - 核对源码可知 `kernel/bare/src/` 为 `#![no_std]`，没有任何 `Mutex` 引用；`std::sync::Mutex` 仅用于上述 4 个宿主机硬件仿真集成测试，且 `bare_sim.rs:10-13` 与 `bare_ext_sim.rs:15-18` 已按最小豁免规范使用 `#![expect(clippy::disallowed_methods, reason = "...")]` 标注线程/条件变量例外。
  - 对比同为 `clippy.toml` 豁免包的 `kernel/win/clippy.toml:15`、`kernel/chan/clippy.toml:10`、`kernel/uring/clippy.toml:13` 与 `bench/suite/clippy.toml:17`，均保留了 `"std::sync::Mutex"` 禁用规则。
- 影响：`hio_bare` 脱离了根 `clippy.toml` 声明的最小豁免边界；若日后 `kernel/bare/src/` 存在 `#[cfg(feature = "...")]` 宿主机路径或测试外模块误引入 `std::sync::Mutex`，Clippy 门禁无法拦截。

## 目标
- `kernel/bare/clippy.toml` 仅豁免 `Arc` 与 `Atomic*`，保持 `std::sync::Mutex` 全包禁用；宿主机仿真测试通过显式 `#![expect(clippy::disallowed_types, reason = "...")]` 局部豁免。

## 改法
- 在 `kernel/bare/clippy.toml` 的 `disallowed-types` 中补回 `"std::sync::Mutex"`（位于 `alloc::sync::Weak` 与 `std::sync::RwLock` 之间，与 `kernel/win/clippy.toml` 一致）。
- 在 `kernel/bare/tests/bare_sim.rs`、`kernel/bare/tests/bare_ext_sim.rs`、`kernel/bare/tests/wake_semantics.rs`、`kernel/bare/tests/waker_alloc.rs` 顶部补充 `#![expect(clippy::disallowed_types, reason = "host simulator test harness protects shared ring/hook state with Mutex")]`（前两个文件可与现有 `#![expect(clippy::disallowed_methods, ...)]` 并列）。

## 验收
- `cargo +nightly clippy -p hio_bare --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 退出码为 0。
- `bun tool/miriTest.js -p hio_bare` 全部裸机仿真测试通过。
- `./test.sh -p hio_bare` 通过。

标签: clippy, governance, bare

## 甄别结论（2026-12-14）

- 成立：根 `clippy.toml` 把 `hio_bare` 的豁免限定为 IRQ 安全原子与 `Arc`，但 `kernel/bare/clippy.toml` 的 `disallowed-types` 缺少 `"std::sync::Mutex"`，整个 crate（含未来宿主机路径）都被放行；源码无 `Mutex`，仅 4 个宿主机仿真测试使用。
- 目标与改法采纳：补回 `std::sync::Mutex`，在 4 个仿真测试顶部加 `#![expect(clippy::disallowed_types, reason = ...)]` 局部豁免。`hio_bare` 的 clippy 全量（tests/all-targets/all-features）必须为 0。
- 待实现（lane governance_docs）。

## 完成情况（2026-12-14）

- 实现：`kernel/bare/clippy.toml` 补回 `"std::sync::Mutex"`；4 个宿主机仿真测试顶部加 `#![expect(clippy::disallowed_types, reason = ...)]` 局部豁免。删除豁免后 clippy 立即报错，确认门禁真实生效。
- 验证：`cargo +nightly clippy -p hio_bare --tests --all-targets --all-features -- -D warnings` 通过；`hio_bare` 60 项测试通过。
