# 431 `ZeroRecvProbe` 未绑定 `&WinSock` 生命周期导致释放/关闭 socket 后 `CancelIoEx` 悬垂句柄
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/tcp/probe.rs:148-226`（`pub struct ZeroRecvProbe`、`arm`、`from_slot`、`Drop`）
  - `kernel/win/src/lib.rs:115`（对外重导出 `pub use tcp::probe::ZeroRecvProbe;`）
  - `kernel/win/src/idle.rs:406-456,485-504,542-555,578-604,701`（`drive_arm`、`arm_slot`、`idle_park`、`idle_rearm`、`idle_rearm_batch`、`idle_wait`）
- 证据：
  1. `ZeroRecvProbe` 仅保存 `driver: Weak<RefCell<DriverInner>>`、`handle: HANDLE` 与 `slot: Option<SlotKey>`，没有任何生命周期参数或引用将之绑定到所探测的 `&WinSock`。
  2. `ZeroRecvProbe::arm(driver: &WinDriver, sock: &WinSock)`（`tcp/probe.rs:162-177`）直接拷贝裸句柄 `handle: sock.raw_handle()`；调用方（包括 `hio_win` 的安全外部调用者）在安全 Rust 中完全可以在 `probe` 仍持有 `slot: Some(key)` 时先 `drop(sock)` 或调用按值消费的 `driver.sock_close(sock)`（触发 `closesocket` 释放内核句柄），随后再析构 `probe`。
  3. 此时 `ZeroRecvProbe::drop`（`tcp/probe.rs:217-225`）对已关闭（甚至已被 OS 复用分配给其他内核对象）的 `self.handle` 调用 `abandon_slot_in(&rc, key, CancelTarget::Overlapped(self.handle), ())` -> `CancelIoEx(self.handle, ov_ptr)`（`iocp/slot.rs:34-40`）。
  4. 核对工作区与下游（`hio/`、`../hio_api`、`/Users/z/rs/any/anydb`）：`ZeroRecvProbe` 在仓外与 `hio` 内部均无调用点，仅在 `kernel/win/src/idle.rs`、`kernel/win/src/tcp/probe.rs` 与 `kernel/win/tests/tcp.rs:1206,1220` 使用。
- 影响：安全代码可构造 `ZeroRecvProbe` 晚于 `WinSock` 析构/关闭的序列，导致对已关闭或已复用的内核 `HANDLE` 发起 `CancelIoEx`。

## 目标
- 通过编译期生命周期约束保证 `ZeroRecvProbe<'a>` 不能活过其关联的 `&'a WinSock`，杜绝在安全 Rust 中对已关闭/已释放的 socket 句柄执行 `CancelIoEx`。

## 改法
- 修改 `kernel/win/src/tcp/probe.rs`：
  - 将 `ZeroRecvProbe` 改为带生命周期的 `pub struct ZeroRecvProbe<'a>`，增加字段 `_sock: PhantomData<&'a WinSock>`。
  - 更新 `pub fn arm<'a>(driver: &WinDriver, sock: &'a WinSock) -> IoResult<Self>`、`pub(crate) fn from_slot<'a>(driver: &WinDriver, sock: &'a WinSock, slot: SlotKey) -> Self` 及 `impl Drop for ZeroRecvProbe<'_>`。
