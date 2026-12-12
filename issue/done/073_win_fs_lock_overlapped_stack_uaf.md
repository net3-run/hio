# 073: `hio_win` 字节范围锁在重叠句柄上用栈 `OVERLAPPED` 且把 `ERROR_IO_PENDING` 当错误返回（栈 UAF）

优先级: P0
批次: R7
前置依赖: 无

## 结论（HEAD `b21828d` 复核）

有效。所有 `WinFile` 都以 `FILE_ATTR_NORMAL | FILE_FLAG_OVERLAPPED` 打开
（`kernel/win/src/fs.rs:310-320`），并绑定到驱动 IOCP
（`kernel/win/src/fs/driver/mod.rs:109-111`）。`file_try_lock_range`
（`kernel/win/src/fs_ext.rs:441-483`）与 `file_unlock_range`
（`fs_ext.rs:485-509`）在 offload 工作线程里构造栈上的
`OVERLAPPED`，`hEvent` 为零，随后直接调用 `LockFileEx` / `UnlockFileEx`。
两者都把除 `ERROR_LOCK_VIOLATION` 之外的失败一律当错误返回：
`ERROR_IO_PENDING` 也走 `Err`，工作线程栈帧随即弹出，而内核仍持有
`&raw mut ov`，完成时写回 `IO_STATUS_BLOCK` 即破坏已复用的栈内存。

原题的第二条影响需要修正：成功或挂起时内核确实会向 IOCP 投递携带栈地址
的完成包，但 `harvest.rs:111-147` 在解引用前按对齐、页缓存与槽位地址
校验，未知地址直接 `continue`，不会读栈内存，也不会计数。真正的漏洞是
**挂起后立刻返回并对栈帧的写穿**，不是完成包本身。

## 可达性

- 本地 NTFS 上 `LOCKFILE_FAIL_IMMEDIATELY` 通常同步返回；SMB / WebDAV
  重定向器、文件系统过滤驱动或拥塞的卷上可以在重叠句柄上挂起，返回
  `ERROR_IO_PENDING`。
- 只要一次挂起命中，offload 工作线程的栈就被内核异步写穿，属于内存破坏。
- 锁操作本来就运行在 offload 阻塞线程上，同步等待完成不会阻塞事件循环。

## 修复方案（对原 AI 方案的一处修正）

原方案建议把 `ov.hEvent` 置为 `event | 1` 抑制 IOCP，再用
`GetOverlappedResult` 等待。低位抑制是"不要向完成端口投递"的约定，而
`GetOverlappedResult` 以 `hEvent` 作为等待对象，两者语义冲突，不应组合
使用。完成包地址已被收割器安全忽略，因此不需要抑制：

1. 在 `kernel/win/src/fs_ext.rs` 增加私有辅助，统一两条路径：
   - `CreateEventW(null, 0, 0, null)` 创建自动重置事件，`ov.hEvent`
     写真实事件句柄（最低位为 0，不清除、不置位）；
   - 写入 `Offset` / `OffsetHigh`；
   - 通过闭包调用 `LockFileEx` 或 `UnlockFileEx`；
   - 返回 `0` 且 `last_os_error() == ERROR_IO_PENDING` 时，在当前
     offload 线程调用 `GetOverlappedResult(handle, &raw const ov,
     &raw mut got, 1)` 阻塞到内核彻底完成并脱离 `ov`，再以该结果判定；
   - 返回其他错误按原语义上抛；`file_try_lock_range` 把
     `ERROR_LOCK_VIOLATION`（同步返回或等待后的最终状态）映射为
     `Ok(false)`。
2. 事件句柄必须在 `ov` 之前或之后保证活到等待结束；两条路径共用同一
   辅助，避免复制一份带 bug 的实现。
3. 新增导入：`Windows::Win32::Foundation::ERROR_IO_PENDING`、
   `System::IO::GetOverlappedResult`、`System::Threading::CreateEventW`。
4. 注释用英文说明：重叠锁即使带 `LOCKFILE_FAIL_IMMEDIATELY` 也可挂起，
   等待完成发生在 offload 线程；成功时残留的完成包地址由收割器忽略，
   不需要低位抑制。

不改变公开 API，不把锁操作移回事件循环线程。

## 验收标准

1. `cargo check -p hio_win --target x86_64-pc-windows-msvc --all-features --tests`
   与 `cargo clippy` 通过。
2. `kernel/win/tests/ext.rs:250-275` 的锁冲突/解锁用例语义不变：本地卷
   上 `Ok(true)` / `Ok(false)` 与 `Ok(())` 的序列保持一致。
3. 复核两条路径在任何返回分支上都不会在内核可能写 `ov` 时离开栈帧。
4. 测试限制：`ERROR_IO_PENDING` 需要网络重定向器或过滤驱动才能实机
   触发，本机为 macOS 只能交叉检查；Windows 主机可在 SMB 共享上验证。

## 修复记录

- `kernel/win/src/fs_ext.rs`：新增私有 `lock_ov` 辅助。创建自动重置事件并把真实句柄写入 `ov.hEvent`（不置最低位抑制），写入 `Offset` / `OffsetHigh` 后由闭包调用 `LockFileEx` / `UnlockFileEx`；调用返回 `ERROR_IO_PENDING` 时在当前 offload 工作线程用 `GetOverlappedResult(..., 1)` 阻塞到内核脱离栈上 `OVERLAPPED`，再以等待结果判定。
- `file_try_lock_range`：同步返回或等待后的 `ERROR_LOCK_VIOLATION` 统一映射为 `Ok(false)`，其余错误上抛；`file_unlock_range` 照旧上抛。两条路径共用同一辅助，不改变公开 API，锁操作仍留在 offload 线程。
- 不使用低位抑制：`GetOverlappedResult` 需要真实事件句柄，两者语义冲突；成功时残留的完成包虽携带栈地址，但 `harvest` 按槽位地址校验后忽略，不会解引用。
- 验证：`cargo fmt -p hio_win -- --check` 通过；`cargo check` 与 `cargo clippy` 的 `-p hio_win --target x86_64-pc-windows-msvc --all-features --lib --tests` 均通过。`ERROR_IO_PENDING` 需 SMB 重定向器或过滤驱动才能实机触发，本机为 macOS 只能交叉检查，Windows 实机验证待补。
