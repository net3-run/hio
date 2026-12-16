# 725 补齐 HTTP/2 与 HTTP/3 响应压缩及请求体自动解压回归测试
优先级: P2
批次: R11
前置依赖: #720

## 现象
- 位置：
  - [http/srv/tests/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/compress.rs)（当前仅覆盖 HTTP/1.1）
  - [http/srv/tests/req_decompress.rs](file:///Users/z/rs/io/hio/http/srv/tests/req_decompress.rs#L204-L358)（HTTP/2 仅覆盖 `zstd` 正常路径与 `x-evil` 415；HTTP/3 零覆盖）
  - [http/srv/tests/h3.rs](file:///Users/z/rs/io/hio/http/srv/tests/h3.rs)（无压缩与请求解压测试）
- 证据：
  - `#682` 验收要求验证 H1 / H2 / H3 三协议响应压缩、`Vary`/`ETag`、`min_len`/回退与 H2/H3 `DATA` + `DeferredHead` 实时流式压缩；`#684` 验收要求验证 H1 / H2 / H3 三协议的 `zstd`/`br`/`gzip`/双层逆序解码、415/413/400 映射与 `with_req_decompress(false)`；
  - 实际落盘测试中，[http/srv/tests/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/compress.rs) 仅含 H1 用例，[http/srv/tests/h3.rs](file:///Users/z/rs/io/hio/http/srv/tests/h3.rs) 完全未测压缩/解压路径，[http/srv/tests/req_decompress.rs](file:///Users/z/rs/io/hio/http/srv/tests/req_decompress.rs) 缺失 H2 下的 413 炸弹/400 损坏帧/双层逆序/`with_req_decompress(false)` 用例以及全部 H3 请求解压用例。
- 影响：
  - H2 流式/延迟头压缩与 H3 全套压缩/解压路径缺少自动化回归保护，改动 [http/srv/src/h2/stream.rs](file:///Users/z/rs/io/hio/http/srv/src/h2/stream.rs)、[http/srv/src/h3/mod.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/mod.rs) 或 [http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs) 时存在回归盲区。

## 目标
- 在 `http/srv/tests/` 补齐 HTTP/2 与 HTTP/3 的响应压缩（含实时流式 `DATA` flush 与 `DeferredHead` 升格）及请求体自动解压（正常链与 415/413/400/`with_req_decompress(false)`）集成测试。

## 改法
- 在 [http/srv/tests/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/compress.rs) 新增 `#[cfg(feature = "h2")]` 与 `#[cfg(feature = "h3")]` 测试模块（复用 `tests/h2.rs` / `tests/h3.rs` 的本地回环夹具）：
  - 覆盖 H2 与 H3 协商优先级、`Vary: accept-encoding`、强 `ETag` 弱化、`DeferredHead` 短流升格 `Content-Length`、以及开放流发送端未关闭前首块即时 `SyncFlush` 解压验证。
- 在 [http/srv/tests/req_decompress.rs](file:///Users/z/rs/io/hio/http/srv/tests/req_decompress.rs) 补齐 `h2` 下的 `gzip, zstd` 双层逆序、解压炸弹 `413`、损坏帧 `400`、`with_req_decompress(false)`，并新增 `#[cfg(feature = "h3")] mod h3` 覆盖 `zstd`/`br`/`gzip`/`gzip, zstd` 解压与 `415`/`413`/`400`/`with_req_decompress(false)`（且验证单流拒绝后同一 QUIC 连接的后续请求仍正常服务）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv --all-features`
- 所有新增 H2/H3 压缩与解压回归测试通过，且不依赖外部网络（全本地回环）。

标签: http, srv, compress, decompress, h2, h3, test, r11

## 甄别结论

**成立（P2）**。核对确认：`http/srv/tests/compress.rs` 只有 H1 用例；`http/srv/tests/req_decompress.rs` 的 H2 只覆盖 `zstd` 正常路径与 `x-evil` 415；`http/srv/tests/h3.rs` 完全没有压缩/解压用例。`#682` 与 `#684` 的验收都写了三协议。

改法补充：新增用例必须跟随 #720 的 `Vary` 判据（协商即写，与请求是否命中无关）与 #721 的"延迟头 + 自定义栈不编码"契约；H3 用现有 `tests/h3.rs` 的本地回环夹具，不引入外部网络；依赖 #720、#721 落地后再跑，避免断言与实现相反。

## 完成情况

新增 24 个 H2/H3 回归测试，全部本地回环，无外部网络。

`http/srv/tests/compress.rs`（`mod h2`，响应压缩）：
- `h2_negotiates_compression_and_weakens_etag`
- `h2_vary_tracks_negotiation_not_the_request`
- `h2_ineligible_responses_carry_no_vary`
- `h2_disabled_compression_leaves_headers_untouched`
- `h2_deferred_short_stream_collapses_to_content_length`
- `h2_streaming_flushes_before_the_sender_closes`
- `h2_custom_stack_skips_a_deferred_head`

`http/srv/tests/req_decompress.rs`（`mod h2`，请求体解压）：
- `h2_decodes_every_coding_and_repeated_fields`
- `h2_rejects_unknown_and_over_nested_codings_and_keeps_serving`
- `h2_rejects_a_decompression_bomb_and_keeps_serving`
- `h2_rejects_a_corrupt_frame_and_keeps_serving`
- `h2_keeps_the_raw_body_when_decoding_is_disabled`

`http/srv/tests/h3.rs`（复用现有回环夹具，响应压缩 + 请求解压）：
- `h3_negotiates_compression_and_weakens_etag`
- `h3_vary_tracks_negotiation_not_the_request`
- `h3_ineligible_responses_carry_no_vary`
- `h3_disabled_compression_leaves_headers_untouched`
- `h3_deferred_short_stream_collapses_to_content_length`
- `h3_streaming_flushes_before_the_sender_closes`
- `h3_custom_stack_skips_a_deferred_head`
- `h3_decodes_every_coding_and_repeated_fields`
- `h3_rejects_unknown_coding_and_keeps_serving`
- `h3_rejects_a_decompression_bomb_and_keeps_serving`
- `h3_rejects_a_corrupt_frame_and_keeps_serving`
- `h3_keeps_the_raw_body_when_decoding_is_disabled`

验证命令：
- `cargo +nightly fmt -p hio_srv`
- `cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo test -p hio_srv --all-features`
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
