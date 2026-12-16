# 721 修复 CompressLayer::with_stack 与 DeferredHead 组合时的截断丢体、过早标记编码与取消泄漏
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/src/compress_layer.rs#L169-L195,L215-L274)（`apply_stack`、`encode_stream`）
  - [http/srv/src/body.rs](file:///Users/z/rs/io/hio/http/srv/src/body.rs#L59-L87,L149-L161,L285-L313)（`buffer_until_release`、`DeferredHead`、`ChunkTx`）
  - [http/srv/src/write.rs](file:///Users/z/rs/io/hio/http/srv/src/write.rs#L177-L221)、[http/srv/src/h2/stream.rs](file:///Users/z/rs/io/hio/http/srv/src/h2/stream.rs#L152-L175)、[http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs#L117-L142)
- 证据：
  1. **短流升格竞态截断丢体**：`encode_stream` 通过 `spawn_local` 启动异步转发任务消费 `inner_rx` 并写入新通道 `tx`，却将原 `head: Rc<DeferredHead>` 与 `deferred = true` 原样透传给写出管线。当上游生产者（如 `../hix/core/src/service.rs` 中的 `RpcService` 批量短调用）先 `tx.send(chunk).await` 再 drop `ChunkTx`（未显式调 `write_head` 或释放后立即 drop）时，`deferred.tx_cnt()` 立刻归零，`buffer_until_release` 立即退出，随后三协议写出路径进入 `if deferred.tx_cnt() == 0` 分支，只非阻塞调用 `rx.try_recv()` 抽干已到字节后就按 `Content-Length` 升格发出。此时 `encode_stream` 的 `spawn_local` 尚未把 `inner_rx` 中的数据编码送入 `tx`，导致 `rx.try_recv()` 为空，服务端直接写出 `Content-Length: 0` 并丢弃全部响应体；
  2. **延迟头释出前过早调用 `mark_encoded`**：`apply_stack` 在第 169 行、第 189 行先于 `DeferredHead` 释放执行 `response_eligible` 并写入 `Content-Encoding` 与弱化 `ETag`。若生产者随后通过 `ChunkTx::set_status(204/304/206)` 或 `ChunkTx::header("content-type", "image/png")` / `("content-encoding", ...)` 修改头部，响应会错误携带自定义 `Content-Encoding` 甚至产生双编码头或对 `204/304` 非法编码；
  3. **连接取消时转发任务与 `inner_rx` 泄漏**：`encode_stream` 第 232 行仅 `await inner_rx.recv()`，未监听 `head.close_notified()`。当客户端断开或重置流导致写出端丢弃 `StreamBody::rx` 时，转发任务永久阻塞在 `inner_rx.recv()` 上持有 `inner_rx`，使上游 `ChunkTx::is_closed()` 始终返回 `false`、`ChunkTx::release_head()` 仍返回 `true`，在生产者发满通道前或仅轮询 `is_closed()` 时无法感知关闭并释放任务。
- 影响：
  - 使用 `CompressLayer::with_stack` 挂载自定义 `CodecStack` 的服务（含 `hix::RpcService` 等 `Response::stream_deferred` 调用方）在短流完成路径会静默截断丢弃响应体，在延迟状态切换路径产生非法 HTTP 响应，在连接中止路径泄漏本地任务与通道接收端。

## 目标
- `CompressLayer::with_stack` 包装 `Body::Stream` 与 `Response::stream_deferred` 时：短流升格绝不丢弃任何已发送块；编码头仅在最终状态/头部确定可压缩时写入；写出端取消时转发任务立刻退出并释放 `inner_rx`。

## 改法
- 在 [http/srv/src/body.rs](file:///Users/z/rs/io/hio/http/srv/src/body.rs#L149-L161) 为 `DeferredHead` 提供仅供 crate 内部转发守卫使用的计数守卫（封装 `tx_inc` / `tx_dec`，在转发任务结束或 drop 时递减 `tx_cnt`）以及在 `encode_stream` 退出时立即 `drop(inner_rx)`：
  1. **消除短流截断竞态**：当 `body.deferred` 为 `true` 时，在 `encode_stream` 内部先运行 `buffer_until_release(&head, &mut inner_rx, &mut pending_li, || head.close_notified())` 等待上游释放头或全部上游 `ChunkTx` 离开（通过 `tx_cnt == 1` 或保留独立上游计数判断），同时由转发守卫维持写出端看到的 `deferred.tx_cnt() >= 1` 直到转发任务把编码后的完整数据（含 `finish()` 尾块）全部送入 `tx` 并关闭 `tx`；随后守卫释放使 `tx_cnt` 归零并唤醒写出端，写出端的 `rx.try_recv()` 必然能无遗漏取到所有已编码块。
  2. **延迟决定自定义编码头**：在 `apply_stack` 中对 `body.deferred == true` 不提前调用 `mark_encoded`；若 `encode_stream` 在 `DeferredHead` 释放后基于合并后的最终 `status` 与 `header_li` 判定仍符合 `response_eligible`（且未带 `no-transform` / 已有 `Content-Encoding` / 不可压缩媒体类型等），通过 `head.push_header("content-encoding", encoding.as_token())` 写入编码头，并由写出端在 `deferred.apply` 后检查若头已含 `content-encoding` 则同步弱化强 `ETag` 与补全 `Vary`（否则原样透传 `pending_li` 与 `inner_rx` 而不编码）。
  3. **取消安全**：在 `encode_stream` 的转发循环中用 `select(head.close_notified(), inner_rx.recv()).await` 监听取消信号，一旦 `head.close_notified()` 就绪立即退出任务并释放 `inner_rx` 与编码器。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 在 [http/srv/tests/compress_layer.rs](file:///Users/z/rs/io/hio/http/srv/tests/compress_layer.rs) 新增回归测试：
  1. `Response::stream_deferred` 先 `tx.send(payload).await` 再直接 drop `tx`（不调 `write_head`）以及 `tx.send().await` 后 `tx.write_head().await` 并立即 drop `tx`，验证客户端收到的 `Content-Length` 与解压后明文完整无截断；
  2. `Response::stream_deferred` 在 `tx.set_status(StatusCode::NO_CONTENT)` 或 `tx.header("content-type", "image/png")` 后释放头，验证不携带 `Content-Encoding` 且响应体未被编码；
  3. 客户端在中途关闭连接后，验证生产者的 `ChunkTx::is_closed()` 变为 `true` 且 `ChunkTx::closed()` 立即完成。

标签: http, srv, compress_layer, deferred_head, cancellation, r11

## 甄别结论

**成立（P1），但第 2、3 条改法需修订**。已核对：
- 截断竞态：`encode_stream` 把 `inner_rx` 移入 `spawn_local` 转发任务、只把新通道的 `rx` 交回写出端，而 `DeferredHead` 的 `tx_cnt` 统计的是生产者 `ChunkTx`，与转发任务无关；生产者发送后立刻 drop，写出端 `buffer_until_release` 提前结束并走 `tx_cnt() == 0` 升格分支，`try_recv()` 取不到尚未编码的字节，直接写出 `Content-Length: 0`。
- 取消泄漏：转发任务只 `await inner_rx.recv()`，不监听 `head.close_notified()`。
- 过早标记：`apply_stack` 在 `DeferredHead` 释放前就 `mark_encoded`，生产者随后 `set_status(204/304)` 或改 `content-type: image/png` 会得到非法/错误编码头。

改法修订：issue 里"转发守卫 + 释放后补写编码头 + 写出端按最终头决定"这套方案需要跨越 `DeferredHead` 的释放时序，风险与控制面都不划算。采用更简单且可证明正确的形态：
- **延迟头体不编码**：`apply_stack` 遇到 `deferred == true` 的 `Body::Stream` 时直接 `resp.no_compress()` 原样透传（不写 `Content-Encoding`、不写 `Vary`、不弱化 `ETag`），把"自定义编码只作用于缓冲体与非延迟流式体"作为明确契约写进 `README.mdt` 与中文源。这样截断、过早标记两个缺陷同时消失，且不会出现"编了码却没有字段"的非法响应。
- **取消安全**：`encode_stream` 的转发循环改为 `select(head.close_notified(), inner_rx.recv()).await`，`close_notified` 就绪即退出并释放 `inner_rx` 与编码器。
- 该形态下无需改动 `body.rs`；测试改为断言"延迟头 + 自定义栈不编码、无 `Content-Encoding`"，以及"客户端中途断开后生产者 `ChunkTx::is_closed()` 变真"。

## 完成情况

按甄别结论的修订形态实现：延迟头自定义栈体完全不编码。

- `http/srv/src/compress_layer.rs`
  - `apply_stack`：先 `take_body`，若为 `Body::Stream` 且 `is_deferred()`，放回 body 并直接 `no_compress()` 返回；不写 `Content-Encoding`、不写 `Vary`、不弱化 `ETag`。因此短流升格截断与过早 `mark_encoded` 两个缺陷同时消失。
  - `encode_stream`：转发循环改为 `select(watch.close_notified(), inner_rx.recv())`，并在每次等待前检查 `watch.is_closed()`（`close_notified` 为边沿触发）；关闭即返回，释放 `inner_rx` 与编码器。
  - 模块文档补充延迟头保持 identity 的契约。
- `http/srv/tests/compress_layer.rs`：`/defer` 断言改为不编码；新增 `deferred_stream_keeps_every_chunk_as_identity`（先 send 后直接 drop，以及 send + write_head 后立即 drop，断言精确 `Content-Length: 1024` 且明文完整）、`deferred_stream_skips_compression_for_late_headers`（`204` 与 `content-type: image/png` 均无 `Content-Encoding`）、`custom_stream_releases_inner_rx_on_client_abort`（客户端断开后生产者 `send` 失败且 `ChunkTx::closed()` 完成）。
- 文档：`README.mdt` 与 `i18n/zh/README.md` 增加延迟头原样透传的说明。
- 未改动 `body.rs`。

验证命令：
- `cargo +nightly fmt -p hio_srv`
- `cargo +nightly clippy -p hio_srv --test compress_layer --all-features -- -D warnings -W clippy::absolute_paths`
- `cargo test -p hio_srv --all-features`（全部通过）
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
