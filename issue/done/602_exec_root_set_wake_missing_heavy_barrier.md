# 602 RootWake::set_wake 替换钩子后缺少重屏障与 SeqCst 配对导致并发根唤醒丢失
优先级: P0
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/exec/cold_root.rs:345-352`（`RootWake::set_wake`）
  - `kernel/exec/src/exec/cold_root.rs:142-154`（`signal_root`）
  - `kernel/exec/src/waker/inbox.rs:182-197`（`WakeHookSlot::wake`）
  - `kernel/queue/src/retire_slot.rs:65-77`（`RetireSlot::load`、`RetireSlot::replace`）
  - 对照实现：`kernel/exec/src/waker/inbox.rs:490-498`（`WakeDrainQueue::set_wake_hook`）
- 证据：
  - `RootWake::set_wake`（`cold_root.rs:345-352`）仅执行：
    ```rust
    pub(crate) fn set_wake<W: RemoteWake>(&self, wake: W) {
      let fresh = self.sig.hook.replace(WakeHook::new(wake));
      if self.is_woken() {
        let hook = unsafe { &*fresh };
        let _ = guard_unwind(|| hook.wake());
      }
    }
    ```
  - 其中 `RetireSlot::replace` 仅做 `current.swap(fresh, Ordering::AcqRel)`（`retire_slot.rs:72`），紧接着 `self.is_woken()` 仅做 `remote_woken.load(Ordering::Acquire)`（`cold_root.rs:326`），既没有 `SeqCst` 语义也没有 `heavy_barrier()`。
  - 跨核线程在 `signal_root`（`cold_root.rs:147-153`）执行 `sig.remote_woken.swap(true, Ordering::AcqRel)`，随后调用 `WakeHookSlot::wake`（`inbox.rs:183-188`）执行 `user.fetch_add(1, SeqCst)` 与 `hook.load()`（`Ordering::Acquire`）。
  - 在 C++20/Miri 内存模型与 ARM64 `+rcpc`（Apple Silicon 将 `Acquire` 编译为可重排到 `Release` 之前的 `LDAPR`）上，`set_wake` 中的 `AcqRel` swap + `Acquire` load 不构成 Dekker 序：`set_wake` 可重排读到 `remote_woken == false`，同时 `signal_root` 读到旧的 `hook` 指针。
  - 同仓库 `WakeDrainQueue::set_wake_hook`（`waker/inbox.rs:491-493`）已在 `hook.replace` 之后显式插入 `barrier::heavy_barrier()` 闭合该配对，而 `RootWake::set_wake` 遗漏了这一屏障。
- 影响：
  - 在有跨核唤醒（`BlockingPool` 或跨线程 `RootWake`）期间调用 `Executor::set_ui_wake` 或 `Executor::clear_ui_wake` 切换唤醒钩子时，新安装的 `UiWakeBridge` / 驱动钩子可能错过该次根唤醒边沿，导致 UI 循环或事件循环卡死等待。

## 目标
- `RootWake::set_wake` 与 `signal_root` 之间构成跨全平台（x86_64、ARM64/`+rcpc`、Linux/macOS/Windows 与 Miri）严格成立的 Dekker 配对，任意并发 `set_ui_wake`/`clear_ui_wake` 与跨线程唤醒下不会丢失新钩子唤醒。

## 改法
- 在 `kernel/exec/src/exec/cold_root.rs` 的 `signal_root`（第 147 行）将 `sig.remote_woken.swap(true, Ordering::AcqRel)` 改为 `Ordering::SeqCst`（仅冷跨线程路径，热本地路径在第 143 行 `is_owner` 提前返回，零原子指令不变）。
- 在 `RootWake::set_wake`（第 346 行之后）插入 `hio_queue::barrier::heavy_barrier();`，并在随后以 `self.sig.owner.woken.get() || self.sig.remote_woken.load(Ordering::SeqCst)` 判定是否补发唤醒，闭合与 `WakeHookSlot::wake`（`SeqCst`）及 `signal_root` 的全平台 Dekker 配对。

## 验收
- 在 `kernel/exec/tests/unit/exec.rs`（或 `kernel/exec/tests/ui_bridge.rs`）补充并发测试：工作线程持续唤醒 `RootWake` 的同时主线程反复调用 `set_wake` 切换钩子，验证每次在旧钩子上未感知的新唤醒均会触发当前钩子（含 Miri 下验证）。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, root-wake, memory-ordering, dekker, lost-wakeup

## 甄别结论

核对成立：`RootWake::set_wake` 只有 `AcqRel` swap + `Acquire` 读，无 `heavy_barrier()`，而同包 `WakeDrainQueue::set_wake_hook` 已有屏障；`signal_root` 为 `AcqRel`，需 SeqCst 闭合 Dekker。

## 完成情况

- `kernel/exec/src/exec/cold_root.rs`
  - `signal_root` 跨线程路径 `remote_woken.swap(true, Ordering::SeqCst)`，随后 `barrier::heavy_barrier()` 再接钩子读取，与 owner 侧形成完整栅栏对；owner 本地快路径仍零原子指令。
  - `RootWake::set_wake` 在 `hook.replace` 后执行 `barrier::heavy_barrier()`，随后以 `owner.woken.get() || remote_woken.load(Ordering::SeqCst)` 判定补发，闭合与 `WakeHookSlot::wake`、`signal_root` 的 Dekker 配对，与 `WakeDrainQueue::set_wake_hook` 保持一致。
- 回归测试：`kernel/exec/tests/unit/exec.rs::concurrent_remote_wake_reaches_fresh_hook`。工作线程每轮在真实线程上发出一次远程唤醒，owner 线程同时替换唤醒钩子，共 `1024`（Miri `8`）轮；断言每轮新钩子都收到该边沿，旧钩子吞掉唤醒会直接失败。
- 验证：
  - `cargo test -p hio_exec --all-features` 通过（新增测试含在其中）。
  - `cargo +nightly clippy -p hio_exec --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无警告。
  - `cargo +nightly fmt -p hio_exec -- --check` 通过。
  - `cargo check -p hio_exec --no-default-features` 通过，确认 `heavy_barrier` 在无 `std` 构建同样可用。

> 复审修正：Miri 复现了单侧 SeqCst 栅栏不足的窗口（生产者 `swap` 后在主线程检查之后读到已退役钩子）。最终实现给 `signal_root` 也加了 `heavy_barrier()`，两侧形成完整的 Dekker 栅栏对；`set_wake` 保留条件回放。5 个 `-Zmiri-seed` 下 `concurrent_remote_wake_reaches_fresh_hook` 均通过，`hio_chan` 的 `ui_wake` 合并测试也不受影响。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
