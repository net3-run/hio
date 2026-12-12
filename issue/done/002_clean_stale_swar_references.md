# 002 清理 `#117` 切换 Fearless SIMD 后残留的 SWAR 文案

优先级: P3
批次: R0
前置依赖: 无

## 甄别结论

有效。`http/http_base/src/swar.rs` 已不存在，控制字符与字段值扫描由
`http/http_base/src/simd.rs` 的运行时向量分发实现；但包描述、模块注释、测试
注释、文档与审查清单仍声称 SWAR。原 issue 漏掉了根 `README.md`、根
`i18n/zh/README.md`、根 `i18n/en/README.md` 与 `CHANGELOG.md` 的未发布条目。

## 现象
- 位置：`http/http1/Cargo.toml:4`、`http/http1/src/lib.rs:4`、
  `http/req/tests/h1.rs:1,155`、`http/srv/i18n/zh/README.md:9`、
  `http/srv/i18n/en/README.md:9`、`README.md:49`、`i18n/zh/README.md:39`、
  `i18n/en/README.md:49`、`CHANGELOG.md:51`、`review.md:96`
- 证据：
  - `#117` 删除了 `http/http_base/src/swar.rs`，改为基于 `fearless_simd` 的
    `simd.rs`；全仓已不存在 SWAR 扫描实现。
  - 上述位置仍把控制字节与字段值扫描描述为 SWAR；其中 `http/http1` 只复用
    `hio_http_base` 的扫描器，并不自己实现扫描。
- 影响：包元数据、模块注释、用户文档与审查清单同实际 SIMD 架构漂移；外部读者
  会按 SWAR 的 8 字节字宽理解实现与性能边界。

## 目标
- 把源码、测试、包描述、中文/英文文档与审查清单中的 SWAR 表述改为共享 SIMD
  扫描，或在不拥有扫描器时直接去掉扫描实现的归属描述。

## 改法
- `http/http1/Cargo.toml:4` 的 `description` 改为
  `Shared HTTP/1.1 byte-level framing for hio: field grammar, read window and chunked decoder`。
- `http/http1/src/lib.rs:4` 把 `a SWAR control-byte scanner` 改为
  `a vectorized control-byte scanner shared with the client and server`，并保持
  “扫描器来自 `hio_http_base`”的语义。
- `http/req/tests/h1.rs:1` 与 `:155` 的 SWAR 改为 SIMD。
- `http/srv/i18n/zh/README.md:9` 的 `SWAR 扫描` 改为 `SIMD 扫描`；
  `http/srv/i18n/en/README.md:9` 同步为 `SIMD scanning`。
- 根 `i18n/zh/README.md:39` 与 `i18n/en/README.md:49` 的 SWAR 改为 SIMD；
  根 `README.md` 由 `README.mdt` include `i18n/en/README.md` 生成，改完源文件后
  运行 `bun x mdt` 重新生成。
- `review.md:96` 的 `http1 SWAR 扫描` 改为 `http1 SIMD 扫描`。
- `CHANGELOG.md:51` 是未发布条目，把 SWAR 改为 SIMD；已发布历史条目不动。
- 其他语言的 `i18n/*/README.md` 是翻译产物，本次不逐个手改，留待下一次
  `i18n-site` 运行。

## 验收
- `cargo +nightly clippy -p hio_http1 -p hio_req -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http1 -p hio_req -p hio_srv`
- `rg -n SWAR` 在源码、测试、`Cargo.toml`、`review.md`、根与 srv 的
  `i18n/{zh,en}`、根 `README.md`、`http/srv/README.md` 与 `CHANGELOG.md` 中结果
  为零；`issue/` 下的历史 issue 与已发布 CHANGELOG 条目不计。

标签: docs, cleanup, http

## 结论

已清理：源码、测试、`Cargo.toml`、根与 srv 的中英文文档、`review.md` 与未发布
`CHANGELOG` 不再出现 SWAR；根 `README.md` 已由 `bun x mdt` 重新生成。其他语言的
翻译产物留待下一次 `i18n-site` 运行。
