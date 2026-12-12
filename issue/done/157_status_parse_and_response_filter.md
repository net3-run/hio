# 157 复用状态码解析与响应字段过滤

优先级: P3
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h1/scan.rs:92-111`（手写状态码解析）、
  `http/http_base/src/grammar.rs:335-345`（`parse_status_code`）、
  `http/srv/src/h2/head.rs:162-170` 与 `http/srv/src/h3/write.rs:127-135`
  （响应字段 lower + validate + drop）
- 证据：客户端状态行逐个数字累加并检查 `100..=599`，与共享
  `parse_status_code` 完全重复；HTTP/2 与 HTTP/3 响应编码各写一遍
  `lower_field_name` + `response_field_ok` + `h2_field_str_err` +
  `drop_invalid_field` 的五行过滤。
- 影响：状态码范围或响应字段过滤规则改动时需要同步三处，容易漏改。

## 目标
- 状态码解析复用 `hio_http_base::grammar::parse_status_code`；HTTP/2 与
  HTTP/3 的响应字段过滤收敛为 `hio_srv` 内一个 helper。

## 改法
- `http/req/src/h1/scan.rs` 的 `start_line` 用
  `parse_status_code(&line[9..12]).ok_or(ReqError::InvalidStatus)?`，保留
  `HTTP/1.`、空格与 reason 的格式检查。
- 在 `http/srv/src/http.rs` 新增
  `pub(crate) fn keep_response_field<'a>(name: &'a str, val: &'a str) -> Option<Cow<'a, str>>`：
  小写化后调用 `response_field_ok`；被拒时仅对语法错误调用
  `drop_invalid_field`；返回可编码的小写名。
- `http/srv/src/h2/head.rs` 与 `http/srv/src/h3/write.rs` 的过滤循环改用该
  helper，删除重复五行。

## 验收
- `cargo +nightly clippy -p hio_http_base -p hio_req -p hio_h2 -p hio_h3 -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http_base -p hio_req -p hio_h2 -p hio_h3 -p hio_srv`
- 回归覆盖：状态码 100、599 接受，99、600、非数字与短行拒绝；H2/H3 响应中
  大写头名小写化、`content-length`/hop-by-hop 静默丢弃、非法 token/控制字符
  记录并丢空、`set-cookie` 多值保持独立。
- `hio_srv` 的 H2/H3 编码测试与 `hio_req` 的状态行测试保持通过。

标签: refactor, http
