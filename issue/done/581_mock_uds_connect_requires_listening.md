# 581 MockNet::connect_uds 未校验目标端点是否处于监听态

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/net/stream.rs:408-422`（`MockNet::uds_bind`）
  - `kernel/mock/src/net/stream.rs:425-444`（`MockNet::connect_uds`）
  - 对照：`kernel/mock/src/net.rs:592-606`（`MockNet::find_listener`）
- 证据：
  - `uds_bind`（`stream.rs:413-420`）创建 `StreamEnd { listener: false, ... }` 即将其插入 `self.uds_map`。
  - `connect_uds`（`stream.rs:426-443`）仅查 `self.uds_map.get(path)` 与 `self.ep_map.get(&listener)`，从未校验该端点是否为 `EpKind::Stream(end)` 且 `end.listener == true`；同时在校验监听者有效前先调用 `self.bind_stream_local(ep_id, dummy_addr())`（第 429 行）。
  - 相比之下，TCP 路径 `find_listener`（`net.rs:600-603`）明确要求 `end.listener`，且 #422 已修复 `accept_ready` 对 `!end.listener` 的处理。
- 影响：对仅执行 `uds_bind` 而未调用 `uds_listen` 的 UDS 套接字发起 `uds_connect`，不会返回 `ConnectionRefused`，而是成功建立连接并向未监听端点的 `accept_sq` 塞入服务端端点。

## 目标
- `MockNet::connect_uds` 仅连接到已进入 `listen` 状态的 UDS 端点；未调用 `uds_listen` 时拒绝连接并返回 `ConnectionRefused`，且不修改客户端本地绑定地址或监听队列。

## 改法
- 在 `kernel/mock/src/net/stream.rs:425-444` 的 `MockNet::connect_uds` 中，先通过 `self.uds_map.get(path)` 与 `self.ep_map.get(&listener)` 校验目标存在且满足 `matches!(&ep.kind, EpKind::Stream(end) if end.listener)`，不满足时直接返回 `Err(err(io::ErrorKind::ConnectionRefused, TXT_REFUSED))`；校验通过后再调用 `self.bind_stream_local(ep_id, dummy_addr())` 并创建配对连接。

## 验收
- 在 `kernel/mock/tests/driver.rs` 新增回归测试：仅 `uds_bind` 不调用 `uds_listen` 时，`uds_connect` 返回 `ErrorKind::ConnectionRefused` 且连接失败后 `live_ep_cnt()` 仅包含该绑定端点（未残留客户端或服务端端点）；随后调用 `uds_listen` 后同一路径可正常 `uds_connect` 与 `uds_accept_unbound`。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, net, uds

## 甄别结论

核对成立：`connect_uds` 只查 `uds_map` 与 `ep_map`，不校验 `end.listener`，且在验证前已 `bind_stream_local`。

## 完成情况（2026-12-14）

- 修复 `kernel/mock/src/net/stream.rs` 的 `MockNet::connect_uds`：先校验 `uds_map` 目标存在、`ep_map` 中为 `EpKind::Stream(end)` 且 `end.listener`，任一不满足直接返回 `ConnectionRefused`；校验通过后才 `bind_stream_local(ep_id, ...)` 并创建配对接与 `accept_sq` 入队。校验失败不再绑定客户端，也不改动监听队列。
- 回归测试：`kernel/mock/tests/driver.rs` 新增 `uds_connect_requires_listening_endpoint`。仅 `uds_bind` 未 `uds_listen` 时 `uds_connect` 返回 `ConnectionRefused` 且 `live_ep_cnt()` 保持 1（无残留客户端/服务端端点）；随后 `uds_listen` 后同一路径可正常连接、`uds_accept_unbound` 并收发。
- 验证：临时回退修复后该测试在旧实现上失败；恢复后全量 `hio_mock` 测试与指定 clippy 通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
