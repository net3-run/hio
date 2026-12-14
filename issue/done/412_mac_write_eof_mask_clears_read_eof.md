# 412 macOS WRITE_MASK 与 CLEAR_WRITE 含 RD_EOF 导致对端半关闭后写侧 EAGAIN 抹除读侧 EOF
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/mac/src/net.rs:274,277`（`MacDriver::WRITE_MASK = WR_READY | RD_EOF | RD_ERR`、`MacDriver::CLEAR_WRITE = WR_READY | RD_EOF | RD_ERR`）
  - `kernel/mac/src/kqueue/event.rs:467-480`（事件分发：`ready_event(ev.filter, eof, err, rd_hint)`）
  - `kernel/mac/src/net.rs:68-76`（`ready_event` 已对 `EVFILT_WRITE` 设置 `writable: true`）
  - `kernel/reactor/src/op.rs:101`、`kernel/reactor/src/send_file.rs:115`（写侧遇 `EAGAIN` 时调用 `ready.clear(H::CLEAR_WRITE)`）
  - `kernel/reactor/src/ready/sock.rs:342-345`（假设 Darwin 需在 `write_mask` 中保留 `RD_EOF` 的注释）
- 证据：
  1. 当 `kqueue` 上报 `EVFILT_WRITE` 且携带 `EV_EOF` 时，`ready_event`（`kernel/mac/src/net.rs:68-76`）已将 `writable` 置为 `true`（即必置位 `WR_READY`），并在 `ev.fflags != 0` 时将 `err` 置为 `true`（`RD_ERR`），因此写等待者根本不需要依赖 `RD_EOF` 来感知 `EVFILT_WRITE` 的结束或错误。
  2. 当全双工连接上对端调用 `shutdown(SHUT_WR)`（发送 FIN）时，XNU 触发 `EVFILT_READ`（`EV_EOF`、`fflags == 0`），`SockReady::on_event` 置位 `RD_EOF`。此时由于 `MacDriver::WRITE_MASK` 包含 `RD_EOF`，正在 `EVFILT_WRITE` 背压上挂起的写任务会被错误唤醒并尝试 `send()`。
  3. 写任务遇到 `EAGAIN` 后，`ready_op` / `send_file_range` 调用 `ready.clear(MacDriver::CLEAR_WRITE)`，将共享 `SockReady` 上的 `RD_EOF` 一并清除。若读侧此前已把前序可读字节排空（`note_stream_read` 清除了 `RD_READY`），下一次读操作会发现 `READ_MASK` / `READ_KERNEL_MASK` 全零而挂起等待，但 `EV_CLEAR` 边沿触发的 `EV_EOF` 已被内核消费且不会再次派发，导致读侧永久卡死。
- 影响：macOS 上全双工流连接的对端半关闭会导致挂起的写侧发生无意义唤醒，且写侧遇到 `EAGAIN` 会破坏 `RD_EOF` 边沿缓存并使并发读侧永久挂起。

## 目标
- `MacDriver::WRITE_MASK` 与 `MacDriver::CLEAR_WRITE` 仅包含 `WR_READY | RD_ERR`（与 `EpollDriver` 语义对齐），确保对端读半关闭不会误唤醒写者，且写侧 `EAGAIN` 不清除已缓存的 `RD_EOF`。

## 改法
- 修改 `kernel/mac/src/net.rs:274,277`：将 `MacDriver::WRITE_MASK` 与 `MacDriver::CLEAR_WRITE` 改为 `WR_READY | RD_ERR`，并清理 `kernel/mac/src/net.rs:24` 中不再使用的 `RD_EOF` 导入。
- 同步更新 `kernel/reactor/src/ready/sock.rs:342-345` 中过时的 `write_mask` 平台差异注释。
- 在 `kernel/mac/tests/unit/net.rs` 补测对端半关闭（`eof: true, readable: false, writable: false`）不唤醒写者以及 `clear(MacDriver::CLEAR_WRITE)` 保留 `RD_EOF`；在集成测试中覆盖“带前置数据的 `EVFILT_READ | EV_EOF` + 写侧 `EAGAIN` 后读侧仍能不挂起地读到 `0` 字节 EOF”。

## 验收
- 新增单测与集成测试全部通过，证实写侧 `EAGAIN` 后 `ready.has(RD_EOF)` 保持为 `true` 且并发读任务不挂起。
- 执行验收命令：
  - `./test.sh -p hio_mac --all-features`
  - `./test.sh -p hio_reactor`
  - `bun tool/sliceCheck.js`

标签: macos, kqueue, readiness, eof, half_close

## 甄别结论

核对成立：`WRITE_MASK`/`CLEAR_WRITE` 均含 `RD_EOF`，写侧 EAGAIN 会清掉读侧 EOF 边沿。

## 完成情况

- `kernel/mac/src/net.rs`
  - `MacDriver::WRITE_MASK` 与 `MacDriver::CLEAR_WRITE` 改为 `WR_READY | RD_ERR`，并移除不再使用的 `RD_EOF` 导入；注释说明对端读半关闭不应唤醒写者，写侧自身 EOF 由 `EVFILT_WRITE` 的 `writable + RD_ERR` 表达。
- `kernel/reactor/src/ready/sock.rs`：更新 `SockReady::on_event` 上过时的 `write_mask` 平台差异注释，改为两后端一致的语义。
- `kernel/mac/tests/unit/net.rs` 新增回归测试
  - `peer_half_close_does_not_wake_a_parked_writer`：`EVFILT_READ + EV_EOF` 只置 `RD_EOF`，唤醒列表为空，写者继续 `Pending`
  - `write_eagain_keeps_the_cached_read_eof`：`ready.clear(CLEAR_WRITE)` 后 `RD_EOF` 仍为真（旧掩码下该测试失败）
  - `write_side_eof_wakes_a_parked_writer`：`EVFILT_WRITE + EV_EOF` 仍能唤醒写者
- `kernel/mac/tests/tcp.rs` 新增集成测试 `tcp_peer_half_close_survives_write_backpressure`：写侧在背压下停泊时对端“带前置数据 + 写半关闭”，断言写者不被唤醒，读侧先读到前缀数据再读到 `0` 字节 EOF。
- 验证：`cargo test -p hio_mac --all-features`、`cargo test -p hio_reactor` 全绿；clippy（mac 宿主 + epoll linux target）通过。
- 说明：按委派约定未执行 `./test.sh` / `bun tool/sliceCheck.js`。