- 同步调整 `kernel/win/src/idle.rs` 中不跨 `set.slab` 可变借用持有 `ZeroRecvProbe<'_>`：
  - 在 `idle_park`（`idle.rs:485-504`）先将 `ParkedWin { handle: ParkedHandle::new(sock), user: meta }` 插入 `set.slab` 得到 `key`，再在局部借用 `&entry.handle.sock` 构造并驱动 `ZeroRecvProbe<'_>`；若首次 `ZeroRecvProbe::arm` 失败，从 `set.slab` 移除 `key` 并清理 waker 后归还 `Err(((sock, meta), err))`。
  - 重构 `arm_slot`（`idle.rs:433-456`），先通过字段拆分 `let WinIdleSet { slab, wake_page_li, wake } = set;` 生成 `waker`，再取得 `let entry = slab.get_mut(key)...;`，在局部从 `&entry.handle.sock` 调用 `ZeroRecvProbe::arm` 并传入 `drive_arm`，`drive_arm` 返回 `ProbeStep` 时即消耗（`into_slot` 或 `drop`）`ZeroRecvProbe<'_>`；`idle_rearm` 与 `idle_rearm_batch` 不再于调用 `arm_slot` 前持有借用 `entry.handle.sock` 的 `ZeroRecvProbe<'_>`。
- `kernel/win/tests/tcp.rs:1206,1220` 保持 `server` 存活于 `probe` 之后，无需破坏现有逻辑；在 `kernel/win/src/tcp/probe.rs` 添加编译期防逃逸注释或编译失败 doctest 验证 `ZeroRecvProbe<'a>` 不可脱离 `WinSock` 生命周期。

## 验收
- 确认 `hio`、`../hio_api`、`/Users/z/rs/any/anydb` 无调用受影响。
- 验证 `ZeroRecvProbe<'a>` 下 `kernel/win/tests/tcp.rs` 与 `WinDriver` `IdlePollDriver` 全部测试编译通过，且将 `drop(sock)` 置于 `ZeroRecvProbe::arm(&driver, &sock)` 与 `drop(probe)` 之间时产生借用检查编译错误。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, tcp, idle, lifetime, handle

## 甄别结论

核对成立：`ZeroRecvProbe` 无生命周期参数，仅存裸 `HANDLE`，安全代码可先关 sock 再析构 probe。

## 完成情况

- `kernel/win/src/tcp/probe.rs`：`ZeroRecvProbe` 改为 `pub struct ZeroRecvProbe<'a>`，新增 `_sock: PhantomData<&'a WinSock>`；`arm` / `from_slot` 的 `sock` 参数绑定 `'a`，`Drop` 为 `impl Drop for ZeroRecvProbe<'_>`。结构体文档说明 `'a` 阻止 probe 活过其 socket，安全 Rust 中不再能对已关闭 / 已复用的句柄调用 `CancelIoEx`；`PhantomData` 为零大小，`ParkedWin<()>` 布局断言不受影响。
- `kernel/win/src/idle.rs`：`drive_arm` 改为显式生命周期 `<'a>(sock: &'a WinSock, probe: ZeroRecvProbe<'a>)`；`arm_slot` 不再接收外部 probe，改为在 `slab.get_mut` 后从 `&entry.handle.sock` 现场 `arm` 并驱动，返回 `IoResult<Option<Waker>>`。
  - `idle_park` 先插入 `ParkedWin` 再 arm；失败时 `clear_slot_waker`、`clear_queued`、移除槽位并归还 `Err(((sock, meta), err))`，保持原语义。
  - `idle_rearm` 与 `idle_rearm_batch` 先用短借用完成 `probe_slot` / `BIT_READY` 检查，再调用 `arm_slot`，不再跨 `slab` 可变借用持有 probe。
  - `idle_wait` 的 `from_slot` 调用点由类型推断自动绑定 `'a`，无需改动逻辑。
- 编译期约束：安全代码若在 `ZeroRecvProbe::arm(&driver, &sock)` 与 `drop(probe)` 之间 `drop(sock)` 或按值 `sock_close(sock)`，会因移动借用值触发借用检查错误；该性质以结构体文档中的注释固化（Windows-only crate 的 `compile_fail` doctest 在非 Windows 宿主无法有意义执行）。
- 验证：`cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过；`cargo +nightly check` 同目标通过；`kernel/win/tests/tcp.rs` 中 `ZeroRecvProbe` 用例保持 `server` 存活，编译通过。运行时测试留待 Windows 主机执行。
