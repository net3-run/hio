# 801 补齐 TraceLog 与压缩管线及异常流结局的集成回归测试
优先级: P2
批次: R13
前置依赖: 无

## 现象
- 位置：
  - [http/srv_mw/tests/middleware.rs](file:///Users/z/rs/io/hio/http/srv_mw/tests/middleware.rs#L20-L58,L691-L793)
  - 对照：[http/srv_mw/src/trace.rs](file:///Users/z/rs/io/hio/http/srv_mw/src/trace.rs#L68-L80,L131-L164)
- 证据：
  - `TestLogger`（`middleware.rs:20-58`）仅采集 `LOG_CNT`/`LOG_MSG`/`LOG_LVL`/`LOG_BYTE`，未采集结构化 kv `outcome`；
  - `middleware.rs:691-793` 的 `TraceLog` 测试仅覆盖 `200` 缓冲响应、`201` 正常完成的 `stream_deferred`（未开启压缩）及普通流回调串联；
  - 在 `#650`（`03832b5`）与 HTTP 压缩管线（`5932410` / `#723`）落地后，缺少针对以下路径的回归验证：
    1. `TraceLog` + `RealIp` + `Cors` + 服务端压缩启用时的 `Body::Stream`（含 `stream_deferred` 短流升格），验证压缩后 `byte` 字段统计与 `Vary: Origin, accept-encoding`、`Content-Encoding` 合并语义；
    2. `StreamOutcome::Aborted`（`write_response` 前丢弃响应流或流式写出挂起时取消任务，日志级别应为 `Warn` 且 `outcome = "aborted"`）与 `StreamOutcome::IoErr`（写出失败，日志级别应为 `Error` 且 `outcome = "io_err"`），以及 `4xx` (`Warn`) / `5xx` (`Error`) 状态码映射。
- 影响：
  - `hio_srv` 压缩管线、延迟头升格或 `StreamDoneGuard` 变动时，`hio_srv_mw` 侧无法自动发现 `TraceLog` 的字节计数、日志级别或 `outcome` 字段回归。

## 目标
- `http/srv_mw/tests/middleware.rs` 完整覆盖 `TraceLog` 与 `Cors`/`RealIp`/压缩/延迟头组合行为及 `Completed`/`Aborted`/`IoErr`/`4xx`/`5xx` 分级和 `outcome` kv 输出。

## 改法
- 在 [http/srv_mw/tests/middleware.rs](file:///Users/z/rs/io/hio/http/srv_mw/tests/middleware.rs#L20-L77) 为 `TestLogger` 增加线程局部 `LOG_OUTCOME: RefCell<Option<String>>`（从 `record.key_values().get(Key::from_str("outcome"))` 读取）。
- 在 [http/srv_mw/tests/middleware.rs](file:///Users/z/rs/io/hio/http/srv_mw/tests/middleware.rs#L793) 后新增集成测试：
  1. **压缩流与组合顺序**：使用 `MockDriver` + `hio_srv::Server`（默认 `SrvCfg::new()` 启用压缩）与 `Router` 挂载 `.layer(Cors::new().with_origin(CorsOrigin::Echo)).layer(TraceLog::new()).layer(RealIp::new().trusted())`，请求带 `Accept-Encoding: zstd`、`Origin` 与 `X-Real-IP` 访问流式及 `stream_deferred` 端点（负载须 `>= 512` 字节且可压缩以达到默认 `CompressCfg::min_len` 阈值，使默认压缩开启并触发 `Vary` 与 `Content-Encoding: zstd`），断言 `LOG_BYTE == Some(resp.body.len() as u64)`（压缩后线上长度）、`Vary` 含 `Origin` 与 `accept-encoding`、`Content-Encoding: zstd` 且日志包含解析后的客户端 IP；
  2. **异常流结局与级别映射**：
     - `IoErr`：通过客户端在流式响应写出阶段 `drop` 连接使服务端写操作返回 `IoError`，断言 `LOG_LVL == Some(Level::Error)` 且 `LOG_OUTCOME == Some("io_err")`（注：HTTP/1.1 下连接任务 `.detach()` 且 `write_stream_body` 不监听对端关闭，客户端 `drop` 仅触发 `IoErr` 而不会触发 `Aborted`）；
     - `Aborted`：通过外层测试 `Layer` 在 `write_response` 前直接丢弃 `TraceLog` 返回的 `Response::stream` 触发 `DoneHook::drop`（`http/srv/src/body.rs:381-391`）（注意 HTTP/1.1 下连接任务已被 `.detach()`，drop server task 不会取消已接受连接），断言 `LOG_LVL == Some(Level::Warn)`、`LOG_OUTCOME == Some("aborted")` 且 `LOG_BYTE == Some(0)`；
     - 状态码映射：覆盖 `404`（`Level::Warn`）与 `500`（`Level::Error`）。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv_mw -p hio_srv`
- 新增测试全部通过，且可区分并稳定命中 `Completed`、`Aborted`/`IoErr` 与 `4xx`/`5xx` 级别分支。

标签: test, trace_log, compress, cors, r13

## 结论
- 在 `http/srv_mw/tests/middleware.rs` 为 `TestLogger` 补充 `LOG_OUTCOME` 采集与 `hio_srv_mw::trace` 目标过滤，新增 `Cors` + `TraceLog` + `RealIp` 压缩流（含 `stream_deferred`）、外层 `Layer` 丢弃流触发 `Aborted`、客户端断开触发 `IoErr` 及 `404`/`500` 状态码映射回归测试。
- 验证：`./test.sh`（含 `hio_srv_mw`、`hio_srv` 共 176 passed）与全仓 clippy 全部通过。
