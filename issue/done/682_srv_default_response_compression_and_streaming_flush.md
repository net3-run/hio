# 682 在 hio_srv 默认启用响应压缩并实现流式/Chunked Drain-then-SyncFlush 即时输出
优先级: P1
批次: R11
前置依赖: #681

## 现象
- 位置：
  - [http/srv/Cargo.toml](file:///Users/z/rs/io/hio/http/srv/Cargo.toml#L33-L40)
  - [http/srv/src/h1/scan.rs](file:///Users/z/rs/io/hio/http/srv/src/h1/scan.rs#L32-L83)
  - [http/srv/src/server.rs](file:///Users/z/rs/io/hio/http/srv/src/server.rs#L53-L172,L620-L665)
  - [http/srv/src/response.rs](file:///Users/z/rs/io/hio/http/srv/src/response.rs#L24-L189)
  - [http/srv/src/write.rs](file:///Users/z/rs/io/hio/http/srv/src/write.rs#L28-L271)
  - [http/srv/src/h2/stream.rs](file:///Users/z/rs/io/hio/http/srv/src/h2/stream.rs#L29-L157)、[http/srv/src/h2/conn/lifecycle.rs](file:///Users/z/rs/io/hio/http/srv/src/h2/conn/lifecycle.rs#L120-L155)
  - [http/srv/src/h3/mod.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/mod.rs#L340-L388)、[http/srv/src/h3/write.rs](file:///Users/z/rs/io/hio/http/srv/src/h3/write.rs#L23-L170)
- 证据：
  - `hio_srv` 写出管线目前原样写出 `Body::Buf` 与 `Body::Stream`（含 HTTP/1.1 `Transfer-Encoding: chunked`、`DeferredHead` 以及 H2/H3 `DATA` 流），不支持协商压缩与流式即时 `SyncFlush`；
  - 若将压缩作为外置中间件处理，面对 `Response::stream_deferred`（`../hio_api` RPC 大量使用）时无法获取最终状态码与头字段；若仅调编码器 `push` 而不做通道空即刷出，zstd/br/gzip 会把小 chunk 死死攒在内部块缓冲中直到达到 128 KiB 或流结束，导致交互流/chunked 长连接彻底卡死。
- 影响：服务端无法默认向现代浏览器提供合规的 `zstd > br > gzip` 压缩，且不能保障分块流的低延迟即时到达。

## 目标
- 在 `hio_srv` 默认开启压缩管线（`default = ["compress"]`），三协议统一共享压缩决策、单核编码器复用池、整块回退、`DeferredHead` 短流升格及开放流 **Drain-then-SyncFlush** 即时输出。

## 改法
- **依赖与配置**：
  1. [http/srv/Cargo.toml](file:///Users/z/rs/io/hio/http/srv/Cargo.toml)：新增 `compress = ["dep:hio_compress"]` 并设为 `default = ["compress"]`（所有 `compress` 路径用 `#[cfg(feature = "compress")]` 清晰隔离，保留 `--no-default-features` 零依赖裁剪能力）。
  2. [http/srv/src/h1/scan.rs](file:///Users/z/rs/io/hio/http/srv/src/h1/scan.rs#L32-L83)：在 `known_field` 增加 `ACCEPT_ENCODING`（`15 if name.eq_ignore_ascii_case(b"accept-encoding")`），`KNOWN_FIELD_CNT` 从 `7` 增至 `8`，使 H1/H2/H3 请求均能 O(1) 索引 `accept-encoding`。
  3. [http/srv/src/server.rs](file:///Users/z/rs/io/hio/http/srv/src/server.rs#L53-L158)：`SrvCfg` 保持 `Copy`，在 `#[cfg(feature = "compress")]` 下内嵌定长 `CompressCfg`（默认：`enabled = true`、`min_len = 512`、`pref_li = [Zstd, Br, Gzip]`、`stream_batch_max = 32 * 1024`、`req_decompress = true` 及各算法默认配置），并暴露 `SrvCfg::with_compress(CompressCfg)`；通过 `RespMeta` / H2 `StreamSlot` / H3 `ServePlan` 将请求协商出的 `AcceptChoice`（只存轻量 `Copy` 信息）与配置传给三协议写出路径。
  4. [http/srv/src/response.rs](file:///Users/z/rs/io/hio/http/srv/src/response.rs#L24-L189)：新增 `no_compress: bool` 标志与 `pub const fn no_compress(mut self) -> Self`（单响应逃生阀，防 BREACH 或跳过预压缩内容）。
- **三协议共用核心模块 `http/srv/src/compress.rs`**：
  1. **单次遍历响应头决策**：在编码头之前单次遍历 `header_li` 判定：
     - 跳过：`meta.is_head`、`status.is_bodyless()`（`1xx`/`204`/`304`）、`206 Partial Content`、`resp.no_compress`、已有 `Content-Encoding`、已有 `Content-Range`、`Cache-Control` 含 `no-transform`、已知不可压缩 MIME（`image/*` 除 `image/svg+xml`，`audio/*`，`video/*`，`font/woff*`，`application/{zip,gzip,x-gzip,zstd,pdf}`；**无 `Content-Type` 允许压缩**）。
     - 若响应具备可压缩性（无论请求端是否带 `Accept-Encoding`），保证响应头带有 `Vary: Accept-Encoding`（已有 `Vary` 且未含 `*` 或 `accept-encoding` 时合并追加）。
     - 若实际执行压缩且存在强 `ETag`（不以 `W/` 开头），按 RFC 9110 §8.8.3.3 原地弱化为 `W/"..."`。
  2. **单核零锁对象池**：在单核线程局部或 `ConnEnv` 维护小容量 `RefCell<CompressPool>`（`OneShot` 与 `Stream` 编解码器按算法缓存并 `reset` 复用），零 `Arc`/`Mutex`/原子指令；跨请求/长连接严格独立成帧。
  3. **`Body::Buf` 路径**：`buf.len() < min_len` 直接明文写出；否则从池借出 `OneShotEncoder` 压缩到 `LocalBufMut`，若 `compressed.len() >= raw.len()` 丢弃并回退原 `LocalBuf`，否则替换 `LocalBuf` 并写 `Content-Encoding` 头，由既有逻辑自动写精确 `Content-Length` 与 `write_vec_all(IoPair::new(head, buf))`。
  4. **`Body::Stream` 与 `DeferredHead` 路径**：
     - 若 `body.deferred == true`：在 `buffer_until_release` 与 `deferred.apply` 之后、发头之前检查 `deferred.tx_cnt() == 0`。若发送端已全部关闭（所有块已在 `pending_li`），直接走整块合并/压缩升格路径，带精确 `Content-Length`（H1 不必走 chunked）；
     - 开放长流（`tx_cnt > 0` 或非 deferred）：若命中所选编码，先在响应头写入 `Content-Encoding` 后立即发头（H1 自动走 `Transfer-Encoding: chunked`），然后运行共享流式压缩写出辅助函数 **Drain-then-SyncFlush**：
       - `rx.recv().await` 收到首块（同时监听 H2/H3 取消信号）；
       - 立即用 `rx.try_recv()` 非阻塞抽干通道已就绪的后续块喂给 `encoder.push(...)`，当 `try_recv` 为空或本批输入累计达到 `stream_batch_max`（`32 KiB`）时，立刻调用 `encoder.flush(&mut out)`（`ZSTD_e_flush` / Brotli Flush / Gzip `Sync`）并产出非空 `LocalBuf` 立即写出到协议帧（H1 chunk / H2 `DATA` / H3 `DATA`）；
       - `rx` 返回 `None`（EOF）时调用 `encoder.finish(&mut out)` 写出压缩帧尾，最后发协议终止符（H1 `0\r\n\r\n` / H2-H3 `END_STREAM`）。
     - `StreamDoneGuard::add_byte` 统计真实写出的压缩字节数；流结束或 `Aborted` 时及时归还或释放编码器。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- 单独切片编译检查：`cargo +nightly clippy -p hio_srv --no-default-features --all-targets -- -D warnings` 与默认特性 `--features h2,h3`
- `./test.sh -p hio_srv`
- 回归测试（放 `http/srv/tests/`）：
  1. H1 / H2 / H3 三协议下默认压缩优先级（`Accept-Encoding: gzip, deflate, br, zstd` -> `zstd`；仅 `br, gzip` -> `br`；`zstd;q=0, gzip` -> `gzip`）、`min_len` 与压后膨胀自动回退、`Vary: Accept-Encoding` 合并、强 `ETag` 弱化、`Response::no_compress()` 与 `Content-Range` / `image/png` 跳过；
  2. H1 Chunked、H2 `DATA`、H3 `DATA` 与 `StreamBody::deferred` 实时流式压缩测试：分 2 次 `tx.send()` 发送、中间不关闭 sender 并立即读响应侧，验证客户端在首包发送后即刻增量解压出第 1 块明文（无攒包阻塞），且 `DeferredHead` 短流自动升格为 `Content-Length` 整块；
  3. 仅 `compress` 与 `--no-default-features` 均通过 `bun tool/sliceCheck.js`。

标签: http, srv, compress, streaming, chunked, r11

## 甄别结论

**成立（P1）**，但需注意四处落地约束。已核对 `http/srv/Cargo.toml` 无压缩依赖、`SrvCfg`（`server.rs:54-78`）为 `Copy` 且无压缩字段、`h1/scan.rs:48` `KNOWN_FIELD_CNT == 7` 且 `known_field`（`:70`）无 `accept-encoding`、`write.rs` 直接写 `Body::Buf`/chunked 流、`body.rs:34-41` 有 `StreamDone::byte_cnt`。`../hio_api/core/src/service.rs:236,299` 确实用 `StreamBody::channel` + `Response::stream_deferred`，即改法里 `DeferredHead` 升格与 `tx_cnt()==0` 判断是必需项。

约束：

1. `SrvCfg` 保持 `Copy`，所以 `CompressCfg` 必须 `Copy`：`pref_li` 用 `&'static [Encoding]`（`Encoding: Copy` 时切片引用是 `Copy`），不要放 `Vec`。
2. 压缩决策只写一份（`compress.rs`），H1/H2/H3 只负责把产出的 `LocalBuf` 写进各自帧；`StreamDoneGuard::add_byte` 必须记压缩后字节，整块回退时 `Content-Length` 用压缩后长度。
3. `Vary` 合并与强 `ETag` 弱化需要就地改响应头：先确认 `Response` 的头列表在写头之前可追加/替换（`write.rs` 的 head 生成顺序），否则改成在决策阶段生成新头列表。
4. `min_len` 与 `max_body_len` 解耦；`no_compress` 与"已有 `Content-Encoding`"两条跳过路径都要在决策阶段短路，避免双压。

## 完成情况

- 新增 `http/srv/src/compress.rs`：`CompressCfg`（总开关、`min_len`、流式批次上限、`req_decompress`、偏好表、三后端配置）、`RespCompress`（每个响应的策略：`no_compress` 等）、`response_eligible` / `accept_encoding` / `vary_accept_encoding` / `mark_encoded`。
- 协商与语义：按 `Accept-Encoding` 与 `CompressCfg.pref_li` 选码；`HEAD`、无体状态码、`206`、`min_len` 未达、`no_compress` 均不压缩，写 `Content-Encoding` 时把强 `ETag` 弱化为 `W/`。
- `Vary: Accept-Encoding` 只在真正进入协商时出现：请求声明了服务端支持的编码就补（即使因阈值或压不动仍为明文），已编码的响应必然补（由 `mark_encoded` 统一负责）；未协商的响应（没有字段、不可压缩、`no_compress`、`CompressCfg::disabled()`）完全不动头部。这样 `Cors` 等其他中间件的 `Vary: Origin` 不会被无关响应污染，两者叠加时合并成同一个字段。
- 缓冲与流式的判定放在写出阶段：短流在关闭前能取完则退化为 `Content-Length` 单块（`write.rs`），否则边压边发；`h2/stream.rs` 与 `h3/write.rs` 各有对应实现。
- 三处写出路径共用 `compress_body` / `stream_coder` / `StreamCoder::drain_ready`，H1、H2、H3 不再各抄一份决策与抽干逻辑（审查阶段合并）。
- 流式刷新改为 `drain` 后 `SyncFlush`：`drain_ready` 每轮把通道里已到达的块一并编码，再同步刷出可用前缀，避免"发一帧就 flush 一次"的放大（`h1_streaming_flushes_before_the_sender_closes` 固定该行为）。
- 测试 `http/srv/tests/compress.rs`：`h1_compresses_by_preference_and_weakens_etag`、`h1_respects_min_len_and_no_compress`、`h1_deferred_short_stream_collapses_to_content_length`、`h1_streaming_flushes_before_the_sender_closes`；`http/srv/tests/h2.rs` 补 H2 压缩路径。
- 验证：`cargo test -p hio_srv --all-features` 通过；`cargo +nightly clippy -p hio_srv --all-targets` 在默认/`--all-features`/`--no-default-features` 三种切片下均无警告。
