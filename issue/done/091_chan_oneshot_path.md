# 091 消除 hio_chan 根目录重复的 oneshot 类型路径

优先级: P2
批次: R9
前置依赖: 无

## 甄别结论
- 成立：`kernel/chan/src/lib.rs` 既 `pub mod oneshot;`，又在根 `pub use oneshot::{OneshotPool, OneshotRx, OneshotTx};`，同一组类型有两条公开路径。
- 已核实根路径的在仓使用点：
  - `kernel/chan/tests/oneshot_race.rs`：`OneshotPool` 从根导入，`OneshotRx` / `OneshotTx` 已从 `oneshot` 模块导入。
  - `hio/src/lib.rs` 的 `hio::chan` 门面从 `hio_chan` 根再导出 `OneshotRx` / `OneshotTx`，并单独再导出 `oneshot` 模块。
  - `kernel/chan/tests/oneshot_null.rs` 已从模块导入池。
- 更正原文：`kernel/chan/examples/mem_audit.rs` 第 41、161、162 行用的是 `hio_queue` 的独立 oneshot 类型，不是 `hio_chan` 的根路径，示例无需改动。
- 外部 `anydb` 不在本仓，无法核实；门面同时保留 `hio::chan::OneshotRx/Tx` 与 `hio::chan::oneshot` 两条路径，避免下游破坏。
- 更正原文：门面从未在 `hio::chan` 根导出 `OneshotPool`，只导出收发端。

## 现象
- 维护者需要在根与模块两处同步类型清单。
- 同一测试文件从两个层级导入同一组类型，容易产生重复与歧义。
- `hio_chan` 的根再导出与仓库“禁止二次导出”的规范冲突。

## 目标
- `hio_chan` 只在公开的 `oneshot` 模块提供 `OneshotPool`、`OneshotTx`、`OneshotRx`。
- `hio` 门面继续支持 `hio::chan::OneshotRx`、`hio::chan::OneshotTx` 与 `hio::chan::oneshot::{...}` 两种导入方式。
- `hio_queue` 的同名类型独立定义，保持原样。

## 改法
- 删除 `kernel/chan/src/lib.rs` 根的 `pub use oneshot::{...}`，保留 `pub mod oneshot;`。
- `kernel/chan/tests/oneshot_race.rs` 改为从 `oneshot::{self, OneshotPool, OneshotRx, OneshotTx}` 一次导入。
- `hio/src/lib.rs` 的 `pub use hio_chan::{...}` 列表中，把 `OneshotRx, OneshotTx, oneshot` 三项合并为 `oneshot::{self, OneshotRx, OneshotTx}`，不新增门面路径。
- 不改 `hio_queue`、示例 `mem_audit.rs` 与 README 中的类型名描述。

## 验收
- 在 `hio/tests/chan_e2e.rs` 增加门面路径用例：同时从 `hio::chan::{OneshotRx, OneshotTx}` 与 `hio::chan::oneshot::{self, OneshotPool}` 导入，构造 `channel()` 并用两种类型标注收发，再从池构造并完成一次收发。
- 运行 `./test.sh -p hio_chan -p hio`。
- 运行 `cargo +nightly clippy -p hio_chan -p hio --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`bun tool/miriTest.js -p hio_chan`、`bun tool/sliceCheck.js`、`./tool/consumerSmoke.sh --path`、`bun tool/winCheck.js`。

标签: chan, pub, anydb
