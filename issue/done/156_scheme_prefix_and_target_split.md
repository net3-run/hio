# 156 下沉 scheme 前缀检测与 H1 target 切分

优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：`http/srv/src/h1/mod.rs:381-389`（`strip_scheme`）、
  `http/req/src/auth.rs:303-319`（`scheme_of`）、
  `http/req/src/client/redirect.rs:101-108`（absolute 前缀判断）、
  `http/srv/src/h1/scan.rs:382-392`（`absolute_target`）与
  `http/srv/src/h1/mod.rs:353-379`（`target_span_li`）
- 证据：`http://` / `https://` 的大小写不敏感前缀检测有三份实现；
  `absolute_target` 与 `target_span_li` 各自执行一遍「先切 `?`、再
  `strip_scheme`、再按首个 `/` 分 authority/path」的同一流程，118 的 query
  覆盖修复正是两处流程漂移导致。
- 影响：URL/target 切分规则重复，新增 form 或调整 query/scheme 边界时容易只改
  一处；客户端与服务端对同一 URL 的判断可能不一致。

## 目标
- `http://` / `https://` 前缀长度只在 `hio_http_base` 判定一次；
  `hio_srv::h1` 的 absolute-form 校验与 path/query span 构建共用一份切分。

## 改法
- 在 `http/http_base/src/grammar.rs` 新增
  `pub fn scheme_prefix_len(raw: &[u8]) -> Option<usize>`，返回 7 或 8。
- `hio_req::auth::scheme_of` 用该函数映射 `Scheme`；
  `hio_req::client::redirect` 的 absolute 判断改为 `is_some()`。
- `hio_srv::h1` 删除 `strip_scheme`，新增
  `TargetParts { scheme_len, authority: Range<usize>, path: Range<usize>,
  query: Range<usize> }` 与 `target_parts(target) -> TargetParts`。
  `absolute_target` 只在 `scheme_len != 0` 时返回 authority/path 切片；
  `target_span_li` 直接用同一份 path/query 范围构建 span。
- 不保留旧 `strip_scheme` 别名或第二套切分函数。

## 验收
- `cargo +nightly clippy -p hio_http_base -p hio_req -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http_base -p hio_req -p hio_srv`
- 回归覆盖：大小写混合的 `HTTP://` / `HTTPS://`；origin-form、asterisk-form、
  authority-form、absolute-form；absolute-form 无 path、带 query、query 内含
  `?`/`/`/非 ASCII；`RequestHead::path()` 与 `query()` 的 span 与 118 修复前
  行为一致。
- `hio_http_base` 单测覆盖 7/8 字节前缀与非前缀；`hio_srv` 的
  `request_target_form_is_validated` 继续通过。

标签: refactor, http
