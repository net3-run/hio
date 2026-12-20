# 982 优化 hio_exec 墙钟同步频率并暴露零系统调用缓存时钟
优先级: P1
批次: R8, R14
前置依赖: 981

## 现象
- `kernel/exec/src/exec.rs:804` 在每次 `submit_wait` 返回后无条件调用 `self.ctx.mark_wall_stale()`。
- 高并发短包 I/O 场景（如数据库每秒数万次 `park`/`unpark`）下，`kernel/exec/src/queue/ctx.rs:160-171` 的 `wall_clock_us_inner` 几乎每次都会命中 `wall_stale == true` 并退化为调用 `SystemTime::now()` 系统调用，使缓存墙钟机制失效。
- 同时 `hio_exec` 与 `hio::time` 尚未向单核数据库暴露零系统调用的核内缓存单调时钟（`cached_now_ns`）与按轮次/停顿边界采样的线程 CPU 时间基座接口，迫使 AnyDB 在每条 wire 帧频繁触发无法走 vDSO 的 `clock_gettime(CLOCK_THREAD_CPUTIME_ID)`。

## 目标
- 短停顿 I/O 循环下的 `wall_clock_us()` 不再每次 park 后触发 `SystemTime::now()` 系统调用，仅在长停顿或同步周期到达时重新锚定。
- 为数据库等低延迟单核应用提供零系统调用的核内缓存单调时钟与轮次级线程 CPU 时间基座。

## 改法
- 在 `Executor::block_on`（及 `try_block_on`）中仅当单次 `submit_wait` 实际停顿耗时超过阈值（例如 10 ms）或距上次同步达到 `RECLAIM_INTERVAL_NS`（1 s）时才调用 `mark_wall_stale()`；短停顿直接复用既有 `wall_epoch_us + elapsed_ns / 1_000` 外推。
- 在 `hio_exec` 暴露 `cached_now_ns()` / `try_cached_now_ns()`（直接读取当前核 `CoreInner` 中缓存的 `Cell<u64>`，零系统调用），并在 `hio::time` 统一导出。
- 评估并提供按调度轮次/park 边界刷新的线程 CPU 基座读取接口，供上层数据库按帧做轻量预算扣减与差值估算（仅在预算临近或重采样边界读取真实内核线程 CPU 时钟）。

## 验收
- 新增单测验证连续短 park 周期内多次调用 `wall_clock_us()` 不触发额外 `SystemTime::now()` 重同步；长 park 超过阈值后正确刷新墙钟锚点。
- 验证 `cached_now_ns()` 零系统调用返回最新轮次缓存单调时间。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_exec -p hio`、`bun tool/miriTest.js -p hio_exec`、`bun tool/auditAtomic.js`。

标签: exec, clock, perf, zero-syscall
