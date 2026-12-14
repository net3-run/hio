# 531 hio_slab 启用 no_std 切片（--no-default-features）时单元测试无法编译
优先级: P2
批次: R1
前置依赖: 无

## 现象
- 位置：
  - `kernel/slab/src/lib.rs:1-8`
  - `kernel/slab/tests/unit/wait.rs:102-149`（`use std::{...}`、`#[global_allocator]`、`Vec`、`vec!`）
  - `kernel/slab/tests/unit/defer.rs:20,41,44,68,74`（未导入的 `Vec`）
  - `kernel/slab/tests/unit/gen_slab.rs:23,24,27,63,71`（未导入的 `Vec` 与 `vec!`）
  - `kernel/slab/tests/unit/paged_gen.rs:98`（未导入的 `Vec`）
- 证据：
  - `kernel/slab/src/lib.rs:1` 声明 `#![cfg_attr(not(feature = "std"), no_std)]` 与 `extern crate alloc;`，但缺少 `#[cfg(test)] extern crate std;`。同为 R1 `no_std` 包的 `kernel/trait/src/lib.rs:16-17` 与 `kernel/buf/src/lib.rs:25-26` 均配有 `#[cfg(test)] extern crate std;`。
  - `kernel/slab/tests/unit/wait.rs:103-140` 在测试模块内直接 `use std::{alloc::{GlobalAlloc, Layout, System}, cell::Cell, sync::atomic::{AtomicUsize, Ordering}};` 并声明 `#[global_allocator]`，且多个 `tests/unit/*.rs` 直接使用标准库预导入的 `Vec` / `vec!`。
  - `tool/sliceCheck.js:252` 仅用 `--lib` 检查 `--no-default-features`，未编译 `--tests`，掩盖了 `--no-default-features` 下单元测试无法编译的问题。
- 影响：按 `review.md` 验证门禁单独编译并运行最小特性与对应测试（`cargo test -p hio_slab --no-default-features` 或 `cargo clippy -p hio_slab --tests --no-default-features`）会因找不到 `std` 与 `Vec` / `vec!` 而编译失败。

## 目标
- `hio_slab` 在关闭默认 `std` 特性时（`--no-default-features` 及 `--no-default-features --features idle`），其 `--lib` 与 `--tests` 均能编译并通过全部测试。

## 改法
- 在 `kernel/slab/src/lib.rs` 的 `extern crate alloc;` 附近添加 `#[cfg(test)] extern crate std;`，与 `kernel/trait/src/lib.rs:16-17` 和 `kernel/buf/src/lib.rs:25-26` 保持一致（同时保持非测试构建下 `--no-default-features` 的纯 `#![no_std]` + `alloc` 语义不变）。

## 验收
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_slab --no-default-features --tests -- -D warnings -W clippy::absolute_paths`
  - `cargo +nightly clippy -p hio_slab --no-default-features --features idle --tests -- -D warnings -W clippy::absolute_paths`
  - `cargo +nightly clippy -p hio_slab --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `cargo +nightly test -p hio_slab --no-default-features`
  - `cargo +nightly test -p hio_slab --no-default-features --features idle`
  - `./test.sh -p hio_slab`
  - `bun tool/miriTest.js -p hio_slab`
  - `bun tool/sliceCheck.js`

标签: slab, no_std, tests, feature-slice

## 甄别结论

核对成立：`kernel/slab/src/lib.rs` 缺 `#[cfg(test)] extern crate std;`，多个 `tests/unit/*.rs` 直接用 `Vec`/`vec!`/`std::`，`--no-default-features --tests` 会编译失败。

## 完成情况

已修复 `hio_slab` 在 `--no-default-features` 下 `--tests` 无法编译的问题：

- `kernel/slab/src/lib.rs`：在 `extern crate alloc;` 旁新增
  `#[cfg(test)] extern crate std;`，非测试构建仍保持纯 `#![no_std]` + `alloc`。
- `kernel/slab/tests/unit/defer.rs`：补充 `alloc::vec::Vec` 导入。
- `kernel/slab/tests/unit/gen_slab.rs`：补充 `alloc::{vec, vec::Vec}` 导入。
- `kernel/slab/tests/unit/paged_gen.rs`：补充 `alloc::vec::Vec` 导入。
- `kernel/slab/tests/unit/wait.rs`：补充 `alloc::vec::Vec` 导入；`thread_local!`
  宏改为在 `alloc_probe` 子模块内 `use std::thread_local;`（子模块不继承父模块导入）。
  `std` 分配器探针与 `#[global_allocator]` 保持不变。

`std` 特性未削弱，布局与签名不变。

验证结果（全部通过）：

- `cargo +nightly test -p hio_slab --no-default-features`：通过。
- `cargo +nightly test -p hio_slab --no-default-features --features idle`：通过。
- `cargo +nightly test -p hio_slab --all-features`：通过。
- `cargo +nightly clippy -p hio_slab --no-default-features --tests -- -D warnings -W clippy::absolute_paths`：无警告。
- `cargo +nightly clippy -p hio_slab --no-default-features --features idle --tests -- -D warnings -W clippy::absolute_paths`：无警告。
- `cargo +nightly clippy -p hio_slab --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无警告。
- 额外：`cargo +nightly clippy -p hio_slab --no-default-features --lib` 通过，
  `cargo +nightly fmt -p hio_slab -- --check` 通过。

未执行 `./test.sh`、`sliceCheck.js`、`winCheck`、`miriTest` 及工作区级 fmt/clippy（按任务约束）。
