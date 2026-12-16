# 450 Sharded DoneSignal 缺少 SeqCst 栅栏导致停机丢失唤醒
优先级: P0
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/mesh/src/sharded/done.rs:31-46` (`DoneSignal::mark_done`, `DoneSignal::poll_done`)
  - `kernel/mesh/src/sharded/wake.rs:27-64` (`WakeSlot::set_waker`, `WakeSlot::wake_take`)
  - 调用链：`Sharded::stop` (`kernel/mesh/src/sharded/mod.rs:363-374`) -> `DoneSignal::poll_done`；工作线程退出 -> `DoneGuard::drop` (`kernel/mesh/src/sharded/done.rs:63-66`) -> `DoneSignal::mark_done`
- 证据：
  - `DoneSignal::mark_done` 先写 `self.done.store(true, Ordering::Release)`（第 32 行），随后调用 `self.waiter.wake_take()`（第 33 行），后者调用 `RetireSlot::swap_out`（`kernel/queue/src/retire_slot.rs:83`）执行 `self.current.swap(ptr::null_mut(), Ordering::AcqRel)`。
  - `DoneSignal::poll_done` 先读取 `self.done.load(Ordering::Acquire)`（第 37 行），未就绪时调用 `self.waiter.set_waker(waker)`（第 40 行，首次注册或更换 waker 时通过 `RetireSlot::replace` 执行 `self.current.swap(fresh, Ordering::AcqRel)`），随后再次读取 `self.done.load(Ordering::Acquire)`（第 41 行）。
  - 两侧对 `done`（`AtomicBool`）与 `waiter.waker.current`（`AtomicPtr<Waker>`）构成典型的双变量 Dekker Store-then-Load 协议，但两侧均只使用了 `Release` / `Acquire` / `AcqRel`，没有任何 `Ordering::SeqCst` 操作或 `fence(Ordering::SeqCst)`。
- 影响：
  - 在 Rust/C++20 抽象内存模型及弱序架构（如 ARM64 / POWER / Miri 模型）下，`Release`/`Acquire`/`AcqRel` 不参与 `SeqCst` 全序，`poll_done` 的第二次 `done.load(Acquire)` 可观测到 `false` 且 `mark_done` 的 `swap_out(AcqRel)` 可同时观测到 `null`，从而漏掉唤醒并导致 `Sharded::stop().await` 永久挂起。

## 目标
- 在 `DoneSignal::mark_done` 与 `DoneSignal::poll_done` 之间建立完整的 `SeqCst` Dekker 边，保证工作线程退出发布 `done = true` 与协调线程注册 `waker` 之间绝不发生双向重排丢唤醒。

## 改法
- 在 `kernel/mesh/src/sharded/done.rs` 引入 `core::sync::atomic::fence`：
  - 在 `DoneSignal::mark_done`（第 32 行 `self.done.store(true, Ordering::Release);` 与第 33 行 `self.waiter.wake_take();` 之间）插入 `fence(Ordering::SeqCst);`。
  - 在 `DoneSignal::poll_done`（第 40 行 `self.waiter.set_waker(waker);` 与第 41 行 `if self.done.load(Ordering::Acquire)` 之间）插入 `fence(Ordering::SeqCst);`。

## 验收
- 在 `kernel/mesh/tests/sharded.rs` 增加并发停机唤醒回归测试（高并发反复构造单核/多核 `Sharded` 并异步 `stop().await`，并在 Miri 下跑通），确保无挂起且无内存/数据竞争问题。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_mesh --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_mesh`
  - `bun tool/miriTest.js -p hio_mesh`

标签: mesh, sharded, atomics, dekker, lost-wakeup

## 甄别结论

核对成立：`done` 与 `waker` 构成双变量 Dekker，两侧均无 `SeqCst`。

## 完成情况

已修复。

- `kernel/mesh/src/sharded/done.rs`
  - `DoneSignal::mark_done`：`done.store(Release)` 与 `waiter.wake_take()` 之间插入 `fence(SeqCst)`。
  - `DoneSignal::poll_done`：`waiter.set_waker()` 与第二次 `done.load(Acquire)` 之间插入 `fence(SeqCst)`。
  - 两侧由 `Release`/`Acquire` 升级为 `SeqCst` Dekker 边，弱序架构下不再出现「双方都看不到对方」的漏唤醒。
- 回归测试 `kernel/mesh/tests/sharded.rs::sharded_stop_never_misses_the_done_signal`
  - 反复构造双 shard 并 `stop().await`（默认 200 轮，Miri 下 8 轮），用 10s 上界等待，漏唤醒即判定失败而非挂死。

验证：

- `cargo test -p hio_mesh -p hio_chan -p hio_dns --all-features` 通过
- `cargo clippy -p hio_mesh -p hio_chan -p hio_dns --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过
- 按任务约束未执行 `./test.sh` / `miriTest` / 工作区级 fmt 与 clippy。

风险：栅栏只在停机路径（每 shard 一次）增加一次全序开销，不进入热路径；行为无接口变化。
