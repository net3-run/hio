# 713 修复 hio_req 关闭 compress 特性切片时的死代码与测试未门控编译失败
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/req/src/client/request.rs](file:///Users/z/rs/io/hio/http/req/src/client/request.rs#L488-L521)
  - [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs#L23)
  - [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs#L174-L222)
  - [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs#L262-L276)
  - [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs#L843-L853)
  - [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs#L2637-L2902)
- 证据：
  - `http/req/Cargo.toml:43` 中 `hio_compress` 为可选依赖（`compress = ["dep:hio_compress"]`），未加入 `[dev-dependencies]`。
  - `http/req/src/client/request.rs:490` 的 `const RANGE: &str = "range";` 未加 `#[cfg(feature = "compress")]`，而其全部引用（498 行与 520 行）均位于 `#[cfg(feature = "compress")]` 内部；在 `tool/sliceCheck.js:231,327` 执行 `cargo clippy -p hio_req --no-default-features --lib -- -D dead_code -D unused_imports` 时会因 `RANGE` 未使用报错。
  - `http/req/tests/client.rs:23` 的 `use hio_compress::{...};`、174-222 行的编码辅助函数、262-276 行（`route`）与 843-853 行（`serve_h2`）的压缩路由分支、以及 2638-2902 行的压缩回归测试均缺少 `#[cfg(feature = "compress")]`，导致 `--no-default-features --all-targets` 无法通过编译（同文件 `tls` 与 `json` 均已用 `#[cfg(feature = ...)]` 门控）。
- 影响：`hio_req` 的 `--no-default-features` 切片检查（`tool/sliceCheck.js`）与禁用 `compress` 时的目标编译/测试均失败。

## 目标
- `hio_req` 在 `--no-default-features`（不启用 `compress`）下通过 `lib` 与全部测试目标的严格 clippy 切片检查及单元测试。

## 改法
- 在 [http/req/src/client/request.rs](file:///Users/z/rs/io/hio/http/req/src/client/request.rs#L488-L490) 为 `const RANGE: &str = "range";` 加上 `#[cfg(feature = "compress")]`。
- 在 [http/req/tests/client.rs](file:///Users/z/rs/io/hio/http/req/tests/client.rs) 为 `use hio_compress::...`、第 174-222 行的编码辅助函数、第 262-276 行（`route()`）与第 843-853 行（`serve_h2()`）的压缩路由分支，以及第 2638-2902 行的压缩回归测试加上 `#[cfg(feature = "compress")]`。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_req --no-default-features --all-targets -- -D warnings -W clippy::absolute_paths`
- `cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo test -p hio_req --no-default-features` 与 `./test.sh -p hio_req`
- `bun tool/sliceCheck.js`

标签: http, req, feature, slice, r11

## 甄别结论

**部分成立（P1）**。`const RANGE` 已在提交 `92fcb17` 之后补上 `#[cfg(feature = "compress")]`（协调者本轮修掉），本单只剩余测试侧门控：`http/req/tests/client.rs` 的 `use hio_compress::...`、编码辅助函数、`route()` / `serve_h2()` 里的压缩分支与压缩回归测试都缺 `#[cfg(feature = "compress")]`，在 `--no-default-features --all-targets` 下无法编译。

改法补充：不需要给 `hio_compress` 加 `[dev-dependencies]`（加进去会让压缩依赖在无压缩切片里也参与编译，反而掩盖门控问题），只做 `#[cfg(feature = "compress")]` 门控；`ACCEPT_ENCODING` 常量在无该特性时仍被 `head_spec` 使用，切勿一起门控。

## 完成情况

- `http/req/src/client/request.rs`：`const RANGE` 已由协调者在 `92fcb17` 之后加好 `#[cfg(feature = "compress")]`，本单无需再改；`ACCEPT_ENCODING` 保持不加门控（`head_spec` 仍在使用）。
- `http/req/tests/client.rs`：为 `use hio_compress::{...}`、`encode`、`compress_plain`、`coded`、`zstd_big_window`、`coded_route` 的压缩分支、`read_stream` 及 6 个压缩回归测试补齐 `#[cfg(feature = "compress")]`；把原先散落在 `route()` / `serve_h2()` 的压缩分支收敛到 `coded_route(method, path)`，其 `#[cfg(not(feature = "compress"))]` 版本返回 `None`，因此非压缩切片下无死代码；`response_enc` 由通用的 `response_enc_li` 取代（不依赖压缩类型，故不门控）。
- 未给 `hio_compress` 添加 `[dev-dependencies]`。
- 新增测试（同时服务于 712）：`h1_merges_repeated_content_encoding_fields`、`h2_merges_repeated_content_encoding_fields`。

验证命令（实际运行）：
- `cargo +nightly fmt -p hio_req`
- `cargo +nightly clippy -p hio_req --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo +nightly clippy -p hio_req --no-default-features --all-targets -- -D warnings -W clippy::absolute_paths`（通过，`header_all` 已随 compress 门控以消除 `dead_code`）
- `cargo test -p hio_req --all-features`
- `cargo test -p hio_req --no-default-features --no-run`
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
