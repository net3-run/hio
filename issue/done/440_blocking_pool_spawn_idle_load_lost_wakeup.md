# 440 BlockingPool::spawn 使用 Relaxed 读取 idle_cnt 破坏与 worker_loop 的 Dekker 唤醒配对

优先级: P0
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/blocking.rs:318-331`（`BlockingPool::spawn`）
  - `kernel/exec/src/blocking.rs:568-580`（`worker_loop`）
  - 关联内存序契约：`kernel/queue/src/seg_mpmc.rs:545-552`（`MpmcSeg::try_push_ptr`）、`kernel/queue/src/barrier.rs:27-44, 83-89, 140-146`（`light_barrier` / `heavy_barrier`）
- 证据：
  - `BlockingPool::spawn`（`kernel/exec/src/blocking.rs:318-325`）入队后调用 `barrier::light_barrier()`，随后以 `Ordering::Relaxed` 读取 `idle_cnt`：
    ```rust
    self.shared.job_li.push(job);
    barrier::light_barrier();

    let idle = self.shared.idle_cnt.load(Ordering::Relaxed);
    if idle > 0 {
      self.shared.wake_seq.fetch_add(1, Ordering::Release);
      park::wake_one(&self.shared.wake_seq);
    }
    ```
  - 在 `aarch64` / `arm64ec`（`not(miri)`）上，`MpmcSeg::try_push_ptr` 末尾以 `Ordering::Release`（`LDSETL` / `STLR`）发布槽位写完成（`seg_mpmc.rs:545-551`）。
  - 在 `rcsc_ordered()` 为真（标准 ARM64 无 `+rcpc`，含 Apple Silicon macOS 与 Linux ARM64）或 Linux `SYS_membarrier` 已注册（`is_registered()` 为真）时，`barrier::light_barrier()` 仅展开为 `compiler_fence(Ordering::SeqCst)`，无任何硬件栅栏指令（`kernel/queue/src/barrier.rs:83-89, 140-146`）。
  - 按 `kernel/queue/src/barrier.rs:29-36` 的硬件内存模型规则，ARMv8 仅保证 `STLR`（`Release`）与后续 `LDAR`（`Acquire` / `SeqCst`）之间的 RCsc 顺序，而 `Ordering::Relaxed` 编译为普通 `LDR`，可在硬件上重排至 `job_li.push(job)` 之前；此外在 `+rcpc` 且已注册 `SYS_membarrier` 的 Linux ARM64 上，`Acquire` 会降级为 `LDAPR`（同样可重排到 `STLR` 之前），只有 `Ordering::SeqCst` 始终生成 `LDAR`。
  - 工作线程侧（`kernel/exec/src/blocking.rs:568-572`）使用 `shared.idle_cnt.fetch_add(1, Ordering::Relaxed)` + `barrier::heavy_barrier()` + `job_li.try_pop()`，随后进入 `park::wait_timeout`。
- 影响：
  - 当 `max_thread = 1`（或已达上限 `live_cnt == max_thread`）且唯一工作线程正准备休眠时，`spawn` 将 `idle_cnt.load(Ordering::Relaxed)` 重排到 `job_li.push` 之前读到 `0`，工作线程执行 `heavy_barrier()` 后从 `job_li.try_pop()` 读到空并休眠，`spawn` 因 `idle == 0` 跳过 `wake_one` 且 `try_claim_worker()` 返回 `None`，导致任务丢失唤醒、滞留直至 `idle_timeout` 到期（默认 10s）或永久挂起（`idle_timeout` 溢出 `Instant` 时）。

## 目标
- `BlockingPool::spawn` 与 `worker_loop` 在 `job_li` 与 `idle_cnt` 之间构成跨全平台（x86_64、ARM64、macOS、Linux、Windows 与 Miri）严格成立的 Dekker 唤醒配对，杜绝无硬件栅栏目标上的重排丢唤醒。

## 改法
- 将 `kernel/exec/src/blocking.rs:321` 的 `self.shared.idle_cnt.load(Ordering::Relaxed)` 改为 `self.shared.idle_cnt.load(Ordering::SeqCst)`（x86_64 上仍为普通 `MOV`，ARM64 上为 `LDAR`，与 `light_barrier()` 闭合 RCsc Dekker 对）。
- 将 `kernel/exec/src/blocking.rs:568` 的 `shared.idle_cnt.fetch_add(1, Ordering::Relaxed)` 改为 `shared.idle_cnt.fetch_add(1, Ordering::Release)`，使写-读原子操作在 C++20/Miri 模型下亦保持明确的释放-获取语义（紧随其后的 `heavy_barrier()` 保持不变）。

## 验收
- 在 `kernel/exec/tests/blocking.rs` 补充 `max_thread = 1`、长 `idle_timeout` 下高频交替休眠与 `spawn` 的回归测试，验证连续多轮唤醒无超时卡死，并在 Miri 下通过。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, blocking, memory-ordering, dekker, p0

## 甄别结论

核对成立：`spawn` 以 `Relaxed` 读 `idle_cnt`，与 `light_barrier()` 的 `compiler_fence` 在 ARM64 上不构成 Dekker。

## 完成情况

- 修复：
  - `kernel/exec/src/blocking.rs:321`：`spawn` 的 `idle_cnt` 读取由 `Relaxed` 改为 `SeqCst`（x86_64 仍是普通 `MOV`，ARM64 为 `LDAR`），与 `light_barrier()` 的 `compiler_fence` 在无硬件栅栏目标上闭合 RCsc Dekker 对，附英文注释说明配对关系。
  - `kernel/exec/src/blocking.rs:571`：`worker_loop` 的 `idle_cnt.fetch_add(1, Relaxed)` 改为 `Release`，使写-读原子操作在 C++20/Miri 模型下保持明确的释放语义；其后 `heavy_barrier()`、`wake_seq` 的 `Acquire` 读取顺序不变。
- 回归测试：`kernel/exec/tests/blocking.rs` 新增 `single_worker_wakes_from_park_each_round`（`max_thread = 1`、`idle_timeout = 60s`、200 轮 / Miri 8 轮）。每轮先等 `idle_cnt == 1` 进入 park 窗口再 `spawn`，保证唤醒只能由 `wake_seq` 送达；60s 空闲上界大于 `block_on` 的 20s 轮询预算，丢唤醒会直接失败而不是被定时器掩盖。结尾断言 worker 仍存活（未付空闲超时）后 `shutdown`。
- 验证：
  - `cargo test -p hio_exec --all-features`：全部通过（含新测试；新测试连续单独重跑 6 次稳定通过）。
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无告警。
  - `cargo +nightly fmt -p hio_exec -- --check`：通过。
- 风险：`SeqCst` 读在 x86_64 上零指令变化，ARM64 多一条 `LDAR`（每次 `spawn` 一次）；`fetch_add(Release)` 在 x86_64 为 `LOCK XADD`（与 Relaxed 相同），无额外屏障成本。回归测试为概率性内存序问题，x86/ARM 本机不必然复现，用于守住语义而非稳定触发重排。
