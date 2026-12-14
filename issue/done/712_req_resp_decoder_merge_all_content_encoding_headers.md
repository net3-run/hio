# 712 修复 hio_req 仅解析首个 Content-Encoding 响应头忽略同名多头
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/req/src/client/decode.rs](file:///Users/z/rs/io/hio/http/req/src/client/decode.rs#L47-L56)
  - [http/req/src/client/response.rs](file:///Users/z/rs/io/hio/http/req/src/client/response.rs#L47-L53)
  - [http/req/src/client/response.rs](file:///Users/z/rs/io/hio/http/req/src/client/response.rs#L57-L124)
- 证据：
  - `RespDecoder::new`（[decode.rs:48](file:///Users/z/rs/io/hio/http/req/src/client/decode.rs#L48)）仅调用 `head.header("content-encoding")`，而 `Head::header`（H1）与 `H2Head::header_str`（H2）均只返回第一条匹配字段。
  - `HeaderIter::new(head)`（[response.rs:57-124](file:///Users/z/rs/io/hio/http/req/src/client/response.rs#L57-L124)）已支持在零堆分配下按线顺序遍历 H1 与 H2 全部响应头；同仓服务端 [http/srv/src/compress.rs:643-649](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L643-L649) 即通过 `head.header_all("content-encoding")` 累计全部头字段并跨头校验 `max_layer_cnt`。
- 影响：
  - 当对端按 RFC 9110 §5.3 / §8.4 发送多个同名 `Content-Encoding` 头（如 `Content-Encoding: gzip` 与 `Content-Encoding: zstd`，或 `Content-Encoding: identity` 与 `Content-Encoding: gzip`）时，`hio_req` 丢弃第二条及之后全部头字段，造成解码失败（`CorruptData`）或直接把压缩密文当明文返回，且超过 2 个同名 `Content-Encoding` 头时可绕过 `max_layer_cnt = 2` 层数上限检查。

## 目标
- `RespDecoder::new` 按线顺序合并全部 `content-encoding` 响应头字段，统一执行层数上限校验并按逆序构建解码链。

## 改法
- 在 [http/req/src/client/response.rs](file:///Users/z/rs/io/hio/http/req/src/client/response.rs) 为 `HeadView` 增加 `header_all<'s, 'n>(&'s self, name: &'n str) -> impl Iterator<Item = &'s str> + 's where 'n: 's`，直接过滤 `HeaderIter::new(self)`（零堆分配，H1/H2 共用一条路径）。
- 在 [http/req/src/client/decode.rs](file:///Users/z/rs/io/hio/http/req/src/client/decode.rs#L47-L56) 遍历 `head.header_all("content-encoding")`，与 `http/srv/src/compress.rs:641-649` 一致地将每个头值传入 `parse_content_encoding_buf(val.as_bytes(), u8::MAX, &mut coding_li[cnt..cap])`（其中 `cap = usize::from(limit.max_layer_cnt).min(coding_li.len())`）累计解析，当 `cnt == 0` 时返回 `Self::identity()`，否则按 `coding_li[..cnt]` 构建解码链。
- 在 [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs) 增加 H1 与 H2 多条 `Content-Encoding` 响应头回归测试（包含两层拆分解码、`identity` + `gzip`、以及 3 条头触发 `TooManyLayer` 并毒化 H1 连接）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_req`
- 回归测试：H1 与 H2 下返回双头 `Content-Encoding: gzip` + `Content-Encoding: zstd` 正确解出明文；返回 `identity` + `gzip` 正确解压；返回 3 个 `Content-Encoding` 头返回 `ReqError::Decompress(CompressError::TooManyLayer)` 且不将 H1 连接放回池。

标签: http, req, compress, header, r11

## 甄别结论

**成立（P1）**。已核对 `http/req/src/client/decode.rs::RespDecoder::new` 只调 `head.header("content-encoding")`，H1 与 H2 的 `header` 都只返回首个匹配字段；同仓服务端 `http/srv/src/compress.rs` 已用 `head.header_all("content-encoding")` 累计全部字段。RFC 9110 §5.3 允许多条同名 `Content-Encoding`，当前实现会丢弃后续字段，也绕过 `max_layer_cnt`。

改法补充：`HeadView` 增零分配的 `header_all`（直接过滤 `HeaderIter`，H1/H2 共用）；`coding_li` 的容量取 `usize::from(limit.max_layer_cnt).min(2)` 与现有两层上限一致；`limit.max_layer_cnt` 仍作为解析上限传入，超过即 `TooManyLayer` 并毒化 H1 连接。测试要覆盖"两条头拆成两层逆序解码"与"三条头被拒"。

## 完成情况

- `http/req/src/client/response.rs`：`HeadView` 新增 `header_all<'s, 'n>(&'s self, name: &'n str) -> impl Iterator<Item = &'s str> + 's`，直接过滤零堆分配的 `HeaderIter`，H1/H2 共用一条路径；仅被解码链使用，故随 `compress` 特性门控。
- `http/req/src/client/decode.rs`：`RespDecoder::new` 改为按线顺序遍历 `head.header_all("content-encoding")`，逐字段 `parse_content_encoding_buf(val.as_bytes(), u8::MAX, &mut coding_li[cnt..cap])` 累计；`cap = usize::from(limit.max_layer_cnt).min(coding_li.len())`，第三层由剩余切片长度直接触发 `TooManyLayer`；`cnt == 0` 返回 `identity()`，否则单次遍历按逆序构建 `Kind::One` / `Kind::Two`（零分配、无 `dyn`）。
- `http/req/tests/client.rs`：压缩路由统一改为 `coded_route(method, path) -> Option<CodedRoute>`（body + 独立 `content-encoding` 字段列表），新增 `/split`（两个独立字段 `gzip`、`zstd`）、`/ident`（`identity` + `gzip`）、`/three`（三个字段超限）；新增回归测试 `h1_merges_repeated_content_encoding_fields` 与 `h2_merges_repeated_content_encoding_fields`，覆盖拆成两层逆序解码、`identity` 跳过、三字段 `TooManyLayer`；H1 断言失败后 `idle_conn_cnt() == 0`（连接被毒化），H2 断言失败流不影响复用连接的后续请求。

验证命令（实际运行）：
- `cargo +nightly fmt -p hio_req`
- `cargo +nightly clippy -p hio_req --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo +nightly clippy -p hio_req --no-default-features --all-targets -- -D warnings -W clippy::absolute_paths`
- `cargo test -p hio_req --all-features`（全部通过）
- `cargo test -p hio_req --all-features --test client -- merges_repeated`（2 passed）
- `cargo test -p hio_req --no-default-features --no-run`
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
