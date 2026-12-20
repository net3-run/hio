# 984 为多核编排新增 run_each_with 并默认开启 NUMA 就近分配
优先级: P1
批次: R14
前置依赖: 无

## 现象
- `hio/src/rt/orch.rs:189-209` 中 `run_each` 硬编码 `RuntimeBuilder::new().pin_cpu(cpu).build_with_topo(topo)`，既未默认启用 `numa_local(!no_numa_local_env())`（`hio/src/rt/builder.rs:67` 默认 `false`），也不向调用方开放每核 `RuntimeBuilder` 配置能力。
- 对于「1 个控制核 + N 个数据核」的数据库拓扑（如 AnyDB 的 Infra 核与 SQL 工作核），无法在 `hio` 门面直接为控制核设置 `PollMode::Interrupt`、为数据核设置 `PollMode::BusyPoll`、`ProfilePreset::Latency`、`sq_cap`、`cq_mult` 或指定 `Backend`。

## 目标
- `run_each` 默认遵循 NUMA 就近内存分配策略（受既有环境变量开关控制）。
- 提供精简的 `run_each_with` 入口，支持按 `core_idx` 与 `CpuInfo` 精细配置每核运行时参数，不增加多余包装层。

## 改法
- 在 `hio/src/rt/orch.rs` 让 `run_each` 默认调用 `.numa_local(!no_numa_local_env())`（受 `#[cfg(feature = "mesh")]` 或将 `no_numa_local_env` 提升至 `driver.rs` 无条件可用）。
- 新增 `pub fn run_each_with<C, F, Fut, T>(core_cnt: usize, place: Placement, configure: C, f: F) -> io::Result<Vec<T>>`，其中 `C: Fn(usize, &CpuInfo, RuntimeBuilder) -> RuntimeBuilder + Sync`，直接复用 `run_each_in` 并将 `(core_idx, &cpu)` 传入 `configure`。
- 在 `hio/src/lib.rs` 根导出 `run_each_with`（与 `run_each` 并列）。

## 验收
- 在 `hio/tests/` 新增单测，验证 `run_each_with` 能按 `core_idx` 为不同核分别应用不同的 `PollBudget` / `sq_cap` 与 NUMA 策略。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio`、`bun tool/sliceCheck.js`、`./tool/consumerSmoke.sh --path`。

标签: rt, numa, poll-mode, topology, api
