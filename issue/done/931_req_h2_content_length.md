# 931 HTTP/2 客户端将短于声明长度的响应正常结束
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h2/head.rs:112-130` 仅调用 `http/http_base/src/grammar.rs:207-215` 的通用字段校验，未解析 Content-Length。接收状态 `http/req/src/h2/state.rs:38-65` 只记录是否允许正文和是否结束。初始头、尾部头（`http/req/src/h2/proto.rs:246-260,288-301`）及 DATA（`http/req/src/h2/proto.rs:89-111`）均未检查剩余长度。
- 证据：按调用链推演，GET 的最终响应头含 `:status: 200`、`content-length: 5`，随后收到携带三个字节且设置 END_STREAM 的 DATA。`http/h2/src/mux/conn.rs:322-339` 只扣连接流控额度并交给 ClientRole。客户端将三个字节入队并设置 end。`http/req/src/h2/stream.rs:81-103,108-119` 先返回三个字节，下一次返回 `Ok(None)`。即使最终响应头直接 END_STREAM，也会正常结束。
- 影响：调用者无法区分截断与完整响应。超过声明长度的 DATA 也会交给上层。问题位于 hio_req 的 ClientRole，anydb 自己的 GrpcRole 不经过此路径。

## 目标
- 对允许正文且声明长度的 H2 响应，只有去掉填充后的 DATA 字节总数等于声明值才可正常结束。

## 改法
- 在 build_head 现有循环中用 `hio_http_base::grammar::parse_decimal_u64`（`http/http_base/src/grammar.rs:315`）解析长度，拒绝非法、溢出与冲突值，将剩余额度保存在 RecvBuf，取走头部不影响计数。按 DATA 的有效范围长度在入队前做受检扣减，初始头、尾部头与 DATA 三种 END_STREAM 都检查额度。异常沿用当前流的 CODE_PROTOCOL 重置和连接额度回收。保留 HEAD、304 的表示长度语义，流控仍按包括填充在内的全帧载荷计费。
- 只在最终头落地时应用声明值，沿用 `http/req/src/h2/conn.rs:134,216` 与 `http/req/src/h2/proto.rs:290` 合成的 body_allowed。无正文响应不建立长度倒计时，已有非空 DATA 拒绝规则不变。头部直接结束而长度不符时，在发布 head 前重置。DATA 或尾部不符时先结束 recv 借用再调用 reset，由 `http/req/src/h2/proto.rs:307-317` 的 fail_slot 统一归还连接额度，避免二次归还。

## 验收
- 在 `http/req/tests/h2.rs:1656-1860` 附近使用同一模拟连接覆盖短读、超长、头直接结束、尾部头提前结束及非法长度。异常流须报协议错误，另一并行流仍可正常读取。覆盖正确长度的多帧填充正文和带非零长度的 HEAD、304。
- 断言头部直接结束的错误从 recv_head 返回。已取走头后，超长或提前结束的 DATA 不入队，next_chunk 返回 `ReqError::H2 { code: CODE_PROTOCOL, .. }`。对端只收到异常流的 RST_STREAM，正常流不受影响。
- 运行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_req -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_req -p hio`、`bun tool/sliceCheck.js`。x86_64 追加 `bun tool/miriTest.js -p hio_req`。确认本地依赖后执行 `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps && cargo check --locked --workspace --all-targets --all-features)`。

标签: hio_req, http2, framing

## 结论
- 单次扫描响应头解析唯一的 `Content-Length`，沿用 H2 服务端、H3 客户端对重复值的拒绝规则。最终头、正文和尾部结束时都检查未填充字节的余额，错误仅重置当前流，连接流控额度按完整载荷归还。
- `cargo +nightly test -p hio_req --test h2 content_length_` 修复前一项失败，修复后两项通过，覆盖并行流、HEAD、304、非法长度和填充正文。`cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过，`./test.sh -p hio_req` 通过 171 项。
