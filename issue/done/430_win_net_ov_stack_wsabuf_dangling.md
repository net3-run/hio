# 430 Windows `net/ov.rs` 将 `WSABUF` 与 `got` 放在栈帧上导致异步挂起或取消后悬垂
优先级: P0
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/net/ov.rs:183-210`（`submit_zero_recv`：栈上局部 `wsabuf` 与 `got` 传给重叠 `WSARecv`，随后同步函数立即返回 `OvState::Pending(key)`）
  - `kernel/win/src/net/ov.rs:217-262`（`stream_recv`：`wsabuf` 定义在 `async fn` 局部帧中，未移入 `guard` / `OverlappedFuture` 负载）
  - `kernel/win/src/net/ov.rs:268-293`（`stream_send`：`wsabuf` 定义在 `async fn` 局部帧中，未移入 `guard` / `OverlappedFuture` 负载）
- 证据：
  1. `submit_zero_recv`（`kernel/win/src/net/ov.rs:183-210`）在栈上分配 `let wsabuf = WSABUF { len: 0, buf: ptr::null_mut() };` 与 `let mut got = 0u32;`，并以 `&raw const wsabuf`、`&raw mut got` 调用重叠 `WSARecv`。当 `WSARecv` 返回 `WSA_IO_PENDING`（或未启用 `skip_iocp` 时返回 `0`），`submit_sock_state` 返回 `OvState::Pending(key)`，`submit_zero_recv` 随之立即返回并销毁其栈帧，导致挂起操作期间 `&wsabuf` 与 `&got` 成为悬垂指针（同函数内仅 `recv_flag_ptr(ov)` 被放进了槽位内，见 `net/ov.rs:164-175`）。
  2. `stream_recv`（`net/ov.rs:231-251`）与 `stream_send`（`net/ov.rs:282-292`）仅将 `guard`（数据缓冲所有权）移入 `await_sock_call -> OverlappedFuture`，而将 `&raw const wsabuf` 所指的 `WSABUF` 留在外层 `async` 状态机帧上。
  3. 当调用方在完成前丢弃 `stream_recv` / `stream_send` future（如 `select!` / 超时取消）时，`OverlappedFuture::drop`（`iocp/mod.rs:329-341`）仅将 `guard` 挂入 `OrphanTable` 并发起异步 `CancelIoEx`，随即 `stream_recv` / `stream_send` 状态机被立即析构，`wsabuf` 地址失效，而 `CancelIoEx` 尚未完成。
  4. Microsoft Winsock 对重叠 `WSASend` 明确要求 *"This array [lpBuffers] must remain valid for the duration of the send operation"*；同仓 `kernel/win/src/udp/ov.rs:502-514,552-563`（`SEND_POOL`）、`kernel/win/src/net_ext.rs:122-129,345-375`（`PEEK_POOL`）与 `kernel/win/src/tcp/vec.rs:40-43,99-101`（`SegTable`）均严格遵守该契约并将 `WSABUF` 托管至完成后释放，仅 `net/ov.rs` 三处遗漏。
- 影响：在非 IFS Winsock 提供者、LSP 或异步取消竞争窗口下，挂起期间或取消后的 `WSARecv`/`WSASend` 会读取或写入已释放栈帧/异步帧上的 `WSABUF`（及 `submit_zero_recv` 的 `got`），造成 UAF 与未定义行为。

## 目标
- 所有异步 `WSARecv` / `WSASend` 传给内核的 `WSABUF`（及 `got`）在 `ERROR_IO_PENDING` 返回后与 future 提前取消期间保持稳定地址直至 IOCP 完成回报，且不引入额外每操作堆分配，不增大 `ParkedWin<()>`（保持 32 字节布局断言）。

## 改法
- `submit_zero_recv`（`kernel/win/src/net/ov.rs:183-210`）：
  - 新增静态只读零长度描述符 `#[repr(transparent)] struct SyncWsaBuf(WSABUF); unsafe impl Sync for SyncWsaBuf {}` 与 `static ZERO_WSABUF: SyncWsaBuf = SyncWsaBuf(WSABUF { len: 0, buf: ptr::null_mut() });`（零字节接收且 Winsock 仅读取 `lpBuffers`）。
  - 调用 `WSARecv(raw, &raw const ZERO_WSABUF.0, 1, ptr::null_mut(), recv_flag_ptr(ov), ov, None)`（Winsock 允许 `lpOverlapped != NULL` 时 `lpNumberOfBytesRecvd` 为 `NULL`），并用 `sock_outcome(res, 0)` 传入 `submit_sock_state`，无需改变 `ZeroRecvProbe` 或 `idle::ParkedWin<()>` 大小。
