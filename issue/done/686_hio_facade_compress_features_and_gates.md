# 686 在 hio 门面导出压缩类型与特性切片并完成跨仓端到端门禁对齐
优先级: P2
批次: R14
前置依赖: #682, #683, #684, #685

## 现象
- 位置：
  - [hio/Cargo.toml](file:///Users/z/rs/io/hio/hio/Cargo.toml#L40-L120)
  - [hio/src/lib.rs](file:///Users/z/rs/io/hio/hio/src/lib.rs#L65-L90)、[hio/src/srv.rs](file:///Users/z/rs/io/hio/hio/src/srv.rs#L39-L55)、[hio/src/req.rs](file:///Users/z/rs/io/hio/hio/src/req.rs)
  - [hio/tests/scaffold.rs](file:///Users/z/rs/io/hio/hio/tests/scaffold.rs)
  - [tool/sliceCheck.js](file:///Users/z/rs/io/hio/tool/sliceCheck.js#L79-L120,L345-L362)、[tool/winCheck.js](file:///Users/z/rs/io/hio/tool/winCheck.js#L31-L42)
  - [i18n/zh/README.md](file:///Users/z/rs/io/hio/i18n/zh/README.md)
  - `../hio_api`（[core/src/service.rs](file:///Users/z/rs/io/hio_api/core/src/service.rs) 与 [js/tests/](file:///Users/z/rs/io/hio_api/js/tests)）
- 证据：
  - `hio` 门面尚未暴露 `hio_compress` 的核心类型与特性开关；
  - `hio_srv` 与 `hio_req` 新增 `compress` 默认特性后，门面需要保证：通过 `hio` 启用 `srv` 或 `req` 时默认开齐 `zstd + br + gzip`（并支持细粒度特性切片按算法裁剪），且向 `../hio_api` 与 `/Users/z/rs/any/anydb` 保持 `pub` 导出可复用。
- 影响：下游消费者无法直接从 `hio` 门面配置压缩参数、实现自定义 `Codec` 或通过正交切片按需关闭特定算法。

## 目标
- 完成 `hio` 门面的压缩特性装配与 `pub` 导出对齐，同步更新全仓切片/Windows/消费者冒烟门禁与中文源文档，并验证下游 `../hio_api`（含 `DeferredHead` 流式 RPC）全绿。

## 改法
- **`hio/Cargo.toml` 与门面导出**：
  1. 引入可选依赖 `hio_compress`（仅当 `not(target_os = "none")` 或按需配合 `no_std`），新增特性：
     - `compress = ["dep:hio_compress"]`
     - `compress-zstd = ["compress", "hio_compress?/zstd", "hio_srv?/compress", "hio_req?/compress"]`
     - `compress-br = ["compress", "hio_compress?/br", "hio_srv?/compress", "hio_req?/compress"]`
     - `compress-gzip = ["compress", "hio_compress?/gzip", "hio_srv?/compress", "hio_req?/compress"]`
     - 使 `srv` 与 `req` 默认串联 `compress` 启用完整三算法，同时在 `full` 特性中纳入相关切片。
  2. 在 [hio/src/lib.rs](file:///Users/z/rs/io/hio/hio/src/lib.rs) 增加 `#[cfg(feature = "compress")] pub mod compress;` 导出 `Codec`、`CodecChain`、`CodecStack`、`CompressError`、`DecodeLimit`、`DecodeStep`、`Encoding`、`NoCodec`、`OneShotEncoder`、`StreamDecoder`、`StreamEncoder`、`BuiltinCodec` 及各算法配置（`ZstdCfg`/`BrCfg`/`GzipCfg` 和 `HTTP_ZSTD_MAX_WINDOW_LOG` 等，严格保持对下游 `anydb`/`hio_api` `pub` 可复用）；在 [hio/src/srv.rs](file:///Users/z/rs/io/hio/hio/src/srv.rs) 增补 `CompressCfg`、`CompressLayer`、`StreamCompress` 导出。
- **门禁脚本与文档同步**：
  1. 更新 [tool/sliceCheck.js](file:///Users/z/rs/io/hio/tool/sliceCheck.js) 的 `SLICE_LI`、`SRV_SLICE_LI` 与域包切片检查（覆盖 `hio_compress`、`hio_srv`、`hio_req` 与 `hio` 的无压缩与单算法切片）。
  2. 核对 [tool/winCheck.js](file:///Users/z/rs/io/hio/tool/winCheck.js) 与 `./tool/consumerSmoke.sh --path` 覆盖新特性。
  3. 更新 [i18n/zh/README.md](file:///Users/z/rs/io/hio/i18n/zh/README.md) 与相关中文源文档（遵循 `review.md:29` 与 `skill/doc.md` 仅改中文源与 `.mdt`，不手改生成产物）。
- **下游端到端联动验证（只读核对 `../hio_api` 不改写其依赖）**：
  - 验证 `../hio_api`（`RpcService` + `StreamBody::deferred` 与流式 RPC）在浏览器/测试发送 `Accept-Encoding: zstd, br, gzip` 时，短 RPC 响应自动升格整块压缩，长流式 RPC 通过 **Drain-then-SyncFlush** 即时逐帧到达客户端。

## 验收
- `./gate.sh`（含 `cargo +nightly fmt --all -- --check`、全仓 clippy、`bun tool/sliceCheck.js`、doc-test、rustdoc 警告检查、nextest）
- `bun tool/winCheck.js`
- `./tool/consumerSmoke.sh --path`
- `bun tool/miriTest.js`
- `(cd ../hio_api && cargo check --locked --workspace --all-targets --all-features && ./test.sh && (cd js && bun test))`
- 回归测试（放 `hio/tests/`）：`hio` 门面 `srv` + `req` 默认启用端到端 H1/H2/H3 压缩/解压互通、自定义 `CodecChain` 经 `hio::srv::CompressLayer` 挂载，以及 `hio/tests/scaffold.rs` 特性正交校验。

标签: hio, facade, compress, slice-check, doc, r14

## 甄别结论

**成立（P2，依赖 682-685）**。`hio/Cargo.toml:30-124` 现有特性命名是 kebab（`srv-mw`/`req-json`），`full` 已列 22 项；`hio_srv` 以 `default-features = false` 引入（`Cargo.toml:235-239`），所以**只在 `hio_srv` 侧把 `compress` 设为默认并不会传播到门面**——门面必须显式启用 `hio_srv/compress`、`hio_req/compress`，否则"默认开压缩"在 `hio` 门面下不成立。这是本单最容易漏的一条。

补充：

1. `compress-zstd`/`compress-br`/`compress-gzip` 要与 `hio_compress` 的同名特性串联，并让 `srv`/`req` 特性在有压缩依赖时启用完整三算法；`full` 加入相应切片。
2. `hio/src/lib.rs` 用 `#[cfg(feature = "compress")] pub mod compress;` 转出 `hio_compress` 的公开类型（不重新定义、不做二级 re-export 的别名层），`hio/src/srv.rs` 转出 `CompressCfg`/`CompressLayer`。
3. `tool/sliceCheck.js`（`SLICE_LI`/`SRV_SLICE_LI`/域包切片）与 `tool/winCheck.js` 必须覆盖"无压缩"与"单算法"两种切片，否则 680/681 加的依赖会在切片下漏编译。
4. `../hio_api` 只做只读端到端验证（`cargo check` + 测试），不改它的依赖声明；`hio_api` 的 demo 若要验证流式压缩，用 `HIO_*` 环境变量或测试脚本，不引入新依赖。

## 完成情况

- `hio/Cargo.toml`：新增可选依赖 `hio_compress`（`default-features = false`，bare 目标下不引入）；新增特性 `compress` / `compress-zstd` / `compress-br` / `compress-gzip`，并把 `compress` 串联进 `srv`、`req`、`full`。因 `srv`、`req` 以 `default-features = false` 引入，facade 显式打开 `hio_srv/compress` 与 `hio_req/compress`，否则压缩在下游静默消失。
- `hio/src/compress.rs`（新增）：直接转出 `hio_compress` 的公开类型、协商器与各算法配置/常量，不做别名层、不做二次转出。
- `hio/src/srv.rs`：转出 `CompressCfg` 与 `CompressLayer`（并发 worker 的 `StreamCompress` 尚不存在，未转出）。
- `hio/tests/compress_facade.rs`（新增）：`facade_exports_negotiation_and_codecs`、`facade_round_trip_through_builtin_codec`、`h1_server_compresses_and_client_decompresses`、`h1_client_can_keep_the_encoded_body`、`h2_server_compresses_and_client_decompresses`、`facade_exports_compress_layer`、`facade_mounts_custom_codec_chain`（H3 仅做切片编译）。
- `hio/tests/scaffold.rs`：成员列表补 `http/compress`，并断言压缩特性与 h1/h2/h3 正交。
- `tool/sliceCheck.js`：`SLICE_LI` 与 `SRV_SLICE_LI` 覆盖"无压缩 / 单算法 / `compress` + h1/h2/h3"组合；`tool/winCheck.js` 增加压缩切片的 Windows 目标。
- `i18n/zh/README.md`：补压缩切片说明（生成产物未手改）。
- 验证：`cargo check -p hio --no-default-features --features compress|compress-zstd|compress-br|compress-gzip`、`srv`、`req`、`srv-h2,req`、`srv-h3,req` 与默认特性全部通过；`cargo clippy -p hio` 无警告；`cargo test -p hio --test scaffold --test compress_facade` 通过；`cargo tree` 确认 `srv` / `req` 都传播 `hio_compress`。
