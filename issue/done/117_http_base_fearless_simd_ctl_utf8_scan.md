# 117: 用 fearless_simd 向量化 HTTP 字段值控制字符扫描并融合 UTF-8 校验

优先级: P1
批次: R11
前置依赖: 无

## 结论（HEAD `4d9f214` 复核）

有效。`has_bad_ctl_impl` 每次用 `u64::read_unaligned` 读取 8 字节，配合约
10 条 SWAR 位运算判断控制字符；`http/http1/src/grammar.rs` 的 `field_split`
与 `http/http_base/src/grammar.rs` 的 `h2_field_err` 还会对同一个值先扫控制
字符、再跑一遍 `core::str::from_utf8`。改为运行时分发的原生向量宽度，并把
UTF-8 判定融合进同一次遍历，可以去掉第二次全量遍历。

实现要点：

- `fearless_simd` 1.3.0 已在 `Cargo.lock` 中（`icode` / `ihash` 的传递依赖），
  本次没有新增下载。启用 `force_support_fallback`，使 Miri 下的
  `Level::fallback()` 在 `dispatch!` 中始终有对应分支。
- `http/http_base/src/simd.rs` 用 `thread_local!` 缓存 `Level`，热路径不碰
  原子；`#[cfg(miri)]` 固定走标量回退。`dispatch!` 按 16/32/64 字节向量宽度
  单态化 `has_bad_ctl` / `has_bad_field_ctl`，不足一个向量的尾部走无分支标量
  循环。
- 新增 `validate_field_value`：一次向量扫描同时累计非法控制字符与
  `>= 0x80` 的非 ASCII 标志；发现控制字符立即返回 `Ctl`，否则仅在存在非
  ASCII 字节时调用 `from_utf8`，纯 ASCII 值完全跳过编码遍历。
- `field_split` 与 `h2_field_err` 改用融合入口，错误优先级保持
  `Name > Ows > Ctl > Value`；`h2_field_str_err` 的输入已是 `&str`，只保留
  控制字符扫描。删除 `swar.rs` 及其 `unsafe` 指针读取。

## 触发条件

每个 HTTP/1.1 字段行、HTTP/2 与 HTTP/3 字段值在解码或校验时都会经过该扫描；
长 Cookie、`User-Agent`、`Authorization`、CSP 与 `Link` 值位于最高频路径。

## 影响

旧实现每 8 字节一次标量迭代，且每个字段值至少遍历两遍；长头值解析吞吐受限。

## 修复方案

- `http/http_base/Cargo.toml`：新增 `fearless_simd = "1.3.0"` 与
  `force_support_fallback`。
- `src/simd.rs`：缓存 `Level`，`dispatch!` 生成向量实现；`scan_field` 单次
  返回 `(bad_ctl, non_ascii)`。
- `src/grammar.rs`：新增 `FieldValErr` 与 `validate_field_value`；
  `h2_field_err` 使用融合校验，`h2_field_str_err` 只查控制符。
- `http/http1/src/grammar.rs`：`field_split` 映射
  `Ctl -> Smuggling(TXT_BAD_VALUE)`、`Utf8 -> InvalidHeader(TXT_VALUE_UTF8)`。
- 删除 `src/swar.rs`，`lib.rs` 改挂 `mod simd`。

## 验收标准

- `cargo +nightly clippy -p hio_http_base -p hio_http1 -p hio_h2 -p hio_h3
  -p hio_req -p hio_srv --tests --all-targets --all-features -- -D warnings`
- `./test.sh`（全量）
- `bun tool/miriTest.js -p hio_http_base`
- 新增对拍测试：长度 `0..=200` 与全部向量边界、`0x00..=0xFF` 在每个探针偏移
  下与标量 oracle 一致；Miri 下按 16 步长抽样以控制解释开销。
- `cargo check --target x86_64-pc-windows-msvc -p hio_http_base -p hio_http1
  --all-features --tests` 通过；i686 上 `hio_http_base --all-features --tests`
  通过。`hio_http1` 依赖的 `hio_exec` 仍按 64 位布局固定尺寸与对齐，32 位全栈
  本就不支持，本次不改动该约束。

## 开发记录

- 2026-12-12：完成实现。受影响 6 个 crate 的测试 398 passed；全量
  `./test.sh` 为 2381 passed、4 skipped；`grammar` 与 `prefix_int` 的 Miri
  各 6/6 通过（需 `env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER` 绕开
  kache runner）；Windows msvc 交叉检查通过，i686 上 `hio_http_base` 通过。

## 修复记录

- 新增 `http/http_base/src/simd.rs`：`thread_local!` 缓存 `Level`，
  `#[cfg(miri)]` 走 `Level::fallback()`；`dispatch!` 单态化 16/32/64 字节
  向量体，`has_bad_ctl` / `has_bad_field_ctl` 的尾部走标量；`scan_field`
  一次遍历同时返回控制字符与非 ASCII 标志。
- `http/http_base/src/grammar.rs`：新增 `FieldValErr` 与
  `validate_field_value`；`h2_field_err` 改用融合校验，`h2_field_str_err`
  只查控制字符（`&str` 已保证 UTF-8）。
- `http/http1/src/grammar.rs`：`field_split` 改用 `validate_field_value`，
  `Ctl` / `Utf8` 分别映射到原有错误。
- 删除 `src/swar.rs` 与其 `unsafe` 裸指针读取；`lib.rs` 改挂 `mod simd`。
- `Cargo.toml` / `Cargo.lock`：新增 `fearless_simd = "1.3.0"`，启用
  `force_support_fallback`。
- `tests/grammar.rs`：新增长度 `0..=200`、全部向量边界与 `0x00..=0xFF`
  逐字节对拍；Miri 下按 16 步长抽样，并覆盖跨边界 UTF-8 与错误优先级。
- 验证：6 个相关 crate 398 passed；全量 `./test.sh` 2381 passed、4 skipped；
  Miri（`grammar` / `prefix_int`）各 6/6；Windows msvc 交叉检查通过，
  i686 上 `hio_http_base` 通过。
- 实机复核：c1（x86_64 Linux，AVX2 路径）全量 2619 passed、4 skipped；
  winyx（Windows 11 msvc）全量 2361 passed、11 skipped；macOS 全量
  2381 passed、4 skipped。
