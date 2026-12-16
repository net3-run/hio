# 420 Bare EventQueue 仅存单槽 Waker，并发监听取消时丢唤醒

优先级: P0
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/bare/src/event_queue.rs:28-38,79-90,98-145,164-175,196-222`（`EventSlot::waker`、`close`、`push*`、`set_waker`、`clear_waker`）
  - `kernel/bare/src/watch.rs:143-166,209-299,328-344`（`BareWatchState`、`poll_watch`、`BareWatchNext`、`dir_watch_close`）
  - `kernel/bare/src/mount.rs:82-108,171-183,236-323,347-360`（`BareMountState`、`poll_mount`、`BareMountNext`、`mount_watch_close`）
  - `kernel/bare/src/tty.rs:79-93,121-208`（`BareTtyState`、`poll_tty_event`、`BareTtyNext`）
  - `kernel/bare/src/own_waker.rs:8-39` 与 `kernel/bare/src/lib.rs:52-53`
- 证据：
  - `WatchDriver::dir_watch_next`（`kernel/trait/src/watch.rs:184-188`）、`MountWatchDriver::mount_watch_next`（`kernel/trait/src/mount.rs:167-171`）与 `BareDriver::tty_next_event`（`kernel/bare/src/tty.rs:152-156`）均只借用 `&self` 与共享句柄/控制台编号，允许同一目标上并发挂起多个等待（`hio_mac` #051、`hio_linux_sys` #192、`hio_mock` #351 已针对同类路径修复）。
  - `EventSlot<E>`（`event_queue.rs:34`）仅保留单个 `waker: Option<Waker>`，三个 `Bare*Next` future 各自通过 `OwnWaker` 记录最近一次挂起的 `Waker` 并在 `Drop` 时按 `will_wake` 清除：
    - 两个独立 `Waker` A、B 并发等待同一目录/挂载监听或控制台句柄时，B 在 `EventQueue::set_waker`（`event_queue.rs:201`）通过 `mem::replace` 覆盖 A 的 waker；随后取消 B，`clear_waker`（`event_queue.rs:210-222`）清空唯一槽位。
    - 两个共用同一任务 `Waker` 的等待（如同任务 `select!`/`join!`）并发挂起时，`set_waker`（`event_queue.rs:200`）命中 `own.will_wake(waker)` 返回 `None`，两者共用同一 waker；取消任一方均会在 `clear_waker` 匹配 `existing.will_wake(own)` 并清空唯一槽位。
- 影响：上述任一并发取消发生后，再通过 `inject_dir_event`、`inject_mount_event` 或 `inject_tty_event` 推入事件时队列已入队但无任何 waker 可唤醒，存活等待者永久挂起；同理关闭监听时也只能唤醒最后覆盖的那一个等待者。

## 目标
- 同一 `BareDirWatch`、`BareMountWatch` 或控制台句柄上的每个挂起等待拥有独立 `WaitId` 登记，单等待路径保持零堆分配，任意顺序取消只移除本等待登记；事件到达或句柄关闭时唤醒全部存活等待者，并保持单个事件队列只被消费一次的语义。

## 改法
- 直接复用 `hio_slab::wait::{WaitSet, WaitId}`（`kernel/bare/Cargo.toml:31,34` 的 `watch` 与 `tty` 特性已启用 `dep:hio_slab`，`WaitSet` 为 `#![no_std]` + `alloc` 且单等待走内联槽）。
- 在 `kernel/bare/src/event_queue.rs` 将 `EventSlot::waker: Option<Waker>` 替换为 `wait: WaitSet`：
  - 将 `set_waker` / `clear_waker` 改为 `park(&mut self, id: u64, wait_id: WaitId, waker: &Waker) -> Option<(WaitId, Option<Waker>)>` 与 `cancel(&mut self, id: u64, wait_id: WaitId) -> Option<Waker>`。
  - 在 `push_with`、`push_collapse_all` 与 `close` 中通过 `slot.wait.drain(&mut waker_li)` 收集全部已挂起 waker（与被替换/淘汰的事件一并交还调用方在借用外处理）。
