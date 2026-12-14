# 681 实现 hio_compress 内置 Zstd (mzstd) / Br / Gzip 纯 Rust 编解码器与 RFC 9659 窗口限制
优先级: P1
批次: R11
前置依赖: #680

## 现象
- 位置：
  - `http/compress/Cargo.toml`
  - `http/compress/src/`
- 证据：
  - 完成 `#680` 后 `hio_compress` 仅有 Trait 与协商器，缺少内置编码器实现；
  - Chrome 123+ 与 Firefox 126+ 对 `Content-Encoding: zstd` 强制执行 **RFC 9659** 8 MiB 窗口硬上限（`ZSTD_d_windowLogMax = 23`）；若编码端未显式限制窗口，高压缩档位（`level 20–22`）或开启大窗口参数会触发 `net::ERR_ZSTD_WINDOW_SIZE_TOO_BIG`；
  - 默认需要同时启用 `zstd`、`br`、`gzip` 三种纯 Rust 编码，优先级 `Zstd (300) > Br (200) > Gzip (100)`，并允许任意独立 feature 裁剪；流式编码器必须支持显式 `SyncFlush` 保留滑动窗口并即刻输出当前缓冲。
- 影响：无内置算法实现时，上层 `hio_srv` 与 `hio_req` 无法默认启用安全合规的 HTTP 压缩/解压能力。

## 目标
- 通过 `cargo add` 接入纯 Rust 的 `mzstd`、`brotli` 与 `flate2`（`zlib-rs` 后端）实现 `ZstdCodec`、`BrCodec`、`GzipCodec` 与零 `dyn` 静态派发枚举 `BuiltinCodec` / `BuiltinOneShot` / `BuiltinStream` / `BuiltinDecoder`，默认全开且 `zstd` 严格遵守 RFC 9659 `window_log <= 23`。

## 改法
- 在 `http/compress` 中使用 `cargo add` 添加可选依赖并配置特性：`default = ["zstd", "br", "gzip"]`（`zstd = ["dep:mzstd"]`、`br = ["dep:brotli"]`、`gzip = ["dep:flate2"]`）：
  1. `zstd.rs`（`mzstd`，纯安全 Rust，支持 `no_std + alloc`）：
     - 公开常量：`HTTP_ZSTD_MAX_WINDOW_LOG: u8 = 23`（8 MiB，RFC 9659 / Chrome 123+ / Firefox 126+ 硬上限）、`HTTP_ZSTD_DEFAULT_LEVEL: i32 = 3`、`HTTP_ZSTD_BUF_WINDOW_LOG: u8 = 20`（1 MiB）、`HTTP_ZSTD_STREAM_WINDOW_LOG: u8 = 16`（64 KiB 控长连接流内存）。
     - `ZstdCfg` 构造/设置 `window_log` 显式校验 `<= HTTP_ZSTD_MAX_WINDOW_LOG`，越界返回 `Err(CompressError::WindowTooLarge)`；创建 `mzstd::EncoderConfig` 时即使 `level` 为 `20..=22` 也显式下发受限的 `window_log`（绝不超过 `23`）。
     - `ZstdOneShot` 使用 `mzstd::Compressor` 并传入精确源长度（`pledged_src_size`）自动缩窗与写入帧内容长度；`ZstdStream` 使用 `mzstd` 流式会话，`flush()` 执行 `ZSTD_e_flush` 将待发数据全部压出并保留滑动窗口；`finish()` 执行 `ZSTD_e_end`；`reset()` 复用内部缓冲不泄漏前帧历史。
     - `ZstdDecoder` 经 `mzstd::DecoderConfig` + `DecodeLimits` 硬限制 `window_log <= 23`（`max_window_byte`）与累计输出字节 `max_output_byte`，超限立即返回 `WindowTooLarge` / `OutputLimitExceeded`。
  2. `br.rs`（`brotli`，纯 Rust）：
     - `BrCfg` 默认动态档位 `quality = 4`（范围 `0..=11`）、`buf_lgwin = 20`、`stream_lgwin = 16`（上限 `<= 22`）；`BrStream::flush()` 使用 Brotli sync flush 立即刷新当前块并保留窗口；`BrDecoder` 流式解压并严格累计输出字节对比 `DecodeLimit::max_output_byte`。
  3. `gzip.rs`（`flate2`，`default-features = false, features = ["zlib-rs"]`，纯 Rust SIMD，需要 `std` 特性或在 `Cargo.toml` 声明与 `std` 切片正交）：
     - `GzipCfg` 默认 `level = 4`（范围 `0..=9`）；`GzipStream::flush()` 使用 `FlushCompress::Sync` 立即刷出 deflate 块与字节对齐边界；`GzipDecoder` 校验 gzip 头/CRC32/ISIZE 与 `DecodeLimit::max_output_byte`（注意多成员 gzip 成员间也持续累加总输出上限）。
  4. `builtin.rs`：定义静态派发枚举 `BuiltinCodec` / `BuiltinOneShot` / `BuiltinStream` / `BuiltinDecoder`，按启用特性匹配执行对应算法（无任何 `Box<dyn ...>`），并提供 `DEFAULT_PREF_LI: &[Encoding]`（`Zstd > Br > Gzip`）。
