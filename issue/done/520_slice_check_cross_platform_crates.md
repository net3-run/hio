# 520 补齐 sliceCheck.js 对跨平台包平台专属分支的交叉切片检查
优先级: P2
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `tool/sliceCheck.js:54,345-356,363-372,374-400,471-492`
  - `crypto/tls/src/stream/mod.rs:32,46,113-141,345,358`（及 `state.rs`、`drive.rs`、`handshake.rs`、`connector.rs`、`rw.rs` 中的 `#[cfg(all(target_os = "linux", feature = "ktls"))]` 分支）
  - `transport/restart/src/lib.rs:21-45`、`transport/restart/src/kernel.rs:1-522`、`transport/restart/src/bpf/mod.rs:97-101`、`transport/restart/src/sd.rs:12-228`
  - `network/dns/src/conf.rs:40,375,390,455`
  - `fs/src/op.rs:434,441`
- 证据：
  - `tool/sliceCheck.js:351` 仅在宿主平台（`''`）执行 `sliceEach('hio_tls', '', featureLi('hio_tls'))`；`tool/sliceCheck.js:398` 虽在 `TRIPLE_LINUX` 下编译 `hio` 的 `uring,ktls`，但正如 `tool/sliceCheck.js:5-7` 注释所述，`cargo clippy -- -D dead_code -D unused_imports` 仅作用于顶层 `-p hio` 包，不会检查依赖包 `hio_tls` 自身的 Linux kTLS 分支（共 36 处 `#[cfg(all(target_os = "linux", feature = "ktls"))]`）。
  - `tool/sliceCheck.js:367` 仅在宿主平台（`''`）执行 `sliceEach('hio_restart', '', [SLICE_BASE, 'test-support'])`，而 `hio_restart` 不在 `hio` 门面中，其 522 行 `transport/restart/src/kernel.rs`（`KernelRouter`、eBPF map/prog 加载）以及 `bpf/mod.rs`、`sd.rs` 的 `#[cfg(target_os = "linux")]` 分支和 `#[cfg(not(unix))]` 路径在 macOS 上跑 `./gate.sh` 与 `bun tool/sliceCheck.js` 时完全不被编译或 lint。
  - `tool/sliceCheck.js:349,352` 仅在宿主平台检查 `hio_dns` 与 `hio_fs`，`tool/winCheck.js` 仅检查 `hio_win` 与 `hio --lib`，使 `network/dns/src/conf.rs` 的 `#[cfg(windows)]`（`LOCAL_HOST_NAME`、`host_file_path`、`seed_local_host`）与 `fs/src/op.rs:441` 的 `#[cfg(not(unix))]` 在非 Windows 主机上脱离 `-D dead_code -D unused_imports` 门禁。
  - 此外，`tool/sliceCheck.js:54` 将 `hio_quic` 列在 `PKG_LI`（第 313 行已跑 `SLICE_BASE`），第 372 行又跑 `[SLICE_BASE, 'test-support']`，导致每次运行重复编译 `hio_quic [base]`（与第 367 行 `hio_restart` 未放进 `PKG_LI` 的写法不一致）。
- 影响：在 macOS 开发机跑 `./gate.sh` 或 `bun tool/sliceCheck.js` 时，无法拦截 `hio_tls` Linux kTLS 分支、`hio_restart` 全部 Linux BPF/手递代码，以及 `hio_dns`/`hio_fs` Windows 分支中的编译错误、`dead_code` 与 `unused_imports` 回归；同时每次切片检查多跑一次冗余的 `hio_quic [base]`。

## 目标
- `bun tool/sliceCheck.js` 在任意宿主平台上均直接对 `hio_tls`（`TRIPLE_LINUX`）、`hio_restart`（`TRIPLE_LINUX` 与 `TRIPLE_WIN`）、`hio_dns` 与 `hio_fs`（`TRIPLE_WIN`）的平台专属分支执行孤立切片检查，且不再重复编译 `hio_quic [base]`。

