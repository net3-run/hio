# 051: `hio_mac` 目录与挂载监听在更换 `Waker` 重轮询时跳过更新导致永久挂起

- **层级**: R5 (`hio_mac`)
- **严重级别**: P1（违反 `Future::poll` 契约，任务迁移或组合子切换 `Waker` 后永久丢失唤醒）
- **位置**（HEAD `0753e84`，修复前）:
  - `kernel/mac/src/mount.rs:328-335`（`wait_change`）
  - `kernel/mac/src/watch.rs:578-584`（`MacDriver::dir_watch_next`）
- **结论**: VALID（HEAD `0753e84` 两处仍只检查 `waker_gen` 与 `is_some()`，未校验 `will_wake`）

## 问题描述

`MacDriver` 的挂载监听等待路径（`wait_change`）与目录监听等待路径（`dir_watch_next`）在优化重复轮询避免克隆 `Waker` 时，仅检查了 `waker_gen` 匹配且槽位有 `Waker`，遗漏了 `waker.will_wake(cx.waker())`：

```rust
// kernel/mac/src/mount.rs:328-335
let stale =
  if guard.waker_gen != 0 && guard.waker_gen == slot.waker_gen && slot.waker.is_some() {
    None
  } else {
    slot.waker_gen = slot.waker_gen.wrapping_add(1);
    guard.waker_gen = slot.waker_gen;
    slot.waker.replace(cx.waker().clone())
  };
```

```rust
// kernel/mac/src/watch.rs:578-584
let stale =
  if wait_guard.waker_gen != 0 && wait_guard.waker_gen == *waker_gen && waker.is_some() {
    None
  } else {
    *waker_gen = (*waker_gen).wrapping_add(1);
    wait_guard.waker_gen = *waker_gen;
    waker.replace(cx.waker().clone())
  };
```

对比同类实现 `kernel/epoll/src/mount.rs:240-252`，`epoll` 侧正确要求了 `owned && slot.waker.as_ref().is_some_and(|waker| waker.will_wake(cx.waker()))`。

### 触发路径与后果

1. 某个 `dir_watch_next` 或 `mount_watch_next` future 首次以 `Waker` A（例如探测性 `Waker::noop()`、外层 `select!` / 组合子包装、或前一个任务的 `Waker`）轮询返回 `Poll::Pending`，此时 `slot.waker = Some(A)` 且 `guard.waker_gen == slot.waker_gen == 1`。
2. 该 future 随后以不同的 `Waker` B 重新轮询（Rust `Future::poll` 契约要求始终注册最近一次 `Context` 提供的 `Waker`）。
3. 由于 `guard.waker_gen != 0 && guard.waker_gen == slot.waker_gen && slot.waker.is_some()` 依然为 `true`，分支直接返回 `None`，不会将槽位中的 `Waker` 替换为 B。
4. 后续内核触发 `EVFILT_VNODE` 或 `EVFILT_FS` 事件时，`on_event` 只唤醒过期的 `Waker` A，真正等待该 future 的 `Waker` B 永远收不到唤醒，任务永久挂起。

## 修复方案（唯一最佳修复）

在两处复用已有 `Waker` 的快速路径中补充 `will_wake(cx.waker())` 判断，与 `kernel/epoll/src/mount.rs:240-252` 保持一致；不新增注册表、不增加第二条唤醒路径，`Waker` 未变时仍然零克隆。

1. `kernel/mac/src/mount.rs:328-343`：

```rust
let same_waker = guard.waker_gen != 0
  && guard.waker_gen == slot.waker_gen
  && slot
    .waker
    .as_ref()
    .is_some_and(|waker| waker.will_wake(cx.waker()));
let stale = if same_waker {
  None
} else {
  slot.waker_gen = slot.waker_gen.wrapping_add(1);
  guard.waker_gen = slot.waker_gen;
  slot.waker.replace(cx.waker().clone())
};
```

2. `kernel/mac/src/watch.rs:578-589`：

```rust
let same_waker = wait_guard.waker_gen != 0
  && wait_guard.waker_gen == *waker_gen
  && waker
    .as_ref()
    .is_some_and(|waker| waker.will_wake(cx.waker()));
let stale = if same_waker {
  None
} else {
  *waker_gen = (*waker_gen).wrapping_add(1);
  wait_guard.waker_gen = *waker_gen;
  waker.replace(cx.waker().clone())
};
```

## 测试

- `kernel/mac/tests/unit/watch.rs:170` `re_poll_with_another_waker_replaces_the_parked_waker`：对同一 `dir_watch_next` future 先用 `Waker` A 轮询返回 `Pending`，再用 `Waker` B 轮询，触发 `on_event` 后断言 B 被唤醒一次、A 为 0。
- `kernel/mac/tests/unit/mount.rs:209` 同名测试：对同一 `wait_change` future 执行相同序列，触发 `EVFILT_FS` 事件后断言 B 被唤醒一次、A 为 0。

## 验证命令

```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target CARGO_INCREMENTAL=0
cargo +nightly clippy -p hio_mac --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_mac
```

预期：clippy 零告警；`146 tests run: 146 passed`（含上述两个新测试）。

## 结论（集成合入）

- 状态：VALID
- 合入提交：`7e9a78277678acc36affb08bbe3128f2f0316bfe`（`fix(#051): replace stale mac watch wakers when they differ.`，由 `2800ee7` cherry-pick 并带 `-x` 溯源）
- 基线与远端：`main` 由 `0753e84` 快进到 `7e9a782`，已推送 `origin/main`。
- 门禁：`cargo +nightly clippy -p hio_mac --tests --all-targets --all-features -- -D warnings` 通过（无告警）；`./test.sh -p hio_mac` 通过，`146 tests run: 146 passed, 0 skipped`，含本单新增的两个 waker 替换测试。
- 结论：陈旧的 mac watch/mount waker 在重新轮询时会被正确替换，挂起问题修复成立，已合入主线。
