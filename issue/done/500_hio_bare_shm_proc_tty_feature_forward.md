# 500 hio 门面 shm、proc、tty 特性漏向 hio_bare 转发

优先级: P1
批次: R14
前置依赖: 无

## 现象
- 位置：
  - `hio/Cargo.toml:57-63`（`shm` 特性定义）
  - `hio/Cargo.toml:73`（`proc` 特性定义）
  - `hio/Cargo.toml:74`（`tty` 特性定义）
  - `kernel/bare/Cargo.toml:29-35`（`hio_bare` 特性定义）
  - `kernel/bare/src/driver/event.rs:105-120`、`kernel/bare/src/shm.rs:15-50`、`kernel/bare/src/proc.rs:15-42`、`kernel/bare/src/tty.rs:15-60`
- 证据：
  - `hio/Cargo.toml` 的 `net`（第 42 行）、`fs`（第 89 行）、`watch`（第 68 行）均显式向可选裸机依赖 `hio_bare` 转发了 `"hio_bare?/net"`、`"hio_bare?/fs"`、`"hio_bare?/watch"`。
  - 然而 `shm`（`"dep:hio_queue", "hio_queue?/shm", "hio_linux/shm", "hio_mac/shm", "hio_win/shm"`）、`proc`（`"hio_linux/proc", "hio_mac/proc", "hio_win/proc"`）与 `tty`（`"hio_linux/tty", "hio_mac/tty", "hio_win/tty"`）均遗漏了对应 `"hio_bare?/*"` 转发，尽管 `kernel/bare/Cargo.toml:32-34` 已定义 `shm = []`、`proc = []`、`tty = ["dep:hio_slab"]`，且 `hio/Cargo.toml:335-339` 在 `target_os = "none"` 下挂接了可选的 `hio_bare`、`hio/src/lib.rs:107-111,145-157,245-249` 在裸机目标暴露 `hio::{proc, shm, tty}`，并且 `tool/sliceCheck.js:465-467` 也已在 `aarch64-unknown-none` 检查 `bare,proc`、`bare,tty`、`bare,shm` 切片。
  - 实测 `cargo tree -p hio --no-default-features --features bare,shm,proc,tty --target aarch64-unknown-none --edges normal -e features -f "{p} [{f}]"` 输出 `├── hio_bare v0.1.6 (/Users/z/rs/io/hio/kernel/bare) []`，`hio_bare` 未启用任何特性；对照 `bare,net,fs,watch` 则输出 `hio_bare ... [fs,net,watch]`。
- 影响：
  - 裸机消费方启用 `hio = { default-features = false, features = ["bare", "shm", "proc", "tty"] }` 时，`hio::PlatDriver`（即 `BareDriver`）缺失 `ShmDriver`、`ProcSpawnDriver`、`TtyDriver` 实现，且 `PlatDriver::CAP` 中 `shm`、`proc_spawn`、`tty` 恒为 `false`。

## 目标
- 在 `target_os = "none"` 下启用 `hio` 的 `bare` 并组合 `shm`、`proc` 或 `tty` 时，`hio_bare` 自动获得对应特性，使 `hio::PlatDriver` 实现对应驱动 trait 且 `CAP` 与已启用特性一致；不转发 std-only 的 `signal`。

## 改法
- 修改 `hio/Cargo.toml`：
  - `shm` 列表追加 `"hio_bare?/shm"`；
  - `proc` 列表追加 `"hio_bare?/proc"`；
  - `tty` 列表追加 `"hio_bare?/tty"`。
- 在 `hio/tests/scaffold.rs` 增加基于 `MANIFEST_HIO` 的断言，确认 `shm`、`proc`、`tty` 分别包含 `hio_bare?/shm`、`hio_bare?/proc`、`hio_bare?/tty`。

## 验收
- 运行 `cargo tree -p hio --no-default-features --features bare,shm,proc,tty --target aarch64-unknown-none --edges normal -e features -f "{p} [{f}]"`，确认 `hio_bare` 显示 `[proc,shm,tty]`。
- 运行 `cargo +nightly clippy -p hio --no-default-features --features bare,shm,proc,tty --lib --target aarch64-unknown-none -- -D warnings -W clippy::absolute_paths`。
- 运行 `./test.sh -p hio`（覆盖 `hio/tests/scaffold.rs` 新增断言）及 `bun tool/sliceCheck.js`。

标签: facade, no_std, bare, feature-slice, cargo

## 甄别结论

核对成立：`hio/Cargo.toml` 的 `shm`/`proc`/`tty` 未转发 `hio_bare?/*`，而 `net`/`fs`/`watch` 已转发。

## 完成情况

- 已修改 `hio/Cargo.toml`：`shm`、`proc`、`tty` 分别追加 `"hio_bare?/shm"`、`"hio_bare?/proc"`、`"hio_bare?/tty"`。
- `hio/tests/scaffold.rs` 新增 `bare_forwards_driver_features`，基于 `MANIFEST_HIO` 断言三项转发存在。
- 验证：
  - `cargo tree -p hio --no-default-features --features bare,shm,proc,tty --target aarch64-unknown-none --edges normal -e features -f "{p} [{f}]"`：`hio_bare v0.1.6 ... [proc,shm,tty]`。
  - `cargo +nightly clippy -p hio --no-default-features --features bare,shm,proc,tty --lib --target aarch64-unknown-none -- -D warnings -W clippy::absolute_paths`：通过。
- 未运行 `./test.sh` / `bun tool/sliceCheck.js`（本轮约束），改用上述定向检查。
- 风险：低。仅新增弱依赖转发，未影响未启用 `bare` 的切片；`signal` 仍保持 std-only 不转发。
