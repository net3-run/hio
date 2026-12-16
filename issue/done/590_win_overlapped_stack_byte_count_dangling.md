# 590 Windows 重叠 Winsock 发送/向量/连接路径仍将 `got`/`sent` 放在 async 栈帧上
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/tcp/vec.rs:44-62`（`WinDriver::recv_vec`：`let mut got = 0u32;` 留在 `async move` 帧，`&raw mut got` 传给 `WSARecv`）
  - `kernel/win/src/tcp/vec.rs:102-119`（`WinDriver::send_vec`：`let mut sent = 0u32;` 留在 `async move` 帧，`&raw mut sent` 传给 `WSASend`）
  - `kernel/win/src/udp/ov.rs:515-535`（`send_overlapped`：`let mut sent = 0u32;` 留在 `async fn` 帧，`&raw mut sent` 传给 `WSASendTo`）
  - `kernel/win/src/udp/ov.rs:565-572`（`send_connected_overlapped`：`let mut sent = 0u32;` 留在 `async fn` 帧，`&raw mut sent` 传给 `WSASend`）
  - `kernel/win/src/udp/ov.rs:662-670`（`send_msg_overlapped`：`let mut sent = 0u32;` 留在 `async fn` 帧，`&raw mut sent` 传给 `WSASendMsg`）
  - `kernel/win/src/net/accept.rs:84-107`（`connect_overlapped_addr`：`let mut sent = 0u32;` 留在 `async fn` 帧，`&raw mut sent` 传给 `ConnectEx`）
  - `kernel/win/src/net/accept.rs:131-159`（`accept_overlapped`：`let mut got = 0u32;` 留在 `async fn` 帧，`&raw mut got` 传给 `AcceptEx`）
- 证据：
  1. `#430` 已将 `net/ov.rs` 中 `submit_zero_recv` 的 `got` 改为 `ptr::null_mut()`、将 `stream_recv` / `stream_send` 的 `got` 移入 `STREAM_POOL`（`OpCell<StreamKernel>`），同仓 `net_ext.rs`（`PeekKernel`、`VecUdpRecvKernel`、`VecUdpSendKernel`）与 `udp/ov.rs`（`RecvState`、`RecvFromState`）亦均把 `got` 放入 `OpPool` 稳定地址槽位。
  2. 但上述 7 处调用仍把 `&raw mut got` / `&raw mut sent` 指向所在 `async` 协程状态机帧上的局部变量；当调用返回 `WSA_IO_PENDING`（或未启用 `skip_iocp`）并随后在完成前被取消丢弃时，`OverlappedFuture::drop` 仅将载荷与 `guard`/`OpCell` 挂入 `OrphanTable` 并发起异步 `CancelIoEx`，而外层 `async` 帧随即析构，`got`/`sent` 地址立即失效。
  3. Winsock2 文档对重叠 `WSARecv` / `WSASend` / `WSASendTo` / `WSASendMsg` 明确警示传非空 `lpOverlapped` 时非 IFS LSP 或异步完成路径可能带来错误写入；与同仓已修复路径对比，这 7 处属于 `#430` 遗留的半闭环。
- 影响：在非 IFS Winsock 提供者、LSP 或取消竞争窗口下，挂起或取消后的重叠调用可能向已销毁 `async` 帧上的 `got`/`sent` 地址写入，引发栈帧 UAF 与未定义行为。

## 目标
- 全仓所有异步重叠 Winsock 调用传给内核的字节计数输出指针（`lpNumberOfBytes*`）在挂起与取消期间均保持稳定地址直至 IOCP 完成回报，且稳态热路径零额外堆分配。

## 改法
- `kernel/win/src/udp/ov.rs`：
  - 在已池化的 `SendState`（`SEND_POOL`）与 `SendMsgState`（`SEND_MSG_POOL`）结构体中直接增加 `got: u32` 字段（初始为 `0`）。
  - 在 `send_overlapped`、`send_connected_overlapped`、`send_msg_overlapped` 中分别传入 `&raw mut (*base).got`，先读取 `let sent = unsafe { (*base).got };` 再移入 `await_sock_call`。
- `kernel/win/src/net/accept.rs`（及调用点 `kernel/win/src/tcp/accept.rs:103`）：
  - 为 `ACCEPT_POOL` 与 `CONNECT_POOL` 定义固定布局单元 `#[repr(C)] pub(crate) struct AcceptKernel { pub(crate) buf: AcceptBuf, got: u32 }` 与 `struct ConnectKernel { addr: SockAddrBuf, sent: u32 }`，分别传入 `&raw mut (*base).got` 与 `&raw mut (*base).sent`，并在 `await_sock_call` 前读取结果；`tcp/accept.rs:103` 改传 `cell.get().buf.as_ptr().cast::<c_void>()` 给 `GetAcceptExSockaddrs`。
