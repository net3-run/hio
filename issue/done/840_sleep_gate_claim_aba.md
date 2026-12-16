# 840 SleepGate 旧唤醒会错误确认下一轮正在投递的唤醒
优先级: P0
批次: R2
前置依赖: 无

## 现象
- 位置：`kernel/queue/src/sleep_gate.rs:73`、`:79`、`:96`、`:111`、`:123` 只比较单字节状态。经 `kernel/exec/src/fast_wake.rs:77-105`，`kernel/mesh/src/wake.rs:130-152` 的消费者可以在生产者的 `notify_impl`（`:190-231`）返回前开始下一轮睡眠。失败时 `ClaimGuard::drop`（`:53-58`）只回滚仍为 PENDING 的状态。
- 证据：A 唤醒成功，目标核已醒，但 A 在执行 `mark_delivered` 前被抢占。目标核 `finish_sleep` 并再次 `prepare_sleep(|| false)` 入睡。B 认领新一轮，状态重新变成 PENDING。A 恢复并把 B 的 PENDING 改成 SIGNALED。B 的后端调用报错，回滚 CAS 失败。重试看到 SIGNALED 直接返回成功。macOS arm64 上通过本地路径独立消费者、两组屏障和可控 `RemoteWake` 实测，重试后状态为 3，后端仅调用 2 次，预期 3 次。
- 影响：`kernel/mesh/src/spawn.rs:313-338` 的任务已入队，按约定只重试通知也无法唤醒目标核。没有其他事件时可无限等待。`kernel/mesh/src/dispatch.rs:613` 亦走同一门。anydb 发布版依赖的调用位置包括 `db/valkey/queue/src/wake.rs:685-688` 与 `db/valkey/server/src/pubsub_inbox.rs:240`。

## 目标
- 每次投递的成功、失败和展开清理只能结算自身认领的睡眠轮次，新一轮失败后可正常重试。

## 改法
- 在 `hio_queue` 的 SleepGate 使用缓存行内的 AtomicUsize。空闲、已布防、已送达沿用小整数，PENDING 存放认领者独占的非零大小、至少四字节对齐栈标记的地址，读取时统一映射回原有状态枚举值。地址只作身份比较，不解引用。用同步闭包限定认领作用域，内部回滚守卫借用该标记至最终 CAS 完成，禁止移出凭据。活跃标记地址互异，无有限轮次回绕、跨门误用和堆分配。提交、报错和展开回滚只对本次地址做 CAS。复用 `kernel/queue/src/barrier.rs:297-318` 的等宽轻屏障探测，保留只读快路径和重屏障。
- 令 CoreState 复用该作用域接口，删除重复的 ClaimGuard，同步改 `kernel/exec/src/ui_wake.rs:107-111` 和 `kernel/chan/src/ui_wake.rs:58-65`、`:108-111`。移除无凭据的结算接口。保留 `hio_mesh::CoreWakeGate` 的构造、通知与睡眠接口，anydb 无需迁移，不新增门面转发。

## 验收
- 在 `kernel/mesh/tests/unit/wake.rs` 以屏障确定上述次序，断言 A 返回后 B 仍为 PENDING，B 报错后为 SLEEPING，第三次通知真实调用后端并成功。另测旧回滚和旧回调展开不得撤销新认领，多轮重置后旧回调仍无法结算当前认领。用本地路径独立消费者按 anydb 的 `CoreWakeGate::new_with_state` 调用复验。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_queue -p hio_exec -p hio_mesh -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_queue -p hio_exec -p hio_mesh -p hio_chan`、`bun tool/miriTest.js -p hio_queue -p hio_exec -p hio_mesh -p hio_chan`、`bun tool/auditAtomic.js`，Linux 执行 `bun tool/insGuard.js` 和 `bun tool/benchGuard.js`。

标签: hio_queue, hio_mesh, wake, aba

## 结论
- `SleepGate` 在同步回调存活期间用独占栈标记的地址标识认领。完成、报错和展开只结算本轮，`CoreState` 与 `CoreWakeGate` 共用同一实现，保留 `anydb` 现有调用路径。无需分配，也不依赖有限代号回绕。
- 屏障测试覆盖延迟成功、失败及展开跨多轮重置。独立消费者以 `cargo +nightly run --offline --release` 复验，后端由错误的两次调用恢复为三次。
- 验收所列 `cargo +nightly fmt`、定向 `clippy`、`./test.sh` 和 `bun tool/miriTest.js` 均通过。原子审计和 Linux 性能门禁由波末统一执行。
