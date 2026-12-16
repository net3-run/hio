# 782 修正 `kernel/sync/i18n/zh/README.md` 违规表格并补充 `Watch` 接口说明
优先级: P3
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/sync/i18n/zh/README.md:23-38, 217-264`
  - 对照实现：`kernel/sync/src/lib.rs:52, 59, 71` 与 `kernel/sync/src/watch.rs`
- 证据：
  - `kernel/sync/i18n/zh/README.md:25-38` 的 `## 文件布局` 使用了 Markdown 表格（`| 文件 | 内容 |`），违反 `./skill/doc.md:32` 与 `./review.md:29`「禁止使用表格，并列信息改用无序列表」规范。
  - `kernel/sync/src/lib.rs:52, 59, 71` 公开导出了 `watch` 模块、`WatchClosed` 及 `Watch`、`WatchChangedFut`、`WatchRef`、`WatchRx`、`WatchTx`，而 `kernel/sync/i18n/zh/README.md:217-264` 的 `## 接口` 完全遗漏了 `watch` / `Watch` 相关说明（`## 核心特点` 与 `## 文件布局` 均已提及 `watch`）。
- 影响：
  - 文档格式不符合 `./skill/doc.md` 规范，且调用方在 `## 接口` 中查不到 `Watch` 的公开 API 与错误类型。

## 目标
- 使 `kernel/sync/i18n/zh/README.md` 符合 `./skill/doc.md` 格式要求，并在 `## 接口` 完整覆盖 `watch` / `Watch` 公开接口。

## 改法
- 阅读 `./skill/doc.md` 后更新 `kernel/sync/i18n/zh/README.md`：
  - 将 `## 文件布局`（`:25-38`）的 Markdown 表格改写为无序列表（`- \`src/...\`: ...`）；
  - 在 `## 接口` 补充 `### 状态广播` 小节（覆盖 `watch::channel`、`Watch`、`WatchTx`、`WatchRx`、`WatchRef`、`WatchChangedFut`），在 `### 多生产者单消费者通道` 补充公开的 `RecvFut`、`RecvManyFut`，并在 `### 错误` 补充 `WatchClosed` 说明；不手改生成文件 `README.md` 与 `i18n/en/README.md`。

## 验收
- 对照 `kernel/sync/src/lib.rs` 与 `./skill/doc.md` 核对 `kernel/sync/i18n/zh/README.md`；确认无 Markdown 表格、无加粗、`## 接口` 覆盖全部公开原语且未修改生成文件。

标签: sync, docs, drift

## 结论
- 修订 `kernel/sync/i18n/zh/README.md`：将 `## 文件布局` 表格改写为无序列表，新增 `### 状态广播` 覆盖 `watch::channel`/`Watch`/`WatchTx`/`WatchRx`/`WatchRef`/`WatchChangedFut`，并在 MPSC 与错误小节补齐 `RecvFut`/`RecvManyFut` 与 `WatchClosed`。
- 验证：对照 `kernel/sync/src/lib.rs` 与 `./skill/doc.md` 核对通过，未手改生成的 `README.md` 与 `i18n/en/README.md`。
