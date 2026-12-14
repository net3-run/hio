# 071 IOCP 对超过一毫秒的非整数等待时长向下取整

优先级: P1
批次: R7
前置依赖: 无

## 甄别结论
- 成立：`kernel/win/src/iocp/mod.rs` 的 `wait_ms` 文档承诺向上取整，实现却用 `dur.as_millis().max(1)`，1,999 微秒被传成 1 毫秒。
- 影响成立：正常等待可能提前返回；孤儿请求回收循环在剩余期限内多进入一次系统调用。
- 上限保护成立：`ms.min(INFINITE - 1)` 有效，问题只在有限时长的小数部分。
- 修订：`hio_win` 整体以 `#![cfg(target_os = "windows")]` 编译，单测无法在 macOS 上执行。本机未配置 Windows 主机，因此验收拆成“单测覆盖换算 + 交叉编译覆盖目标”，不声称真机运行。

## 现象
- 1 纳秒到 1 毫秒之间的正时长被按 1 毫秒处理，符合预期。
- 1 毫秒到 2 毫秒之间的时长被截断成 1 毫秒，可能提前一个调度周期返回。
- `Duration::MAX` 仍被限制为 `INFINITE - 1`，该分支正确。

## 目标
- 正的有限等待值按毫秒向上取整，最高保持 `INFINITE - 1`。
- 非阻塞返回 0，阻塞且无期限返回 `INFINITE`。
- 语义与文档一致。

## 改法
- 在 `wait_ms` 的有限分支用 `dur.as_nanos().div_ceil(1_000_000)` 计算毫秒数，再沿用现有上限后转成 `u32`。
- 用 `u128` 中间量避免 `Duration::MAX` 的纳秒数溢出。
- 保留 `!block` 与 `None` 两个早退分支。

## 验收
- 在 `kernel/win/tests/unit/iocp.rs` 增加 `wait_ms_rounds_up`：
  - 1 纳秒、1 毫秒、1 毫秒加 1 纳秒、1,999 微秒、`Duration::MAX` 分别得到 1、1、2、2、`INFINITE - 1`。
  - `wait_ms(Some(1ms), false) == 0`。
  - `wait_ms(None, true) == INFINITE`。
- 运行 `bun tool/winCheck.js` 与 `cargo +nightly clippy -p hio_win --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`，确认单测目标与实现都能为目标平台编译。
- 说明：本机无 Windows 主机，不执行该单测；配置了 `$WIN_HOST` 后可用 `bun tool/testRun.js -H "$WIN_HOST" -p hio_win --all-features` 真机运行。

标签: win, iocp, timeout