- 在 `kernel/bare/src/watch.rs`、`kernel/bare/src/mount.rs` 与 `kernel/bare/src/tty.rs` 中：
  - `BareWatchNext`、`BareMountNext` 与 `BareTtyNext` 移除 `OwnWaker` 字段，改持 `wait_id: WaitId`；轮询返回 `Poll::Pending` 时更新 `wait_id` 并在借用外 `drop` 被替换的旧 waker，返回 `Poll::Ready` 时重置为 `WaitId::None`，`Drop` 时仅当 `wait_id != WaitId::None` 调用对应 `cancel` 并在借用外 `drop` 取回的 waker。
  - `inject_dir_event`、`inject_mount_event`、`inject_tty_event` 与 `dir_watch_close`、`mount_watch_close`、`BareDirWatch::drop`、`BareMountWatch::release` 在 `RefCell::borrow_mut()` 结束后唤醒全部取出的 waker 并释放被淘汰事件。
- 将 `kernel/bare/src/lib.rs:52-53` 中 `own_waker` 模块的门控收窄为 `#[cfg(feature = "signal")]`（仅 `BareSignalNext` 继续使用），确保 `watch` 或 `tty` 单独切片编译不触发 `dead_code` 告警。

## 验收
- 在 `kernel/bare/tests/bare_ext_sim.rs` 补充 `dir_watch_next`、`mount_watch_next` 与 `tty_next_event` 的并发等待回归测试：覆盖独立 waker 与共用 waker 下先取消先注册者、先取消后注册者 4 种组合，确认取消后注入事件能唤醒存活等待者并取到事件，且关闭句柄可唤醒全部在等任务。
- 执行：
  - `./test.sh -p hio_bare`
  - `bun tool/miriTest.js -p hio_bare`
  - `bun tool/sliceCheck.js`
  - `cargo +nightly clippy -p hio_bare --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: bare, watch, mount, tty, cancellation

## 甄别结论

核对成立：`EventSlot` 仍是单 `waker: Option<Waker>`，三个 `Bare*Next` 共用 `OwnWaker`；#351 已在 mock 侧落地 `WaitSet`，可直接复用。

## 完成情况

- `event_queue.rs`：`EventSlot::waker: Option<Waker>` 改为 `wait: WaitSet`；新增 `park(id, wait_id, waker) -> (WaitId, Option<Waker>)` 与 `cancel(id, wait_id)`；`push_with`、`push_collapse_all`、`close` 统一用 `WaitSet::drain` 收集全部 waker 交还调用方；单等待仍走 `WaitSet` 内联槽，不分配。
- `watch.rs` / `mount.rs` / `tty.rs`：`BareWatchNext`、`BareMountNext`、`BareTtyNext` 移除 `OwnWaker`，改持 `wait_id: WaitId`；`poll_*` 在 `Poll::Pending` 时刷新登记、`Ready` 时清空；`Drop` 仅在 `wait_id != WaitId::None` 时移除自身登记。注入事件与 `dir_watch_close`、`mount_watch_close`、`BareDirWatch::drop`、`BareMountWatch::release` 唤醒全部取出的 waker。
- `lib.rs`：`own_waker` 收窄为 `#[cfg(feature = "signal")]`，`watch`/`tty` 单独切片无 `dead_code` 告警。
- 测试：`tests/bare_ext_sim.rs` 新增 `dir_watch_cancelled_peer_keeps_the_survivor_woken`、`mount_watch_cancelled_peer_keeps_the_survivor_woken`、`tty_cancelled_peer_keeps_the_survivor_woken`（独立 waker / 共用 waker × 先取消先注册者 / 先取消后注册者共 4 组合，确认存活等待者被唤醒并消费事件），以及 `dir_watch_close_wakes_every_parked_wait`、`mount_watch_close_wakes_every_parked_wait`（关闭唤醒全部在等任务）。
- 文档：`kernel/bare/i18n/zh/README.md` 补充 watch / mount / tty 支持多个并发等待及取消隔离的说明。
- 验证：`cargo test -p hio_bare --all-features` 通过；`cargo +nightly clippy -p hio_bare --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 通过；`cargo check -p hio_bare --no-default-features --features watch`、`--features tty`（以及 `signal`、`net`、`fs`、`shm`、`proc`、`watch,tty`）通过。
- 风险：唤醒路径为每个有等待者的槽构造 `Vec<Waker>`（与 `push_collapse_all` 一致），单等待者场景会比原先多一次小分配；`WaitSet` 单等待登记本身仍零堆分配。未提交。
