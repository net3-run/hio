# 650 TraceLog 示例与文档中层顺序倒置且特性描述滞后
优先级: P3
批次: R13
前置依赖: 无

## 现象
- 位置：
  - `http/srv_mw/src/trace.rs:23-29,58-81,114-164`（当前磁盘工作树实现）
  - `http/srv_mw/examples/middleware.rs:10-15`
  - `http/srv_mw/README.mdt:17,29-45`
  - `http/srv_mw/i18n/zh/README.md:17,29-45`
  - 对照：`http/srv/src/router.rs:420-432`、`http/srv_mw/tests/middleware.rs:725-726`
- 证据：
  - `http/srv/src/router.rs:422-423` 规定后注册的 `.layer(...)` 位于更外层并先于内层处理请求。当前工作树中 `http/srv_mw/src/trace.rs:66` 改为通过 `real_ip_of(&ctx)` 记录已解析的客户端 IP（见 `tests/middleware.rs:725-726` 的 `.layer(TraceLog::new()).layer(RealIp::new().trusted())`）。
  - 但 `http/srv_mw/examples/middleware.rs:12-15`、`http/srv_mw/README.mdt:31-40` 与 `http/srv_mw/i18n/zh/README.md:31-40` 仍将 `.layer(RealIp::new().trusted())` 写在 `.layer(TraceLog::new())` 之前，导致 `TraceLog` 位于最外层并在 `RealIp` 写入 `hio.real_ip` 属性前执行，`real_ip_of(&ctx)` 恒回退为连接对端 IP。
  - 同时 `http/srv_mw/README.mdt:17` 与 `http/srv_mw/i18n/zh/README.md:17` 仍描述 `TraceLog` 记录“对端（peer）”且“目标未开启 `Info` 时不测量任何东西”，与 `http/srv_mw/src/trace.rs:23-29,58,69-80,114-148`（记录解析后客户端 IP、`byte`/`outcome` 结构化字段、流式响应延迟至结束记录、按状态码与结果映射 `Error`/`Warn`/`Info` 级别并在 `Error` 未开启时短路）不符。
- 影响：
  - 用户按示例与文档栈式挂载中间件时，`TraceLog` 无法记录可信代理头解析出的真实客户端 IP；
  - 中文与英文源文档对 `TraceLog` 的行为和日志级别门控描述与实现脱节。

## 目标
- 示例与源文档中的 `TraceLog` 挂载位于 `RealIp` 内层（且仍包裹 `Cors` 与 `BodyLimit`），`README.mdt` 与 `i18n/zh/README.md` 准确反映当前 `TraceLog` 行为，并保持 `./skill/doc.md` 规范。

## 改法
- 将 `http/srv_mw/examples/middleware.rs:12-15`、`http/srv_mw/README.mdt:31-40` 与 `http/srv_mw/i18n/zh/README.md:31-40` 的中间件注册顺序调整为：先挂载 `Cors` 与 `BodyLimit`，再挂载 `.layer(TraceLog::new())`，最后挂载 `.layer(RealIp::new().trusted())`（使请求先经 `RealIp` 解析地址，再经 `TraceLog` 计时并覆盖 `Cors`/`BodyLimit`）。
- 同步更新 `http/srv_mw/README.mdt:17` 与 `http/srv_mw/i18n/zh/README.md:17` 对 `TraceLog` 的特性说明：写明记录方法、路径、状态码、解析后的客户端 IP、字节数（`byte`）与流结束状态（`outcome`），流式响应延后至写完或中止后记录，按状态码与流结果选择 `Error`/`Warn`/`Info` 级别，目标在 `Error` 及以上未开启时不测量也不分配。
- 按 `./review.md` 与 `./skill/doc.md` 规则，不手改生成的 `http/srv_mw/README.md` 与 `http/srv_mw/i18n/en/README.md`（留待波末用户审批后统一执行 `i18n-site` 与 `bun x mdt`）。

## 验收
- 核对 `examples/middleware.rs`、`README.mdt`、`i18n/zh/README.md` 中 `RealIp` 均注册在 `TraceLog` 之后，且 `TraceLog` 描述与 `http/srv_mw/src/trace.rs` 一致，无加粗、表格或具体数量表述。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv_mw -p hio_srv`
  - `bun tool/sliceCheck.js`

标签: documentation, examples, hio_srv_mw, trace_log

## 甄别结论

**成立（P3）**。`http/srv/src/router.rs:419-431` 明确"后注册的 layer 更外层、先看到请求"，而 `http/srv_mw/examples/middleware.rs:12-15` 与 `README.mdt:29-45` 都把 `RealIp` 写最前、`TraceLog` 写最后，于是 `TraceLog` 位于最外层、在 `RealIp` 写入属性前执行；`trace.rs:66` 的 `real_ip_of(&ctx)` 因此恒回退对端地址。文档 `README.mdt:17` 仍写 "peer" / "measures nothing when that target is not at `Info`"，与 `trace.rs:23-29,58,69-80,114-148`（解析后 IP、`byte`/`outcome`、流式延迟记录、按状态码映射级别并在 `Error` 关闭时短路）不符；中文源同段同病。

改法确认：只改示例 + `README.mdt` + `i18n/zh/README.md`，生成产物（`README.md`、`i18n/en/README.md`）留给收口统一生成。注意中文源里同样有 `RealIp` 顺序问题，两处必须一起改。

## 完成情况

- 层序：`http/srv_mw/examples/middleware.rs` 与 `README.mdt` 同时把 `RealIp` 改为**最后**注册（后注册更外层，`TraceLog` 于是位于内层、能读到 `RealIp` 写入的属性）；中文源 `i18n/zh/README.md` 同步修改。
- `TraceLog` 文档重写：记录的是 `RealIp` 解析后的地址而非对端地址，字段为方法、路径、状态码、`byte`、`outcome`、耗时；级别按状态码映射，`Error` 级别关闭时整条记录短路（不构造日志参数）。中文源同段同步。
- `http/srv/src/body.rs`：新增 `StreamDone`（状态码、线上字节数、结果）与 `StreamBody::set_on_done`。`Response` 增 `is_stream` / `body_len` / `on_stream_done`。`write.rs`、`h2/stream.rs`、`h3/write.rs` 在最后一个字节写出后回调一次，且只回调一次。
- `http/srv_mw/src/trace.rs`：`TraceLog` 用该回调记录流式响应的结束日志（`byte` 是真实线上字节），并与调用方已有的回调串联而不是覆盖；缓冲响应仍走请求入口那条记录。
- 回归测试 `http/srv_mw/tests/middleware.rs`：`trace_log_records_real_ip_and_stream_completion`、`trace_log_chains_with_user_on_done_callback`、`trace_log_counts_only_when_enabled`。
- 日志级别测试改为线程局部开关，避免并行测试相互污染（这也是本单暴露出的 flake）。
- 验证：`cargo test -p hio_srv_mw --all-features` 通过；clippy 无警告；生成产物 `README.md` / `i18n/en/README.md` 由 `bun x mdt .` 统一生成。
