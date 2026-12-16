# 484 HTTP/3 请求头与响应头消除多轮字段扫描并统一校验 content-length

优先级: P2
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `http/h3/src/head.rs:92-140`（`RequestHead::from_field`）
  - `http/h3/src/head.rs:215-284`（`check_request_parts`、`has_authority`）
  - `http/h3/src/head.rs:319-399`（`ResponseHead::validate`、`response_from_field`、`check_response_field`）
  - `http/h3/src/conn/client.rs:221-242`（`H3ResponseReader::recv_head_inner`）
- 证据：
  - `RequestHead::from_field`（`http/h3/src/head.rs:102-123`）先遍历一遍 `field_li` 分离伪头并构造 `header_li`，随后 `check_request_parts`（第 125 行、第 223-237 行）对 `header_li` 做第二轮遍历（重复检查 `starts_with(b":")`、校验字段语法/连接字段并解析 `content-length`），最后 `has_authority`（第 267 行、第 279-284 行）对 `header_li` 做第三轮遍历寻找非空 `host`。
  - `response_from_field`（`http/h3/src/head.rs:355-399`）的 `check_response_field` 已扫描过所有字段并检测了重复的 `content-length`（第 392-397 行），但未调用 `parse_decimal_u64` 校验其数字合法性（导致 `ResponseHead::validate` 与 `response_from_field` 会放行 `content-length: abc`）；同时 `H3ResponseReader::recv_head_inner`（`http/h3/src/conn/client.rs:232-238`）在 `response_from_field` 返回后再对 `header_li` 做第二轮线性查找以解析 `content-length`。
- 影响：HTTP/3 请求/响应热路径在已由 QPACK 产出的字段表上存在不必要的 2–3 轮扫描，且响应侧对非法 `content-length` 的拒绝推迟到了 `H3ResponseReader`（`1xx` 响应头与 `ResponseHead::validate` 漏检）。

## 目标
- `RequestHead::from_field` 与 `H3ResponseReader::recv_head_inner` 均在单次遍历内完成伪头分离、字段校验、`host`/`content-length` 提取，且 `response_from_field` / `ResponseHead::validate` 与客户端接收路径对 `content-length` 保持一致的语法校验。

## 改法
- 在 `http/h3/src/head.rs`：
  - 抽出共享的常规字段校验逻辑 `validate_regular_request_field(field: &HeaderField, content_length: &mut Option<u64>, has_host: &mut bool) -> Result<()>`，在 `RequestHead::from_field` 的单次循环中随常规字段推入直接完成 `validate_field`、`check_regular`、`content-length` 解析与非空 `host` 记录；`check_request_parts` 仅保留伪头与 `has_host` 的结构性校验供 `RequestHead::validate` 复用。
  - 在 `check_response_field` 中当 `field.name.as_slice() == b"content-length"` 时同步解析 `parse_decimal_u64(&field.value)` 并写入 `content_length: &mut Option<u64>`（非法则直接返回 `Err(Error::Head("invalid content-length"))`）；抽出 `pub(crate) fn response_parts_from_field(field_li: Vec<HeaderField>, max_header_cnt: usize) -> Result<(u16, Vec<HeaderField>, Option<u64>)>`，保留 `pub fn response_from_field` 对外签名不变（转发前者并丢弃第 3 元组项）。
- 在 `http/h3/src/conn/client.rs:221-242` 的 `H3ResponseReader::recv_head_inner` 改用 `response_parts_from_field` 并在非 `1xx` 分支直接使用返回的 `content_length`，删掉第 232-238 行的二次线性查找。

## 验收
- 在 `http/h3/tests/head.rs` 补充测试：验证 `ResponseHead::new(200).header("content-length", b"abc".to_vec()).validate()` 与 `response_from_field` 对非法 `content-length` 均返回 `Err(Error::Head(_))`；既有 `head.rs` 与 `e2e.rs` 测试全部通过。
- 执行：
  - `cargo +nightly clippy -p hio_h3 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_h3`

标签: hio_h3, head, performance, single-pass

## 甄别结论

核对成立：`check_response_field` 只查重复 `content-length`，不解析数字；`recv_head_inner` 事后二次线性查找。

## 完成情况

- `http/h3/src/head.rs`：
  - 新增 `validate_regular_request_field(field, content_length, has_host)`，一次完成 `validate_field`、`check_regular`、`content-length` 解析（含重复检查）与非空 `host` 记录。
  - `RequestHead::from_field` 在分离伪头的同一轮循环中调用上述函数，`check_request_parts` 只保留伪头结构校验并改收 `has_host: bool`（`has_authority` 同步改为读该标记）；`RequestHead::validate` 复用同一逐字段函数后再比对 `content_length`。
  - `check_response_field` 在检测重复 `content-length` 的同时解析十进制值，非法值直接返回 `Err(Error::Head("invalid content-length"))`；新增 `pub(crate) fn response_parts_from_field(..) -> Result<ResponseParts>`（`ResponseParts = (u16, Vec<HeaderField>, Option<u64>)`），`response_from_field` 保持原签名转发并丢弃第三项。
- `http/h3/src/conn/client.rs`：`H3ResponseReader::recv_head_inner` 改用 `response_parts_from_field`，非 `1xx` 分支直接使用返回的 `content_length`，删除事后线性查找与重复解析。
- 测试 `http/h3/tests/head.rs`：新增 `invalid_content_length_fails_both_response_paths`，覆盖 `abc`、`12x`、空值、`-1` 在 `response_from_field` 与 `ResponseHead::validate` 均返回 `Err(Error::Head(_))`，合法值正常通过。
- 文档：`http/h3/i18n/zh/README.md` 说明 `content-length` 在同一次扫描中解析。
- 验证：`cargo test -p hio_h3 --all-features` 全部通过；`cargo +nightly clippy -p hio_h3 --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警。
- 风险：响应侧现在会以 `H3_MESSAGE_ERROR`/头部错误提前拒绝非法 `content-length`（此前客户端延后到读取响应头时失败），属于收紧校验；请求侧错误优先级变为先报字段错误再报缺失伪头，类别仍为 `Error::Head`。未提交。
