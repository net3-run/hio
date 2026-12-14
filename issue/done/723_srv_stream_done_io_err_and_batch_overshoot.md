# 723 修复 H1 与 H3 流式压缩出错时错报 StreamOutcome::Aborted 的问题
优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/write.rs](file:///Users/z/rs/io/hio/http/srv/src/write.rs#L353-L408)（`write_compressed_stream`、`flush_coder`）
  - [http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs#L199-L205,L223-L287)（`write_h3_stream`、`stream_compressed`、`flush_coder`）
  - [http/srv/src/body.rs](file:///Users/z/rs/io/hio/http/srv/src/body.rs#L426-L448)（`StreamDoneGuard`）
- 证据：
  1. 在 HTTP/1.1 的未压缩流分支（[http/srv/src/write.rs](file:///Users/z/rs/io/hio/http/srv/src/write.rs#L319-L339)），每次 `write_data` / `finish_stream` 失败都会先调用 `done_guard.finish(StreamOutcome::IoErr)` 再返回 `Err`；但在压缩流分支 `write_compressed_stream` 中，第 359 行与第 368 行的 `flush_coder(...).await?`、第 367 行的 `coder.drain_ready(rx)?` 直接使用 `?` 向上传播错误，未先调用 `done_guard.finish(StreamOutcome::IoErr)`。`write_response` 返回 `Err` 时局部 `done_guard` 被 drop，触发 `StreamDoneGuard::drop`（[http/srv/src/body.rs](file:///Users/z/rs/io/hio/http/srv/src/body.rs#L438-L448)），将传输 I/O 失败或编码错误误报为 `StreamOutcome::Aborted`；
  2. 在 HTTP/3 的未压缩流分支 `stream_chunk_li`（[http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs#L296-L319)）正确区分 `writer.stopped()`（`StreamOutcome::Aborted`）与 `writer.write_data` / `writer.finish()` 失败（`StreamOutcome::IoErr`），而压缩流分支 `stream_compressed` 仅返回 `bool`，在 `write_h3_stream` 第 200–204 行把所有失败一律映射为 `StreamOutcome::Aborted`。
- 影响：
  - `Response::on_stream_done` 与 `hio_srv_mw::TraceLog` 在压缩流遭遇网络写入失败时收到 `Aborted` 而非 `IoErr`，导致错误级别降级为 `Warn`（`outcome=aborted`）而非 `Error`（`outcome=io_err`），监控与排障指标与未压缩流不一致。

## 目标
- HTTP/1.1 与 HTTP/3 的压缩流在发生传输写入失败或编码器错误时均准确报告 `StreamOutcome::IoErr`，仅在对端主动停止/取消流时报告 `StreamOutcome::Aborted`。

## 改法
- 在 [http/srv/src/write.rs](file:///Users/z/rs/io/hio/http/srv/src/write.rs#L345-L408) 的 `write_compressed_stream` 中，对第 359、367、368 行的错误路径补全 `done_guard.finish(StreamOutcome::IoErr)`（或在 `write_stream_body` 调用 `write_compressed_stream(...).await` 失败时统一 `done_guard.finish(StreamOutcome::IoErr)`，消除函数内多处重复调用）。
- 在 [http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs#L199-L287) 中让 `stream_compressed` 返回 `StreamOutcome`（`writer.stopped()` 返回 `StreamOutcome::Aborted`，`coder` 或 `writer.write_data` / `writer.finish()` 失败返回 `StreamOutcome::IoErr`，正常完成返回 `StreamOutcome::Completed`），由 `write_h3_stream` 直接调用 `done_guard.finish(outcome)`。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 回归测试：构造已开启流式压缩的 H1 响应，在首包写出时断开对端连接触发写入 I/O 错误，验证 `on_stream_done` 收到 `StreamOutcome::IoErr`（不再是 `Aborted`）。

标签: http, srv, compress, stream_done, observability, r11

## 甄别结论

**成立（P2）**。已核对：`write_compressed_stream` 里 `flush_coder(...).await?`、`coder.drain_ready(rx)?` 直接 `?` 传播，未先 `done_guard.finish(StreamOutcome::IoErr)`，`write_response` 返回 `Err` 后守卫在 `drop` 里报 `Aborted`；H3 的 `stream_compressed` 返回 `bool`，`write_h3_stream` 把所有失败都当 `Aborted`。

改法补充：不要在 `write_compressed_stream` 内部逐点补 `finish`，改为"错误一律向上传播，调用点统一 `done_guard.finish(StreamOutcome::IoErr)`"（与未压缩分支的写法对齐），`flush_coder` 内也不要再各自 finish；H3 的 `stream_compressed` 返回 `StreamOutcome`（`Aborted` / `IoErr` / `Completed`）。回归测试用 H1 压缩流首包写出前断开对端，断言 `on_stream_done` 收到 `IoErr`。

## 完成情况

### 改动内容

- `http/srv/src/write.rs`
  - `write_stream_body` 的压缩分支不再用 `?...` 直接传播 `write_compressed_stream` 的错误，改为在一个调用点统一结算守卫：`Ok(())` → `StreamOutcome::Completed`，`Err` → 先 `done_guard.finish(StreamOutcome::IoErr)` 再返回错误（与未压缩分支写法一致）。
  - `write_compressed_stream` 内部移除所有逐点 `done_guard.finish(StreamOutcome::IoErr)`，只保留 `done_guard.add_byte` 计数；`coder.push` / `coder.drain_ready` / `coder.flush` / `coder.finish` / `write_data` / `finish_stream` 的错误一律 `?` 向上传播。`flush_coder` 保持只传播错误、不结算守卫。
- `http/srv/src/h3/write.rs`
  - `stream_compressed` 返回值由 `bool` 改为 `StreamOutcome`：对端 `writer.stopped()`（`select` 左支）返回 `Aborted`；编码器 `push` / `drain_ready` / `flush` / `finish` 失败、`writer.write_data` / `writer.finish` 失败返回 `IoErr`；正常结束返回 `Completed`。
  - `write_h3_stream` 压缩分支直接 `done_guard.finish(outcome)`，不再把一切失败映射为 `Aborted`。
  - `flush_coder` 保持返回 `bool`（是否成功），由调用方映射为 `IoErr`，并补充 doc 说明。
- `http/srv/src/h2/stream.rs`：未改动。H2 的 `send_data` 把 `SendEnd::Closed`（连接关闭）与 `SendEnd::Aborted`（流被取消）都压成 `false`，本 issue 目标只覆盖 H1/H3，且 H2 未压缩分支同样统一报 `Aborted`，为避免超出 lane 范围与语义不一致，保持原状。

### 实际执行的验证

- `cargo +nightly fmt -p hio_srv`
- `cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths`（通过）
- `cargo test -p hio_srv --all-features --no-fail-fast`（所有 target 全部通过：42 + 3 + 2 + 4 + 9 + 23 + 12 + 26 + 7 + 2 + 1）

### 未完成的验收项

- H1 压缩流首包写出时断开对端、断言 `on_stream_done` 收到 `StreamOutcome::IoErr` 的回归测试**未添加**：`http/srv/tests/` 目录归其他 lane 所有，本 lane 无权编辑（`src/write.rs` 的单元测试也只能通过 `#[path = "../tests/unit/write_field.rs"]` 引入）。需要由 tests/ lane 补该用例。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
