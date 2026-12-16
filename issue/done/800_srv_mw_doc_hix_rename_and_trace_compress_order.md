# 800 同步 srv_mw 文档中的 hix 更名引用并明确 TraceLog 与压缩管线的字节口径
优先级: P3
批次: R13
前置依赖: 无

## 现象
- 位置：
  - [http/srv_mw/README.mdt](file:///Users/z/rs/io/hio/http/srv_mw/README.mdt#L17,L54,L65)
  - [http/srv_mw/i18n/zh/README.md](file:///Users/z/rs/io/hio/http/srv_mw/i18n/zh/README.md#L17,L54,L65)
  - [http/srv_mw/src/trace.rs](file:///Users/z/rs/io/hio/http/srv_mw/src/trace.rs#L23-L29,L68-L80,L115)
- 证据：
  1. 下游仓库已在 `../hix`（`f357bd7`）将 `hio_api_core` 更名为 `hix`（`../hix/core/Cargo.toml:2`、`../hix/core/src/ip.rs:8`、`../hix/demo/src/api/todo.rs:108`），`#700` 已同步顶层文档与 `review.md` 并明确将 `http/srv_mw` 留归 R13。当前 [http/srv_mw/README.mdt](file:///Users/z/rs/io/hio/http/srv_mw/README.mdt#L54,L65) 与 [http/srv_mw/i18n/zh/README.md](file:///Users/z/rs/io/hio/http/srv_mw/i18n/zh/README.md#L54,L65) 仍写 `use hio_api_core::{Ext, Result};` 与 `hio_api_core::Extract`；
  2. `#650`（`03832b5`）落地后新增的默认响应压缩（`5932410`）在 `hio_srv` 的写出阶段对 `Body::Buf` 执行 `compress_body`，而 `TraceLogSvc::call` 在 `trace.rs:74-80` 直接取中间件返回时的 `resp.body_len()` 记录 `byte`（未包含内建写出压缩后的缩减，且在自定义栈 `CompressLayer::with_stack` 位于 `TraceLog` 外层时亦然；注：`CompressLayer::new` / `CompressLayer::with_cfg` 仅设置 `compress_override`，同样在写出阶段编码），流式与延迟头响应则经 `StreamDoneGuard` 记录压缩后的实际线上写出字节数；当前 `README.mdt:17`、`i18n/zh/README.md:17` 与 `trace.rs:23-29` 仅笼统写“response byte count / 响应字节数”，未区分缓冲体与流式体的统计时机及 `CompressLayer::with_stack` 推荐置于 `TraceLog` 内层的顺序。
- 影响：
  - 下游用户按 `hio_srv_mw` 文档复制 `use hio_api_core::{Ext, Result};` 将无法编译；
  - 开启默认响应压缩或 `CompressLayer::with_stack` 时，读者可能误解 `Body::Buf` 与 `Body::Stream` 在 `TraceLog` 中 `byte` 字段的口径差异。

## 目标
- `http/srv_mw/{README.mdt,i18n/zh/README.md}` 中不再残留 `hio_api_core`，且中英文源文档与 `trace.rs` 注释准确说明缓冲体与流式/延迟头响应在压缩场景下的 `byte` 口径及 `CompressLayer::with_stack` 层序（不引入缓冲响应堆分配回调）。

## 改法
- 修改 [http/srv_mw/README.mdt](file:///Users/z/rs/io/hio/http/srv_mw/README.mdt#L54,L65) 与 [http/srv_mw/i18n/zh/README.md](file:///Users/z/rs/io/http/srv_mw/i18n/zh/README.md#L54,L65)：将 `hio_api_core::{Ext, Result}` 改为 `hix::{Ext, Result}`，将 `hio_api_core::Extract` 改为 `hix::Extract`。
- 修改 [http/srv_mw/README.mdt](file:///Users/z/rs/io/hio/http/srv_mw/README.mdt#L17)、[http/srv_mw/i18n/zh/README.md](file:///Users/z/rs/io/hio/http/srv_mw/i18n/zh/README.md#L17) 与 [http/srv_mw/src/trace.rs](file:///Users/z/rs/io/hio/http/srv_mw/src/trace.rs#L23-L29)：写明对非流式缓冲响应，`TraceLog` 在中间件返回时按 `Response::body_len` 记录响应体长度（先于服务端内建压缩及 `CompressLayer::new`/`with_cfg` 的写出压缩；若使用自定义栈 `CompressLayer::with_stack` 且希望计入其对缓冲体的编码后长度，应将 `CompressLayer::with_stack` 置于 `TraceLog` 内层），而流式与延迟头响应延后至写完或中止后按实际线上字节记录。
- 遵循 `review.md` 与 `skill/doc.md`：只改 `README.mdt`、`i18n/zh/README.md` 与源码注释，不手改生成的 `http/srv_mw/README.md` 与 `i18n/en/README.md`（留待波末统一执行 `i18n-site` 与 `bun x mdt`）。

## 验收
- `rg -n "hio_api" http/srv_mw/README.mdt http/srv_mw/i18n/zh/README.md http/srv_mw/src http/srv_mw/examples` 返回 0 匹配。
- 核对 `http/srv_mw/{README.mdt,i18n/zh/README.md}` 无加粗、无表格、无具体数量表述，符合 `skill/doc.md`。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv_mw`

标签: docs, hix, trace_log, compress, r13

## 结论
- 将 `http/srv_mw/{README.mdt,i18n/zh/README.md}` 中残留的 `hio_api_core` 替换为 `hix`，并在两个源文档及 `http/srv_mw/src/trace.rs` 阐明缓冲响应与流式/延迟头响应在压缩管线及 `CompressLayer::with_stack` 层序下的 `byte` 统计口径。
- 验证：`rg -n "hio_api" http/srv_mw/README.mdt http/srv_mw/i18n/zh/README.md http/srv_mw/src http/srv_mw/examples` 返回 0 匹配，`./test.sh` 与全仓 clippy 通过，未手改生成文件。
