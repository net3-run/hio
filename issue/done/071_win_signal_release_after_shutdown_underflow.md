# 071: `hio_win` 驱动析构期间释放 `WinSignal` 触发 `SignalState::release` 计数器下溢与全局注册表损坏

优先级: P1
批次: R7
前置依赖: 无

## 结论（HEAD `d75a66a` 复核）

有效。`WinDriver::drop`（`kernel/win/src/iocp/pump.rs:8-24`）先调用
`signal.shutdown()` 把本循环的 `armed_cnt`、`kind_cnt` 与进程级
`GLOBAL.ref_cnt` 全部清零，随后在同一个 `Drop::drop` 函数体内
`drop(signal_waker_li)`。此时 `self.inner`（`Rc<RefCell<DriverInner>>`）
仍然存活，`WinSignal::close_inner`（`kernel/win/src/signal.rs:371-383`）的
`self.inner.upgrade()` 因此成功，进入 `SignalState::release`
（`signal.rs:263-276`），而该函数不检查停机状态，无条件执行三次递减：

- `self.armed_cnt -= 1`（`:265`，此时为 0）
- `self.kind_cnt[kind_idx] -= 1`（`:269`，此时为 0）
- `global.ref_cnt[kind_idx] -= 1`（`:270`，`shutdown` 已扣过）

`SignalState::shutdown`（`:333-349`）只在 `armed_cnt == 0` 时提前返回，
本身没有停机标志，与 `kernel/linux_sys/src/signal.rs:434` 的
`shut` 状态机不一致（Linux 侧 `release` 在 `:354` 先判 `shut`）。

## 触发条件（含对原 AI 结论的修正）

原题断言"释放等待 `signal_next` 的 `Waker` 即会级联析构持有
`WinSignal` 的任务"。复核后该路径**不成立**：`signal_next` 在
`Poll::Pending` 分支同时把 `cx.waker().clone()` 交给 `WaitGuard`
（`signal.rs:482`），槽位里的 `Waker` 与守卫里的 `Waker` 是同一个
任务的两份强引用。`shutdown` 丢掉的只是槽位那份，任务仍被守卫那份
钉住，不会在析构链上被释放。

真正的必要条件是：**某个 `WinSignal` 在信号状态已停机、而
`DriverInner` 仍存活（即 `WinDriver::drop` 尚未结束）时被析构**。
可达路径需要句柄的所有者被析构链路释放，例如：

1. 任务 A 持有 `WinSignal`，但它的 pending future 是同一循环上的另一
   类操作（目录监听、管道读、文件读），`Waker` 存放在对应等待表里。
2. `WinDriver::drop` 中的 `drain_defer_wait`（`pump.rs:14`）或收尾的
   `leaked_waker_li`（`pump.rs:114-139`）丢弃这些等待的 `Waker`；若它
   是任务 A 的最后一份强引用，任务 A 同步析构并级联析构 `WinSignal`。
3. 用户自定义执行器的 `Waker` 析构同样可能释放持有句柄的任务。

因此触发窗口窄，但不需要任何 unsafe 或误用，且一旦命中就改写到
进程级静态计数。仅"句柄比驱动活得久"不会触发：现有测试
`a_handle_outliving_its_loop_stays_inert`（`kernel/win/tests/signal.rs:385-397`）
在驱动完全析构后才丢句柄，`upgrade` 失败，函数直接返回。

同一类的 `hio_mac` 不进入该路径：`MacDriver::drop`
（`kernel/mac/src/kqueue/driver.rs:494-506`）对 `shutdown_signal` 交回的
`Waker` 选择 `wake()` 而不是 `drop`，且析构前清掉本循环的延迟释放项。
本 issue 只改 `hio_win`。

## 影响

