# 570 MacMountWatch 并发等待回归测试中“先取消前者”用例实际取消了后者
优先级: P2
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/mac/tests/unit/mount.rs:227-251`（`cancelled_first_wait_leaves_the_second_parked`）
  - `kernel/mac/tests/unit/mount.rs:285-306`（`cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake`）
  - 对照：`kernel/mac/tests/unit/mount.rs:256-280`、`kernel/mac/tests/unit/mount.rs:311-332`、`issue/done/410_mac_mount_watch_concurrent_wait.md:33,54-55`
- 证据：
  1. `#410` 验收与完成情况要求在 `kernel/mac/tests/unit/mount.rs` 分别覆盖同 waker 与不同 waker 下“先取消前者”与“先取消后者”两类并发取消路径。
  2. 实际磁盘上的 `cancelled_first_wait_leaves_the_second_parked`（第 237–247 行）将 `second` 放入内层作用域并在第 242 行提前 drop `second`，随后断言 `first_cnt == 1`、`second_cnt == 0` 及 `first.is_ready()`，与 `cancelled_second_wait_leaves_the_first_parked`（第 266–276 行）完全重复。
  3. 同样，`cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake`（第 293–302 行）也在第 298 行提前 drop `second` 并断言 `first.is_ready()`，与 `cancelled_second_of_two_waits_sharing_a_waker_keeps_one_wake`（第 319–328 行）完全重复。
  4. `hio_slab::wait::WaitSet` 将首个等待存放在内联槽 `WaitId::One`，第二个等待存放在 `WaitId::Key`。只取消 `second` 仅验证了 `WaitId::Key` 撤销，未覆盖 `WaitId::One` 被取消时保留 `WaitId::Key` 的关键路径。
- 影响：`#410` 遗留测试盲区，若 `WaitSet::remove(WaitId::One)` 或 `MountWaitGuard` 在内联槽撤销上出现回归，该测试集无法检出。

## 目标
- `cancelled_first_wait_leaves_the_second_parked` 与 `cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake` 真正先取消 `first`、保留 `second` 并在 `EVFILT_FS` 到来后验证 `second` 收到唤醒且就绪。

## 改法
- 修改 `kernel/mac/tests/unit/mount.rs:227-251` 与 `kernel/mac/tests/unit/mount.rs:285-306`：先 poll `first` 和 `second` 至 `Pending`，再通过 `Option` / `drop(first.take())` 显式先取消 `first`，触发 `fire_mount_event(&driver)` 后断言 `second` 收到唯一唤醒（不同 waker 用例中 `first_cnt == 0 && second_cnt == 1`；同 waker 用例中 `cnt == 1`）且 `second.as_mut().poll(...)` 返回 `Ready`。

## 验收
- 执行验收命令：
  - `./test.sh -p hio_mac --all-features`
- 确认四组并发取消单测均通过，且取消 `first`（`WaitId::One`）时仅存活的 `second`（`WaitId::Key`）被唤醒。

标签: macos, mount, test, cancellation

## 甄别结论

核对成立：`cancelled_first_wait_leaves_the_second_parked` 在内层作用域先 drop 了 `second`，与 `cancelled_second_*` 完全重复，`WaitId::One` 撤销路径未被覆盖。

## 完成情况

- `kernel/mac/tests/unit/mount.rs`
  - `cancelled_first_wait_leaves_the_second_parked`：两个等待均 poll 到 `Pending` 后，把 `first` 放进 `Box::pin`（drop 即运行 `MountWaitGuard`，撤销 `WaitId::One`），`second` 保持栈上 `pin!`；`fire_mount_event` 后断言 `first_cnt == 0`、`second_cnt == 1` 且 `second` 再 poll 返回 `Ready`。
  - `cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake`：同样先 drop `first`、保留共享 waker 的 `second`，事件后 `cnt == 1` 且 `second` 就绪。
  - 与既有的 `cancelled_second_*` 两例互补，四例分别覆盖 `WaitId::One` 与 `WaitId::Key` 的撤销路径。
- 验证：`cargo test -p hio_mac --all-features` 全绿（`mount::test::` 11 例）；`cargo +nightly clippy -p hio_mac --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 通过。
- 说明：按委派约定未执行 `./test.sh`。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
