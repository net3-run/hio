# 943 H3 服务端允许发出非法或截断的 GOAWAY 流编号
优先级: P1
批次: R12
前置依赖: 无

## 现象
- `http/h3/src/conn/server.rs:109-136` 的公开方法 H3ServerConn::goaway_with 接受任意 u64，先设置 sent_goaway 和 goaway_limit，再直接执行 varint::put。服务端按原值决定是否接受请求（`http/h3/src/conn/server.rs:248,294`）。
- `transport/quic/src/varint.rs:10-11,35-39,65-75,128-138` 的编码器要求输入已在范围内。macOS arm64 本地路径消费者用 put 编码 `1_u64 << 62`，用 Reader::var 读回 0。`http/h3/src/conn/control.rs:210-212,273-288` 使用同一解码路径，客户端和服务端因此持有不同的拒绝界限。
- 传入 1 也会原样发送，客户端按 `http/h3/src/conn/control.rs:247-255` 报 H3_ID_ERROR。`http/h3/tests/e2e.rs:1330-1353` 已覆盖接收侧拒绝，发送侧仍可能主动写出该值。

## 目标
- 服务端只发布可用 QUIC 变长整数无损表示的客户端双向流编号，拒绝非法参数时保留后续发送机会。

## 改法
- 在 goaway_with 变更状态之前检查 first_refused 不超过 varint::MAX 且是 4 的倍数，失败时返回 Error::h3(code::H3_ID_ERROR, ...)。沿用内部变长整数编码器的前置契约，更新公开方法错误说明。

## 验收
- 在 `http/h3/tests/e2e.rs:565-618` 的回环场景依次传入 1、2、3、1_u64 << 62，均应返回 H3_ID_ERROR，且对端未收到 GOAWAY。随后发送合法界限 4 可成功，对端读回 4。另覆盖最大合法值 varint::MAX - 3。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_h3 -p hio_srv -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_h3 -p hio_srv -p hio_req`、`bun tool/sliceCheck.js`。核对路径依赖后执行 `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps && cargo check --locked --workspace --all-targets --all-features && ./test.sh && bun test test/e2e/e2e.test.js)`。

标签: hio_h3, goaway, varint

## 结论
- 在写入服务端状态前检查流编号是否为客户端双向流且可由 QUIC 变长整数表示。收发共用编号检查，非法输入返回 `H3_ID_ERROR`，保留重试机会。
- 真实回环测试核对非法参数未触发对端 GOAWAY，合法编号 4 与 `varint::MAX - 3` 均能正确传递。验收所列格式检查和定向 clippy 通过，`./test.sh -p hio_h3 -p hio_srv -p hio_req` 通过 424 项。
