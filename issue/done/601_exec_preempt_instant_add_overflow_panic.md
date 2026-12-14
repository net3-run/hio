# 601 sched/preempt.rs 对 std::time::Instant 使用 unchecked 加法导致 macOS/Windows 溢出 panic
优先级: P1
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/sched/preempt.rs:82-84`（`mono_deadline`）
  - `kernel/exec/src/sched/preempt.rs:111-113`（`set_preempt_slice_ns`）
  - `kernel/exec/src/sched/preempt.rs:156-163`（`preempt_arm_from_anchor`）
  - `kernel/exec/src/sched/preempt.rs:185-188`（`preempt_ensure_armed`）
  - `kernel/exec/src/sched/preempt.rs:229-233`（`preempt_check_clock`）
- 证据：
  - `mono_deadline(ns)`（`preempt.rs:83`）直接执行 `Instant::now() + Duration::from_nanos(ns)`；
  - `preempt_arm_from_anchor`（`preempt.rs:158, 162`）直接执行 `origin + Duration::from_nanos(now_ns.saturating_sub(anchor_ns))` 与 `now + Duration::from_nanos(slice_ns)`；
  - `preempt_check_clock`（`preempt.rs:230`）直接执行 `now + Duration::from_nanos(slice_ns)`。
  - 与同包 `blocking.rs:568`（`Instant::now().checked_add(shared.cfg.idle_timeout)`）不同，unchecked `+` 在 `std::time::Instant` 底层为 `u64` 纳秒/ticks 的平台（macOS Darwin `mach_absolute_time`、Windows `i64` 100ns QPC，`~292` 年上限）加上 `Duration::from_nanos(u64::MAX)`（`~584` 年）或大值时必定溢出 panic，而在 Linux 64 位 `timespec` 上不会触发。
- 影响：
  - 调用公开函数 `set_preempt_slice_ns(u64::MAX)`（或大时间片值）后触发 `need_preempt()`、`maybe_yield()`、`drive_budget()` 或 `block_on()`，或在通过 `CoreContext::set_clock_anchor` 锚定后推进时钟至 `u64::MAX` 时，在 macOS/Windows 上直接 panic。

## 目标
- `sched/preempt.rs` 所有 `Instant + Duration` 运算在任何合法 `u64` 时间片与时钟读数下均不 panic，跨 Linux/macOS/Windows 行为一致。

## 改法
- 将 `mono_deadline(ns: u64)` 改为返回 `Option<Mono>`，在 `std` 下使用 `Instant::now().checked_add(Duration::from_nanos(ns))`（`not(std)` 返回 `Some(0)`）。
- 在 `set_preempt_slice_ns`（`preempt.rs:112`）与 `preempt_ensure_armed`（`preempt.rs:187`）中直接写入 `st.deadline.set(mono_deadline(ns))`。
- 在 `preempt_arm_from_anchor`（`preempt.rs:156-163`）中改为：
  ```rust
  let deadline = match anchor {
    Some((origin, anchor_ns)) => {
      origin.checked_add(Duration::from_nanos(now_ns.saturating_sub(anchor_ns)))
    }
    None => Some(Instant::now()),
  }
  .and_then(|now| now.checked_add(Duration::from_nanos(slice_ns)));
  st.deadline.set(deadline);
  ```
- 在 `preempt_check_clock`（`preempt.rs:229-233`）的 `None` 分支使用 `st.deadline.set(now.checked_add(Duration::from_nanos(slice_ns)))` 并保持返回 `false`（溢出 `Instant` 表示时间片永不自动到期）。

## 验收
- 在 `kernel/exec/tests/sched.rs` 补充测试：调用 `set_preempt_slice_ns(u64::MAX)` 后执行 `need_preempt()`、`maybe_yield()` 及 `Executor::block_on`（并在 `CoreContext::set_clock_anchor` 下调用 `advance_time(u64::MAX)`），断言 macOS/Linux/Windows 均不 panic 且任务正常完成。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, preempt, instant, overflow, cross-platform

## 甄别结论

核对成立：`mono_deadline`、`preempt_arm_from_anchor`、`preempt_check_clock` 均用 unchecked `Instant + Duration`，macOS/Windows 的 `Instant` 上限远小于 `Duration::from_nanos(u64::MAX)`。

## 完成情况

- 已修复 `kernel/exec/src/sched/preempt.rs`：
  - `mono_deadline` 返回 `Option<Mono>`：`std` 用 `Instant::now().checked_add(Duration::from_nanos(ns))`，`not(std)` 返回 `Some(0)`。
  - `set_preempt_slice_ns` 与 `preempt_ensure_armed` 直接写入 `mono_deadline(slice_ns)`。
  - `preempt_arm_from_anchor`：锚点偏移 `origin.checked_add(...)` 与时间片 `now.checked_add(...)` 均为 checked，任一溢出则 `deadline = None`。
  - `preempt_check_clock` 的 `None` 分支改用 `now.checked_add(...)`；溢出表示时间片永不自动到期，仍返回 `false`。
- 保留 `not(std)` 行为：裸机不跟踪 `Instant`，仍由轮询计数驱动。
- 新增测试 `kernel/exec/tests/sched.rs::max_slice_and_saturated_anchor_never_overflow_the_instant`：手控时钟加 `Instant` 锚点，`set_preempt_slice_ns(u64::MAX)` 且时钟推进到 `u64::MAX`，在 `block_on` 内执行 `need_preempt()` 与 `maybe_yield()`，断言不 panic 且根 future 完成；覆盖锚点 arm、`ensure_armed`、时钟刷新与 `block_on` 路径。
- 验证：
  - `cargo test -p hio_exec --all-features`：全部通过。
  - `cargo +nightly clippy -p hio_exec --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths`：无警告。
  - `cargo check -p hio_exec --no-default-features`：通过（裸机行为保持）。
- 风险：低。极端大时间片下不再触发协作抢占，等价于“时间片极长”；默认 500 µs 配置与其他值行为不变。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
