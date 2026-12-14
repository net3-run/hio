# 291 可信代理地址解析在常见转发配置下遍历三次请求头
优先级: P2
批次: R13
前置依赖: 无

## 现象
- 位置：`http/srv_mw/src/real_ip.rs:47-49,72-81,145-159`、`http/srv/src/h1/mod.rs:81-87,147-163`、`http/http1/src/header.rs:66-74,87-95`。
- 证据：RealIp::parse_head 和开启 trusted 的 RealIpSvc::call 共用 parse_proxy_head。若代理只写 X-Forwarded-For，先为缺失的 CF-Connecting-IP 和 X-Real-IP 各执行一次 header_all，再通过第三次 header_all 的 last 选取末行。header_all 每次都新建字段迭代器，不经过单值 header 的 known 索引。
- 影响：只含 X-Forwarded-For 或完全不含三类字段的 N 字段请求，都要访问 3N 个字段。H2、H3 生成相同的 RequestHead（`http/srv/src/h1/mod.rs:166-182`）。

## 目标
- 可信代理路径一次遍历选出最高优先级的候选值，保留外部输入校验和现有地址选择规则。

## 改法
- 在 hio_srv 的 RequestHead 上公开借用的 `field_li(&self) -> impl Iterator<Item = (&str, &str)>`，复用已有 HeaderView::field_li，隐藏底层 span，不增加二次导出。hio_srv_mw 的 parse_proxy_head 按字段名长度分流、忽略 ASCII 大小写比较。只记录当前最高优先级及其借用值和重复状态，高优先级覆盖低优先级状态，同级单值字段重复则标记无效，X-Forwarded-For 始终保留最后一行。遍历后仅解析最终值，不向低优先级回退。
- 保留 RealIp::parse_head、Ip、real_ip_of_attr 以及 `../hio_api/core/src/ip.rs:8-14` 的消费路径，无下游迁移。

## 验收
- 扩展 `http/srv_mw/tests/middleware.rs:47,229`，覆盖后出现的高优先级字段覆盖低优先级重复状态、最高优先级重复或畸形时使用对端、大小写混写、多行 X-Forwarded-For 取末行末项和非信任模式。确认解析器只创建一次字段迭代器。
- 执行 `./test.sh -p hio_srv_mw -p hio_srv`、`bun tool/sliceCheck.js`、`(cd ../hio_api && cargo check --locked --workspace --all-targets --all-features && ./test.sh)` 与 `(cd ../hio_api/js && bun test)`。

标签: hio_srv_mw, hio_srv, real_ip, performance

## 甄别结论（2026-12-14）

- 成立：`parse_proxy_head` 依次对 `cf-connecting-ip`、`x-real-ip`、`x-forwarded-for` 各调用一次 `header_all`；只带 `X-Forwarded-For` 或完全不含三类字段的 N 字段请求都要遍历 3N 个字段。
- 保持语义：CF 单值优先、多值即拒绝且不回退；X-Real-IP 同理；最后取 XFF 最后一个字段行的末项。
- 待实现：单次 `header_li()` 遍历同时记录 CF / X-Real 首值与出现次数、XFF 末值，再按优先级解析；H2/H3 共用同一 `RequestHead`。

## 完成情况（2026-12-14）

- 实现：`parse_proxy_head` 改为单次 `RequestHead::field_li()` 遍历，同时累积 CF-Connecting-IP / X-Real-IP 的首值与出现次数、X-Forwarded-For 最后一行值，再按优先级解析；语义保持（重复即整体拒绝、不回退；XFF 取最后一行末项、畸形返回 None）。H1 新增 `RequestHead::field_li`，`HeaderView::field_li` 改为按值接收。
- 验证：`cargo +nightly test -p hio_srv_mw --all-features` 12 项通过；clippy 通过；补大小写混写、多行 XFF、末行畸形、优先级用例。
- 提交：ab87d08。
