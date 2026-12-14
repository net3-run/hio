# 515 insBench pairReport 仅检查第 0 轮 skipped 导致后续轮次跳过时产生 NaN
优先级: P2
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `tool/insBench.js:646-675`
- 证据：
  - `pairReport` 在 `repeat_cnt` 轮（默认 `REPEAT_PAIR = 3`）测量中逐轮执行 `rowMeasure` 并将结果分别推入 `base_li` 和 `cur_li`（`647-649`）。
  - 当任意轮次触发 `skipRun` 时，返回对象为 `{ scene, imp, unit: '', skipped: true, skip_reason }`，不含 `instr`、`cycle`、`ns`、`span`、`wall_s`、`retry_cnt` 等数值字段。
  - 然而聚合处仅检查了索引 `0`：
    ```js
    // tool/insBench.js:672-674
    if (base_li[0]?.skipped) return [base_li[0], cur_li[0] ?? base_li[0]]
    if (cur_li[0]?.skipped) return [base_li[0], cur_li[0]]
    return [reduceRun(base_li, base_item), reduceRun(cur_li, cur_item)]
    ```
- 影响：
  - 若第 `0` 轮成功测量，而第 `1` 或第 `2` 轮发生 `skipRun`（例如某轮 `span > SPAN_MAX`），`base_li[0]?.skipped` 与 `cur_li[0]?.skipped` 均为假，函数继续调用 `reduceRun` 对包含 `undefined` 数值字段的列表求 `median`/`cvPct`，最终输出或写入报告 `NaN`。

## 目标
- 在 `pairReport` 的任意轮次中，只要 `base_li` 或 `cur_li` 存在任意 `skipped` 元素，整对场景即按约定安全标记为 skipped 返回，绝不将含 `skipped` 项的列表传入 `reduceRun`。

## 改法
- 将 `tool/insBench.js:672-673` 修改为查找首个跳过项：
  ```js
  const base_skip = base_li.find((r) => r.skipped),
    cur_skip = cur_li.find((r) => r.skipped)
  if (base_skip) return [base_skip, cur_skip ?? cur_li[0] ?? base_skip]
  if (cur_skip) return [base_li[0], cur_skip]
  ```
  并可提取成纯函数配合单测验证多轮中第 1/2 轮跳过时的行为。

## 验收
- `bun test tool/insGuard.test.js` 通过；若在 `tool/` 新增/扩充纯函数单测，覆盖 `base_li = [ok, skipped]` 与 `cur_li = [ok, skipped]` 不返回 `NaN`。
- 在 Linux 具备 `perf stat` 的主机执行 `bun tool/insBench.js --base <binA> --cur <binB> --scene <scene>`，确认正常对比与任意轮次 skipped 处理均无 `NaN` 产出。

标签: insBench, 健壮性, 工具链

## 甄别结论

核对成立：`pairReport` 仅检查第 0 轮 `skipped`，后续轮跳过会让 `reduceRun` 吃到缺字段行。

## 完成情况

- 新增 `tool/lib/base/skip.js` 的纯函数 `pairSkip(base_li, cur_li)`：检查两边的每一轮，任一侧出现 `skipped === true` 即返回该跳过项与另一侧首轮（或自身），全部有数值时返回 `undefined`。
- `tool/insBench.js` 的 `pairReport` 改用 `pairSkip`，不再只检查索引 0；含 skipped 项的列表不会进入 `reduceRun`。
- 新增 `tool/lib/base/skip.test.js` 覆盖第 1 轮跳过、两侧各自跳过与无跳过三种情况。
- 验证：`bun test tool/insGuard.test.js tool/lib/base/skip.test.js` 9 通过 0 失败；`bun fmt --check` 通过。
