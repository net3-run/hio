# 510 insGuard 未处理 insBench 返回的 skipped 行导致 TypeError 崩溃
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `tool/insBench.js:356-362, 561-562, 826-858`
  - `tool/insGuard.js:295-351, 430-463, 520, 611, 636`
- 证据：
  - `tool/insBench.js` 在单行测量遇到无法归一化或 `span` 超限时通过 `skipRun` 生成 `{ scene, imp, unit: '', skipped: true, skip_reason }`（无 `instr`/`cycle`/`cv_instr`/`cv_cycle` 字段），并在 `858` 行打印 `{ host, row: res }` 后以默认 `fail_code = ST_OK`（`0`）退出：
    ```js
    // tool/insBench.js:356-362
    const skipRun = (item, reason) => ({
      scene: item.scene,
      imp: item.imp,
      unit: '',
      skipped: true,
      skip_reason: reason
    })
    ```
  - `tool/insGuard.js:295-351` 中的 `rowMeasure` 仅在 `out.exitCode !== 0 || out.signal !== null` 时重试或返回 `null`，解析 JSON 后只校验了 `row === undefined || row.scene !== item.scene || row.imp !== item.imp`，未检查 `row.skipped`，直接将 `{ skipped: true, skip_reason }` 返回给调用方：
    ```js
    // tool/insGuard.js:337-351
    const row = JSON.parse(out.stdout.slice(at)).row
    if (row === undefined || row.scene !== item.scene || row.imp !== item.imp) {
      ...
    }
    return row
    ```
  - 随后 `--update` 分支（`tool/insGuard.js:520` `row.instr.toFixed(2)`）和校验分支（`tool/insGuard.js:611, 636` `row.instr.toFixed(2)`）均直接访问 `row.instr.toFixed(2)`。
- 影响：
  - 当任一受保护行触发 `insBench.js` 的 `skipRun` 时，`insGuard.js` 不会触发重试，也不会将其记入 `measure_skip_li` 并安全中止 `--update`（`456-463`），而是直接抛出未捕获的 `TypeError: Cannot read properties of undefined (reading 'toFixed')` 崩溃。

## 目标
- `tool/insGuard.js` 的 `rowMeasure` 必须将 `insBench.js --json` 返回的 `row.skipped === true`（或缺少数值指标）识别为测量失败并返回 `null`，使其统一进入 `measure_skip_li` 与 `--update` 完整性拦截路径。

## 改法
- 将 `tool/insGuard.js` 中的 JSON 行解析与校验拆为独立纯函数（或复用导出函数供单元测试直接覆盖），在 `rowMeasure`（`tool/insGuard.js:295-351`）及该解析函数中：
  1. 若 `row.skipped === true`，记录告警日志（包含 `row.skip_reason`），视作一次测量失败并参与最多 `MEASURE_ATTEMPT` 次重试；
  2. 所有重试仍为 `row.skipped === true` 时返回 `null`，由 `tool/insGuard.js:431-463` 的既有 `measure_skip_li` 逻辑在 `--update` 时拒绝局部更新（`ERR_EXEC`），在比对模式下输出 `SKIP` 行而非抛出 `TypeError`。
- 在 `tool/insGuard.test.js` 补充 `row.skipped === true` 的回归用例（覆盖返回 `null` 与 `measure_skip_li` 处理）。

## 验收
- `bun test tool/insGuard.test.js` 全部通过（含新增 `row.skipped === true` 回归测试）。
- 在 Linux 具备 `perf stat` 的主机执行 `bun tool/insGuard.js` 与 `bun tool/insGuard.js --update`（必要时通过环境变量或受控桩模拟 `insBench` 输出 `{ host, row: { scene, imp, unit: '', skipped: true, skip_reason: '...' } }`），确认不再抛出 `TypeError`，校验模式报告 `SKIP`，`--update` 以 `ERR_EXEC` 拒绝局部写入基线。

标签: insGuard, insBench, 门禁可靠性

## 甄别结论

核对成立：`rowMeasure` 只看退出码与 `scene`/`imp`，未检查 `row.skipped`，`insGuard` 后续读取 `instr` 等字段会崩溃。

## 完成情况

- `tool/insGuard.js` 新增纯函数 `rowParse`：解析 `insBench --json` 输出并校验 `scene`/`imp`；`row.skipped === true`、缺行、JSON 不可读都返回失败原因（跳过原因带 `skip_reason`）。
- `rowMeasure` 把每轮解析失败（含 skipped 行）记入重试，最多 `MEASURE_ATTEMPT` 次；全部失败时输出含原因与 stderr 尾部的告警并返回 `null`，统一进入既有 `measure_skip_li` 与 `SKIP` 行路径，不再访问 `row.instr.toFixed`。
- `tool/insGuard.test.js` 的桩支持 `INS_FAKE_SKIP`，新增两个回归用例：`--update --only` 被拒且基线不变；比对模式报 `could not measure` 且不出现 `TypeError`。
- 验证：`bun test tool/insGuard.test.js tool/lib/base/skip.test.js` 9 通过 0 失败；`bun fmt --check` 通过。
- 说明：比对模式下所有选中行都被跳过时，`cmp_cnt == 0` 会按既有逻辑以非零码退出并列出跳过行，这是预期行为。
