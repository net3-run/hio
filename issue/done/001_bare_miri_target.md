# 001 裸机 Miri 默认矩阵漏跑唤醒相关测试

优先级: P2
批次: R0
前置依赖: 无

## 甄别结论
- 成立：`tool/miriTest.js` 的 `BARE_RUN_LI` 只有 `bare_ext_sim` 与 `bare_sim`，`bareRun` 未指定 `--test` 时直接使用该列表。`--all-features` 不会让 Cargo 额外执行其他集成测试目标。
- 成立：`kernel/bare/tests` 共有五个集成目标 `bare_ext_sim`、`bare_sim`、`wake_semantics`、`waker_alloc`、`waker_reentry`，后三个不在默认矩阵中。
- 成立：`gate.sh --miri` 调用 `bun tool/miriTest.js`（无包名），会经 `CORE_PKG_LI` 走到 `hio_bare` 的 `bareRun`，因此同一缺口也影响门禁。
- 修订：默认矩阵只覆盖集成测试目标，`--lib` 仍只在显式指定时运行，与原语义一致；目标顺序固定，避免每次运行顺序漂移。

## 目标
- 常规裸机 Miri 审查覆盖全部集成测试，仅 `bare_sim` 以宽松 provenance 运行。
- 显式 `--test` 复用同一模式映射，未知目标默认严格模式。

## 改法
- 在 `bareRun` 的无显式目标分支用 `cargo metadata` 读取 `hio_bare` 的测试目标，构造默认列表。
- 目标名 `bare_sim` 映射到 `BARE_FLAG`，其余目标映射到 `MIRI_FLAG`。显式 `--test` 走同一映射。
- 目标按名称排序，保持输出稳定；metadata 缺少目标时以非零退出。
- 保留 `--lib`、特性参数与 `--` 之后测试参数的原有语义。

## 验收
- `bun tool/miriTest.js -p hio_bare` 分别执行五个目标，后三个使用严格模式。
- `bun tool/miriTest.js -p hio_bare --test waker_reentry` 只执行该目标。
- `./gate.sh --miri` 的裸机部分使用相同目标与模式，任一目标失败即传播退出码。

标签: miri, bare, coverage
