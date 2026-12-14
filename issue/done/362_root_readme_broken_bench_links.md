# 362 修复根文档 i18n/zh/README.md 两处目录迁移残留的悬空链接
优先级: P3
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `i18n/zh/README.md:19`
  - `i18n/zh/README.md:24`
  - `README.md:29,34`（由 `README.mdt` 与 `i18n/en/README.md` 生成）
- 证据：
  - `i18n/zh/README.md:19` 链接 `[评测报告](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md)` 指向的 `bench/suite/bench/i18n/zh/README.md` 在仓库中不存在；实际评测报告中文路径为 `bench/suite/i18n/zh/README.md`（已核对磁盘文件存在）。
  - `i18n/zh/README.md:24` 链接 `[hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)` 指向的 `bench_mem` 目录在仓库中不存在；`Cargo.toml:64` 与磁盘实际目录为 `bench/mem`。
- 影响：根中文 README 及据此同步生成的 `README.md` 与多语言 README 中的评测报告和内存证明链接均指向 404 路径。

## 目标
- `i18n/zh/README.md` 中所有仓库内链接均指向当前真实存在的目录与文件路径。

## 改法
- 按 `./skill/doc.md` 仅修改中文源文档 `i18n/zh/README.md`（不在循环中手改生成的 `README.md` 或 `i18n/en/README.md`）：
  - 第 19 行将 `https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md` 改为 `https://atomgit.com/net3/hio/blob/main/bench/suite/i18n/zh/README.md`。
  - 第 24 行将 `https://atomgit.com/net3/hio/tree/main/bench_mem` 改为 `https://atomgit.com/net3/hio/tree/main/bench/mem`。
- 波末收口经用户审批后统一执行 `i18n-site` 与 `bun x mdt .` 重新生成各语言译文与根 `README.md`。

## 验收
- 核对 `i18n/zh/README.md:19,24` 链接路径与仓内实际路径 `bench/suite/i18n/zh/README.md`、`bench/mem` 一致。
- 运行 `git diff --check -- i18n/zh/README.md` 退出码为 0。
- 波末用户审批后运行 `i18n-site` 与 `bun x mdt .`，确认生成后的 `README.md` 与 `i18n/en/README.md` 不再包含 `bench/suite/bench/` 与 `tree/main/bench_mem`。

标签: documentation, readme, drift

## 甄别结论（2026-12-14）

- 成立：`bench/suite/bench/i18n/zh/README.md` 与 `bench_mem` 均不存在；实际为 `bench/suite/i18n/zh/README.md` 与 `bench/mem`。同一错误也存在于 `i18n/en/README.md` 与生成的根 `README.md`（第 29、34 行）。
- 目标修正：不止改中文。en 是 `README.mdt` 的来源，必须同时修 `i18n/en/README.md` 与 `i18n/zh/README.md`，再 `bun x mdt .` 重新生成根 `README.md`，否则根文档仍是 404。
- 待实现（lane governance_docs）。

## 完成情况（2026-12-14）

- 实现：`i18n/zh/README.md` 与 `i18n/en/README.md` 同时修正评测报告与内存证明链接，`bun x mdt .` 重新生成根 `README.md`。
- 验证：三处文件对 `bench/suite/bench` 与 `tree/main/bench_mem` 零命中；目标路径存在。其余语言译文待波末 `i18n-site` 重生成。
