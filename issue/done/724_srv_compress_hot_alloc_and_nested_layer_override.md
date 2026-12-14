# 724 消除 content_type_skip 热路径堆分配、修正 drain_ready 批次边界并收敛嵌套 CompressLayer 优先级
优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L386-L403)（`StreamCoder::drain_ready`）
  - [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L552-L585)（`content_type_skip`）
  - [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L127-L168)（`CompressLayerSvc::call`、`apply_policy`、`apply_stack`）
- 证据：
  1. **热路径每次响应堆分配**：`content_type_skip` 第 561–566 行对每个含 `Content-Type` 的响应调用 `.to_ascii_lowercase()` 分配一个堆 `String`，仅为了与 4 个前缀（`image/`、`audio/`、`video/`、`font/`）和 6 个固定常量做 ASCII 不区分大小写比较；
  2. **`drain_ready` 超出 `stream_batch_max` 多拉一块**：在三协议流式压缩循环中，`rx.recv().await` 收到首块并 `coder.push` 后立刻调用 `coder.drain_ready(rx)`。当首块本身已达到或超过 `batch_max`（如 64 KiB >= 32 KiB）时，`drain_ready` 循环顶部未先检查 `if self.batch_full()`，仍会再调用一次 `rx.try_recv()` 并多送入一块后才判定 `batch_full()`；
  3. **嵌套 `CompressLayer` 外层覆盖内层路由配置**：当子路由通过 `Router::nest` 挂载局部 `CompressLayer::with_cfg(inner_cfg)` 而外层路由挂载全局 `CompressLayer::with_cfg(outer_cfg)`（或 `with_stack`）时，外层 `apply_policy` 在第 149 行无条件执行 `resp.set_compress_override(comp)`，直接覆盖内层更具体的路由策略（而 `disabled()` 却因走 `resp.no_compress()` 得以保留，语义分裂）。
- 影响：
  - 每个带 `Content-Type` 的响应在写出前多一次堆分配与释放；大块流式推送在首块已满批时额外多吃一块才 flush；子路由定制压缩参数在外层也挂有 `CompressLayer` 时静默失效。

## 目标
- `content_type_skip` 零堆分配；`StreamCoder::drain_ready` 严格在未满批时才继续 `try_recv`；内层路由的 `CompressLayer` 策略不被外层 `CompressLayer` 覆盖。

## 改法
- 在 [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L552-L585) 中将 `content_type_skip` 改为直接基于 `&str` 切片与 `eq_ignore_ascii_case` 比较（先以 `;` 分割并 `trim()`，用 `starts_with_ignore_ascii_case` 辅助函数检查前缀，用 `eq_ignore_ascii_case` 检查 `image/svg+xml` 与 `application/*` 列表），彻底移除 `.to_ascii_lowercase()` 堆分配。
- 在 [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L386-L403) 的 `StreamCoder::drain_ready` 循环顶部先检查 `if self.batch_full() { return Ok(true); }`，已满批则立即返回。
- 在 [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L143-L168) 中：
  - `apply_policy` 在 `resp.compress_override().is_some() || resp.is_no_compress()` 时直接保留内层已设策略不再覆写；
  - `apply_stack` 在 `resp.compress_override().is_some()` 时同样保留内层显式覆盖（注：仅在内层明确挂了 `CompressLayer` 时 `compress` 字段才为 `Some`）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 回归测试：
  1. 大小写混合 `Content-Type: TEXT/PLAIN; charset=utf-8` 与 `IMAGE/PNG`、`Image/Svg+Xml` 的判定单测；
  2. 首块 `>= stream_batch_max` 且通道另有待取块时 `drain_ready` 不多拉取下一块；
  3. 内层 `CompressLayer::with_cfg(min_len = 64)` 嵌套在外层 `CompressLayer::with_cfg(min_len = 8192)` 内时，256 字节响应按内层 `min_len = 64` 生效压缩。

标签: http, srv, compress, perf, layer, r11

## 甄别结论

**成立（P2）**。已核对：`content_type_skip` 对每个带 `Content-Type` 的响应 `.to_ascii_lowercase()` 分配一个 `String`；`drain_ready` 只在 `push` 之后才检查 `batch_full()`，首块已达批仍会多拉一块；`apply_policy` 无条件 `set_compress_override`，外层 `CompressLayer` 会覆盖内层更具体路由的策略（而 `disabled()` 因走 `no_compress` 得以保留，语义分裂）。

改法补充：`content_type_skip` 用 `eq_ignore_ascii_case` 与一个 `starts_with_ignore_ascii_case` 小助手，先按 `;` 切分并 `trim`，全程零分配；`drain_ready` 循环顶部先判 `batch_full()`；嵌套覆盖保留内层显式设置（`compress_override().is_some() || is_no_compress()` 时不再覆写）。第 3 条落在 `compress_layer.rs`，与 #721 同一文件，由同一条 lane 处理。

## 完成情况（item 3，本 lane）

- `http/srv/src/compress_layer.rs`
  - `apply_policy`：若响应已有 `compress_override()` 或 `is_no_compress()`，外层直接保留内层策略，不再 `set_compress_override`。
  - `apply_stack`：同样在 `compress_override().is_some()` 时提前返回，保留内层显式策略。
- `http/srv/tests/compress_layer.rs`：新增 `nested_layer_keeps_the_inner_min_len`（内层 `min_len = 64`、外层 `min_len = 8192`，256 字节响应按内层压缩，断言 `Content-Encoding: zstd`）。
- item 1（`content_type_skip` 零分配）与 item 2（`drain_ready` 批边界）属于 `compress.rs` 的另一 lane，本文件暂留 `issue/ing`。

验证命令：
- `cargo +nightly fmt -p hio_srv`
- `cargo +nightly clippy -p hio_srv --test compress_layer --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo test -p hio_srv --all-features`

## 完成情况

本 lane 只处理第 1、2 条（第 3 条嵌套 `CompressLayer` 覆盖由另一 lane 在 `compress_layer.rs` 处理）。

- 第 1 条：`content_type_skip` 去掉 `.to_ascii_lowercase()` 堆分配，直接对 `;` 前的 `&str` 用 `eq_ignore_ascii_case` 比较，并新增零分配助手 `starts_with_ignore_ascii_case`（按字节比较，避免非 ASCII 类型切到字符边界）；前缀与精确列表提为 `SKIP_PREFIX_LI` / `SKIP_MIME_LI` 常量。
- 第 2 条：`StreamCoder::drain_ready` 在循环顶部先判 `batch_full()`，首块已满批时立即返回，不再多拉一块。
- 测试（`http/srv/tests/unit/compress.rs`）：`content_type_skip_ignores_ascii_case`（`TEXT/PLAIN; charset=utf-8`、`IMAGE/PNG`、`Image/Svg+Xml` 等）、`drain_ready_stops_at_a_full_batch`（满批不多拉、未满批继续收、空通道返回 false）。
- 验证：`cargo +nightly fmt -p hio_srv`；`cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths`；`cargo test -p hio_srv --all-features`（全部通过）。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