## 改法
- 修改 `tool/sliceCheck.js`：
  - 从 `PKG_LI`（第 54 行）移除 `'hio_quic'`（保留第 372 行的 `await sliceEach('hio_quic', '', [SLICE_BASE, 'test-support'])`）。
  - 在 `TRIPLE_LINUX` 切片区（第 399 行后）追加：
    - `await sliceEach('hio_tls', TRIPLE_LINUX, [SLICE_BASE, ...featureLi('hio_tls')])`
    - `await sliceEach('hio_restart', TRIPLE_LINUX, [SLICE_BASE, 'test-support'])`
  - 在 `TRIPLE_WIN` 切片区（第 492 行后）追加：
    - `await sliceEach('hio_dns', TRIPLE_WIN, [SLICE_BASE, ...featureLi('hio_dns')])`
    - `await sliceEach('hio_fs', TRIPLE_WIN, [SLICE_BASE, ...featureLi('hio_fs')])`
    - `await sliceEach('hio_restart', TRIPLE_WIN, [SLICE_BASE, 'test-support'])`

## 验收
- `bun tool/sliceCheck.js` 在 macOS 与 Linux 均退出码为 0，输出包含 `hio_tls @ x86_64-unknown-linux-musl [ktls]`、`hio_restart @ x86_64-unknown-linux-musl [base]` / `[test-support]`、`hio_dns @ aarch64-pc-windows-msvc [tcp]`、`hio_fs @ aarch64-pc-windows-msvc [ext]`、`hio_restart @ aarch64-pc-windows-msvc [base]`，且 `hio_quic [base]` 仅出现一次。
- `./gate.sh` 通过。

标签: slice, tool, ktls, restart, cross-platform

## 甄别结论

核对成立：`hio_quic` 同时在 `PKG_LI` 与 `[base, test-support]` 中被编译；`hio_tls`/`hio_dns`/`hio_fs`/`hio_restart` 的切片只在宿主平台或完全缺失。修正一点：`hio_restart` 源码只有 `#[cfg(unix)]`，没有 `#[cfg(not(unix))]` 分支，Windows 切片只是证明该包在非 Unix 下编译为空库；若新增切片暴露目标分支缺陷，需一并修复。

## 完成情况

- `tool/sliceCheck.js`：
  - `PKG_LI` 移除 `hio_quic`，`hio_quic [base]` 只由 `[base, test-support]` 那一处编译一次。
  - `TRIPLE_LINUX` 区新增 `hio_tls [base, ktls]` 与 `hio_restart [base, test-support]` 切片。
  - `TRIPLE_WIN` 区新增 `hio_dns [base, tcp]`、`hio_fs [base, ext, std, watch]`、`hio_restart [base, test-support]` 切片。
- 新增切片全部通过，未发现需要修改 `hio_tls`、`hio_restart`、`hio_dns`、`hio_fs` 源码的 `dead_code` / `unused_imports` / 编译错误。

逐切片验证（等价于 `sliceCheck` 的命令，逐条退出码 0）：

- `hio_tls x86_64-unknown-linux-musl base`
- `hio_tls x86_64-unknown-linux-musl ktls`
- `hio_restart x86_64-unknown-linux-musl base`
- `hio_restart x86_64-unknown-linux-musl test-support`
- `hio_dns aarch64-pc-windows-msvc base`
- `hio_dns aarch64-pc-windows-msvc tcp`
- `hio_fs aarch64-pc-windows-msvc base`
- `hio_fs aarch64-pc-windows-msvc ext`
- `hio_fs aarch64-pc-windows-msvc std`
- `hio_fs aarch64-pc-windows-msvc watch`
- `hio_restart aarch64-pc-windows-msvc base`
- `hio_restart aarch64-pc-windows-msvc test-support`

按任务约束未运行完整 `bun tool/sliceCheck.js`、`./gate.sh`、`./test.sh`。
