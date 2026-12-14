# 361 补齐 sliceCheck.js 对 Linux idle+ktls、跨平台 ktls 特性树及 quic test-support 的检查
优先级: P2
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `tool/sliceCheck.js:54,180-188,196-204,283-285,303-307,359-363`
  - `kernel/linux/src/idle.rs:13-14,21-22,189-190`
  - `kernel/linux/Cargo.toml:30-43`
  - `transport/quic/Cargo.toml:29`
  - `transport/quic/src/lib.rs:16-26`
- 证据：
  - `kernel/linux/src/idle.rs:13-14,21-22,189-190` 在 `idle` 模块内包含 `#[cfg(feature = "ktls")]` 条件分支（调用 `hio_linux_sys::ktls::consume_ktls_close_notify` 处理 `EIO`）。但 `tool/sliceCheck.js:181` 过滤掉 `feat !== 'ktls'`，第 186 行 `poll,...` 组合缺少 `idle` 与 `ktls`，第 187 行 `uring,...,ktls,signal` 缺少 `idle`，且第 196-204 行 `LINUX_HIO_SLICE_LI` 同样缺失 `idle` 与 `ktls`。在 macOS 主机跑 `./gate.sh` 时，宿主机 `cargo clippy --workspace` 跳过 `[target."cfg(target_os = \"linux\")"]`，使 `idle + ktls` 编译路径及 `hio` 在 Linux 下的 `idle`/`ktls` 切片完全脱离本地门禁。
  - `tool/sliceCheck.js:303-307` 将 `KTLS_TREE_LI` 检查限制在 `if (platform === 'linux')`，因第 285 行 `cargo tree` 未传 `--target`。实测在 macOS 上执行 `cargo tree -p hio --no-default-features --features tcp,uring,ktls --target x86_64-unknown-linux-musl -e features -f "{p} [{f}]"` 可直接解析并输出 `hio_linux`、`hio_uring` 与 `hio_tls` 的 `ktls` 特性传播。
  - `transport/quic/Cargo.toml:29` 与 `transport/restart/Cargo.toml:29` 同样定义了 `test-support = []`，但 `tool/sliceCheck.js:359-363` 为 `hio_restart` 单独检查 `[SLICE_BASE, 'test-support']`，而 `hio_quic`（第 54 行）仅在 `PKG_LI` 中检查 `SLICE_BASE`；同时 `hio_exec`、`hio_net` 的 `std` 特性也未在 `sliceEach` 中随 `hio_slab`/`hio_buf`/`hio_queue`/`hio_trait`（第 313-316 行）一同检查 `--lib` 切片。
- 影响：非 Linux 开发机无法通过 `./gate.sh` 与 `bun tool/sliceCheck.js` 提前拦截 `hio_linux` 的 `idle+ktls` 编译错误、`hio` Linux `idle`/`ktls` 特性漏转及 `hio_quic` `test-support` 的死代码/未使用导入回归。

## 目标
- `bun tool/sliceCheck.js` 在所有宿主平台上完整覆盖 `hio_linux` 的 `idle+ktls`（含 `uring`/`poll`）、`hio` 在 `TRIPLE_LINUX` 的 `idle`/`ktls` 切片、Linux `KTLS_TREE_LI` 特性树解析，以及 `hio_quic` 的 `test-support`（与 `hio_exec`/`hio_net` 的 `std`）切片。

## 改法
- 修改 `tool/sliceCheck.js`：
  - `LINUX_SLICE_LI`（第 181、186-187 行）：移除 `&& feat !== 'ktls'` 过滤，在 `poll,...` 与 `uring,...` 组合列表中同时包含 `idle` 与 `ktls`（如 `'poll,net,tcp,udp,uds,fs,watch,shm,proc,tty,idle,ktls,signal'` 与 `'uring,net,tcp,udp,uds,fs,watch,shm,proc,tty,idle,ktls,signal'`）。
  - `LINUX_HIO_SLICE_LI`（第 196-204 行）：追加 `'idle'` 与 `'ktls'`，并在 `TRIPLE_LINUX` 的 `hio` 切片中增加 `'uring,idle,ktls'`（或将 `withBackend([SLICE_BASE, ...LINUX_HIO_SLICE_LI, 'idle,ktls'], 'uring')` 一并纳入）。
  - `featureTreeCheck`（第 285、303-307 行）：为 `cargo tree` 增加 `--target ${TRIPLE_LINUX}` 参数，移除 `if (platform === 'linux')` 条件，使所有宿主平台均校验 `KTLS_TREE_LI`。
  - 从 `PKG_LI` 保持或移出后在独立切片区（第 313-317、359-363 行附近）显式执行 `await sliceEach('hio_quic', '', [SLICE_BASE, 'test-support'])` 及 `await sliceEach('hio_exec', '', featureLi('hio_exec'))`、`await sliceEach('hio_net', '', featureLi('hio_net'))`。

## 验收
- `bun tool/sliceCheck.js` 在本地（macOS）与 Linux 均退出码为 0，输出包含 `feature graph: hio -F tcp,uring,ktls`、`feature graph: hio -F tcp,epoll,ktls`、`hio_linux @ x86_64-unknown-linux-musl` 的 `idle,ktls` 切片、`hio @ x86_64-unknown-linux-musl` 的 `uring,idle` / `uring,ktls` 切片，以及 `hio_quic [test-support]`。
- `./gate.sh` 通过。

标签: slice, tool, ktls, linux, quic

## 甄别结论（2026-12-14）

- 成立：`LINUX_SLICE_LI` 过滤 `ktls`，组合列表缺 `idle`；`LINUX_HIO_SLICE_LI` 缺 `idle`/`ktls`；`featureTreeCheck` 只在 Linux 宿主运行且 `cargo tree` 未传 `--target`；`hio_quic` 的 `test-support` 与 `hio_exec`/`hio_net` 的 `std` 切片未纳入。非 Linux 开发机因此漏掉这些编译路径。
- 目标与改法采纳：去掉 `ktls` 过滤并补齐 `idle,ktls` 组合与 `hio` Linux 切片；`cargo tree` 加 `--target $TRIPLE_LINUX` 并移除平台门；补 `hio_quic [test-support]`、`hio_exec`/`hio_net` 特性切片。
- 验收以 `bun tool/sliceCheck.js` 在 macOS 退出码 0 且输出含对应切片为准。
- 待实现（lane tool_slice）。

## 完成情况（2026-12-14）

- 实现：`LINUX_SLICE_LI` 去掉 `ktls` 过滤并补齐 `idle,ktls` 组合；`LINUX_HIO_SLICE_LI` 增加 `idle`、`ktls`；`cargo tree` 加 `--target $TRIPLE_LINUX` 并移除平台门；新增 `hio_exec`/`hio_net` 特性切片与 `hio_quic [test-support]` 切片。
- 验证：macOS 上 `bun tool/sliceCheck.js` 退出码 0，输出含 `hio -F tcp,uring,ktls` / `tcp,epoll,ktls`、`hio_linux [uring,poll,idle,ktls]`、`hio @ linux [uring,idle,ktls]`、`hio_quic [test-support]`。