- `kernel/win/src/slice_table.rs` 与 `kernel/win/src/tcp/vec.rs`：
  - 为 `SegTable` 内部存储携带 `got: u32`：`Inline(OpCell<InlineSeg>)`（`#[repr(C)] struct InlineSeg { buf: [WSABUF; INLINE_IOV_CNT], got: u32 }`，复用 `SEG_TABLE_POOL` 无额外分配）与 `Heap(Box<HeapSeg>)`（`struct HeapSeg { buf: Vec<WSABUF>, got: u32 }`，长向量本已堆分配且 `Box` 保持地址在移动后稳定）。
  - 为 `SegTable` 提供 `got_ptr(&mut self) -> *mut u32` 与 `got(&self) -> u32`，`tcp/vec.rs` 的 `recv_vec` / `send_vec` 改用 `seg_li.got_ptr()` 与 `seg_li.got()`，消除局部 `got`/`sent`。

## 验收
- 在 `kernel/win/tests/tcp.rs` 与 `kernel/win/tests/udp.rs` 补充 `tcp_recv_vec`、`tcp_send_vec`、`tcp_connect` / `tcp_accept_unbound` 与 `udp_send_to` / `udp_send_connected` / `udp_send_gso` 挂起后立即取消压力测试，断言 `live_slot_cnt() == 0`、`orphan_cnt() == 0`。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, iocp, winsock, soundness, cancellation

## 甄别结论

核对成立：`tcp/vec.rs`、`udp/ov.rs`、`net/accept.rs` 共 7 处把 `got`/`sent` 留在 async 帧上并以 `&raw mut` 传入重叠调用；`#430` 只闭环了 `net/ov.rs`。

## 完成情况（2026-12-14）

- 实现：剩余 7 处 `got`/`sent` 全部迁入地址稳定的池化单元，稳态路径零额外堆分配。
  - `udp/ov.rs`：`SendState`、`SendMsgState` 各增 `got: u32`，`send_overlapped`、`send_connected_overlapped`、`send_msg_overlapped` 传 `&raw mut (*base).got`，调用后经 `(*base).got` 取值再交给 `await_sock_call`。
  - `net/accept.rs`：新增 `#[repr(C)] AcceptKernel { buf, got }` 与 `#[repr(C)] ConnectKernel { addr, sent }`，`ACCEPT_POOL`/`CONNECT_POOL` 换型；`connect_overlapped_addr`/`accept_overlapped` 分别传 `&raw mut (*base).sent` / `&raw mut (*base).got`，地址仍取自池化单元；`tcp/accept.rs` 改读 `cell.get().buf`。
  - `slice_table.rs`：`SegTable::Inline(OpCell<InlineSeg>)`（`SEG_TABLE_POOL` 复用，无额外分配）、`SegTable::Heap(Box<HeapSeg>)`；新增 `got_ptr()`/`got()`，`tcp/vec.rs` 的 `recv_vec`/`send_vec` 删除栈上 `got`/`sent`。
- 回归测试：
  - `kernel/win/tests/tcp.rs`：`tcp_vec_cancel_stress`（内联表与 >16 段堆表各 32 轮 `tcp_recv_vec`/`tcp_send_vec` 首轮 pending 即取消）、`tcp_accept_connect_cancel_stress`（32 轮 `tcp_accept_unbound` 与 32 轮对已关闭端口的 `tcp_connect`）；结束时断言 `live_slot_cnt()==0`、`orphan_cnt()==0`，并验证监听与连接仍可用。
  - `kernel/win/tests/udp.rs`：`udp_send_cancel_stress`（`udp_send_to`、`udp_send_gso` 在连接前，`udp_send_connected` 在连接后，各 32 轮首轮轮询后取消），断言槽位与孤儿清零且套接字仍可达对端。
- 验证：
  - `cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`：通过。
  - `cargo check -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc`：通过。
  - `cargo +nightly fmt -p hio_win -- --check`：通过。
  - 运行时测试未在本机执行，待 Windows 主机 `bun tool/testRun.js -H <win_host> -p hio_win --all-features`。
- 风险：
  - 超过内联窗口的散列向量现在是一条 `Vec<WSABUF>` 加一个 `Box<HeapSeg>`（多一次堆分配），长向量本就不在稳态热路径，且为 issue 指定写法。
  - UDP 发送在 loopback 上通常内联完成，取消分支只在真正背压的主机触发；测试对两种结果都断言无泄漏。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
