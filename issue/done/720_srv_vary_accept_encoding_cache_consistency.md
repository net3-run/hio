# 720 修复 Vary: Accept-Encoding 发射时机以保证 HTTP 缓存一致性
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L219-L236)（`plan_response`）
  - [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L158-L196)（`apply_stack`）
  - [http/srv/tests/unit/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/unit/compress.rs#L243-L294)（`vary_follows_negotiation_not_eligibility`）
- 证据：
  - 提交 `4d87c9c` 将 `plan_response` 改为先执行 `let encoding = comp.accept?;`，再调用 `vary_accept_encoding(header_li)`，最后才检查 `if body_len.is_some_and(|len| len < cfg.min_len)`：
    1. 当响应满足压缩条件（`cfg.enabled && response_eligible(...)` 且 `body_len >= min_len` 或流式响应）但请求未携带 `Accept-Encoding`、仅带 `identity` 或仅带服务端不支持的编码（如 `deflate`）时，`comp.accept` 为 `None`，`plan_response` 在调用 `vary_accept_encoding` 之前提前返回 `None`，导致响应漏发 `Vary: accept-encoding`；
    2. 当 `body_len < cfg.min_len` 时，无论请求带何种 `Accept-Encoding` 都绝不会压缩，但只要 `comp.accept.is_some()`，`plan_response` 仍在第 231 行发出 `Vary: accept-encoding`，反而污染小响应的缓存键；
    3. `CompressLayer::with_stack` 在 [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L172-L195) 中，对可压缩响应在 `!accepted`（客户端未接受自定义编码）或 `encode_buf` 膨胀回退路径均直接返回 `resp.no_compress()` 且未补 `Vary: accept-encoding`。
- 影响：
  - 违反 RFC 9110 §12.5.5 与 RFC 9111 §4.1：若未带 `Accept-Encoding` 的客户端先访问同一可压缩资源，共享缓存（CDN/代理）会存入一条不含 `Vary: accept-encoding` 的明文响应并直接复用给随后携带 `Accept-Encoding: zstd` 的客户端（或覆盖既有带 `Vary` 的缓存条目），造成缓存一致性破坏与压缩失效。

## 目标
- 只要响应实际参与 `Accept-Encoding` 内容协商（`cfg.enabled`、`!cfg.pref_li.is_empty()`、`response_eligible(...)` 且非已知 `< min_len`），无论请求是否携带或命中服务端支持的编码，以及无论后续整块压缩是否因膨胀回退，均发出 `Vary: accept-encoding`；对 `disabled()`、`no_compress()`、`HEAD`、无体状态码、`206`、不可压缩媒体类型及 `< min_len` 响应保持不发送 `Vary: accept-encoding`。

## 改法
- 在 [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L219-L236) 的 `plan_response` 中调整判断顺序：
  1. 先判定 `!cfg.enabled || cfg.pref_li.is_empty() || body_len.is_some_and(|len| len < cfg.min_len) || !response_eligible(status, is_head, header_li, comp.no_compress)`，命中直接返回 `None`（不发 `Vary`）；
  2. 确认响应可进入编码选择后调用 `vary_accept_encoding(header_li)`；
  3. 最后返回 `comp.accept`。
- 在 [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L158-L196) 的 `apply_stack` 中：
  - 跳过 `Body::Empty` 与 `Body::Buf(buf)` 且 `buf.len() < cfg.min_len` 的情况（绝不压缩，不发 `Vary`）；
  - 其余满足 `cfg.enabled && !resp.is_no_compress() && response_eligible(...)` 的路径在判断 `accepted` 或 `encode_buf` 回退前调用 `vary_accept_encoding(resp.header_li_mut())`，确保自定义栈子树在未命中或回退明文时同样维持缓存键一致。
- 同步更新 [http/srv/tests/unit/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/unit/compress.rs#L243-L294) 并新增无 `Accept-Encoding` 请求及 `< min_len` 响应的 `Vary` 回归断言（覆盖 H1 集成测试）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 回归断言：
  1. 可压缩 `200 OK` 响应（`len >= min_len` 或 `Body::Stream`）在请求未带 `Accept-Encoding`、带 `Accept-Encoding: identity` 或 `Accept-Encoding: deflate` 时均返回 `Vary: accept-encoding`；
  2. `len < min_len`、`image/png`、`no_compress()` 与 `CompressCfg::disabled()` 即使请求带 `Accept-Encoding: zstd` 也不发射 `Vary: accept-encoding`；
  3. `CompressLayer::with_stack` 下客户端不带自定义编码请求大响应时仍返回 `Vary: accept-encoding`。

标签: http, srv, compress, vary, cache, r11

## 甄别结论

**成立但改法需修订（P1）**。`plan_response` 目前先 `let encoding = comp.accept?` 再补 `Vary`：请求未带 `Accept-Encoding`（或只带 `deflate`/`identity`）时大响应不补 `Vary`，而 `< min_len` 的小响应当请求带了任意支持编码时反而补 `Vary` —— 两个方向都不对。正确的判据是"该响应是否真的进入了内容协商"，与请求是否命中无关。

改法修订（按本单第 1 条的顺序，但要写清判据）：
1. 先判 `!cfg.enabled || cfg.pref_li.is_empty() || body_len.is_some_and(|len| len < cfg.min_len) || !response_eligible(...)`，命中直接 `None` 且不写 `Vary`；
2. 再 `vary_accept_encoding(header_li)`（此时无论 `comp.accept` 是否为 `None` 都要写：这个响应是可编码表示，缓存必须按 `Accept-Encoding` 分键）；
3. 最后返回 `comp.accept`。
`CompressLayer::with_stack`（`apply_stack`）同样在"可压缩且达到 `min_len`"之后、`accepted` 判定之前补 `Vary`；`disabled()`、`no_compress()`、`HEAD`、无体状态码、`206`、不可压缩媒体类型一律不写。注意：`mark_encoded` 仍自带 `Vary`，两条路径不可重复添加（`ensure_vary` 已幂等，保留即可）。

同时更新协调者上一轮写的 `http/srv/tests/unit/compress.rs::vary_follows_negotiation_not_eligibility`：`accept == None` 但达到 `min_len` 的大响应现在必须带 `Vary`。

## 完成情况

- `compress.rs::plan_response` 调整判定顺序：先排除 `!cfg.enabled`、空 `pref_li`、已知 `body_len < min_len`、`response_eligible` 失败，然后调用 `vary_accept_encoding`，最后返回 `comp.accept`。因此可编码响应即使请求未带 `Accept-Encoding`（或只带 `identity`/`deflate`）也会发 `Vary: accept-encoding`；< min_len、`image/png`、`no_compress`、`disabled()` 一律不发。`mark_encoded`/`ensure_vary` 仍幂等，不会重复追加。
- 测试：
  - `http/srv/tests/unit/compress.rs`：改写 `vary_follows_negotiation_not_eligibility`；新增 `vary_covers_requests_without_a_supported_coding`、`no_vary_outside_negotiation`。
  - `http/srv/tests/compress.rs`：新增 `h1_vary_tracks_negotiation_not_the_request`（无 AE 的大响应无 `content-encoding` 但有 `Vary`；小响应带 `zstd` 无 `Vary`）。
- 验证：`cargo +nightly fmt -p hio_srv`；`cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths`；`cargo test -p hio_srv --all-features`（全部通过）。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