- **Debug / 测试构建**：算术下溢 panic；若发生在栈展开中则进程 abort。
- **Release 构建**：`armed_cnt`、`kind_cnt`、`GLOBAL.ref_cnt` 静默回绕为
  `usize::MAX`。`GLOBAL.ref_cnt` 是进程级静态量，损坏后即使所有循环的
  信号句柄都已关闭，`ctrl_handler`（`signal.rs:150-162`）仍认为该信号有
  订阅者，不再返回 `0` 交还系统默认处理，`Ctrl+C` / 关闭事件行为永久异常。
- `is_active()` 也会恒为真，空转的 `drain` 扫描无法关闭。

## 修复方案（唯一最佳）

参照 Linux 停机状态机，在 `SignalState` 增加 `shut: bool`，把停机做成
显式状态而不是依赖计数为零的隐式推断：

1. 字段与构造：`shut: bool`，`SignalState::new` 初始化为 `false`。
2. `shutdown(&mut self)` 入口**无条件** `self.shut = true;`，放在
   `if self.armed_cnt == 0` 提前返回之前；其余顺序不变。
3. `release(&mut self, key: ReadyKey, set: SignalSet)` 入口先判
   `if self.shut { return None; }`，不再碰共享表与任何计数。
4. 注释说明：停机后槽位已由 `close_all` 释放，`release` 只能来自
   析构链上的迟到句柄，必须成为无操作。

不引入新的公开 API，不改 `hio_slab::SignalTable` 的返回约定；计数递减
仍以句柄自己的 `set` 为准。`SignalTable::release` 对已回收槽位本来就会
返回 `EMPTY`，但本 bug 的计数递减在检查之前执行，所以不能依赖它兜底。

## 验收标准

1. `kernel/win/src/signal.rs` 中 `shut` 状态机就位，`cargo check -p hio_win
   --target x86_64-pc-windows-msvc --all-features --tests` 通过。
2. 新增单元回归测试（`kernel/win/tests/unit/signal.rs`，由
   `src/signal.rs` 以 `#[cfg(test)] mod test` 引入），直接复刻析构序列：
   打开句柄并轮询 `signal_next` 得到 `Pending`，调用
   `SignalState::shutdown()` 取回并丢弃槽位 `Waker`，再在驱动仍存活时
   丢弃 `WinSignal` 与 future。修复前该测试在 debug 下必然下溢 panic。
3. 断言：不 panic；`armed_cnt == 0`、`kind_cnt` 全零、`is_active()` 为
   假；`simulate_ctrl_event(CTRL_C_EVENT)` 返回 `None`（进程级
   `GLOBAL.ref_cnt` 归零）。
4. 追加断言：同一进程内新建驱动仍能订阅 `Ctrl+C` 并收到事件
   （`simulate_ctrl_event` 返回 `Some`），证明 `GLOBAL.ref_cnt` 未被
   回绕破坏。
5. 运行宿主可执行的测试：`./test.sh`（Windows 目标用例需在 Windows 主机
   实机运行，macOS 上只能交叉 `cargo check`）。

## 开发记录

- 甄别：确认有效；但原题"释放等待 `signal_next` 的 `Waker` 即触发"的
  级联路径不成立（`WaitGuard` 另持一份 `Waker`），真正的窗口是任何
  `WinSignal` 在 `shutdown` 之后、驱动析构结束之前被释放；修复与测试
  按这个不变量落地。
- 范围：仅 `hio_win`；`hio_mac` 的析构路径已用 `wake()` 规避同类问题。

## 修复记录

- `SignalState` 新增 `shut: bool`，`shutdown` 入口无条件置位，`release` 入口命中停机状态时直接返回 `None`，不再触碰共享表或任何计数。
- 新增回归单测 `kernel/win/tests/unit/signal.rs`（由 `src/signal.rs` 的 `#[cfg(test)] mod test` 引入），复刻 `shutdown` 之后驱动仍存活时丢弃 `WinSignal` 的析构序列，并断言本地与进程级计数归零、同一进程的新驱动仍能订阅。
- 验证：`cargo fmt -p hio_win -- --check` 通过；`cargo check -p hio_win --target x86_64-pc-windows-msvc --all-features --lib` 与 `--tests` 通过；Windows 实机运行待补。
