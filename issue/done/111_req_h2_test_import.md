# 111 客户端独立测试依赖未启用的 H2 测试导出

优先级: P1
批次: R11
前置依赖: 无

## 甄别结论
- 成立：`http/req/tests/client.rs` 无条件从 `hio_req` 导入 `HpackDecoder`、`HpackEncoder`、`PREFACE`，三者只在 `hio_req` 的 `test-support` 特性下导出；`hio_req` 默认特性为空。
- 已复现：`cargo +nightly check -p hio_req --test client --no-default-features` 报 E0432，缺失项正是 `test-support` 门控的三个符号。
- 成立：`http/srv/tests/h2.rs` 也绕道 `hio_req` 引用这三个符号，`http/srv/Cargo.toml` 的开发依赖启用了 `hio_req/test-support`，合并构建时掩盖了缺口。
- 可行：`hio_req` 对 `hio_h2` 的依赖是无条件的，测试可直接从 `hio_h2::frame`、`hio_h2::hpack` 导入，无需新增特性。
- 约束：`hio_req` 公开的 `HpackField` 是下游（anydb 的 gRPC 原型）正在使用的路径，必须保留。

## 目标
- 客户端与服务端集成测试直接使用协议定义模块，独立运行无需额外测试特性。
- 删除只为测试存在的二次导出与 `test-support` 特性。
- 保留 `HpackField` 的公开导出。

## 改法
- `http/req/tests/client.rs` 与 `http/srv/tests/h2.rs` 改为从 `hio_h2` 按需导入。
- 删除 `http/req/src/lib.rs` 中 `test-support` 门控的三个测试导出，删除 `http/req/Cargo.toml` 的 `test-support` 特性。
- `http/srv/Cargo.toml` 对 `hio_req` 的开发依赖只保留 `tls`。
- 全仓确认没有其他 crate 启用 `hio_req/test-support`。

## 验收
- `cargo +nightly check -p hio_req --test client --no-default-features` 与 `cargo +nightly check -p hio_req --test client --features tls` 独立通过。
- 运行 `./test.sh -p hio_req -p hio_srv`、`bun tool/sliceCheck.js`，H2 线格式与 TLS 测试保持覆盖。

标签: hio_req, hio_srv, h2, feature
