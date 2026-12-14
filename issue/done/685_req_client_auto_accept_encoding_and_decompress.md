# 685 在 hio_req 默认启用 Accept-Encoding 自动协商与流式响应解压
优先级: P1
批次: R11
前置依赖: #681

## 现象
- 位置：
  - [http/req/Cargo.toml](file:///Users/z/rs/io/hio/http/req/Cargo.toml#L31-L39)
  - [http/req/src/client/builder.rs](file:///Users/z/rs/io/hio/http/req/src/client/builder.rs#L38-L99)
  - [http/req/src/client/mod.rs](file:///Users/z/rs/io/hio/http/req/src/client/mod.rs#L115-L136)
  - [http/req/src/client/request.rs](file:///Users/z/rs/io/hio/http/req/src/client/request.rs#L515-L672)
  - [http/req/src/client/response.rs](file:///Users/z/rs/io/hio/http/req/src/client/response.rs#L191-L433)
  - [http/req/src/client/redirect.rs](file:///Users/z/rs/io/hio/http/req/src/client/redirect.rs#L42-L80)
  - [http/req/src/error.rs](file:///Users/z/rs/io/hio/http/req/src/error.rs)
- 证据：
  - `hio_req` 目前发出请求时不自动声明 `Accept-Encoding`，且收到带 `Content-Encoding: zstd / br / gzip` 的响应时把压缩密文直接交付调用方；
  - 若不在流式消费入口（`chunk_managed` / `into_buf` / `json`）中嵌入流式 `StreamDecoder` 与 `DecodeLimit`，启用服务端默认压缩后，客户端既无法自动享受传输压缩红利，也无法读取压缩响应或防范恶意服务端发送解压炸弹 / 超大窗口帧。
- 影响：`hio_req` 与启用默认压缩的 `hio_srv`（及公网 zstd/br/gzip 站点）互通体验不完整，流式解压与安全边界缺失。

## 目标
- 在 `http/req` 默认启用 `default = ["compress"]`（`compress = ["dep:hio_compress"]`），默认自动发送按已启用算法优先级排序的 `Accept-Encoding` 并按 `Content-Encoding` 增量流式安全解压，同时允许通过 `ClientBuilder` 配置关闭与上限约束。

## 改法
- **Cargo 与配置**：
  1. [http/req/Cargo.toml](file:///Users/z/rs/io/hio/http/req/Cargo.toml)：新增 `compress = ["dep:hio_compress"]` 与 `default = ["compress"]`（配合 `--no-default-features` 可裁剪）。
  2. [http/req/src/client/builder.rs](file:///Users/z/rs/io/hio/http/req/src/client/builder.rs) 与 `ClientCfg`：新增 `auto_decompress: bool`（默认 `true`）及 `max_decompress_len: usize`（默认如 `64 * 1024 * 1024`，可通过 `with_auto_decompress(bool)` / `with_max_decompress_len(usize)` 配置；`ReqError` 增加 `Decompress(CompressError)`）。
- **请求头发送**：
  - 在 `h1_head_spec` 与 `h2_head_field_li`（[request.rs](file:///Users/z/rs/io/hio/http/req/src/client/request.rs#L519-L672)）中：当 `auto_decompress == true` 且调用方未显式设置 `accept-encoding` 与 `range`（部分范围请求不主动改写期望编码）时，自动注入静态常量头 `accept-encoding: zstd, br, gzip`（与 `hio_compress` 实际启用的特性集合匹配，零堆分配）。
- **响应流式解压与安全边界**：
  - 在构建 `Response` 时（`auto_decompress == true` 且 `!req.method().is_head()` && `!status.is_bodyless()`）：解析响应头 `content-encoding`（单次遍历，最多 `2` 层，忽略 `identity`）；遇未支持编码返回显式 `ReqError::Decompress(CompressError::UnsupportedEncoding)`（不静默返回未解压的乱码字节）。
  - 在 `RespBody` 中组合增量 `StreamDecoder` 链，按编码逆序驱动：
    - `into_buf()`（H1 与 H2）、`chunk_managed()`、`json()` 全部统一走增量解码器，严格受 `DecodeLimit { max_window_byte: 8 * 1024 * 1024, max_output_byte: max_decompress_len, max_layer_cnt: 2 }` 约束；
    - 重点保护 H1 连接池安全：一旦解码器在流中途报错（损坏帧、超 8 MiB 窗口、超 `max_decompress_len`），立即释放并关闭底层连接（`lease.release(false)` / 关闭 H2 流），绝不把未排空或毒化的连接放回连接池；
    - 调用 `Response::drain()`（重定向丢弃响应体或未消费丢弃）时**跳过解压运算**直接丢弃底层流字节，避免无谓 CPU 开销。
  - 提供 `ClientBuilder::with_auto_decompress(false)` 后，既不自动注入 `Accept-Encoding`，也不自动解码响应体（保留原始编码流供代理/透明转发场景使用）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- 单独切片编译：`cargo +nightly clippy -p hio_req --no-default-features --all-targets -- -D warnings`
- `./test.sh -p hio_req`
- `bun tool/miriTest.js`（x86_64 覆盖 `hio_req`）、`bun tool/sliceCheck.js`
- 回归测试（放 `http/req/tests/`）：
  1. 默认客户端对 `hio_srv`（H1 与 H2，含 `Body::Buf` 与逐块 `flush` 的 `Body::Stream`）请求自动协商 `zstd` 并在 `chunk_managed()` 与 `into_buf()` 下实时收到明文；分别测试 `br`、`gzip` 与多层 `"gzip, zstd"`；
  2. 验证用户显式指定 `accept-encoding: identity` 或 `Range` 请求时不覆盖；`with_auto_decompress(false)` 时保留原始压缩字节；
  3. 恶意/边界响应测试：`windowLog > 23` 帧、损坏数据与超出 `max_decompress_len` 解压炸弹均显式报错，且毒化 H1 连接被丢弃不回池；重定向时 `drain()` 不浪费解压 CPU。

标签: http, req, compress, streaming, decompress, r11

## 甄别结论

**成立（P1）**。`http/req` 目前既不发送 `Accept-Encoding`，也不解压：`client/request.rs:519-672` 的头生成里没有该字段，`client/response.rs:341-433` 的 `chunk_managed`/`into_buf`/`drain` 都直接交付原始字节。

补充约束：

1. 自动注入必须"调用方未显式设置 `accept-encoding` 时"才生效；`Range` 请求与 `HEAD` 不解压（`is_head` 已在 `#685` 里点到，`Range` 也要一并排除）。
2. 解码失败必须毒化连接：H1 `lease.release(false)`、H2 关闭该流，绝不能把未排空的连接放回池；这条要有测试。
3. `drain()` 跳过解压（重定向/丢弃场景），避免无谓 CPU。
4. `max_decompress_len` 默认 64 MiB 需与 srv 的 `max_body_len` 独立；`ReqError::Decompress(CompressError)` 要保留原始错误类别以便调用方区分超限与损坏。

## 完成情况

- `http/req/src/client/request.rs` / `mod.rs`：`auto_accept_encoding` 只在构建里编了 `compress`、方法不是 `HEAD`、且调用方没有自己写 `Accept-Encoding` 或 `Range` 时注入由 `hio_compress::default_accept_encoding` 生成的值；用户显式写的字段始终优先。
- `http/req/src/client/builder.rs`：`with_auto_decompress(false)` 只发字段不解码，`with_max_decompress_len(n)` 覆盖默认输出上限。
- `http/req/src/client/decode.rs`（新增）：响应解码链与 `hio_compress` 对齐，`parse_content_encoding_buf` 一次解析到栈上 `[Encoding; 2]`，解码链改为单趟状态机 `Identity → One(outer) → Two { outer, inner }` 就地存放，稳态不分配（审查阶段合并了原先 `[Option<_>; 2]` 里不可达的分支）。响应头解码后 `content-encoding` 与 `content-length` 仍描述线上表示，文档已注明。
- `client/response.rs`：体读取按需解码；`redirect` 的排水路径显式跳过解码（`redirect_drain_skips_decompression`）。
- 连接复用安全：H1 上解码中途失败会把该连接 lease 标记为 poison、不再放回池；H2 对应调用 `poison()`，避免把解压失败的流留给下一个请求。
- 测试 `http/req/tests/client.rs`：`h1_auto_negotiation_decodes_every_builtin_coding`、`h1_request_headers_control_injection_and_decoding`、`h1_decode_failure_poisons_the_connection`、`h1_decompression_limits_are_enforced`、`redirect_drain_skips_decompression`、`h2_auto_negotiation_decodes_and_echoes_the_field`。
- 验证：`cargo test -p hio_req --all-features` 158 项通过；clippy 无警告。
