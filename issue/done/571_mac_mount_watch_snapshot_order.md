# 571 MacMountWatch::mount_watch_next 并发快照乱序恢复会倒退基线并误报 Unmounted
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/mac/src/mount.rs:188-195`（`MacMountWatch` 仅有 `seeded: Cell<bool>` 与 `prev_li: RefCell<Vec<MountEvent>>`，无快照序号）
  - `kernel/mac/src/mount.rs:280-303`（`SeedOutcome` 与 `MacMountWatch::seed_or_diff`）
  - `kernel/mac/src/mount.rs:437-456`（`MacDriver::mount_watch_next` 的首轮建基线与稳态 diff 路径）
- 证据：
  1. `MountWatchDriver::mount_watch_next(&self, watch: &Self::MountWatch, ...)` 允许对同一 `MacMountWatch` 并发发起多个异步等待。`snapshot_mount_async(self)` 通过 `FsPool::run_blocking` 在后台线程读取 `getfsstat` 后再 `.await` 恢复到核心线程。
  2. 假设 Task A 先发起快照读到挂载变化前的旧表 `S1 = [/]`；期间发生新挂载 `/mnt`（`EVFILT_FS` 置位 `slot.dirty = true`）；Task B 后发起快照读到新表 `S2 = [/, /mnt]`。两者都在同一轮 `AuxDrain` 被唤醒后，执行器若先轮询 Task B 再轮询 Task A：
     - 首轮未建基线时（`!watch.seeded.get()`）：Task B 先执行 `seed_or_diff(S2, ...)` 将 `prev_li` 设为 `S2` 并返回 `Seeded`；随后 Task A 恢复并携带旧快照 `S1` 进入 `seed_or_diff`，此时 `seeded` 已为 `true`，`diff_mount_snapshot(&mut prev_li, S1, ...)` 将新表 `S2` 与旧表 `S1` 求差，错误向 `out_li` 输出 `MountEventKind::Unmounted`（对刚刚挂载的 `/mnt` 误报卸载）并把 `prev_li` 倒退回 `S1`。
     - 稳态阶段（`seeded == true`，第 449–456 行）存在完全相同的缺陷：Task B 用 `S2` 发出 `Mounted(/mnt)` 并更新 `prev_li = S2` 后，后恢复的 Task A 用更早采样的 `S1` 执行 `diff_mount_snapshot`，同样发出虚假 `Unmounted(/mnt)` 并将 `prev_li` 回退为 `S1`（随后再次触发又重复上报 `Mounted(/mnt)`）。
- 影响：同一 `MacMountWatch` 上并发调用 `mount_watch_next` 时，跨 `.await` 的快照乱序恢复会破坏单调基线、产出虚假 `Unmounted` 事件并在下一轮重复上报 `Mounted`。

## 目标
- 同一 `MacMountWatch` 上的并发 `mount_watch_next` 无论恢复次序如何，基线仅单调向前推进，已提交更新快照之后恢复的旧快照被丢弃，绝不倒退 `prev_li` 或误报虚假 `Unmounted` 事件。

## 改法
- 在 `kernel/mac/src/mount.rs` 中将 `MacMountWatch::seeded: Cell<bool>` 替换为 `next_seq: Cell<u64>` 与 `prev_seq: Cell<u64>`（`prev_seq == 0` 表示尚未建立基线，零额外堆分配）。
- 在 `MacDriver::mount_watch_next` 每次调用 `snapshot_mount_async(self).await?` 前分配单调递增提交序号 `seq`（`FsPool` 为单工作线程 FIFO 执行 `run_blocking`，提交序号与内核采样时间序严格一致）。
- 将 `SeedOutcome` / `seed_or_diff` 收敛为 `SnapshotOutcome { Seeded, Stale, Diff(usize) }` 与 `apply_snapshot(seq, cur_li, out_li)`：
  - `prev_seq == 0`：记录 `prev_seq = seq`、`prev_li = cur_li`，返回 `Seeded`；
  - `seq <= prev_seq`：直接丢弃过时快照返回 `Stale`（循环重试，不触碰 `prev_li`）；
  - `seq > prev_seq`：更新 `prev_seq = seq` 并调用 `diff_mount_snapshot` 返回 `Diff(added)`。
- 在 `kernel/mac/tests/unit/mount.rs` 补充首轮并发与稳态并发下较早序号快照晚于较晚序号快照恢复的回归测试，验证不产生虚假 `Unmounted` 且 `prev_li` 不倒退。

## 验收
- 执行验收命令：
  - `./test.sh -p hio_mac --all-features`
  - `bun tool/sliceCheck.js`
- 新增单测证明序号较小快照晚恢复时不修改 `prev_li` 且 `out_li` 为空，序号更大快照恢复时正常递增 diff。

标签: macos, mount, concurrency, snapshot

## 甄别结论

核对成立：`MacMountWatch` 只有 `seeded` 与 `prev_li`，`seed_or_diff` 在并发首轮会用旧快照与已提交的新基线求差，稳态路径同样可用旧快照倒退 `prev_li`；需要提交序号。

## 完成情况

- `kernel/mac/src/mount.rs`
  - `MacMountWatch` 的 `seeded: Cell<bool>` 改为 `next_seq: Cell<u64>` + `prev_seq: Cell<u64>`（`prev_seq == 0` 表示基线未建立，零额外堆分配）。
  - 新增 `claim_seq`，在每次 `snapshot_mount_async` 前分配提交序号；`FsPool` 单工作线程 FIFO，序号顺序即内核采样顺序。
  - `SeedOutcome` / `seed_or_diff` 收敛为 `SnapshotOutcome { Seeded, Stale, Diff(usize) }` / `apply_snapshot(seq, cur_li, out_li)`：`prev_seq == 0` 记录基线返回 `Seeded`；`seq <= prev_seq` 丢弃过时快照返回 `Stale`，不触碰 `prev_li`；`seq > prev_seq` 先推进 `prev_seq` 再 `diff_mount_snapshot` 返回 `Diff(added)`。
  - `mount_watch_next` 改为单条循环：先取序号，基线已建时先清 `dirty` 再取快照；`Seeded` 与 `Diff(0)` 挂起，`Stale` 直接重扫，`Diff(added > 0)` 返回。
- `kernel/mac/tests/unit/mount.rs`
  - `out_of_order_first_round_snapshot_is_dropped`：序号 2 快照先建立含 `/mnt` 的基线，序号 1 旧快照后恢复返回 `Stale`，`out_li` 为空、`prev_seq` 仍为 2、`prev_li` 保持 2 条。
  - `out_of_order_steady_snapshot_is_dropped`：稳态下序号 3 报告 `Mounted(/b)`，序号 2 旧快照返回 `Stale` 且不倒退 `prev_li`，随后序号 4 正常 `Diff(1)` 报告 `Mounted(/c)`。
  - 移除旧的 `concurrent_first_snapshot_keeps_the_established_baseline`（由上述两例覆盖）。
- 文档：`kernel/mac/i18n/en/README.md`、`kernel/mac/README.md`、`kernel/mac/i18n/zh/README.md` 补充并发等待按提交顺序提交快照、旧快照被丢弃的说明。
- 验证：`cargo test -p hio_mac --all-features` 全绿；`cargo +nightly clippy -p hio_mac --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 通过。
- 说明：按委派约定未执行 `./test.sh` 与 `bun tool/sliceCheck.js`；其他语言 README 待 i18n-site 重新生成。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
