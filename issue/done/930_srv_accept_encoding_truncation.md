# 930 服务端只协商前四行 Accept-Encoding，忽略后续拒绝项
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：`http/srv/src/h1/mod.rs:158-173` 提供同名字段完整迭代器，`http/srv/src/compress.rs:193-207` 却把字段复制进四槽数组，遇到第五行直接结束。经 `http/srv/src/compress.rs:161-165` 影响 `http/srv/src/server.rs:669`、`http/srv/src/h2/conn/lifecycle.rs:162`、`http/srv/src/h3/mod.rs:412` 和 `http/srv/src/compress_layer.rs:128-132`。
- 证据：按顺序发送五行值 `*`、`br;q=0`、`gzip;q=0`、`deflate;q=0`、`zstd;q=0`。本地路径消费者调用 `hio_compress::negotiate_accept_encoding`，用默认三种编码顺序分别传入前四行和全部五行，结果为 `Some(Zstd)` 和 `None`。另在 macOS arm64 用本地路径的 hio_test_http::run_once 向默认服务端请求 4096 个相同字符，五行返回 Content-Encoding: zstd，合并成一行时不带该字段。显式权重覆盖通配符的逻辑见 `http/compress/src/negotiate.rs:51-74`。#720 只修订了 Vary 的发送条件。
- 影响：可压缩的大文本响应通过 `http/srv/src/compress.rs:332` 或 `:354` 采用客户端明确拒绝的编码。相同逻辑列表合并成单行时则正确发送明文。

## 目标
- 对完整请求头按线序协商，字段的拆行方式不改变结果，不额外分配堆内存。

## 改法
- 在已有的公开模块 `http/compress/src/lib.rs:27` 中直接公开 `hio_compress::negotiate::negotiate_iter`，不增加根级二次导出。将 `accept_encoding` 中的临时数组替换为传入 `head.header_all("accept-encoding").map(str::as_bytes)`。在 `CompressLayerSvc::call` 中只计算一次 `RespCompress::for_head`，自定义栈读取其 accept，内置策略直接使用该值。

## 验收
- 用可压缩的重复文本覆盖 H1、H2、H3 和路由层策略。上述五行及合并单行均无 Content-Encoding，正文不变；去掉第五行后应选择 zstd。再验证仅第五行允许 gzip 能正确协商。外部路径消费者从定义模块导入迭代接口，关闭默认特性亦可编译。
- 运行 `cargo +nightly fmt --all -- --check`、`cargo +nightly check -p hio_compress --no-default-features --test negotiate`、`cargo +nightly clippy -p hio_compress -p hio_srv -p hio_req -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_compress -p hio_srv -p hio_req -p hio_srv_mw`、`bun tool/miriTest.js -p hio_compress`、`bun tool/sliceCheck.js`。确认 `../hix` 的路径依赖后执行 `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps && cargo check --locked --workspace --all-targets --all-features && ./test.sh && bun test test/e2e/e2e.test.js)`。

标签: hio_srv, hio_compress, negotiation

## 结论
- 直接公开 `hio_compress::negotiate::negotiate_iter`。服务端依次处理全部同名字段，路由层只协商一次，不再使用固定容量的临时数组，也不增加根级转发。
- H1、H2、H3 和路由层回归对照多行和合并单行的内容编码及解码正文。禁用默认特性的独立路径消费者可直接调用新接口。验收所列格式检查、`cargo +nightly check -p hio_compress --no-default-features --test negotiate`、定向 clippy 和 `./test.sh` 通过，组合测试通过 385 项。
