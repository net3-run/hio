# 701 收紧 kernel/uring/clippy.toml 豁免，恢复禁用 std/alloc Weak
优先级: P3
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `kernel/uring/clippy.toml:6-15`
  - `clippy.toml:23-24`
- 证据：
  - 根 `clippy.toml:23-24` 将 `"std::sync::Weak"` 与 `"alloc::sync::Weak"` 列入全仓 `disallowed-types`。
  - 其他只豁免 `Arc` 与原子类型的局部配置（`kernel/queue/clippy.toml:10-11`、`kernel/mesh/clippy.toml:13-14`、`kernel/win/clippy.toml:13-14`、`kernel/bare/clippy.toml:9-10`、`bench/suite/clippy.toml:15-16`）均显式保留这两项禁用，仅实际使用 `WeakRx`/`WeakTx` 的 `kernel/chan/clippy.toml` 予以放行。
  - 在 `kernel/uring/` 全目录检索 `sync::(Arc|Weak|Mutex|RwLock|atomic)`，仅 `kernel/uring/src/wake.rs:21` 使用 `std::sync::Arc`（其余 `Weak` 均为单核 `std::rc::Weak`），并未使用 `std::sync::Weak` 或 `alloc::sync::Weak`，但 `kernel/uring/clippy.toml:6-15` 遗漏了这两项禁用。
- 影响：`hio_uring` 的 `clippy.toml` 豁免范围大于实际跨核边界需要，未能阻止后续代码误引入跨线程 `sync::Weak`。

## 目标
- `kernel/uring/clippy.toml` 仅豁免实际使用的跨核 `Arc` 与原子原语，保持对 `std::sync::Weak` 与 `alloc::sync::Weak` 的禁用。

## 改法
- 在 `kernel/uring/clippy.toml` 的 `disallowed-types` 数组中补回 `"std::sync::Weak"` 与 `"alloc::sync::Weak"`（与 `kernel/win/clippy.toml:13-14` 一致）。

## 验收
- `cargo +nightly clippy -p hio_uring --tests --all-targets --all-features --target x86_64-unknown-linux-musl -- -D warnings -W clippy::absolute_paths`（或在 Linux 主机跑 `cargo +nightly clippy -p hio_uring --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`）通过。
- `bun tool/sliceCheck.js` 通过。

标签: clippy, governance, uring, r0

## 甄别结论

**成立（P3），但"没有同步 `Weak`"的判断有误**。已核对：`kernel/uring/clippy.toml` 的 `disallowed-types` 只剩哈希族与 `std::sync::Mutex` / `RwLock`，既没有 `Arc` 也没有 `Weak` 与原子类型；而 `kernel/queue`、`kernel/mesh`、`kernel/win`、`kernel/bare`、`bench/suite` 的局部配置都显式保留 `std::sync::Weak` / `alloc::sync::Weak` 禁用。但 `kernel/uring/src/bufring.rs:184` 的 `wake_inner: SyncWeak<WakeInner>`（`std::sync::Weak` 改名导入）是真实的跨核弱引用：ring 被 drop 时唤醒注册可能仍然持有它。补回整条禁用后该字段立即报错。

改法修订：补回 `Weak` 两条禁用，同时按根 `clippy.toml` 已写明的做法，在 `bufring.rs` 的那个字段上加条目级 `#[expect(clippy::disallowed_types, reason = "...")]`，而不是把整仓豁免扩大。`Arc` 与原子类型不要加回禁用表（`wake.rs` 与 ring 状态需要它们）。

## 完成情况

- `kernel/uring/clippy.toml`：补回 `std::sync::Weak` / `alloc::sync::Weak` 两条禁用，并把注释改写为"只豁免本包实际拥有的 `Arc` 与原子原语"。
- `kernel/uring/src/bufring.rs`：甄别发现该文件确有跨核弱引用（`wake_inner: SyncWeak<WakeInner>`，ring 被 drop 后唤醒注册仍可能持有），因此按根 `clippy.toml` 写明的做法加条目级豁免：字段上的 `#[expect(clippy::disallowed_types, reason = "...")]`，以及一个 `#[cfg(test)]` 的 `sync_weak_new()` 构造函数（两处构造共用，豁免只出现一次）。
- 验证：`cargo +nightly clippy -p hio_uring --all-targets --all-features --target x86_64-unknown-linux-musl -- -D warnings -W clippy::absolute_paths` 与同参数 `--lib` 均无告警。
