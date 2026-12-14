# 792 hio_chan 中文 README 唤醒协议容量阈值与种类列表漂移

优先级: P3
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/i18n/zh/README.md:21`
  - `kernel/chan/i18n/zh/README.md:46-47`
  - 对照源码与下文：`kernel/chan/src/shared.rs:55`、`kernel/chan/i18n/zh/README.md:215`、`kernel/chan/src/mpsc.rs:42`、`kernel/chan/src/mpmc.rs:40`
- 证据：
  - `kernel/chan/i18n/zh/README.md:21` 仍写为「小容量（`cap <= 8`）与其余平台保持对称 SC，见 `shared::async_sc_bounded`」，而同文件第 `215` 行已更新为 `cap <= ASYNC_SC_MAX_BOUND（256）`，与 `kernel/chan/src/shared.rs:55` 中 `pub(crate) const ASYNC_SC_MAX_BOUND: usize = 256;` 一致，前后矛盾。
  - `kernel/chan/i18n/zh/README.md:46-47` 文件布局说明只列出 `Ring`、`One`、`Seg`、`Null`，遗漏了已在下文第 `157`、`166`、`168` 行介绍的 `SegFifo`（`mpsc::SegFifo` 与 `mpmc::SegFifo`）。
- 影响：
  - 读者在文件开头「核心特点」中读到过时的 `cap <= 8` 阈值与不完整的种类列表，与后文及源码行为不一致。

## 目标
- 使 `kernel/chan/i18n/zh/README.md` 中的 `ASYNC_SC_MAX_BOUND` 阈值描述及 `mpsc` / `mpmc` 种类别名清单与当前源码一致。

## 改法
- 修改 `kernel/chan/i18n/zh/README.md`（不手改生成的 `README.md` 与 `i18n/en/README.md`）：
  - 第 `21` 行将 `异步端点` 改为 `跨线程端点`，并将 `cap <= 8` 更正为 `cap <= ASYNC_SC_MAX_BOUND`（`256`）（遵循 `./skill/doc.md` 规范，与第 `215` 行保持一致）。
  - 将第 `24-30` 行 `## 特性门控` 的 Markdown 表格改写为无序列表（遵循 `./skill/doc.md` 禁用表格规范）。
  - 在 `## 文件布局` 补充 `src/spin_stat.rs`，第 `46-47` 行补充 `SegFifo`。
  - 补全 `TypedSelect::select_with_timer`、`OneshotRx`（`Future`、`recv_with_timer`、`recv_timeout_async`、`bind_ui_wake`）与 `WaitGroup`（`wait_async`、`bind_ui_wake`）说明，并顺带修正 `kernel/chan/src/mpmc.rs:161` 文档注释笔误（`unbounded_block_fifo` 误写为自身）。

## 验收
- 人工核对 `kernel/chan/i18n/zh/README.md` 与 `kernel/chan/src/shared.rs:55`、`kernel/chan/src/mpsc.rs`、`kernel/chan/src/mpmc.rs` 一致，且未修改自动生成的 `README.md` 与 `i18n/en/README.md`。
- 若已取得文档生成审批，再统一执行 `i18n-site` 与 `bun x mdt`；开发循环中仅修改中文源文档即可。

标签: chan, docs, readme

## 结论
- 修订 `kernel/chan/i18n/zh/README.md`：第 21 行更正为 `跨线程端点` 与 `cap <= ASYNC_SC_MAX_BOUND`（`256`），将 `## 特性门控` 表格改写为无序列表，补充 `src/spin_stat.rs`、`SegFifo` 及 `TypedSelect`/`OneshotRx`/`WaitGroup` 遗漏方法，并修正 `kernel/chan/src/mpmc.rs:161` 文档注释笔误。
- 验证：对照源码与 `./skill/doc.md` 核对通过，未手改生成的 `README.md` 与 `i18n/en/README.md`。
