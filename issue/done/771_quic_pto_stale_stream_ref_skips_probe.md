# 771 QUIC PTO 命中已重置或已回收流的在途包时物化为空导致不发探测包且定时器空转
优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/recovery.rs:360-365,575-626`（`LossOutcome`、`Recovery::on_loss_timeout`、`Recovery::probe`）
  - `transport/quic/src/conn/close.rs:177-190`（`Conn::on_timeout`）
  - `transport/quic/src/conn/stream.rs:110-142,369-399`（`Conn::reset_stream`、`Conn::drop_stream_replay`、`Conn::materialize`）
  - `transport/quic/src/conn/frame.rs:545-553`（`Conn::handle_stop`）
  - `transport/quic/src/frame.rs:386-417`（`Frame::ack_eliciting`、`Frame::retransmittable`）
  - `transport/quic/src/conn/send.rs:143-148,232-254,478-505,527-545`（`Conn::emit_path`、`Conn::emit`、`Conn::record_sent`、`pack_control`）
- 证据：
  - `Conn::reset_stream` 与 `Conn::handle_stop` 仅从 `retry_li` / `probe_li` 清理该流的帧（`drop_stream_replay`），并随后通过 `mark_done` / `reap_stream` 将流从 `self.stream` 移除；此前已发出且尚未确认的含 `Frame::StreamRef { id, .. }` 数据包仍留在 `recovery.space[SPACE_DATA].sent` 中，且保持 `ack_eliciting: true`。
  - 当 PTO 超时触发 `Conn::on_timeout`（`transport/quic/src/conn/close.rs:177-190`）时：
    ```rust
    let loss = self.recovery.on_loss_timeout(now);
    let frame_li: Vec<(usize, Frame)> = loss
      .frame_li
      .into_iter()
      .filter_map(|(space, frame)| self.materialize(space, frame).map(|frame| (space, frame)))
      .collect();
    ```
  - `Recovery::probe`（`transport/quic/src/recovery.rs:615-625`）递增 `self.pto_count` 并无条件选取 `loss.sent` 中最早的 `ack_eliciting` 包（`loss.sent.iter().find(|(_, pkt)| pkt.ack_eliciting)`）返回其 `frame_li`；若该最老包仅携带已重置或已回收流的 `StreamRef`，`Conn::materialize` 返回 `None`，导致过滤后 `frame_li` 为空、`self.probe_li[SPACE_DATA]` 未写入任何帧，随后的 `poll_transmit` 不发包且 `loss.latest` 不刷新。
  - 同时存在发送端记账阻断链：
    1. `Frame::Ping.retransmittable()` 返回 `false`（`transport/quic/src/frame.rs:397-417`），`pack_control`（`transport/quic/src/conn/send.rs:541-543`）仅在 `frame.retransmittable()` 为真时把帧推入 `record`（`emit_path` 对 `PathChallenge`/`PathResponse` 同理，且 `pack_stream` 对 `StreamDataBlocked`/`DataBlocked` 亦未入 `record`）；
    2. `Conn::record_sent`（`transport/quic/src/conn/send.rs:488-490`）在 `frame_li.is_empty()` 时直接返回，不调用 `self.recovery.on_sent(...)`。因此即便推入 `Frame::Ping`，发出的 `PING` 探测包也不会进入 `recovery.space[space].sent`、无法刷新 `latest`（收到 ACK 也无法重置 `pto_count` 与更新 RTT）；且若 `sent` 中存在 `frame_li` 为空但 `ack_eliciting == true` 的探测包，后续 `Recovery::probe` 返回空 `frame_li`，调用方也无法从 `loss.frame_li.first()` 获知触发 PTO 的空间。
  - 综合结果：`recovery.space[SPACE_DATA].latest` 保持旧时间戳不变，若 `pto_time(SPACE_DATA) <= now`，`arm_timer` 与 `Endpoint::run` 以 `MIN_WAIT`（50 µs）空转递增 `pto_count`；每次 PTO 均再次命中同一最老废包，既违反 RFC 9002 §6.2.4（无其他可发帧时必须发送 `PING` 探测包），也使同空间后续真实未确认帧（如 `RESET_STREAM`）无法通过探测触发确认与丢包恢复。
- 影响：
  - 在途流发生 `reset_stream` 或收到 `STOP_SENDING` 且旧数据包未确认时，PTO 探测失效、事件循环短时定时器空转，新控制帧需拖延至连接空闲超时才结束；纯 `Frame::Ping` 等不可重传 `ack_eliciting` 探测包也缺失发包与 RTT/PTO 记账。

## 目标
- 当 PTO 到期命中任意存在未确认 `ack_eliciting` 包的空间时，连接必定为该空间至少入队一个可发送的探测帧（所有原始帧均已物化失效时回退为 `Frame::Ping`），且所有携带 `ack_eliciting` 帧（含纯 `Frame::Ping`）的数据报均调用 `recovery.on_sent` 刷新 `latest` 并参与 ACK/RTT/PTO 闭环。

## 改法
- 修改 `LossOutcome`（`transport/quic/src/recovery.rs:360-365`）与 `Recovery::probe` / `Recovery::on_loss_timeout`（`recovery.rs:575-626`）：
  - 令 `LossOutcome` 显式携带 `pub probe_space: Option<usize>`（而非仅 `probe: bool`）；
  - 在 `Recovery::on_loss_timeout` 中记录 `let mut loss_fired = false;`，当任一空间的 `loss_time <= now` 触发 `detect_lost` 时置 `loss_fired = true`，若 `loss_fired` 为真直接返回 `LossOutcome { frame_li, probe_space: None }`（防止判丢 `frame_li: []` 包后错误穿透到 `probe`）；
  - `Recovery::probe` 在某空间触发 PTO 时明确返回该触发空间 `Some(space)`（即使被选包的 `frame_li` 为空，如纯 `PING` 探测包）。
- 修改 `Conn::on_timeout`（`transport/quic/src/conn/close.rs:177-190`）：当 `let Some(space) = loss.probe_space` 且经 `self.materialize` 过滤后 `frame_li.is_empty()` 时，先顺序扫描 `self.recovery.space[space].sent.values().filter(|p| p.ack_eliciting)` 寻找首个能物化出非空帧的包并入队 `self.probe_li[space]`；若全部不可物化且 `self.probe_li[space].is_empty()`，向 `self.probe_li[space]` 推入 `Frame::Ping`（按 RFC 9002 §6.2.4 补发探测帧）。
- 修改发送记账链（`transport/quic/src/conn/send.rs`）：
  - 在 `pack_control`（`send.rs:527-545`）、`pack_stream`（`send.rs:392-408`，编码 `StreamDataBlocked`/`DataBlocked` 时置 `*ack_eliciting = true`）、`emit`（`send.rs:232-254,282`）及 `encode_test_frame`（`send.rs:473`）中显式累计包是否携带 `ack_eliciting` 帧；
  - 在 `emit_path`（`send.rs:143-148`）仅当 `addr == self.peer_addr` 时传入 `frame.ack_eliciting()`（发往未验证候选地址 `addr != self.peer_addr` 的路径探测不得污染主路径 `recovery` 与 cwnd，RFC 9000 §9.4）；
  - 将 `Conn::record_sent`（`send.rs:478-505`）收口为 `record_sent(&mut self, now: Instant, meta: SentMeta, frame_li: Vec<Frame>)`（`SentMeta { space: usize, pn: u64, size: u64, ack_eliciting: bool }`，满足 `too-many-arguments = 6`），仅在 `!meta.ack_eliciting && frame_li.is_empty()` 时跳过 `self.recovery.on_sent(...)`，并用 `let ack_eliciting = meta.ack_eliciting || frame_li.iter().any(Frame::ack_eliciting);` 传入 `SentPacket`，使含 `Frame::Ping`（及主路径 `PathChallenge`/`PathResponse`、`StreamDataBlocked`/`DataBlocked`）的探测包正常写入 `recovery.space[space].sent`、刷新 `latest` 并在收到 ACK 时重置 `pto_count` 与采样 RTT。

## 验收
- 在 `transport/quic/tests/unit/send.rs` 更新既有 `pack_stream` 单测签名，并新增回归测试：
  1. 在已建立连接上写入流数据并发送（在 `recovery.space[SPACE_DATA].sent` 中留下 `StreamRef`），随后调用 `reset_stream` 使流被回收；推进时间越过 `pto_time(SPACE_DATA)` 调用 `on_timeout` 与 `poll_transmit`，断言发出了包含 `Frame::Ping` 的探测数据报、`recovery.space[SPACE_DATA].sent` 记录了该 `ack_eliciting` 探测包、`next_deadline` 向前推进至新基准（不立即重触发），且对端 ACK 该探测包后 `pto_count` 归零并触发前置丢包恢复。
  2. 构造仅含 `Frame::Ping`（无重传帧）的 `probe_li` 探测包发送后再次触发 PTO，断言 `on_loss_timeout` 仍能通过 `probe_space == Some(SPACE_DATA)` 补发 `Frame::Ping`。
  3. 验证 `DataBlocked`/`StreamDataBlocked` 置位 `ack_eliciting`，以及 `emit_path` 发往 `addr != self.peer_addr` 不污染主路径 `recovery`。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`

标签: hio_quic, rfc9002, recovery, pto, timer

## 结论
- `LossOutcome` 改为携带 `pub probe_space: Option<usize>`，`Recovery::on_loss_timeout` 新增 `loss_fired` 守卫避免判丢空 `frame_li` 包后误穿透 `probe`；`Conn::on_timeout` 在 PTO 触发包物化为空时先扫描同空间后续可物化的 `ack_eliciting` 包，仍为空且 `probe_li[space].is_empty()` 时补入 `Frame::Ping`。
- 发送端在 `pack_control`、`pack_stream`（覆盖 `StreamDataBlocked`/`DataBlocked`）、`emit`、`emit_path`（仅 `addr == self.peer_addr` 记入主路径恢复表）及 `encode_test_frame` 累计 `ack_eliciting`，并在 `record_sent` 传入 `SentMeta` 完成记账闭环。
- 在 `transport/quic/tests/unit/send.rs` 更新签名并新增 4 项回归测试；`./test.sh`、全仓 clippy 与 `bun tool/winCheck.js` 均通过。
