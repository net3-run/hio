# 031 macOS 的套接字 linger 把秒数当作内核时钟滴答

优先级: P1
批次: R3
前置依赖: 无

## 甄别结论
- 成立：`kernel/posix/src/net_ext.rs` 的 `sock_linger` 与 `set_linger` 对读写都用 `libc::SO_LINGER`，并把 `l_linger` 直接换算成秒。
- 常量成立：libc 0.2.191 的 Apple 模块把 `SO_LINGER` 定义为 `0x0080`（内核时钟滴答），把 `SO_LINGER_SEC` 定义为 `0x1080`（秒）。Darwin 上用 `SO_LINGER` 写入 2 秒后，`l_linger` 只有 2 个滴答；外部按秒写入的 2 秒会被读成 200 秒。
- 调用链成立：`kernel/mac/src/net_ext.rs` 通过 `hio_reactor::net_ext_driver_impl!` 转发到这份共享实现，`kernel/posix/tests/net.rs` 与 `kernel/mac/tests/net_uds_ext.rs` 都用同一对封装往返，因此发现不了单位不符。
- 修订：原文限定 macOS，实际应按 Apple 目标选择选项（`target_vendor = "apple"` 覆盖 macOS/iOS 等），其他 Unix 的 `SO_LINGER` 本来就是秒。公开接口与亚秒向上取整语义不变。

## 现象
- macOS 上设置 2 秒只给内核 2 个滴答，可能过早结束等待。
- 外部按秒设置的值经封装读出被放大 100 倍。
- 现有往返测试由同一封装写入和读出，单位错误被掩盖。

## 目标
- macOS 与其他 Apple 目标的 linger 公开接口以秒与系统互操作，与 Linux 语义一致。
- 保留禁用、立即关闭与非零亚秒向上取整语义。
- 不新增公开导出。

## 改法
- 在 `kernel/posix/src/net_ext.rs` 增加私有的选项常量：
  - `#[cfg(target_vendor = "apple")] use libc::SO_LINGER_SEC as LINGER_OPT;`
  - `#[cfg(not(target_vendor = "apple"))] use libc::SO_LINGER as LINGER_OPT;`
- `sock_linger` 与 `set_linger` 共用 `LINGER_OPT`，其余逻辑不变。
- 从公共 import 列表移除仅在非 Apple 使用的 `SO_LINGER`，避免未使用告警。

## 验收
- 在 `kernel/posix/tests/net.rs` 增加仅在 `target_vendor = "apple"` 下编译的交叉读写测试：
  - 用 `set_linger(raw, Some(2s))` 写入，随后用原生 `getsockopt(SOL_SOCKET, SO_LINGER_SEC)` 读出 `(l_onoff, l_linger) == (1, 2)`。
  - 用原生 `setsockopt(SOL_SOCKET, SO_LINGER_SEC, (1, 2))` 写入，随后 `sock_linger` 读出 `Some(2s)`。
- 保留现有的 5 秒往返、500 毫秒向上取整、零值立即关闭与禁用检查。
- 运行 `./test.sh -p hio_posix -p hio_mac --all-features`、`bun tool/sliceCheck.js`。

标签: macos, posix, net