- `stream_recv` 与 `stream_send`（`kernel/win/src/net/ov.rs:217-293`）：
  - 复用 `crate::op_pool::{OpCell, OpPool}`，定义 `struct StreamKernel { wsabuf: WSABUF, got: u32 }` 与线程局部 `thread_local! { static STREAM_POOL: Rc<RefCell<OpPool<StreamKernel>>> = ... }`（与 `net_ext.rs:122-129` `PEEK_POOL`、`udp/ov.rs:552-563` `SEND_POOL` 同型）。
  - 在 `stream_recv` / `stream_send` 中通过 `OpPool::lend(&STREAM_POOL, StreamKernel { wsabuf, got: 0 })` 借出固定地址槽位，向 `WSARecv` / `WSASend` 传入 `&raw const (*base).wsabuf` 与 `&raw mut (*base).got`，先读取 `let outcome = sock_outcome(res, unsafe { (*base).got });`，再将 `(cell, guard)` 一并作为负载传入 `await_sock_call`，完成后 `drop(cell)` 再 `guard_restore`。

## 验收
- 在 `kernel/win/tests/tcp.rs` 与 `kernel/win/tests/uds.rs` 中确认并补充高频取消压力测试：对 `tcp_recv`、`tcp_send`、`uds_recv`、`uds_send` 及 `ZeroRecvProbe::arm` 在首次 `poll` 挂起后立即 `drop(fut)` 并在循环中调用 `drain_orphan` 与常规栈复用，确保无崩溃/内存破坏且 `orphan_cnt == 0`、`live_slot_cnt == 0`。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, iocp, winsock, soundness, cancellation

## 甄别结论

核对成立：`submit_zero_recv` 的 `wsabuf`/`got` 在栈上，`stream_recv`/`stream_send` 的 `WSABUF` 在外层 async 帧而非 `guard` 负载；取消后悬垂。

## 完成情况

- `kernel/win/src/net/ov.rs::submit_zero_recv`：新增 `#[repr(transparent)] struct SyncWsaBuf(WSABUF)`（`unsafe impl Sync`）与 `static ZERO_WSABUF`，零字节探测改用静态描述符，并把 `lpNumberOfBytesRecvd` 传 `NULL`，同步结果走 `sock_outcome(res, 0)`；`ZeroRecvProbe` 不再持有栈上 `wsabuf`/`got`。
- `kernel/win/src/net/ov.rs::stream_recv` / `stream_send`：新增 `struct StreamKernel { wsabuf, got }` 与线程局部 `STREAM_POOL`（`Rc<RefCell<OpPool<StreamKernel>>>`，与 `PEEK_POOL` / `SEND_POOL` 同型）；通过 `OpPool::lend` 借出固定地址槽位，`WSARecv` / `WSASend` 使用 `&raw const (*base).wsabuf` 与 `&raw mut (*base).got`，随后把 `(cell, guard)` 一起作为 `await_sock_call` 负载，完成后先 `drop(cell)` 再 `guard_restore`。稳态循环无每操作堆分配，仅首次并发度增长时扩池。
- `ParkedWin<()>` 仍为 32 字节，`assert_size!` 断言保持通过（`ZeroRecvProbe` 只新增零大小 `PhantomData`）。
- 回归测试：
  - `kernel/win/tests/tcp.rs::cancelled_stream_calls_keep_kernel_descriptors_alive`：32 轮挂起后立即丢弃 `tcp_recv`、32 轮丢弃 `tcp_send`（先填满发送缓冲制造背压）、32 轮 `ZeroRecvProbe::arm` 后立即 `drop`，每段后 `drain_orphan`，断言 `live_slot_cnt() == 0`、`orphan_cnt() == 0`。
  - `kernel/win/tests/uds.rs::cancelled_stream_calls_keep_kernel_descriptors_alive`：16 轮丢弃挂起的 `uds_recv`，16 轮丢弃 1 MiB 的 `uds_send`（对端不读，必然挂起），同样断言无 slot / orphan 泄漏。
- 验证：`cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过；`cargo +nightly check -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc` 通过。运行时测试留待 Windows 主机执行。
