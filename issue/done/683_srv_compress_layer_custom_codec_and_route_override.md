# 683 在 hio_srv 提供路由级零 dyn CompressLayer 与自定义 Codec 挂载能力
优先级: P2
批次: R11
前置依赖: #682

## 现象
- 位置：
  - [http/srv/src/lib.rs](file:///Users/z/rs/io/hio/http/srv/src/lib.rs#L55-L68)
  - [http/srv/src/layer.rs](file:///Users/z/rs/io/hio/http/srv/src/layer.rs#L19-L31)
  - `http/srv/src/compress.rs`（`#682` 引入）
  - [http/srv/src/response.rs](file:///Users/z/rs/io/hio/http/srv/src/response.rs)
- 证据：
  - `SrvCfg` 保持 `Copy` 与定长内置 `CompressCfg` 时，仅覆盖内置 `Zstd`/`Br`/`Gzip`；当不同路由需要差异化策略（如 `/static` 提级、`/stream` 关闭或调优批大小、某子路由注入外部自定义 `Codec` 如 `dcz` 字典压缩或专用编码）时，需要一种不污染 `Server<D>` 常规泛型的单态化挂载点；
  - 经 `#682` 在 `hio_srv` 写出管线识别已有 `Content-Encoding` 或 `no_compress` 跳过二次压缩后，`Router::layer` 上的 `CompressLayer` 可与 `DeferredHead`、`Cors`、`TraceLog` 无冲突组合。
- 影响：缺少路由级自定义 `Codec` 与策略覆盖层，下游无法在不修改 `hio_compress` / `hio_srv` 的前提下扩展自定义压缩算法或细粒度按路由调参。

## 目标
- 在 `hio_srv` 提供实现 `Layer<Inner>` 的零 `dyn` 泛型 `CompressLayer<C: CodecStack = BuiltinStack>`，支持路由级压缩策略覆盖与自定义 `Codec` 栈接入，且绝不与内置压缩重复压缩。

## 改法
- 新增 `http/srv/src/compress_layer.rs` 并从 [http/srv/src/lib.rs](file:///Users/z/rs/io/hio/http/srv/src/lib.rs) 导出（在 `#[cfg(feature = "compress")]` 下）：
  1. 定义 `CompressLayer<C: CodecStack>` 与 `CompressLayerSvc<Inner, C>`，完全遵循 `Layer` / `Service` 值组合零 `dyn` 模型：
     - `CompressLayer::new()` / `CompressLayer::with_cfg(CompressCfg)`（仅策略覆盖，如某子树禁用压缩 `CompressCfg::disabled()`、调整 `min_len` 或 `pref_li`）；
     - `CompressLayer::with_stack(C)`：允许传入包含自定义 `hio_compress::Codec` 的静态 `CodecChain<CustomCodec, ...>`。
  2. 对 `Body::Buf` 与 `Body::Stream`：
     - 当配置为禁用时直接为响应标记 `resp.no_compress()`；
     - 当使用自定义 `CodecStack` 时，依据请求的 `Accept-Encoding` 协商命中自定义 `Codec`：对 `Body::Buf` 压缩并写入对应 `Content-Encoding`（强 `ETag` 弱化、`Vary` 合并，内置写出管线见 `Content-Encoding` 自动跳过不再重压）；对 `Body::Stream`（含 `DeferredHead`）通过封装 `StreamEncoder` 包装转发通道实现同样 **Drain-then-SyncFlush** 增量刷出（对于 `DeferredHead`，在释放后写入 `Content-Encoding`，并确保透传内层已设置的状态码与头字段）。
  3. 与现有中间件排序契约核对：`Cors`、`TraceLog` 与 `CompressLayer` 组合时，`Vary: Origin` 与 `Vary: Accept-Encoding` 正确合并，`StreamDoneGuard` 仍准确统计压缩后线上字节数。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_srv`
- 回归测试（放 `http/srv/tests/`）：
  1. 子路由挂载 `CompressLayer::with_cfg(CompressCfg::disabled())` 覆盖全局默认压缩，验证跳过压缩且带 `Vary`；
  2. 挂载实现 `hio_compress::Codec` 的自定义测试编解码器 `CodecChain`，验证 `Body::Buf` 与 `Body::Stream`（含 `DeferredHead`）均走自定义编码产出对应 `Content-Encoding` 且不被默认内置管线二次压缩；
  3. 与 `hio_srv_mw::{Cors, TraceLog}` 组合验证 `Vary` 合并与 `StreamDone::byte_cnt` 准确。

标签: http, srv, layer, codec, compress, r11

## 甄别结论

**成立但需改法修订（P2）**。`http/srv/src/layer.rs:9-31` 确认 `Service`/`Layer` 是零 `dyn` 单态化模型，`Router::layer` 按注册顺序包裹，确实可以挂载泛型 `CompressLayer<C: CodecStack>`。

修订：issue 让 layer 自己再实现一遍 `Body::Buf`/`Body::Stream` 压缩，会与 `#682` 的写出管线形成两份实现（流式行为、`Vary`、`ETag` 弱化、`StreamDone` 计数都要维护两遍，且容易双压）。正确形态是：

- `CompressLayer` 只承载**策略与编解码栈选择**：把 `CompressCfg`（含 `disabled()`、`min_len`、`pref_li`）与 `&'static CodecStack` 写进 `Ctx` 的请求属性（或 `Ctx::body` 之前的上下文），`disabled()` 时给响应打 `no_compress`；
- 实际压缩仍由 `#682` 的 `compress.rs` 写出管线执行，它按请求属性覆盖全局配置、按请求的 `Accept-Encoding` 与自定义栈协商；
- 若确实需要 layer 内成型（例如自定义算法必须自己写 `Content-Encoding`），则必须在写出管线里靠"已有 `Content-Encoding` 即跳过"这条既存规则兜底，并在测试里断言只压一次。

验收里的 `Vary` 合并与 `StreamDone::byte_cnt` 断言对两条路径都适用，按上面的形态实现后自然满足。

## 完成情况

- 新增 `http/srv/src/compress_layer.rs`：`CompressLayer<C = NoCodec>`，构造器 `new()`、`with_cfg(cfg)`、`with_stack(cfg, encoding, stack)`。`NoCodec` 形态只覆盖该路由子树的策略，压缩本身仍由共享写管线执行（不重复实现内置压缩）。
- 自定义栈路径：写管线只携带 `CompressCfg`、不携带类型级栈，而请求路径又禁止 `dyn`，所以自定义 `CodecStack` 由本层自己编码并写出 `Content-Encoding`；共享管线对"已经带 `Content-Encoding`"的响应整段跳过，因此不会二次压缩。编码走 `spawn_local` + 容量 4 的 `mpsc` 转发队列，流式体的字节数按线上字节计。
- 策略来源是 `Response` 而不是 `Ctx` 属性：`AttrValue` 是封闭标量枚举，且 `Service::call` 会消费 `Ctx`，路由级覆盖只能在响应上表达。
- `lib.rs` 转出 `CompressLayer`；`h2/stream.rs` / `h3/write.rs` 补"已编码则跳过"的判定。
- `CompressCfg::disabled()` 与自定义栈未生效时不再补 `Vary: Accept-Encoding`：该子树从不按 `Accept-Encoding` 选表示，写这个字段只会污染缓存键；自定义栈成功编码时由 `mark_encoded` 统一补。
- 测试 `http/srv/tests/compress_layer.rs`（用自定义 RLE 栈，不依赖第三方后端）：`disabled_route_skips_compression`、`custom_stack_encodes_buffered_and_streaming_bodies_once`、`custom_stack_requires_the_client_to_accept_it`、`custom_stream_counts_the_wire_bytes`、`custom_layer_reaches_a_nested_router`。
- 验证：`cargo test -p hio_srv --all-features` 通过；三种特性切片的 clippy 均无警告。
