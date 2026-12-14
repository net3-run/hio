# 112 请求总超时转换为纳秒时截断

优先级: P1
批次: R11
前置依赖: 无
同 crate: 与 113 共用 `http/req/src/client`，由同一代理顺序完成

## 甄别结论
- 成立：`http/req/src/client/mod.rs` 的 `Client::execute` 用 `dur.as_nanos() as u64` 把总超时换算成纳秒，超过 `u64::MAX` 时静默截断。
- 触发成立：`Duration::new(18_446_744_073, 709_551_616)` 正好是 2^64 纳秒，转换后为 0，`deadline` 等于当前时钟，`remain` 立即报 `Timeout`。
- 对照成立：`http/req/src/pool/mod.rs` 的 `PoolCfg::idle_timeout_ns` 已用 `u128` 比较后饱和到 `u64::MAX`，两处语义不一致。
- 更正：`request.rs` 的 `timeout` / `read_timeout` 只保存 `Duration`，真正的截断点只有 `client/mod.rs` 一处；`builder.rs` 同理。

## 目标
- 总预算随 `Duration` 单调不减，超过时钟范围时截止时间饱和到 `u64::MAX`。
- 零超时仍立即失败，重定向继续共用同一绝对预算。

## 改法
- 在 `hio_req` 内抽出一个 crate 内共用的 `const fn ns_saturating(Duration) -> u64`：`as_nanos()` 超过 `u64::MAX` 时返回 `u64::MAX`。
- `PoolCfg::idle_timeout_ns` 与 `Client::execute` 共用该函数。
- `execute` 保留 `saturating_add` 与跨跳共享的绝对截止时间。

## 验收
- 在 mock 客户端分别通过 `ClientBuilder::with_timeout` 与单次 `RequestBuilder::timeout` 设置 `Duration::new(18_446_744_073, 709_551_616)`，正常响应成功。
- 零超时仍立即返回 `Timeout`；重定向链继续共用同一预算。
- 运行 `./test.sh -p hio_req -p hio_srv` 与 `bun tool/sliceCheck.js`。

标签: hio_req, timeout
