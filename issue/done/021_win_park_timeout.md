# 021 Windows 有限等待的毫秒值可能与无限等待哨兵重合

优先级: P1
批次: R2
前置依赖: 无

## 甄别结论
- 成立：`kernel/queue/src/park_shared/win_impl.rs` 的 `remaining_ms` 用 `u32::try_from(as_millis().max(1))`，`INFINITE_MS = u32::MAX`。截断后的毫秒数恰为 `u32::MAX` 时（剩余 [4294967295, 4294967296) 毫秒）转换成功，把有限等待传成无限等待。
- 可达：`MAX_WAIT` 是 `u32::MAX` 秒，`deadline_of` 允许剩余时长远超 `u32::MAX` 毫秒。
- 影响成立：`WaitOnAddress` 与 `WaitForSingleObject` 收到无限等待值后不会返回 `ERROR_TIMEOUT` / `WAIT_TIMEOUT`，两条路径的超时后复查无法执行，无唤醒时会永久阻塞。
- 修订：原文只说“上限以秒计”，补充为 `MAX_WAIT = u32::MAX` 秒；改法增加可在本机运行的纯换算接缝，避免只能依赖 Windows 主机验证。

## 现象
- `wait_local_u32` 与 `wait_shared_u32` 均经 `remaining_ms` 取每次系统调用的毫秒数。
- 剩余时长落在哨兵区间时，系统调用退化为无限等待。
- 上限保护 `unwrap_or(INFINITE_MS - 1)` 只覆盖 `u32::try_from` 失败的情况，覆盖不到截断后恰好等于 `u32::MAX` 的情况。

## 目标
- 只有 `None`（无期限）能产生无限等待值。
- 有限等待每次最多阻塞 `INFINITE_MS - 1` 毫秒，并在绝对期限到达后返回超时。
- 亚毫秒正剩余仍按 1 毫秒等待，已到期返回 0。

## 改法
- 新增 `kernel/queue/src/park_shared/wait_time.rs`，承载 `deadline_of` 与 `remaining_ms` 两个平台无关的纯换算，由 `win_impl` 调用：
  - `deadline_of(timeout)` 保持现有 `MAX_WAIT` 饱和语义。
  - `remaining_ms(deadline, now)` 接受调用方传入的当前时刻；`dl.saturating_duration_since(now)` 为零时返回 0；否则用 `left.as_nanos().div_ceil(1_000_000)`，以 `u128` 限制在 `1..=u128::from(INFINITE_MS - 1)` 后再转 `u32`。
- 两个调用点改为 `remaining_ms(deadline, Instant::now())`。
- 模块用 `cfg(any(target_os = "windows", test))` 控制编译，非 Windows 正式构建不引入死代码。
- 单测放 `kernel/queue/tests/unit/wait_time.rs`，用 `#[path]` 挂到该模块，本机可直接运行。

## 验收
- 新增单测覆盖：
  - 剩余 `INFINITE_MS - 1` 毫秒、`INFINITE_MS` 毫秒、`INFINITE_MS + 1` 毫秒都得到 `INFINITE_MS - 1`。
  - 剩余 500 微秒得到 1，已到期得到 0，无期限得到 `None`。
  - `deadline_of(Some(Duration::MAX))` 的剩余值仍被限制为 `INFINITE_MS - 1`。
- 运行 `./test.sh -p hio_queue`、`bun tool/miriTest.js -p hio_queue`。
- 运行 `cargo +nightly clippy -p hio_queue --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 与 `bun tool/winCheck.js`，确认 Windows 调用点与单测目标都能编译。
- 本机没有配置 Windows 主机，系统调用路径不做真机执行；单测验证换算，交叉编译验证调用点。

标签: windows, shared_park, timeout
