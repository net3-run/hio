# 722 修复单核编码器复用池未按配置键控、无容量上限与出错归还问题
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L281-L296)（`encode_buf`）
  - [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs#L360-L373,L434-L532)（`StreamCoder`、`StreamGuard`、`Pool`、`POOL`、`take_one_shot`、`put_one_shot`、`take_stream`、`put_stream`）
- 证据：
  1. **配置串用**：`Pool` 以 `(Encoding, BuiltinOneShot)` 和 `(Encoding, BuiltinStream)` 存储实例，`take_one_shot`（第 504 行）与 `take_stream`（第 521 行）仅比较 `*enc == encoding`，完全忽略 `cfg.zstd`（`level` / `window_log`）、`cfg.br`（`quality` / `lgwin`）和 `cfg.gzip`（`level`）。当同一核上挂载多个不同 `CompressLayer::with_cfg(...)` 路由或多个 `Server` 实例时，后者会误复用前者留下的不同压缩级别/窗口编码器，导致配置静默失效；实际上 [http/compress/src/builtin.rs](file:///Users/z/rs/io/hio/http/compress/src/builtin.rs#L91-L102) 的 `BuiltinCodec` 已实现 `Copy + Eq + PartialEq`；
  2. **池容量无上限**：`put_one_shot`（第 514 行）与 `put_stream`（第 531 行）无条件 `push` 到 `thread_local` `Vec`。在 `MAX_STREAM_LIMIT = 128` 并发流突发（尤其 `BrStream` 每实例含 18 个堆分配表及 16 KiB 缓冲、`GzipStream` 与 `ZstdStream` 各自持有独立状态与 16 KiB 缓冲）结束后，所有编码器将永久驻留该核线程局部内存直至线程退出；
  3. **错误实例回池**：`encode_buf` 第 290–291 行在 `encoder.compress_into(...)` 返回 `Err` 时仍无条件执行 `put_one_shot(encoding, encoder)`，且 `OneShotEncoder` 无 `reset` 语义。
- 影响：
  - 不同路由或服务的压缩级别/窗口配置会在单核内互相串用；高并发流式峰值后每核长期滞留大量编码器内存；出错的一次性编码器可能带着脏状态继续服务后续请求。

## 目标
- 编码器复用池按 `BuiltinCodec` 精确匹配配置、限制单核缓存上限，且仅在正常完成（或经 `StreamEncoder::reset` 重置）时回收编码器。

## 改法
- 在 [http/srv/src/compress.rs](file:///Users/z/rs/io/hio/http/srv/src/compress.rs) 中：
  1. 定义小容量上限常量（如 `const POOL_CAP: usize = 16;`），将 `Pool` 字段改为 `one_shot: Vec<(BuiltinCodec, BuiltinOneShot)>` 与 `stream: Vec<(BuiltinCodec, BuiltinStream)>`；
  2. `take_one_shot`、`put_one_shot`、`take_stream`、`put_stream` 与 `StreamGuard` 统一持有 `BuiltinCodec`（由 `codec(encoding, cfg)?` 构造），取用时按 `*key == wanted` 精确匹配，归还时若对应 `Vec::len() >= POOL_CAP` 直接丢弃而不 `push`；
  3. 在 `encode_buf` 中仅当 `res.is_ok()` 时调用 `put_one_shot(key, encoder)`，失败分支直接丢弃该编码器。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 在 [http/srv/tests/unit/compress.rs](file:///Users/z/rs/io/hio/http/srv/tests/unit/compress.rs) 补充单元测试：
  1. 先用非默认 `ZstdCfg`（如 `level = 9`）归还编码器，再用默认 `ZstdCfg`（`level = 3`）取用，验证池不会跨配置误命中，同配置可复用；
  2. 连续归还超过 `POOL_CAP` 个编码器后验证池长度不超过上限。

标签: http, srv, compress, pool, memory, r11

## 甄别结论

**成立（P1）**。已核对：`take_one_shot` / `take_stream` 只比较 `Encoding`，完全忽略 `cfg.zstd` / `cfg.br` / `cfg.gzip`，同核多路由或双 `Server` 会串用不同级别的编码器；`put_one_shot` / `put_stream` 无条件 `push`，峰值后编码器常驻线程局部；`encode_buf` 在 `compress_into` 失败后仍把脏编码器放回池。`BuiltinCodec` 已实现 `Copy + Eq`，可直接当键。

改法补充：键用 `BuiltinCodec`（由 `codec(encoding, cfg)` 得到），池上限 `POOL_CAP` 取 8~16 即可（单核并发流上限 128，缓存过多只增内存）；`StreamGuard` 同步持有 `BuiltinCodec`；失败实例直接丢弃。测试用"非默认 `ZstdCfg` 归还 → 默认 `ZstdCfg` 取用不复用"和"归还超过上限后池长度不超"两条断言。

## 完成情况

- `Pool` 的 `one_shot` / `stream` 均改为以 `BuiltinCodec` 为键，`take_*` 精确匹配 `BuiltinCodec`（含 `zstd`/`br`/`gzip` 配置），不再跨配置串用；`StreamGuard` 持有 `BuiltinCodec` 归还。
- 新增 `POOL_CAP = 16`，`put_one_shot` / `put_stream` 达到上限后直接丢弃，不再无限驻留线程局部。
- `encode_buf` 改为先 `codec(encoding, cfg)` 得到键，仅 `compress_into` 成功才归还编码器；失败实例直接丢弃（一次性编码器无 reset，避免脏状态复用）。
- 测试（`http/srv/tests/unit/compress.rs`）：`pool_separates_codec_configs`（level 9 归还后 level 3 不复用，同配置可取回）、`pool_caps_cached_encoders`（归还超过上限后长度仍为 `POOL_CAP`）。
- 验证：`cargo +nightly fmt -p hio_srv`；`cargo +nightly clippy -p hio_srv --all-targets --all-features -- -D warnings -W clippy::absolute_paths`；`cargo test -p hio_srv --all-features`（全部通过）。
- 协调者验证（提交 `e675fa2`/`c374827`/`baa2477`/`e1038a8`）：本机 `./sh/clippy.sh` 零告警、`./test.sh` 2555 项通过、`bun fmt --check`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 全部通过；c1（Linux）`cargo test --workspace --all-features` 退出码 0，winyx（Windows）全量测试 0 失败；下游 `../hix` 的 `cargo check --locked --workspace --all-targets --all-features` 退出码 0（未改其清单与锁文件）。
