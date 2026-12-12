# 021 ShmPagedSlab 载荷写入误用逐字 Release 内存序
优先级: P1
批次: R2
前置依赖: 无

## 现象
`kernel/queue/src/shm_slab.rs:206-232` 的 `write_payload_atomic` 文档注释明确写着：
`/// Atomically writes val bytes into dst using AtomicU64/AtomicU8 relaxed stores.`
且唯一两处调用点 `try_claim_slot`（第 459 行）与 `update`（第 532 行）均在 `write_payload_atomic` 返回后紧接 `st_gen.store(pack_state(TAG_LIVE, ...), Ordering::Release)` 发布状态（第 457 行注释也说明该 `Release` 存储已对之前所有载荷写入定序）。

然而 `write_payload_atomic` 循环体内实际对每个 8 字节字与每个尾部字节都使用了 `Ordering::Release`（第 223、230 行）：
```rust
atom.store(word, Ordering::Release);
...
atom.store(byte, Ordering::Release);
```
在 ARM64 等弱内存序架构上，每写 8 字节都会发射一条 `STLR` 存储释放屏障指令，而非普通 `STR`（`Ordering::Relaxed`），造成显著的写路径额外屏障开销。

## 目标
将 `write_payload_atomic` 内部的逐字/逐字节原子存储改为 `Ordering::Relaxed`，仅由调用方末尾对 `state_gen` 的一次 `Ordering::Release` 存储统一建立 happens-before 关系。

## 改法
将 `kernel/queue/src/shm_slab.rs:223` 与 `:230` 的 `Ordering::Release` 改为 `Ordering::Relaxed`。

## 验收
- `cargo +nightly clippy -p hio_queue --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_queue` 与 `bun tool/miriTest.js -p hio_queue` 全绿通过。

标签: perf, atomic-ordering, shm

## 结论

- 结论: INVALID（原 issue 的优化前提不成立）
- 提交: 3d11e03（cherry-pick 自 1f9c453，仅文档改动，无行为变更）
- 修正原因: 逐字 `Release` 存储不是多余的屏障，而是 Release 链的一部分：它先把 `TAG_WRITING` 转换锚定到载荷之前，并保证各 chunk 之间的顺序；因此读取方即使 `state_gen` 重读拿到旧值，也不会看到字段混合的快照。调用方末尾对 `state_gen` 的 `Release` 再发布完整载荷。若改为 `Relaxed` 会削弱该保证。
- 门禁结果:
  - `./test.sh -p hio_queue`：通过（103 passed, 4 skipped）
  - `env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER cargo miri test -p hio_queue`：通过（全部 test result ok）
- 对原始判断的修正: 原 issue 声称“仅由调用方一次 Release 统一建立 happens-before”即可，实际遗漏了 `TAG_WRITING` 转换与分块写入之间的顺序要求，故不作性能改动。
