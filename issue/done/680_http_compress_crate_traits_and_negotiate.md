# 680 新增 hio_compress crate 与零 dyn 算法 Trait 及 Accept-Encoding 协商器
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [Cargo.toml](file:///Users/z/rs/io/hio/Cargo.toml#L34-L43)（`http/*` 成员清单）
  - [tool/lib/base/const.js](file:///Users/z/rs/io/hio/tool/lib/base/const.js#L25-L50)（`CORE_PKG_LI`）
  - [tool/sliceCheck.js](file:///Users/z/rs/io/hio/tool/sliceCheck.js#L44-L61,L345-L356)
  - [tool/winCheck.js](file:///Users/z/rs/io/hio/tool/winCheck.js#L26-L42)、[tool/crateNameCheck.js](file:///Users/z/rs/io/hio/tool/crateNameCheck.js)、[review.md](file:///Users/z/rs/io/hio/review.md#L91-L94)、[i18n/zh/README.md](file:///Users/z/rs/io/hio/i18n/zh/README.md)
  - [http/http_base/Cargo.toml](file:///Users/z/rs/io/hio/http/http_base/Cargo.toml)
- 证据：
  - 当前全仓 `Cargo.lock` 与 `http/` 各包均无 HTTP 内容编码协商、压缩编解码 Trait 与算法封装；
  - 若将压缩库直接塞入 `hio_http_base`，会迫使纯线语法/帧协议包（`hio_http1`、`hio_h2`、`hio_h3`）带上压缩依赖，违背分层正交性；若将 Trait 耦合在 `hio_srv` 内，则 `hio_req` 客户端与下游 `../hio_api`、`/Users/z/rs/any/anydb` 无法共享同一套协商器与编码器抽象。
- 影响：缺少独立的底层压缩契约包，`hio_srv` 与 `hio_req` 无法复用统一编码 Trait、协商逻辑与解压安全限制。

## 目标
- 在工作区建立纯内存、无 `dyn`、支持 `#![cfg_attr(not(feature = "std"), no_std)]` + `alloc` 且可跑 Miri 的 `http/compress`（`hio_compress`）基础包，`default-features = false` 时零第三方压缩依赖；并同步更新全仓构建与门禁清单。

## 改法
- 新建 `http/compress/Cargo.toml`（包名 `hio_compress`，`[lints] workspace = true`，依赖 `hio_http_base` 与 `thiserror`，`std` 特性默认开启，`default-features = false` 为 `no_std + alloc`）及 `http/compress/src/{lib,error,encoding,codec,negotiate}.rs`、`http/compress/i18n/zh/README.md` 与 `http/compress/README.mdt`：
  1. `encoding.rs`：定义 `Encoding`（`Identity`、`Zstd`、`Br`、`Gzip`、`Custom(&'static str)`，与具体算法 feature 解耦保持可见性稳定）及 HTTP token 转换、不区分大小写解析、`Content-Encoding` 逗号列表单次遍历解析 `parse_content_encoding_li`（拒绝超限层数与非法 token）。
  2. `error.rs`：定义 `CompressError`（尺寸 ≤ 96B，满足 `clippy.toml` `large-error = 96`），显式区分外部边界错误（`WindowTooLarge`、`OutputLimitExceeded`、`CorruptData`、`UnsupportedEncoding`、`InvalidCfg`）与编码失败，绝不静默吞错。
  3. `codec.rs`：定义零 `dyn` 静态多态 Trait 体系：
     - `OneShotEncoder`（`compress_into(&mut self, src: &[u8], dst: &mut Vec<u8>) -> Result<(), CompressError>`）
     - `StreamEncoder`（`push(&mut self, src: &[u8], dst: &mut Vec<u8>)`、`flush(&mut self, dst: &mut Vec<u8>)`、`finish(&mut self, dst: &mut Vec<u8>)`、`reset(&mut self)`）
     - `StreamDecoder`（`push(&mut self, src: &[u8], dst: &mut Vec<u8>) -> Result<DecodeStep, CompressError>`、`finish(&mut self, dst: &mut Vec<u8>)`、`reset(&mut self, limit: DecodeLimit)`）
     - `Codec: Clone + 'static`（关联常量 `ENCODING: Encoding`、`NAME: &'static str`、`PRIORITY: u16`，关联类型 `OneShot` / `Stream` / `Decoder` 与构造器）
     - `DecodeLimit`（`max_window_byte: usize` 默认 `8 * 1024 * 1024`、`max_output_byte: usize`、`max_layer_cnt: u8` 默认 `2`）
     - 静态递归组合链 `CodecStack`、`CodecChain<C: Codec, Next: CodecStack>` 与终止单元 `NoCodec`，使服务端或下游拓展任意算法无需修改主仓且全程零 `dyn`。
  4. `negotiate.rs`：实现单次遍历、零堆分配的 RFC 9110 §12.5.3 `Accept-Encoding` 协商器 `negotiate_accept_encoding(header_val_li, pref_li) -> Option<Encoding>`：
     - 栈上固定数组记录各候选编码（及 `*`）最高优先级匹配权重 `q: 0..=1000`；
     - 精确匹配覆盖通配符 `*`；`q=0` 显式拒绝；非法参数/非规范 `q`（负值、>1.000、超 3 位小数）作为外部不可信输入按无效项跳过而不 panic；
     - 选有效 `q > 0` 最大者，同 `q` 严格按服务端 `pref_li` 顺序胜出。
- 同步更新工程清单（遵循 `review.md` 第 30 行）：根 `Cargo.toml` 成员表加入 `"http/compress"`，`tool/lib/base/const.js` `CORE_PKG_LI` 加入 `'hio_compress'`，`review.md` R11 范围及 `i18n/zh/README.md` 同步登记。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_compress --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_compress`
- `bun tool/miriTest.js -p hio_compress`
- `bun tool/sliceCheck.js`、`bun tool/winCheck.js`、`bun tool/crateNameCheck.js`
- 回归测试（放 `http/compress/tests/`）：覆盖 Chrome `gzip, deflate, br, zstd`、显式 `q` 权重与 `*;q=0` / `zstd;q=0` 拒绝、大小写与 OWS、多头合并与畸形 `q` 边界、自定义 `CodecChain` 单态化组合。

标签: http, compress, trait, negotiate, r11

## 甄别结论

**成立，按下列修订落地（P1）**。已核对：`http/` 下只有 `http_base`/`http1`/`h2`/`h3`/`req`/`srv`/`srv_mw` 七个成员，`Cargo.toml:32-43` 无压缩包；全仓无内容编码协商/编解码 Trait（只有 HPACK/QPACK 静态表里出现 `accept-encoding` 字面量）；`hio_http_base` 是纯字节语法包（依赖 `fearless_simd` + `hio_buf`），确认不宜塞入压缩逻辑。

修订点：

1. **不要依赖 `hio_http_base`**：`hio_compress` 只需要 token/OWS 级解析，为它拖入 SIMD 与 buf 会污染切片。保持 core+alloc（+可选 `thiserror`）即可，token 解析在本包内实现。
2. `Encoding` 必须实现 `PartialEq`/`Eq`/`Copy`，`Custom(&'static str)` 的相等性按 HTTP token 大小写不敏感比较（`Encoding::Custom` 与 `Zstd` 不能互相相等）。
3. `negotiate_accept_encoding` 返回 `Option<Encoding>` 时，`*` 命中必须回落到 `pref_li` 中最靠前的可用候选；不要让 `*` 直接变成返回值。`q` 解析要按 RFC 9110 拒绝 >3 位小数与负值（跳过该候选而不是整头失败）。
4. 工程清单要一次改齐三处：根 `Cargo.toml` 成员、`tool/lib/base/const.js` 的 `CORE_PKG_LI`、`tool/sliceCheck.js` 与 `tool/winCheck.js` 的包清单；只改两处会让门禁红。
5. 验收里 Miri 与 `--no-default-features` 都要过：`Vec`/`String` 只能经 `alloc`，不得用 `std::collections`。

## 完成情况

- 新增 `http/compress`（`hio_compress`）crate，`default-features = false` 时只依赖 `core` + `alloc`，不链接任何压缩后端；`zstd` / `br` 为 `no_std`，`gzip` 蕴含 `std`（`flate2` 无 `no_std`）。
- `encoding.rs`：`Encoding` 把 RFC 9110 内容编码名与"本次构建编译了哪些算法"解耦；`parse_content_encoding_buf`（调用方自有缓冲，含堆/栈两种用法）/ `parse_content_encoding_li` 单趟解析、`trim_ows` / `is_tchar` / `is_token` 复用同一套 token 规则。
- `negotiate.rs`：`negotiate_accept_encoding` 单趟、零堆分配地按 q 值选码；服务端偏好表来自 `DEFAULT_PREF_LI`，`ACCEPT_LIST` 由它折叠生成而非另写一张 8 项对照表；`negotiate_accept_encoding_owned` 直接消费自有字段值，不先切片到临时 `Vec`（`36449a5`）。服务端顺序、显式 q、通配符 `*`、`q=0` 拒绝、大小写与 OWS、多字段合并、坏 q 值跳过都有覆盖。
- `codec.rs`：`Codec` 只声明关联的编解码类型，编码名与优先级统一由 `Encoding::priority` 提供（审查阶段删除了零消费者的 `ENCODING`/`NAME`/`PRIORITY` 关联常量，避免同一组数字两处维护）；`Codec` / `CodecStack` / `CodecChain` / `NoCodec` / `PassEncoder` / `PassDecoder` / `ChainEncoder` / `ChainDecoder` / `StreamEncoder` / `StreamDecoder` / `OneShotEncoder` / `DecodeStep` / `DecodeLimit`。全程无 `dyn`，每次调用单态化；空栈即恒等；`DecodeLimit` 同时约束窗口（默认 8 MiB）、输出（默认 64 MiB）与嵌套层数（默认 2）。
- 测试 `http/compress/tests/{encoding,negotiate,codec}.rs`：`parses_list_with_ows_in_one_pass`、`chrome_order_selects_zstd`、`explicit_weight_beats_server_order`、`wildcard_falls_back_to_server_preference`、`multiple_fields_share_one_list`、`malformed_weights_are_skipped`、`chain_applies_layers_in_order_and_reverses_on_decode`、`layer_limit_rejects_a_deeper_stack`、`pass_decoder_enforces_output_limit` 等。
- 验证：`cargo test -p hio_compress --all-features` 通过；clippy `-D warnings -W clippy::absolute_paths` 无警告。
