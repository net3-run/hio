# 153 下沉 H1 头字段文本访问与查找到 hio_http1

优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h1/head.rs:106-146`、`http/srv/src/h1/mod.rs:141-172`、
  `http/srv/src/h1/mod.rs:94-127`（method/target/path/query 文本）
- 证据：客户端的 `Head::header` / `header_all` 与服务端的
  `RequestHead::header` / `header_all` 各写一遍 span 查找，并各自重复
  `HeaderSpan::name_unchecked` / `value_unchecked` 与 `Span::text_unchecked`
  的 `unsafe` 块（两端合计 8 处）。两端的 `header_all` 函数体形态一致。
- 影响：同一份「span 必须来自本 head 的 raw 且已通过 UTF-8 校验」不变量被复制到
  两个 crate；字段查找规则或安全注释变更时容易漂移，`unsafe` 审计面扩大。

## 目标
- 头字段的文本访问与大小写不敏感查找只在 `hio_http1` 实现一次，客户端与服务端
  复用同一 `HeaderView`，两端不再出现直接 span `unsafe` 读取。

## 改法
- 新增 `http/http1/src/header.rs`：
  - `pub struct HeaderView<'a> { raw: &'a [u8], span_li: &'a [HeaderSpan] }`。
  - 构造 `unsafe fn new` 集中写清 span/raw 配对与 UTF-8 由扫描阶段保证的
    `// SAFETY:`。
  - 起始行 `text(span)` 重新做一次短串 UTF-8 校验，因此是安全方法：调用方即使
    传入外来 span 也只会 panic，不会触发 UB。
  - 字段文本只经 `field(idx)` / `field_li()` 暴露，索引在 `span_li` 内做边界检查；
    不接受调用方传入的 `HeaderSpan`，避免安全方法被伪造 span 击穿。
  - `header(name)` / `header_all(name)` 走 `field_li()`，不再各自写 `unsafe`。
- `hio_http1` 导出 `HeaderView`；`hio_req::h1::Head` 与
  `hio_srv::h1::RequestHead` 各加一个 `view()`，删除本地的 span `unsafe` 与
  两套 `header_all` 实现。服务端的已知字段槽位快路径保留，只把槽位值读取改为
  `field_li` 下标（`u32`），读取改为 `view.field(idx)`。

## 验收
- `cargo +nightly clippy -p hio_http1 -p hio_req -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http1 -p hio_req -p hio_srv`
- 新增 `http/http1/tests/header.rs`：起始行文本、大小写不敏感查找、重复字段顺序、
  空值、越界索引。
- `hio_http1` 不再新增 `unsafe` 之外的重复实现；`hio_req` / `hio_srv` 的
  `head.rs` / `h1/mod.rs` 中 span 文本读取只经 `HeaderView`。
- 现有 `header` / `header_all` / 请求行访问测试保持通过；大小写不敏感、
  重复字段按序返回、空值等行为不变。

标签: refactor, http
