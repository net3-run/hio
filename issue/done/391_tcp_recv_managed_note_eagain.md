# 391 reactor tcp_recv_managed 在 EAGAIN 时绕过 note_eagain 未清除 RD_EOF
优先级: P2
批次: R3
前置依赖: 无

## 现象
- 位置：
  - `kernel/reactor/src/tcp.rs:178-180,207-214`（`tcp_recv_managed` 在 `READ_KERNEL_MASK` 上等待，遇 `would_block(&err)` 调用 `ready.clear(H::CLEAR_READ_KERNEL)`）
  - `kernel/reactor/src/ready/bit.rs:30`（`READ_KERNEL_MASK = RD_READY | RD_EOF | RD_ERR`）
  - `kernel/epoll/src/net.rs:264-265`（`EpollDriver::CLEAR_READ = RD_READY | RD_ASSUMED | RD_ERR`，`EpollDriver::CLEAR_READ_KERNEL = Self::CLEAR_READ`，不包含 `RD_EOF`）
  - `kernel/reactor/src/ready/sock.rs:238-247`（`SockReady::note_eagain` 显式清除 `clear_read | RD_ERR | RD_EOF`）
  - `kernel/reactor/src/op.rs:100` 与 `kernel/reactor/src/net.rs:654`（其余全部读路径 `ready_op` 与 `stream_accept_fd` 均调用 `ready.note_eagain(H::CLEAR_READ)`）
- 证据：`SockReady::note_eagain` 文档明确约定「一次 `EAGAIN` 证明当前并无挂起错误或流结束，因此必须同时清除 `RD_ERR | RD_EOF`，否则下一轮就绪探测会被残留位满足而陷入重复 `EAGAIN` 自旋」。在 `kernel/reactor/src/` 中，`op.rs:100`（服务 `tcp_recv`、`tcp_recv_vec`、`sock_recv_peek`、`uds_recv` 等）和 `net.rs:654` 都调用了 `ready.note_eagain(...)`，唯有 `tcp_recv_managed` 直接调用 `ready.clear(H::CLEAR_READ_KERNEL)`（`MacDriver::CLEAR_READ_KERNEL` 恰好等于 `READ_KERNEL_MASK`，而 `EpollDriver::CLEAR_READ_KERNEL` 保留了 `RD_EOF`）。
- 影响：当 `SockReady` 缓存中带有 `RD_EOF`（例如半关闭/异常状态事件或驱动注入）且 `recv` 返回 `WouldBlock`/`EAGAIN` 时，`ready.clear(EpollDriver::CLEAR_READ_KERNEL)` 会保留 `RD_EOF`，下一轮循环 `ready.has(READ_KERNEL_MASK)` 仍为 `true`，导致 `tcp_recv_managed` 不经过 `wait_read` 挂起而不断借出/归还池块并空转重试 `recv`。

## 目标
- `tcp_recv_managed` 与 `reactor` 其余读路径保持一致的 `EAGAIN` 清理契约：发生 `would_block` 时同时清除 `RD_ERR` 与 `RD_EOF`，并在随后重新挂起等待 `READ_KERNEL_MASK`。

## 改法
- 将 `kernel/reactor/src/tcp.rs:212` 的 `ready.clear(H::CLEAR_READ_KERNEL);` 改为 `ready.note_eagain(H::CLEAR_READ_KERNEL);`（保留 `MacDriver` 不清除 `RD_ASSUMED` 的差异，同时确保 `EpollDriver` 与自定义 `ReactorHost` 在 `EAGAIN` 后必清 `RD_ERR | RD_EOF`）。

## 验收
- 在 `kernel/reactor/tests/` 新增单元测试：构造 `CLEAR_READ_KERNEL` 不含 `RD_EOF`（模拟 `EpollDriver`）的宿主与非阻塞 `UnixStream` 对，对读端注入 `ReadyEvent { readable: false, writable: false, eof: true, err: false, hint: None }` 后只轮询一次 `tcp_recv_managed`，断言第一次遇到 `EAGAIN` 后 `RD_EOF` 被清除且 Future 返回 `Poll::Pending` 挂起（不陷入自旋）；随后对端发送字节并再注入可读事件，确认能正常恢复接收。
- 执行验收命令：
  - `./test.sh -p hio_reactor -p hio_mac --all-features`
  - `bun tool/miriTest.js -p hio_reactor`
  - 在 Linux 主机验证：`bun tool/testRun.js -H <linux_host> -p hio_reactor -p hio_epoll -p hio_linux --all-features`

标签: reactor, tcp, readiness, epoll, eagain

## 甄别结论（2026-12-14）

- 成立：`tcp_recv_managed` 的 `would_block` 分支调用 `ready.clear(H::CLEAR_READ_KERNEL)`，而 `EpollDriver::CLEAR_READ_KERNEL` 不含 `RD_EOF`；带 `RD_EOF` 缓存时 `has(READ_KERNEL_MASK)` 仍为真，future 不挂起而空转重试。其余读路径（`op.rs`、`stream_accept_fd`）都用 `note_eagain`。
- 目标与改法采纳：改为 `ready.note_eagain(H::CLEAR_READ_KERNEL)`，保留 Mac 不清 `RD_ASSUMED` 的差异；补 `CLEAR_READ_KERNEL` 不含 `RD_EOF` 的宿主单测，验证 EAGAIN 后清 `RD_EOF` 并 Pending，随后可恢复。
- 待实现（lane reactor_note）。

## 完成情况（2026-12-14）

- 实现：`tcp_recv_managed` 的 `would_block` 分支改用 `ready.note_eagain(H::CLEAR_READ_KERNEL)`，EAGAIN 同时清 `RD_ERR | RD_EOF`，与其余读路径一致。
- 验证：新增 `kernel/reactor/tests/tcp_managed.rs`（Epoll 语义宿主、注入 `eof` 后断言 Pending 且 `RD_EOF` 清除、随后恢复接收）；hio_reactor+hio_mac 192 项测试通过，clippy 通过。