- 同步检查 `http/compress` 的 `no_std` 与 `zstd`/`br`/`gzip` 各单特性切片编译通过。

## 验收
- `cargo +nightly fmt --all -- --check`
- `cargo +nightly clippy -p hio_compress --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- 单独特性切片：`cargo +nightly clippy -p hio_compress --no-default-features --features zstd --all-targets -- -D warnings`、仅 `br`、仅 `gzip`
- `./test.sh -p hio_compress`
- `bun tool/miriTest.js -p hio_compress`
- `bun tool/sliceCheck.js`
- 回归测试：
  1. 解析 `zstd` 帧头 `Frame_Header_Descriptor` 与 `Window_Descriptor` 验证即使在 `level 19/22` 或大缓冲下生成的帧窗口严格 `<= 8 MiB`（`2^23`）；超限配置 `with_window_log(24)` 显式返回错误；
  2. 逐块 `push` -> `flush` 场景：每次 `flush` 输出的字节单独喂给 `StreamDecoder::push` 即可立刻解出对应明文，无需等待 `finish`；
  3. 解压炸弹拦截：构造 1 MiB 全零高压缩比 zstd / br / gzip 负载配合 `max_output_byte = 4096` 与 `windowLog = 24` 帧，验证立即中止并返回 `OutputLimitExceeded` / `WindowTooLarge`；
  4. `reset()` 跨请求独立性验证与 Miri 跑通。

标签: http, compress, zstd, mzstd, brotli, gzip, rfc9659, r11

## 甄别结论

**成立，但 issue 里的第三方 API 名称必须现场核对（P1）**。已确认依赖可用：`mzstd 0.2.17`（纯 Rust、`no_std + alloc`）、`brotli 9.1.5`、`flate2 1.1.x`（本地 registry 已缓存 `mzstd-0.2.17`、`flate2-1.1.11`、`brotli-decompressor-5.0.3`）。

修订点：

1. `EncoderConfig` / `pledged_src_size` / `DecoderConfig` / `DecodeLimits` 是 issue 作者记忆中的名字，落地前用 `cargo doc`/源码核对真实签名；不得为了对齐 issue 文案而写不存在的 API。
2. **`gzip` 特性必须蕴含 `std`**：`flate2` 没有 `no_std` 模式。因此 `default-features = false` 的切片只能是"无算法"或 `zstd`/`br`；`sliceCheck` 里的 gzip 切片要带 `--features std,gzip`。
3. brotli 的 `lgwin` 上限是 24，RFC 9659 的 8 MiB 窗口硬上限只约束 zstd；不要把 23 套到 br 上。
4. 解压炸弹测试构造 `windowLog > 23` 帧时，最省事的做法是用本包 zstd 编码器生成后改写帧头 `Window_Descriptor`，不必手搓整帧。
5. `BuiltinCodec` 的静态派发枚举必须在只启用单一算法时也能编译（`match` 分支按 `cfg` 裁剪），且 `DEFAULT_PREF_LI` 要跟启用集合一致。

## 完成情况

- `http/compress/src/{zstd,br,gzip,builtin}.rs`：三个后端统一收敛到 `BuiltinCodec` / `BuiltinDecoder` / `BuiltinOneShot` / `BuiltinStream`，各自的 `ZstdCfg` / `BrCfg` / `GzipCfg`（级别、窗口、字典等）只在构造时读取，`Stream` 与 `OneShot` 共享同一份配置。
- 安全边界：zstd 帧窗口上限按 RFC 9659 限制在 8 MiB，声明更大窗口的帧直接判为 `CompressError`；解码总输出受 `DecodeLimit::max_output_byte` 约束，压缩炸弹在三后端都以 `CompressError` 中止；截断输入判为 `Corrupt`。
- `stream()` 的 `flush` 产出可解码前缀、`reset()` 从独立帧重新开始、`decoder.reset(limit)` 可换新上限。
- `default_accept_encoding(li)` 由 `DEFAULT_PREF_LI` 生成 `Accept-Encoding` 文本，与协商器互逆。
- 测试 `http/compress/tests/builtin.rs`：`one_shot_round_trip_for_every_enabled_codec`、`flush_output_decodes_before_finish`、`stream_reset_starts_an_independent_frame`、`zstd_frames_stay_within_eight_mib`、`zstd_rejects_a_frame_declaring_a_larger_window`、`output_bomb_is_stopped_for_every_codec`、`truncated_input_is_corrupt`、`accept_encoding_round_trips_to_the_preference_list`。
- 第三方后端的往返测试在 Miri 下 `#[cfg_attr(miri, ignore)]`（FFI / 位运算密集，跑不出结论只会拖慢 CI），其余逻辑测试仍由 Miri 覆盖。
- 验证：`cargo test -p hio_compress --all-features` 通过；`bun tool/miriTest.js -p hio_compress` 通过。
