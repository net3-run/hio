# 001 补齐 sliceCheck 特性切片与 Miri 纯内存包覆盖
优先级: P2
批次: R0
前置依赖: 无

## 现象
1. `tool/sliceCheck.js:136-148` 的 `EPOLL_SLICE_LI` 缺少 `'ktls'` 与 `'tcp,ktls'`，而 `kernel/epoll/Cargo.toml` 已定义 `ktls` feature 且同文件的 `URING_SLICE_LI` 与 `KTLS_TREE_LI` 均覆盖 `ktls`。
2. `tool/sliceCheck.js:244-247` 对 `hio_trait` 仅检查 `SLICE_BASE`（未测 `std`、`idle`），对 `hio_chan` 仅检查 `'rt'`（未测 `spin-stats`）。
3. `tool/lib/base/const.js:22-43` 的 `CORE_PKG_LI` 未纳入纯内存且无 OS 系统调用的 `hio_http_base`（含 `http/http_base/src/grammar.rs:325` `unsafe` SWAR `read_unaligned`）、`hio_http1`（含 7 处 `unsafe`）、`hio_quic_dcid` 与 `hio_cert_trait`，导致 `bun tool/miriTest.js` 漏测 `hio_http_base` 与 `hio_http1` 的 `unsafe` 路径。

## 目标
补全 `tool/sliceCheck.js` 的特性切片矩阵，并将纯内存 crate 纳入 `CORE_PKG_LI` 接受 Miri Tree Borrows + strict provenance 门禁检查。

## 改法
1. 在 `tool/sliceCheck.js`：
   - `EPOLL_SLICE_LI` 追加 `'ktls'`、`'tcp,ktls'`。
   - 对 `hio_trait` 与 `hio_chan` 改为 `await sliceEach(pkg, '', featureLi(pkg))`（与其他包保持一致，由 manifest 驱动）。
2. 在 `tool/lib/base/const.js` 的 `CORE_PKG_LI` 追加 `'hio_http_base'`、`'hio_http1'`、`'hio_quic_dcid'`、`'hio_cert_trait'`（验证 `hio_http_base`/`hio_http1` 不依赖 `ihash` 的 aarch64 AES 内联汇编；若依赖则按 `SKIP_ARCH_MAP` 规则显式标注）。
3. 同步更新 `review.md` R11/R12 验证命令列表。

## 验收
- `bun tool/sliceCheck.js` 全绿通过。
- `bun tool/miriTest.js -p hio_http_base -p hio_http1 -p hio_quic_dcid -p hio_cert_trait` 全绿通过。

标签: gate, miri, slice-check

## 结论

- 结论: VALID
- 提交: 8c1342d（cherry-pick 自 7db67cc，保留 -x 来源）
- 门禁结果:
  - `bun tool/sliceCheck.js`：通过（slice check passed）
  - `bun tool/miriTest.js -p hio_http_base -p hio_http1 -p hio_quic_dcid -p hio_cert_trait`：通过（miri tests passed）
- 环境说明: 宿主 `~/.cargo/config.toml` 配置了 `CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER=kache test-runner`，会让 cargo-miri 生成的 JSON 执行体被 kache 直接执行而报 Permission denied；门禁在 `env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER` 下执行通过。与代码无关，无需改代码。
- 对原始判断的修正: 无。
