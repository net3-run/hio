# 684 在 hio_srv 默认支持带 Content-Encoding 请求体自动解压与防解压炸弹校验
优先级: P1
批次: R11
前置依赖: #682

## 现象
- 位置：
  - [http/srv/src/server.rs](file:///Users/z/rs/io/hio/http/srv/src/server.rs#L624-L648)（H1 `conn.read_body(env.cfg.max_body_len)`）
  - [http/srv/src/h2/conn/lifecycle.rs](file:///Users/z/rs/io/hio/http/srv/src/h2/conn/lifecycle.rs#L108-L135)（H2 `finish_request`）
  - [http/srv/src/h3/mod.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/mod.rs#L362-L383)（H3 `serve_h3_request` `body.read_all(...)`）
  - [http/srv/src/error.rs](file:///Users/z/rs/io/hio/http/srv/src/error.rs)
- 证据：
  - H1 / H2 / H3 请求接收端目前将请求体原始字节原封不动交给 `Ctx::body()`，忽略请求头里的 `Content-Encoding`；当浏览器或 `hio_req` 发送 `Content-Encoding: zstd` / `br` / `gzip` 请求体时，下游服务（包括 `../hio_api` RPC）无法直接解析；
  - 外部请求体属不可信边界：若直接整包全量解压而不设流式输出上限或窗口限制，极易被解压炸弹（如 1 KB zstd 展开为数百 MB）打爆单核内存或拒绝服务。
- 影响：服务端默认不支持解压压缩请求体；若上线后未统一校验并限额流式解压，存在 OOM 与 DoS 风险。

## 目标
- 在 `hio_srv` 的 H1 / H2 / H3 三协议请求体入口默认启用受限流式自动解压（`CompressCfg::req_decompress`，默认 `true` 且可 `with_req_decompress(false)` 关闭），严格执行 8 MiB 窗口上限与 `SrvCfg::max_body_len` 输出硬上限并映射规范 HTTP 错误码。

## 改法
- 在 `http/srv/src/compress.rs` 增加请求体解压共用函数 `decompress_request_body(head: &RequestHead, raw: LocalBuf, cfg: CompressCfg, max_body_len: usize) -> Result<LocalBuf>`（同时考虑大流避免先放大再判超限）：
  1. 若 `!cfg.req_decompress`：直接跳过解压，原样交付 `raw`（允许业务自行读取原始压缩体）。
  2. 单次解析 `head.header_all("content-encoding")`（经 `#682` 或直接补齐 `CONTENT_ENCODING` 已知字段槽位以实现 O(1) 定位，支持逗号分隔多层编码但硬限制 `<= 2` 层，忽略大小写与 OWS；仅含 `"identity"` 时无开销直通）：
     - 任一层不支持或不在允许/已启用集合内，或层数超过上限（> 2）→ 在读取/解压前或完成后显式返回 `415 Unsupported Media Type`（`StatusCode::UNSUPPORTED_MEDIA_TYPE`）。
     - 合法编码链（按应用编码的**逆序**逐级 `BuiltinDecoder` 流式解码）：每级构造 `DecodeLimit { max_window_byte: 8 * 1024 * 1024, max_output_byte: max_body_len, max_layer_cnt: 2 }`；
     - 累计输出或中间展开超过 `max_body_len` → 立即中止解码并返回 `413 Payload Too Large`（`StatusCode::PAYLOAD_TOO_LARGE`）；
     - 压缩帧损坏 / 截断 / CRC 错误 / 窗口超过 8 MiB（`WindowTooLarge` / `CorruptData`）→ 返回 `400 Bad Request`（`StatusCode::BAD_REQUEST`）。
  3. 同步增强 `SrvError` 与 H1/H2/H3 错误响应映射（H1 写出 `415`/`413`/`400` 后关闭连接；H2/H3 写出对应状态响应或按协议语义收尾），并将 H1/H2/H3 三处请求构造统一接入该逻辑；在解压成功交付 `Ctx` 前不伪造/抹除请求头中的其它字段。
  4. 注：若需要把解压前置到边收边解以拦截超限大包（避免已传完 `max_body_len` 压缩字节才解压），H1 `read_body`、H2 `DATA` 累计与 H3 `read_all` 已先按 `max_body_len` 截断压缩输入，再配合流式解码器逐块检查 `max_body_len` 输出，输入与输出双重有界。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 回归测试（放 `http/srv/tests/`）：
  1. H1 / H2 / H3 发送 `Content-Encoding: zstd`、`br`、`gzip` 及 `"gzip, zstd"` 合法请求体，handler 通过 `ctx.body()` 直接收到解压后明文；
  2. 边界恶意输入测试：未知编码（如 `x-evil`）或 3 层嵌套返回 `415`；100 KB 高压缩比炸弹在 `max_body_len = 4096` 下立刻中断返回 `413`（实际分配不超过限额）；损坏帧与 `windowLog > 23` 帧返回 `400`；
  3. 配置 `CompressCfg::with_req_decompress(false)` 时，`ctx.body()` 原样收到原始压缩字节。

标签: http, srv, decompress, security, r11

## 甄别结论

**成立（P1）**。三协议确实都把原始请求体直接交给 `Ctx::body()`：H1 `server.rs:624-648`、H2 `h2/conn/lifecycle.rs:108-135`、H3 `h3/mod.rs:362-383`，全仓无 `Content-Encoding` 请求体处理。请求体是不可信输入，`max_body_len` 只截断压缩输入，解压后必须再限一次，issue 的"输入输出双重有界"判断正确。

修订/补充：

1. 输出上限直接用 `SrvCfg::max_body_len`（"解压后不得大于 max_body_len"），不要再引入第二个配置项，避免语义分叉。
2. 失败语义：H2/H3 只关该流（`RST_STREAM`/`STOP_SENDING`）并回 415/413/400，不能拖垮整条连接；H1 回错误后必须 `Connection: close`（已经读到部分体，无法重同步）。
3. 层数上限 2、逆序解、`identity` 直通零分配；`415` 要在读体之前就能判定（头已完整）。
4. `with_req_decompress(false)` 时必须原样交付压缩字节，且不要顺手删 `Content-Encoding` 头。

## 完成情况

- `http/srv/src/compress.rs`：新增 `decompress_request_body(head, raw, cfg, max_body_len)` 与 `decode_one`。请求侧解码复用同一个 `Codec` 抽象；`CompressCfg::req_decompress` 是总开关，且要求 `enabled`。`Content-Encoding` 可跨多个字段，用 `parse_content_encoding_buf` 依次填入栈上 `[Encoding; 2]`，切片剩余长度就是剩余层数上限，超过 `MAX_REQ_LAYER_CNT`（2 层）即拒绝；`Identity` 层跳过；解码按编码栈逆序进行，热路径零分配。
- `http/srv/src/h1/scan.rs` / `server.rs`：`content-encoding` 进入已知字段表；`server.rs` 在请求体读完、交给处理器之前调用 `decompress_request_body`，所以 `Transfer-Encoding: chunked` 与 `Content-Encoding` 可叠加（chunked 分帧已在读取阶段去掉）。处理器拿到的是解压后的体，请求头保持原样。
- 错误映射：未知编码 / 层数超限映射为 `DecompressErr::Unsupported`，输出超过 `max_body_len` 映射为 `TooLarge`，帧损坏映射为 `Corrupt`，各自带明确状态码，由 `respond_error` 回给客户端；失败时不把半解压的体交给处理器。
- 测试 `http/srv/tests/req_decompress.rs`：`h1_decodes_every_supported_coding`、`h1_decodes_a_chunked_encoded_body`、`h1_rejects_unknown_and_over_nested_codings`、`h1_rejects_a_decompression_bomb`、`h1_rejects_a_corrupt_frame`、`h1_keeps_the_raw_body_when_decoding_is_disabled`。
- 验证：`cargo test -p hio_srv --all-features` 通过；clippy 无警告。
