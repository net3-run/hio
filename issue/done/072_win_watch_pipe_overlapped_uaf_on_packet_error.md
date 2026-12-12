# 072: `hio_win` 管道 `raw_fd_wait` 在 `await_wait_packet` 提前失败路径释放内核仍在写的 `OVERLAPPED`（UAF）

优先级: P0
批次: R7
前置依赖: 无

## 结论（HEAD `ca3927d` 复核）

有效。`WinDriver::raw_fd_wait` 的管道分支在
`kernel/win/src/watch/driver.rs:192-238` 先创建事件、提交零字节重叠读，
再把 `event` 与 `Box<OVERLAPPED>` 交给
`await_wait_packet(self, event.as_raw_handle(), Some(event), Some((handle, ov)))`。
`await_wait_packet`（`kernel/win/src/watch/packet.rs:432-486`）在构造
`WaitPacketFuture` 之前有四条提前 `Err` 返回：

- `nt_wait_api()` 为 `None`（`:438-443`）
- `(nt.create)(...)` 返回负 `NTSTATUS`（`:454-456`）
- `packet_raw.is_null()`（`:457-460`）
- `(nt.associate)(...)` 返回负 `NTSTATUS`（`:479-484`）

这四个分支都按普通 `Err` 返回，参数 `hold: Option<OwnedHandle>` 与
`pipe: Option<(HANDLE, Box<OVERLAPPED>)>` 随即析构：事件句柄被关闭，
`OVERLAPPED` 的堆内存被释放。但此时 `ReadFile` 已返回
`ERROR_IO_PENDING`，内核持有 `&raw mut *ov` 与 `ov.hEvent`，会在数据到达、
对端关闭或 `CancelIoEx` 完成时向该地址写 `IO_STATUS_BLOCK` 并置位事件。
成功路径与 `WaitPacketFuture::drop`（`packet.rs:249-298`）都已正确处理
取消与结算，缺口只在 future 构造之前的错误返回。

## 可达性与影响

- 不依赖远端输入，但要命中需要环境或资源条件：`ntdll` 不导出
  `NtCreateWaitCompletionPacket`（旧系统）、完成包创建失败（内存/句柄
  配额耗尽）或 `associate` 失败。
- 一旦命中，内核在错误返回后的任意时刻写入已释放的堆页，属于内核态
  Use-After-Free；事件句柄关闭后 `ov.hEvent` 也可能被复用为其他内核
  对象。`abort` 后无人再读取结果，破坏不可恢复。
- 旧系统路径是确定性的：当前顺序先提交 `ReadFile` 再发现 API 缺失，
  每次都释放内核正在使用的记录。
- 因此按 P0 处理：修复成本低，后果是内存破坏，且资源耗尽可被本地
  攻击者触发。

## 修复方案

两处正交改动，缺一不可：

1. `kernel/win/src/watch/packet.rs`：新增内部辅助
   `abort_pending_pipe(hold: Option<OwnedHandle>, pipe: Option<(HANDLE, Box<OVERLAPPED>)>)`，
   在四条提前 `Err` 返回前调用：
   - 对 `pipe` 调用 `CancelIoEx(handle, &raw const *ov)`；
   - 以零等待调用 `GetOverlappedResult(handle, &raw const *ov, &raw mut got, 0)`；
   - 若返回 `0` 且 `last_os_error()` 为 `ERROR_IO_INCOMPLETE`，把
     `(hold, ov)` 一起 `mem::forget`，与 `DeferWaitTls::drop` /
     `drain_defer_wait` 的既有策略一致：内核仍可能写穿这两份存储时绝不
     释放；
   - 其他结果（成功或 `ERROR_OPERATION_ABORTED` 等）表示内核已不再引用，
     正常释放。
   四个 `return Err` 之前都要经过该辅助，包括 `nt_wait_api()` 缺失的
   第一分支。

2. `kernel/win/src/watch/driver.rs`：在管道分支创建事件与提交
   `ReadFile` 之前先取 `nt_wait_api()`，缺失时直接返回
   `Unsupported` + `TXT_NO_NT_WAIT`。这是确定性的旧系统路径，提前失败
   既不提交无谓的重叠 I/O，也不进入需要收拾内核状态的窗口；其余三个
   失败点仍由第 1 条兜底。

3. `kernel/win/src/watch/mod.rs` 的 `Win32::Foundation` 导入补
   `ERROR_IO_INCOMPLETE`。

不改变公开 API，不引入阻塞等待：错误路径仍不在循环线程上等待取消完成。

## 验收标准

1. `cargo check -p hio_win --target x86_64-pc-windows-msvc --all-features --tests`
   通过。
2. 复核 `await_wait_packet` 从入口到 `WaitPacketFuture` 构造之间不存在
   绕过 `abort_pending_pipe` 的 `return`；`pipe == None` 的进程等待路径
   不受影响。
3. 复核 `driver.rs` 的管道分支在 `create_event()` 之前完成 API 检查，
   且检查失败不触碰句柄与事件。
4. 说明测试限制：需要注入 ntdll 缺失或完成包分配失败才能实机复现，
   本机为 macOS 只能交叉 `cargo check`；Windows 主机可在旧系统或资源
   受限环境下验证不再崩溃。

## 修复记录

- `kernel/win/src/watch/packet.rs`：新增 `abort_pending_pipe`，在
  `await_wait_packet` 的四条提前 `Err` 返回（`nt_wait_api()` 缺失、完成包创建
  失败、句柄为空、`associate` 失败）之前先 `CancelIoEx` 该请求，再用零等待
  `GetOverlappedResult` 判定结算：仍为 `ERROR_IO_INCOMPLETE` 时把
  `(hold, ov)` 一起 `forget`，与 `drain_defer_wait` 的泄漏策略一致；成功或
  `ERROR_OPERATION_ABORTED` 表示内核已不再引用，正常释放。
- `kernel/win/src/watch/driver.rs`：管道分支在 `create_event()` 与提交
  `ReadFile` 之前先检查 `nt_wait_api()`，缺失时直接返回
  `Unsupported` + `TXT_NO_NT_WAIT`，旧系统不再先提交无谓的重叠 I/O。
- `kernel/win/src/watch/mod.rs`：`Win32::Foundation` 导入补
  `ERROR_IO_INCOMPLETE`。
- 验证：`cargo fmt -p hio_win -- --check` 与
  `cargo check -p hio_win --target x86_64-pc-windows-msvc --all-features --lib`、
  `--tests` 均通过。本机为 macOS，只能交叉检查；复现需要 Windows 旧系统或注入
  ntdll/完成包分配失败，Windows 实机验证待补。
