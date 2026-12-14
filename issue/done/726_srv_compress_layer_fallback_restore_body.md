# 726 修复 CompressLayer::with_stack 回退分支未还原响应体导致静默丢体
优先级: P0
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L179-L217,L219-L241)（`apply_stack`、`encode_buf`、`encode_stream`）
  - [http/srv/src/response.rs](file:///Users/z/rs/io/hio/http/srv/src/response.rs#L176-L188)（`Response::set_body`、`Response::take_body`）
  - [http/srv/src/body.rs](file:///Users/z/rs/io/hio/http/srv/src/body.rs#L343-L391)（`CloseGuard`、`DoneHook`）
- 证据：
  1. `apply_stack` 第 179 行先调用 `let body = resp.take_body();`，将 `resp.body` 替换为 `Body::Empty`；
  2. 在第 200–207 行 `Body::Buf(buf) => match encode_buf(buf, stack, cfg.min_len)` 中，`encode_buf` 按值消费 `raw: LocalBuf` 并返回 `Option<LocalBuf>`；当 `raw.len() < min_len`（第 221 行）、`stack.encoder()` 失败（第 224 行）、`enc.push` / `enc.finish` 失败（第 226–227 行）或压缩膨胀 `out.len() >= raw.len()`（第 228 行）时，`encode_buf` 直接丢弃原 `raw` 并返回 `None`，第 206 行 `None => resp.no_compress()` **未把原 `buf` 放回 `resp`**，导致所有小于 `min_len`、不可压缩或编码器出错的缓冲响应变成 `Body::Empty`（线端写出 `200 OK` + `Content-Length: 0`）；
  3. 在第 208–215 行 `Body::Stream(body) => match encode_stream(body, stack, cfg.stream_batch_max.max(1))` 中，`encode_stream` 同样按值移动 `body: StreamBody` 并返回 `Option<StreamBody>`；若第 241 行 `stack.encoder()` 返回 `Err`，`body` 在函数内直接 drop（触发 `DoneHook::drop` 误报 `StreamOutcome::Aborted` 并触发 `CloseGuard::drop` 关闭上游通道），第 214 行 `None => resp.no_compress()` 同样把 `resp.body` 留成 `Body::Empty`。
- 影响：
  - 在挂载 `CompressLayer::with_stack` 且客户端携带匹配 `Accept-Encoding` 的路由上，任何短于 `min_len`（默认 512B）或压后膨胀的 `Body::Buf` 响应都会静默丢失全部响应体；自定义流式编码器构造失败时也会静默丢失整个流并错发空体与 `Aborted` 回调。

## 目标
- `CompressLayer::with_stack` 的 `apply_stack` 在 `Body::Buf` 与 `Body::Stream` 走任何未编码/回退分支时均完整归还原 `LocalBuf` 或 `StreamBody`，绝不丢弃响应体或误触发 `DoneHook` / `CloseGuard`。

## 改法
- 在 [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L198-L248) 将 `encode_buf` 与 `encode_stream` 改为无损所有权签名（与 [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L281-L296) 的 `encode_buf` 一致）：
  1. `fn encode_buf<C: CodecStack>(raw: LocalBuf, stack: &C, min_len: usize) -> Result<LocalBuf, LocalBuf>`：在 `raw.len() < min_len`、`stack.encoder()` 失败、`enc.push` / `enc.finish` 失败及 `out.len() >= raw.len()` 时全部返回 `Err(raw)`；
  2. `fn encode_stream<C: CodecStack>(body: StreamBody, stack: &C, batch_max: usize) -> Result<StreamBody, StreamBody>`：在 `stack.encoder()` 失败时返回 `Err(body)`，避免提前 drop `body`；
  3. 在 `apply_stack` 的 `Body::Buf` 与 `Body::Stream` 回退臂分别执行 `Err(raw) => { resp.set_body(Body::Buf(raw)); resp.no_compress() }` 与 `Err(body) => { resp.set_body(Body::Stream(body)); resp.no_compress() }`（不修改任何公开接口）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 在 [http/srv/tests/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/tests/compress_layer.rs) 新增回归测试：
  1. 挂载 `CompressLayer::with_stack` 且客户端携带匹配的 `Accept-Encoding` 时：
     - 小于 `min_len` 的 `Body::Buf` 响应完整保留原文、状态码与精确 `Content-Length` 且无 `Content-Encoding`；
     - 达到 `min_len` 但压缩后不更小（膨胀回退）的 `Body::Buf` 响应完整保留原文且无 `Content-Encoding`；
     - 自定义 `Codec::stream()` 返回 `Err` 时，`Body::Stream` 原样流式透传给客户端且 `on_stream_done` 报告 `StreamOutcome::Completed`（而非 `Aborted` 和空体）。

标签: http, srv, compress_layer, data_loss, fallback, r11

## 甄别结论

**成立（P0）**。核对 `http/srv/src/compress_layer.rs` 的旧实现：`apply_stack` 先 `resp.take_body()`，`encode_buf` / `encode_stream` 按值消费并返回 `Option`，回退臂只 `no_compress()` 而不还原，缓冲响应因此变成 `Body::Empty`（线上 `Content-Length: 0`），流式编码器构造失败还会提前 drop `StreamBody` 误触发 `DoneHook`（报 `Aborted`）与 `CloseGuard`。本单与代码审查同轮发现，已由审查 lane 一并修掉：两个助手改为 `Result<T, T>` 无损签名，回退臂 `set_body(...)` 后 `no_compress()`。

## 完成情况

- `http/srv/src/compress_layer.rs`：`encode_buf` / `encode_stream` 改为 `Result<LocalBuf, LocalBuf>` / `Result<StreamBody, StreamBody>`；`apply_stack` 的 `Err(raw)` / `Err(body)` 分支先 `set_body` 还原再 `no_compress()`，不再丢体、不再提前 drop 流。
- 顺带在 `apply_stack` 中补齐协商期 `Vary`（`#720` 的同一条判据）：可协商且达到 `min_len` 的响应在客户端不接受自定义编码、或压后回退明文时同样带 `Vary: Accept-Encoding`；延迟头分支仍不写。
- 回归测试 `http/srv/tests/compress_layer.rs`：
  - `custom_stack_falls_back_without_dropping_the_body`（短于 `min_len`、压后膨胀两条路径完整保留原文与精确 `Content-Length`）。
  - `custom_stack_stream_failure_keeps_the_stream`（`Codec::stream()` 返回 `Err` 时原样透传且 `on_stream_done` 报 `Completed`）。
  - `custom_stack_varies_when_the_client_declines_the_coding`。
- 验证：`cargo test -p hio_srv --all-features`（含 H1/H2/H3 全部压缩用例）、`cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过；协调者本地全仓门禁 `./sh/clippy.sh` / `./test.sh`（2555 项）/ `bun fmt --check` / `bun tool/sliceCheck.js` / `bun tool/winCheck.js` 全部通过。

