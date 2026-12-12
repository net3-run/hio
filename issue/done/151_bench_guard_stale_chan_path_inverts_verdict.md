# 151: `tool/benchGuard.js` 硬编码过期路径 `chan/src/shared.rs`，导致 `ASYNC_SC_MAX_BOUND` 静默读取失败并反转吞吐量判定

优先级: P1
批次: R11
前置依赖: 无

## 结论（HEAD `ca3927d` 复核）

有效。`chan` crate 已迁入 `kernel/chan/`，常量实际位于
`kernel/chan/src/shared.rs:55`（`ASYNC_SC_MAX_BOUND: usize = 256`），而
`tool/benchGuard.js:57` 仍指向 `chan/src/shared.rs`。读取失败被
`boundRead()` 的 `catch` 吞掉并返回 `null`，下游出现两种错误结果：

- Linux（`light_free === true`）：`item.cap <= bound` 因 `bound === null`
  为假，`spsc_b100` / `mpsc4_b100` 落入 `sc / auto >= 1.15` 分支。两端在
  `cap <= ASYNC_SC_MAX_BOUND` 时本应走同一 SC 实现，该断言要求凭空 1.15×
  加速，必然误报失败。
- macOS / Windows（`light_free === false`）：同一分支以
  `ok = true` 静默跳过，容量规则完全没有执行。

两条路径都使该 guard 失去意义：一条阻断 CI，一条给出假绿。

## 触发条件

运行 `./tool/benchGuard.js`（任意平台）。只要 `BOUND_SRC` 路径不存在，
`boundRead()` 就返回 `null`，`boundCheck()` 前置校验与
`cap <= ASYNC_SC_MAX_BOUND` 的吞吐分支同时失效。

## 影响

`benchGuard.js` 是 `ASYNC_SC_MAX_BOUND` 容量规则的唯一自动化守卫；
路径过期后该规则在 Linux 上误报、在其他平台静默跳过，无法阻止
park 密集端点相对 forced-asymmetric 孪生端点的性能回归。

## 修复方案

1. `BOUND_SRC` 改为 `ROOT + '/kernel/chan/src/shared.rs'`。
2. `boundRead()` 不再降级：`readFile` 失败或正则不匹配时向 `stderr`
   输出 `error:` 并 `exit(ERR_EXEC)`，返回值恒为数字。
3. 删除 `boundCheck()`、`cap <= bound` 分支与汇总行中的 `bound === null`
   死分支，使容量判定始终可执行。

## 验收标准

- `./tool/benchGuard.js --round 1 --sec 0.05` 输出 `bound 256`，
  `spsc_b100` / `mpsc4_b100` 的判定列为 `auto / sc <= 1.15`，
  不再出现 `cannot read .../chan/src/shared.rs` 警告，最终 `PASS` 且
  退出码为 0。
- `node --check tool/benchGuard.js` 通过。

## 开发记录

- 2026-12-12：修正路径与 `boundRead()` 错误处理，删除 `null` 分支；
  macOS 实测 `bound 256`、四行全 PASS、`light barrier free false`，
  耗时 9.1 s，退出码 0。

## 修复记录

- `tool/benchGuard.js`：`BOUND_SRC` 指向 `kernel/chan/src/shared.rs`；
  `boundRead()` 在读取失败或正则不匹配时输出 `error:` 并
  `exit(ERR_EXEC)`，不再返回 `null`；删除 `boundCheck()`、`cap <= bound`
  判定与汇总行中的 `bound === null` 分支。
- 验证：`node --check tool/benchGuard.js` 通过；
  `./tool/benchGuard.js --round 1 --sec 0.05` 输出 `bound 256`，
  `spsc_b100` / `mpsc4_b100` 走 `auto / sc <= 1.15`，4/4 PASS，
  退出码 0。
- 本修复不影响任何 crate 源码，`./test.sh` 无需重跑。
