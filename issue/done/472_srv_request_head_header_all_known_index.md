# 472 RequestHead::header_all 绕过 known 索引导致全头字段重复扫描
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：`http/srv/src/h1/mod.rs:147-163`（`RequestHead::header_all`）、`http/srv/src/h1/scan.rs:32-48,70-83`（`KNOWN_FIELD_CNT` 与 `known_field`）、`http/srv/src/server.rs:689`（`apply_expect`）
- 证据：
  - `RequestHead` 在 `HeadScan` 与 `HeadBuild` 单次扫描时已为 `host`、`cookie`、`origin`、`expect`、`content-length`、`connection`、`transfer-encoding` 记录了首现位置索引 `known: [Option<u32>; KNOWN_FIELD_CNT]`，`RequestHead::header`（`http/srv/src/h1/mod.rs:147-155`）利用该索引实现 O(1) 查找。
  - 然而 `RequestHead::header_all`（`http/srv/src/h1/mod.rs:158-163`）直接调用 `self.view().header_all(name)`，完全绕过 `self.known`，每次均从第 0 个字段起全量线性扫描 `self.field_li`。
  - 全部已知调用点均落在热路径：
    1. `http/srv/src/server.rs:689` 的 `apply_expect` 在每条 HTTP/1.1 请求必经路径调用 `head.header_all("expect")`，即使 `known[EXPECT]` 为 `None` 仍遍历全部 N 个请求头。
    2. `http/srv_mw/src/cors.rs:206` 对每次 CORS 请求调用 `ctx.head().header_all("origin")`。
    3. `../hio_api/cookie/src/cookie.rs:485` 对每次鉴权请求调用 `.header_all("cookie")`。
- 影响：包含 N 个请求头的正常 HTTP/1.1 请求（以及 CORS / Cookie 中间件请求）在字段缺失或位于头尾位置时被迫额外执行 O(N) 次字符串大小写比较与 span 解码。

## 目标
- `RequestHead::header_all` 对 `known_field` 命中的字段在缺失时 O(1) 返回空迭代器、存在时从首现索引处起扫，同时保持全部 `pub` 签名与语义不变。

## 改法
- 在 `http/srv/src/h1/mod.rs:158-163` 的 `RequestHead::header_all` 中先调用 `known_field(name.as_bytes())` 计算起始切片偏移 `start`：命中 `Some((idx, _))` 时若 `self.known[idx]` 为 `None` 则取 `self.field_li.len()`（构造空切片视图），为 `Some(first)` 则取 `first as usize`；未命中 `known_field` 时取 `0`。随后用 `&self.field_li[start..]` 构造 `HeaderView` 并调用 `.header_all(name)`。

## 验收
- 在 `http/srv/tests/unit/known_field.rs` 补充测试，验证对含多字段的 `RequestHead`：缺失的已知字段（如 `expect`/`origin`/`cookie`）和位于首/中/尾的重复已知字段通过 `header_all` 返回与全量扫描完全一致的结果，且缺失时无匹配遍历。
- 执行：
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv -p hio_srv_mw`
  - `(cd ../hio_api && cargo check --locked --workspace --all-targets --all-features)`

标签: hio_srv, performance, header, known_field

## 甄别结论

核对成立：`header_all` 直接 `view().header_all`，未使用 `known` 索引；`known_field` 与索引已存在。

## 完成情况

已修复：`RequestHead::header_all` 使用 `known` 首现索引决定扫描起点，已知字段缺失时对空切片扫描，O(1) 返回空。

改动文件：

- `http/srv/src/h1/mod.rs`：`header_all` 先 `known_field(name)`；命中时取 `known[idx]` 作为起点，缺失则取 `field_li.len()`（空切片），未命中取 0；用 `HeaderView::new(raw, &field_li[start..])` 构造后缀视图后调用 `header_all`。签名与语义不变。
- `http/srv/tests/unit/known_field.rs`：新增重复已知字段位于首/中/尾、缺失已知字段、大小写变体三组测试，逐一与全量扫描结果对比。

验证：

- `cargo test -p hio_srv -p hio_srv_mw --all-features`：全部通过。
- `cargo clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无警告。

风险：`start` 依赖 `known` 索引与 `field_li` 一致（构建器与扫描器都只记录首现位置），越界不会发生。
