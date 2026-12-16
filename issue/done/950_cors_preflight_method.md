# 950 CORS 将空值、重复或非法方法字段误判为预检
优先级: P1
批次: R13
前置依赖: 无

## 现象
- 位置：`http/srv_mw/src/cors.rs:223-238` 检查 Origin 必须单一且非空，但对 Access-Control-Request-Method 只查 `is_some()`。经 `http/srv/src/ctx.rs:211-213`、`http/srv/src/h1/mod.rs:147-154`、`http/http1/src/header.rs:78-82` 只返回第一个值，既不判断是否为方法 token，也不检测第二行。命中后直接执行 `http/srv_mw/src/cors.rs:198-209`。
- 证据：沿用 `http/srv_mw/tests/middleware.rs:452-469` 的 OPTIONS 路由与 Echo 策略。macOS arm64 本地路径独立消费者使用 `hio_test_http::run_once`，单一 Origin 配合缺失方法字段时实测 200；方法字段为空、单行 `PUT, GET`、分两行 `PUT` 和 `GET` 均返回 204 和 Access-Control-Allow-Methods，与合法单行 PUT 相同。#490 处理了重复 Origin 和通配策略，未覆盖上述方法字段。
- 影响：畸形方法声明被当作有效预检提前结束，原有 OPTIONS 路由收到的请求与预期不符。此处只涉及服务分发，未据此推断浏览器会授予跨域权限。

## 目标
- 只有满足既有来源条件且请求方法字段恰好出现一次、值为非空方法 token 的 OPTIONS 才由预检分支应答。

## 改法
- OPTIONS 路径用 `ctx.head().field_li()` 单次遍历同时记录 Origin 与 Access-Control-Request-Method 的唯一值，重复时使预检失效。用 `hio_http_base::grammar::is_token`（`http/http_base/src/grammar.rs:91`）验证方法值。与既有重复 Origin 处理一致，不满足条件时交给普通路由，不附加预检专有字段。非 OPTIONS 保持 #490 的通配快路径。
- `http/srv/src/h1/mod.rs:181-182` 返回字段名和已去空白的字段值。按 ASCII 忽略大小写匹配字段名，混合大小写的同名行同样计入重复判定。方法字段无效时仍保留普通路由对合法单一 Origin 的响应策略。

## 验收
- 扩展 `http/srv_mw/tests/middleware.rs`，确认空值、逗号列表、重复同值及异值均得到路由正文和 200，不带允许方法、允许请求头与缓存时长字段。单一 PUT 保持 204，重复 Origin 与普通 GET 的行为不变。
- 运行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_srv_mw -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_srv_mw -p hio_srv`、`bun tool/sliceCheck.js`。确认本地依赖后执行 `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps && cargo check --locked --workspace --all-targets --all-features && ./test.sh && bun test test/e2e/e2e.test.js)`。

标签: hio_srv_mw, cors, preflight

## 结论
- 同一次扫描检查 `Origin` 和预检方法字段，方法必须恰好出现一次且满足 `is_token`。畸形声明交给普通路由处理，保留单一合法来源的普通响应策略。
- 空值、逗号列表、混合大小写的重复字段及合法预检均已覆盖。验收所列格式检查和定向 clippy 通过，`./test.sh -p hio_srv_mw -p hio_srv` 通过 179 项。
