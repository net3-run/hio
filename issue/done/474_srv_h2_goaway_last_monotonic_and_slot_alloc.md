# 474 H2 服务端 GOAWAY 后推进 last_stream_id 且在头校验前分配 StreamSlot
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - `http/srv/src/h2/conn/lifecycle.rs:81-94`（`process_head`）
  - `http/srv/src/h2/conn/dispatch.rs:241-243`（`ServerRole::goaway_last`）
  - `http/srv/src/h2/conn/pump.rs:151-153`（`control` 发送优雅停机 `GOAWAY`）
- 证据：
  - `control` 触发优雅排空时设置 `st.goaway = true` 并入队 `GOAWAY(st.ids.last(), CODE_NO_ERROR)`。
  - 若对端在收到该 `GOAWAY` 前发来更高流号 `id` 的 `HEADERS`，`process_head` 第 81 行先执行 `conn.ids.accept(id)`（推进 `conn.ids.next = id + 2`），第 82-84 行再因 `conn.goaway` 返回 `RST_STREAM(CODE_REFUSED)`。此后若连接在排空结束前遇到连接级错误触发 `conn.fail_conn`，`ServerRole::goaway_last` 返回已经推进过的 `conn.ids.last()`，导致第二个 `GOAWAY` 携带比首个 `GOAWAY` 更大的 `last_stream_id`，违反 RFC 9113 §6.8（"An endpoint MUST NOT increase the value it sends in the last stream identifier"）。
  - 同时 `process_head` 第 90 行在第 91 行调用 `build_request(&field_li)` 校验之前就执行 `let slot = Rc::new(new_slot(id, conn.peer_win));`，导致每个语义非法的 HTTP/2 请求头都会先堆分配一个完整 `StreamSlot` 再立即释放。
- 影响：违反 RFC 9113 §6.8 `GOAWAY` 单调不增约束，可能误导对端重试策略；每个非法 HTTP/2 请求头产生一次无用的 `Rc<StreamSlot>` 堆分配与释放。

## 目标
- 服务端连接一旦发出 `GOAWAY`，后续任何 `GOAWAY` 的 `last_stream_id` 永不超过首次发出的值；`process_head` 仅在 `build_request` 校验通过后才分配 `Rc<StreamSlot>`。

## 改法
- 在 `http/srv/src/h2/conn/state.rs` 的 `ServerExtra` 中增加 `goaway_last: Option<u32>`：
  - `control`（`pump.rs:152`）发送 `GOAWAY` 时通过 `let last = *st.extra.goaway_last.get_or_insert_with(|| st.ids.last());` 固化 `last_stream_id`；
  - `ServerRole::goaway_last`（`dispatch.rs:241`）返回 `conn.extra.goaway_last.unwrap_or_else(|| conn.ids.last())`，并在 `Shared::fail_conn` / `Conn::fail_conn` 首次失败前同样锁存或由 `Role::goaway_last` 返回 `min`。
  - （保留 `conn.ids.accept(id)` 使已排空中的活跃流不会因对端在途 `GOAWAY` 竞态 `DATA` 误触发整条连接的 `TXT_IDLE_STREAM`。）
- 在 `http/srv/src/h2/conn/lifecycle.rs:90-94` 将 `let Some((head, content_len)) = build_request(&field_li) else { ... };` 移到 `let slot = Rc::new(new_slot(id, conn.peer_win));` 之前。

## 验收
- 在 `http/srv/tests/h2.rs` 补充回归测试：在发送停机 `GOAWAY(last=1)` 后接收流 3 的 `HEADERS`（被 `REFUSED_STREAM` 拒绝）并紧接触发连接级协议错误（如非法帧或 HPACK 错误），验证第二帧 `GOAWAY` 报告的 `last_stream_id` 仍为 `1` 而非 `3`。
- 执行：
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv`

标签: hio_srv, h2, goaway, rfc9113, allocation

## 甄别结论

核对成立：`process_head` 先 `ids.accept(id)` 再判 `goaway`，后续 `goaway_last` 会返回已推进的 `last()`；`Rc::new(new_slot(..))` 位于 `build_request` 之前。

## 完成情况

已修复：首个 `GOAWAY` 的 `last_stream_id` 被锁存，后续 `GOAWAY` 不再增大；`StreamSlot` 在 `build_request` 校验通过后才分配。

改动文件：

- `http/srv/src/h2/conn/state.rs`：`ServerExtra` 增加 `goaway_last: Option<u32>`。
- `http/srv/src/h2/conn/pump.rs`：`control` 入队优雅 `GOAWAY` 时锁存首个 `ids.last()`。
- `http/srv/src/h2/conn/dispatch.rs`：`ServerRole::goaway_last` 返回锁存值，未锁存时取当前 `ids.last()`；`Conn::fail_conn` 的第二个 `GOAWAY` 因此复用首个值。
- `http/srv/src/h2/conn/lifecycle.rs`：`build_request` 校验提前到 `Rc::new(new_slot(..))` 之前；保留 `ids.accept(id)`。
- `http/srv/tests/h2.rs`：新增 `goaway_last_stream_id_never_increases`：停机 `GOAWAY(last=1)` 后接收流 3 的 `HEADERS`（`REFUSED_STREAM`），再以偶数流 `HEADERS` 触发连接级错误，断言第二个 `GOAWAY` 仍为 1。

验证：

- `cargo test -p hio_srv --all-features`：全部通过。
- `cargo clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无警告。

风险：若在首个 `GOAWAY` 之前发生连接错误，仍按当前高水位报告，保持既有语义。
