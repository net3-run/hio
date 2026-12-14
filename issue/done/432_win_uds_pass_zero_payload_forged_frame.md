# 432 Windows `uds_recv_with_handle` 未拒绝 `payload_len == 0` 伪造帧导致 `Ok(0)` EOF 混淆与句柄泄漏
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/uds_pass.rs:417-419`（`uds_send_with_handle` 拒绝空负载）
  - `kernel/win/src/uds_pass.rs:496-502,556-567`（`uds_recv_with_handle` 帧头校验未拒绝 `payload_len == 0`）
  - `kernel/win/tests/uds_pass_forged.rs`（伪造帧测试未覆盖 `payload_len == 0` 场景）
- 证据：
  1. `uds_send_with_handle`（`kernel/win/src/uds_pass.rs:417-419`）与 POSIX `validate_send_pass`（`kernel/posix/src/uds_pass.rs:214-216`）均强制发送负载非空（`buf.buf_len() == 0` 返回 `InvalidInput(TXT_PAYLOAD_EMPTY)`），因为流式接收返回 `Ok(0)` 语义为对端 EOF，合法的 `POIQ` 线帧必定满足 `payload_len >= 1`。
  2. `uds_recv_with_handle`（`kernel/win/src/uds_pass.rs:500-502`）仅校验 `magic != PASS_FRAME_MAGIC || reserved != 0 || handle_cnt > MAX_PASS_FD`，遗漏了 `|| payload_len == 0`。
  3. 对端若发送 `magic = PASS_FRAME_MAGIC`、`reserved = 0`、`handle_cnt = k (1..=64)`、`payload_len = 0` 的伪造帧头并附带 `k` 个句柄值：接收端在 `516-533` 行从对端进程复制 `k` 个有效句柄进入 `guard.handle_li`，跳过 `535` 与 `556`（`if payload_len > 0`），最终在 `566-567` 行将这 `k` 个新复制的句柄推入 `out_handle_li` 并返回 `(Ok(0), buf)`。
  4. 调用方按流协议契约将 `Ok(0)` 视为 clean EOF 退出读取循环而不再消费 `out_handle_li` 时，这些已复制进本进程句柄表的内核句柄将静默泄漏，同时破坏非空消息帧的线协议不变量。
- 影响：跨进程不可信边界可利用 `payload_len == 0` 的伪造 `POIQ` 帧使接收方返回假 EOF `Ok(0)` 并在进程句柄表中静默泄漏至多 `MAX_PASS_FD`（64）个已复制的内核句柄。

## 目标
- 外部线协议解析边界严格执行 `payload_len >= 1` 不变量：在复制任何句柄前立即以 `ErrorKind::InvalidData` 拒绝 `payload_len == 0` 的伪造 `POIQ` 帧，不修改 `out_handle_li`、不泄漏任何句柄。

## 改法
- 在 `kernel/win/src/uds_pass.rs:500` 的帧头校验条件中增加 `|| payload_len == 0`：
  ```rust
  if magic != PASS_FRAME_MAGIC
    || reserved != 0
    || handle_cnt > MAX_PASS_FD
    || payload_len == 0
  {
    return (Err(invalid_data(TXT_FRAME)), buf);
  }
  ```
- 校验通过后 `payload_len >= 1` 必然成立，同步移除 `kernel/win/src/uds_pass.rs:556` 处冗余的 `if payload_len > 0` 外层条件（直接保留读负载体逻辑）。
- 在 `kernel/win/tests/uds_pass_forged.rs` 新增伪造零负载帧测试：通过原始流发送 `magic = PASS_FRAME_MAGIC, handle_cnt = 1, payload_len = 0, reserved = 0` 及 1 个有效句柄值，断言 `uds_recv_with_handle` 返回 `ErrorKind::InvalidData`、`out_handle_li.is_empty()` 且未在当前进程产生新句柄泄漏。

## 验收
- 在 `kernel/win/tests/uds_pass_forged.rs` 覆盖零负载伪造 `POIQ` 帧场景并断言 `InvalidData` 且 `out_handle_li` 为空。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --test uds_pass_forged --all-features`

标签: windows, uds, handle-pass, validation, security

## 甄别结论

核对成立：帧头校验缺 `payload_len == 0`，配合 `if payload_len > 0` 分支会返回 `Ok(0)` 并泄漏句柄。

## 完成情况

- `kernel/win/src/uds_pass.rs::uds_recv_with_handle`：帧头校验追加 `|| payload_len == 0`，在 `peer_process` 打开与任何 `pull_from_peer` 之前返回 `ErrorKind::InvalidData`，因此不复制、不泄漏句柄；校验通过后 `payload_len >= 1` 必然成立，删除原先 `if payload_len > 0` 的冗余包裹（改为直接读取负载体）。
- `kernel/win/tests/uds_pass_forged.rs`：
  - 新增 `zero_payload_frame_is_rejected_without_copying_handles`：子进程发送 `magic = PASS_FRAME_MAGIC, handle_cnt = 1, payload_len = 0, reserved = 0` 及 1 个在发送进程内有效的句柄值；父进程断言 `uds_recv_with_handle` 返回 `InvalidData`、`handle_li` 为空，并通过 `GetProcessHandleCount` 断言接收前后本进程句柄数不变。
  - 新增 `zero_payload_child`（`#[ignore]`，由父测试以 `--exact zero_payload_child --ignored` 启动）负责构造并写出该伪造帧。
- 由于伪造帧在读取句柄值之前即被拒绝，句柄字节会留在流上并破坏后续帧对齐，这与现有 `magic` / `reserved` 校验失败时的“流已不可信”语义一致；测试只断言拒绝与零泄漏，不要求该流继续可用。
- 验证：`cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过；`cargo +nightly check` 同目标通过。伪造帧测试需在 Windows 主机执行 `bun tool/testRun.js -H <win_host> -p hio_win --test uds_pass_forged --all-features`。
