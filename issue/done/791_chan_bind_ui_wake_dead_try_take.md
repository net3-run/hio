# 791 bind_ui_wake 与 set_ui_hook 对未武装新钩子执行无效 try_take_wake

优先级: P3
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/sel_state.rs:574-587`（`SelState::bind_ui`）
  - `kernel/chan/src/wait/single.rs:680-693`（`SingleWait::set_ui_hook`）
  - `kernel/chan/src/wait_multi.rs:623-635`（`MultiWait::set_ui_hook`）
  - `kernel/chan/src/wg.rs:759-773`（`WaitGroup::bind_ui_wake`）
  - `kernel/chan/src/oneshot.rs:696-737`（`OneshotRx::bind_ui_wake`）
- 证据：
  - `UiWakeHook::new`（`kernel/chan/src/ui_wake.rs:83-90`）创建的 `ChanUiGate` 初始状态恒为 `UI_IDLE`（`SleepGate::new()`），而 `UiWakeHook::try_take_wake`（`kernel/chan/src/ui_wake.rs:107-116`）在 `self.gate.state() == UI_ARMED` 不成立时恒返回 `None`。
  - 在 `SelState::bind_ui`、`SingleWait::set_ui_hook`、`MultiWait::set_ui_hook` 与 `WaitGroup::bind_ui_wake` 中，新建的 `UiWakeHook` 尚未发布到任何共享槽位且 `gate` 尚未返回给调用方，状态必定为 `UI_IDLE`，却先执行 `self.any_ready()` / `self.is_ready()` / `closed` 判断并调用 `hook.try_take_wake()`；在 `OneshotRx::bind_ui_wake` 中同样不存在任何能将 `hook` 置于 `UI_ARMED` 的并发路径（`hook.arm()` 仅在 `&mut self` 的 `poll_wait` 调用，`tests/ui_wake.rs:162` 的 `oneshot_bind_ui_wake_after_send_releases_cold` 也显式断言绑定后立即同步唤醒计数为 `0`），第 `721-734` 行的二次加锁与 `try_take_wake()` 同样不可达。
- 影响：
  - 5 处均包含不可达的立即唤醒分支；其中 `SelState::bind_ui` 额外遍历 `word_cnt` 个原子字（`any_ready()`），`WaitGroup::bind_ui_wake` 额外执行两次原子读（`is_ready()`），`OneshotRx::bind_ui_wake` 在已退出发送端路径上多取一次 `OS_LOCK` 自旋锁。

## 目标
- 清理上述 5 处对刚构造的 `UI_IDLE` 钩子调用 `try_take_wake()` 的死代码及伴随的冗余原子读/锁获取，保持所有 `pub` 签名与语义（`bind_ui_wake` 仅安装钩子、不在未武装前同步触发 `wake_ui`）不变。

## 改法
- `kernel/chan/src/sel_state.rs:574-587`：移除 `notify_now` 与 `self.any_ready()` 调用，直接将 `hook` 写入 `self.ui_hook` 并设 `self.has_ui` 为 `true`。
- `kernel/chan/src/wait/single.rs:680-693`：移除 `closed` / `notify_now` 与 `boxed.try_take_wake()` 分支，直接替换 `ui_hook` 并置位 `SW_UI_BIT`。
- `kernel/chan/src/wait_multi.rs:623-635`：移除 `closed` / `notify_now` 与 `hook.try_take_wake()` 分支，直接在锁内写入 `guard.ui_hook` 并刷新发布状态。
- `kernel/chan/src/wg.rs:759-773`：移除 `wake_now` 与 `self.is_ready()` 调用，直接写入 `inner.ui_hook` 并置位 `WGI_UI_BIT`。
- `kernel/chan/src/oneshot.rs:718-736`：将 `let post = kernel.unlock_arm_if_open(...)` 改为忽略返回值并移除第 `721-734` 行二次取锁及 `try_take_wake()` 分支。

## 验收
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan`（含 `tests/ui_wake.rs`）
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, ui_wake, dead-code

## 结论
- 清理 `SelState::bind_ui`、`SingleWait::set_ui_hook`、`MultiWait::set_ui_hook`、`WaitGroup::bind_ui_wake` 与 `OneshotRx::bind_ui_wake` 中对初始 `UI_IDLE` 钩子调用 `try_take_wake()` 的不可达分支及伴随的冗余原子读/二次锁。
- 验证：`./test.sh`、全仓 clippy 与 `bun tool/miriTest.js -p hio_chan` 全部通过。
