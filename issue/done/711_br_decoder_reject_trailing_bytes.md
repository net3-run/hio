# 711 修复 BrDecoder 静默忽略 Brotli 流结束后的尾随字节
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/compress/src/br.rs](file:///Users/z/rs/io/hio/http/compress/src/br.rs#L376-L414)
  - [http/compress/src/codec.rs](file:///Users/z/rs/io/hio/http/compress/src/codec.rs#L123-L124)
- 证据：
  - `StreamDecoder::push` 契约明确要求：`The decoder consumes all of src or returns an error`。且 RFC 7932 Brotli 格式不支持多帧拼接。
  - 在 `BrDecoder::push`（[br.rs:397-401](file:///Users/z/rs/io/hio/http/compress/src/br.rs#L397-L401)）中，一旦 `BrotliDecompressStream` 返回 `BrotliResult::ResultSuccess`，代码直接设置 `self.done = true` 并返回 `Ok(DecodeStep::Done)`，未校验 `rest.is_empty()`；若同一块中 Brotli 流后跟垃圾字节，剩余字节被直接忽略。
  - 此外，当流已在前一块结束（`self.done == true`）而后续仍有非空块传入时（例如 `hio_req` 的 `next_decoded` 会持续将所有原始块喂入 `decoder.push` 直到原始 EOF），`brotli-decompressor` 在 `BROTLI_STATE_DONE` 状态下对任意输入都会直接返回 `BrotliResult::ResultSuccess` 且 `consumed = 0`（不消耗任何字节），导致 `BrDecoder::push` 再次静默返回 `Ok(DecodeStep::Done)`。
- 影响：对端在 `Content-Encoding: br` 流末尾夹带垃圾字节、截断后续载荷或额外数据时，`BrDecoder` 与 `hio_req` 均不报错，违反 `StreamDecoder::push` 消费完备性契约并削弱外部边界校验。

## 目标
- `BrDecoder::push` 在 Brotli 流完成后若同一块仍有剩余字节或后续再次收到非空输入，一律显式返回 `Err(CompressError::CorruptData)`。

## 改法
- 在 [http/compress/src/br.rs](file:///Users/z/rs/io/hio/http/compress/src/br.rs#L376-L401)：
  1. 在 `BrDecoder::push` 开头检查 `if self.done { return if src.is_empty() { Ok(DecodeStep::Done) } else { Err(CompressError::CorruptData) }; }`；
  2. 在 `BrotliResult::ResultSuccess` 分支检查 `if !rest.is_empty() { return Err(CompressError::CorruptData); }`，再设置 `self.done = true; return Ok(DecodeStep::Done);`。
- 在 [http/compress/tests/builtin.rs](file:///Users/z/rs/io/hio/http/compress/tests/builtin.rs) 补充 Brotli 同块尾随字节与跨块尾随字节返回 `Err(CompressError::CorruptData)` 的回归测试。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_compress --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_compress` 与 `./test.sh -p hio_req`
- `bun tool/miriTest.js -p hio_compress`
- 回归测试：分别在单次 `push` 传入 `[valid_br, garbage]` 与分两次 `push` 先传 `valid_br` 再传 `garbage`，断言均返回 `Err(CompressError::CorruptData)`；空切片 `push(&[], &mut out)` 在 `done` 后仍返回 `Ok(DecodeStep::Done)`。

标签: http, compress, brotli, boundary, r11

## 甄别结论

**成立（P1）**。已核对 `http/compress/src/br.rs`：`BrotliResult::ResultSuccess` 分支直接 `self.done = true; return Done`，未校验 `rest.is_empty()`；`brotli-decompressor` 在 `BROTLI_STATE_DONE` 下对任意输入都返回 `ResultSuccess` 且 `consumed = 0`，因此"流结束后再收到非空块"同样被静默吞掉。RFC 7932 没有多流拼接语义，`StreamDecoder::push` 的契约要求消费完 `src` 或报错，当前实现两条都不满足。

改法补充：`push` 开头的 `if self.done` 分支要区分空块（仍 `Done`）与非空块（`CorruptData`）；`ResultSuccess` 分支在置 `done` 前查 `rest.is_empty()`。zstd 有合法多帧语义（RFC 8878），不要照搬到 `zstd.rs`。

## 完成情况

- `http/compress/src/br.rs`：
  - `BrDecoder::push` 开头新增 `if self.done` 分支：空输入仍返回 `Ok(DecodeStep::Done)`，非空输入返回 `Err(CompressError::CorruptData)`（RFC 7932 无多流拼接语义）。
  - `BrotliResult::ResultSuccess` 分支在置 `done = true` 前检查 `rest.is_empty()`，同块尾随字节返回 `CorruptData`。
  - `zstd` 的多帧语义未改动。
- `http/compress/tests/builtin.rs` 新增测试：
  - `br_rejects_trailing_bytes_in_one_chunk`：单次 `push([valid_br, b"junk"])` 返回 `CorruptData`，且尾部校验前已输出的明文完整。
  - `br_rejects_a_chunk_after_the_stream_ended`：流结束后 `push(&[])` 仍返回 `Done`，随后 `push(b"!")` 返回 `CorruptData`，`finish()` 仍为 `Ok(())`。
- 验证命令（实际运行）：
  - `cargo +nightly fmt -p hio_compress`
  - `cargo +nightly clippy -p hio_compress --all-targets --all-features -- -D warnings -W clippy::absolute_paths`（exit 0）
  - `cargo test -p hio_compress --all-features`（全部通过）
  - `cargo check -p hio_compress --no-default-features [--features gzip|br|zstd] --all-targets`（exit 0）
  - 回归有效性：临时移除两处校验后两个 br 测试均失败，恢复后通过。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
