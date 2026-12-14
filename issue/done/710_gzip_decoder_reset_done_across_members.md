# 710 修复 GzipDecoder 多成员跨块边界未重置 done 导致截断成员被放行
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/compress/src/gzip.rs](file:///Users/z/rs/io/hio/http/compress/src/gzip.rs#L254-L260)
  - [http/compress/src/gzip.rs](file:///Users/z/rs/io/hio/http/compress/src/gzip.rs#L278-L281)
- 证据：
  - `GzipDecoder::push` 在 `Status::StreamEnd` 且 `rest.is_empty()` 时设置 `self.done = true` 并返回 `Ok(DecodeStep::Done)`（不调用 `self.dec.reset(true)`）。
  - 若多成员 gzip 流按 HTTP chunk 或 HTTP/2 DATA 帧刚好在成员 1 末尾分块，`hio_req` 的 `Response::next_decoded`（[response.rs](file:///Users/z/rs/io/hio/http/req/src/client/response.rs#L430-L456)）会继续将后续块喂入 `decoder.push` 直到原始流 EOF；`zlib-rs` 在 `Mode::Done` 下返回 `Status::StreamEnd` 且 `consumed = 0`，此时 `!rest.is_empty()` 触发 `self.dec.reset(true)` 开始解码第二成员，但 **`self.done` 未被重置为 `false`**。
  - 若第二成员被截断或缺少 trailer（CRC32/ISIZE），`push` 返回 `Ok(DecodeStep::NeedInput)` 后调用 `GzipDecoder::finish`，第 279 行 `if self.done { return Ok(()); }` 直接成功返回，完全跳过 `FlushDecompress::Finish` 校验。
- 影响：跨块切分的多成员 gzip 流在第二成员截断时不会报 `CompressError::CorruptData`，截断数据被静默视为合法响应，且 `hio_req` 会将携带截断流的处理结果当成正常响应并把 H1 连接放回池。

## 目标
- `GzipDecoder::push` 开启下一 gzip 成员前清除 `done` 标记，确保任一后续成员未完整结束时 `finish()` 必返回 `Err(CompressError::CorruptData)`。

## 改法
- 在 [http/compress/src/gzip.rs](file:///Users/z/rs/io/hio/http/compress/src/gzip.rs#L254-L260) 的 `Status::StreamEnd` 分支中，当 `!rest.is_empty()` 准备解码下一成员时，先设置 `self.done = false;`，再执行 `self.dec.reset(true);`。
- 在 [http/compress/tests/builtin.rs](file:///Users/z/rs/io/hio/http/compress/tests/builtin.rs) 增加跨 chunk 边界两成员 gzip 测试：完整两成员累积解码成功且共享 `DecodeLimit::max_output_byte`；第二成员截断时 `finish()` 返回 `Err(CompressError::CorruptData)`。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_compress --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_compress` 与 `./test.sh -p hio_req`
- `bun tool/miriTest.js -p hio_compress`
- 回归测试：分别以单独 `push` 投喂完整 member1、再投喂截断 member2 后调用 `finish()`，断言返回 `Err(CompressError::CorruptData)`；投喂完整 member1 与完整 member2 断言输出合并明文且总输出超限时返回 `Err(CompressError::OutputLimitExceeded)`。

标签: http, compress, gzip, boundary, r11

## 甄别结论

**成立（P1）**。已核对 `http/compress/src/gzip.rs`：`Status::StreamEnd` 且 `rest.is_empty()` 时置 `done = true` 并返回 `Done`；下一块进入时 `zlib-rs` 在 `Mode::Done` 下返回 `StreamEnd` 且 `consumed = 0`，代码走 `!rest.is_empty()` 分支 `self.dec.reset(true)` 开始解第二成员，但 `self.done` 仍是 `true`，于是 `finish()` 第 279 行提前返回 `Ok(())`，跳过 `FlushDecompress::Finish` 的 CRC/ISIZE 校验。gzip 允许多成员（RFC 1952 §2.2），`hio_req` 会持续把原始块喂到 EOF，所以这条路径可从网络触发。

改法补充：`reset` 前的 `self.done = false` 之外，`finish()` 里 `done` 为真时也应确认 `dec.total_in()` 已覆盖到 `StreamEnd`（保持现状即可）；测试要覆盖"成员 1 恰好跨块收齐、成员 2 截断"与"两块完整成员合并解出、共享 `max_output_byte`"。

## 完成情况

- `http/compress/src/gzip.rs`：`push` 的 `Status::StreamEnd` 分支在 `rest` 非空（开始下一个成员）时先 `self.done = false` 再 `self.dec.reset(true)`，`finish()` 因此在任一后续成员截断时不再提前返回 `Ok(())`，而走 `FlushDecompress::Finish` 返回 `CorruptData`。`finish()` 的 `done` 短路保持原样（甄别结论要求）。
- `http/compress/tests/builtin.rs` 新增测试：
  - `gzip_concatenated_members_split_at_boundaries`：两个完整成员分别以独立 `push` 投喂（成员边界跨块），断言均返回 `Done` 且输出为两份明文拼接。
  - `gzip_members_share_one_output_budget`：两个成员共享 `DecodeLimit::max_output_byte`，总输出超限时第二个 `push` 返回 `OutputLimitExceeded`。
  - `gzip_truncated_later_member_fails_finish`：成员 1 完整、成员 2 截断，`push` 返回 `NeedInput`，`finish()` 返回 `CorruptData`。
- 验证命令（实际运行）：
  - `cargo +nightly fmt -p hio_compress`
  - `cargo +nightly clippy -p hio_compress --all-targets --all-features -- -D warnings -W clippy::absolute_paths`（exit 0）
  - `cargo test -p hio_compress --all-features`（全部通过）
  - `cargo check -p hio_compress --no-default-features [--features gzip|br|zstd] --all-targets`（exit 0）
  - 回归有效性：临时移除 `self.done = false` 后 `gzip_truncated_later_member_fails_finish` 失败，恢复后通过。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
