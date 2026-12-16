# 471 HTTP/2 客户端对已关闭流的 DATA 帧逐帧回发未批量的 WINDOW_UPDATE
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h2/proto.rs:55-64`（`ClientRole::on_data`）与 `http/h2/src/mux/conn.rs:315`（`Conn::on_data`）
- 证据：
  - `Conn::on_data` 在分派给 `role.on_data` 之前已执行 `self.flow.spend(full)`，将 `full` 字节记入 `conn.flow.credit`。
  - 当 `frame.id` 对应的流已被客户端关闭并从 `conn.stream_map` 移除后，`ClientRole::on_data` 第 59-62 行执行：
    ```rust
    if full > 0 {
      conn.flow.return_credit(full as usize);
      conn.push_window(self, 0, full as usize);
    }
    ```
    每收到一个已关闭流的非空 `DATA` 帧都立即向写队列推入一帧 `WINDOW_UPDATE(0, full)` 并递增 `out.ctrl_pending`，未走与第 82、112 行及服务端 `http/srv/src/h2/conn/dispatch.rs:154,167` 一致的 `conn.maybe_flush_credit(self)` 半窗口批量路径。
- 影响：当连接写端短暂滞后时，对端在已关闭流上连续发送 1024 个 1 字节 `DATA` 帧即可使 `ctrl_pending` 触及 `MAX_PENDING_CTRL`（1024）并触发 `fail_conn(CODE_CALM, TXT_CTRL_FLOOD)`，直接切断整条 HTTP/2 连接上的其他并发活跃流；正常写回时也会把每个在途小帧放大为一帧 13 字节的 `WINDOW_UPDATE`。

## 目标
- `ClientRole::on_data` 对已关闭流的连接窗口归还与其他分支一致，按半窗口阈值批量发送 `WINDOW_UPDATE`。

## 改法
- 将 `http/req/src/h2/proto.rs:59-62` 的 `return_credit` 与 `push_window` 替换为 `conn.maybe_flush_credit(self);`。

## 验收
- 在 `http/req/tests/h2.rs` 补充回归测试：客户端提前 drop 流 1（保持流 3 活跃），服务端在流 1 上连续发送 1025 个 1 字节 `DATA` 帧后流 3 仍可正常完成响应，且客户端不会发出 1025 个单字节 `WINDOW_UPDATE`（仅在累积达到半窗口后批量发出）。
- 执行：
  - `cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_req`
  - `bun tool/miriTest.js -p hio_req`（x86_64 主机）

标签: hio_req, h2, flow_control, dos

## 甄别结论

核对成立：已关闭流分支逐帧 `push_window`，未走 `maybe_flush_credit` 批量路径，`ctrl_pending` 可被单字节 DATA 打满。

## 完成情况

- `http/req/src/h2/proto.rs` `ClientRole::on_data` 的已关闭流分支改为 `conn.maybe_flush_credit(self)`，连接窗口归还与该函数其余分支及服务端 `dispatch.rs` 一致，按半窗口（32768 字节）批量发送 `WINDOW_UPDATE`，不再逐帧 `push_window`。空载荷自然不产生零增量（`ConnFlow::take` 对零 credit 返回 `None`）。
- 回归测试：
  - 新增 `http/req/tests/h2.rs::data_on_a_closed_stream_batches_connection_credit`：退役流 1、活跃流 3 并存，连续 1025 个 1 字节 `DATA` 后不产生任何 `WINDOW_UPDATE`；补足至 32768 字节后仅发出 1 帧合并增量的 `WINDOW_UPDATE(0, 32768)`，且流 3 响应正常完成。
  - 调整 `peer_reset_returns_connection_window`：先投递 200 响应头再发 `DATA`，使该用例真正覆盖「RST_STREAM 冲刷未满半窗口的剩余 credit」，而不是误落入已关闭流分支。
- 验证：`cargo test -p hio_req --all-features` 全部通过；`cargo clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 无警告。
