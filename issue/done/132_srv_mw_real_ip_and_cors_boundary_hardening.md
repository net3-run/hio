# 132 srv_mw 代理 IP 单值头与 CORS 重复 Origin 边界校验加固
优先级: P1
批次: R13
前置依赖: 无

## 现象
1. `http/srv_mw/src/real_ip.rs:143-155` 的 `parse_proxy_head` 对单值代理头 `CF-Connecting-IP` 与 `X-Real-IP`：
   - 仅用 `head.header(...)` 取第一条，若存在重复的 `CF-Connecting-IP`/`X-Real-IP` 请求头（例如客户端伪造了一条、下游代理追加了第二条而非覆盖），会静默信任第一条客户端伪造值。
   - 将单值头统一送入 `parse_value`（`value.rsplit(',').next()?.trim()`），导致畸形单值头如 `X-Real-IP: garbage, 1.2.3.4` 被静默接受而不是拒绝。
2. `http/srv_mw/src/cors.rs:198` 的 `CorsSvc::call` 使用 `ctx.header("origin")` 仅取第一条 `Origin` 头；若外部客户端发送重复 `Origin` 头，会静默忽略后续头而不拒绝。

## 目标
在外部 HTTP 中间件不可信边界消除重复头与单值头逗号分割导致的歧义与潜在绕过。

## 改法
1. 在 `http/srv_mw/src/real_ip.rs`：
   - 新增单值头提取辅助：用 `head.header_all(name)` 检查，若出现 0 次返回未命中，若出现 1 次则直接 `parse_addr(val.trim())`（不按逗号切分），若出现 >= 2 次则直接判定畸形返回 `None`（不向低优先级头回退）。
   - 仅 `X-Forwarded-For` 走 `header_all("x-forwarded-for").last()` + `parse_value` 逗号尾部解析。
2. 在 `http/srv_mw/src/cors.rs`：
   - 用 `ctx.head().header_all("origin")` 读取：仅当恰好存在 1 条非空 `Origin` 时才参与匹配；存在多条 `Origin` 头时视为非法（`origin = None`，不回显 `Access-Control-Allow-Origin`）。

## 验收
- 在 `http/srv_mw/tests/` 补充重复 `CF-Connecting-IP`/`X-Real-IP`、含逗号 `X-Real-IP` 与重复 `Origin` 的边界测试。
- `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_srv_mw` 通过。

标签: security, cors, real-ip, boundary-check

## 结论

- 结论: VALID
- 提交: 0fddbae（cherry-pick 自 5f6cd22，保留 -x 来源）
- 门禁结果:
  - `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_srv_mw`：通过（12 passed, 0 skipped）
- 对原始判断的修正: 无。单值头改为 `header_all` 计数：0 次不命中、1 次整值 `parse_addr` 不按逗号切分、>=2 次直接判为畸形；仅 `X-Forwarded-For` 保留逗号尾部解析。CORS 仅在恰好一条非空 `Origin` 时回显。已补重复头与含逗号单值头回归测试。
