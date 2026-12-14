# 920 IdleTcpSet 接纳其他驱动的流后可能读写无关连接
优先级: P0
批次: R10
前置依赖: 无

## 现象
- 位置：`network/tcp/src/idle.rs:74-81`、`network/tcp/src/idle.rs:91-106` 在拆出流后直接用集合的驱动停泊。`kernel/slab/src/idle.rs:126-141`、`kernel/slab/src/idle.rs:160-168` 交由该驱动登记。Mock 通过 `kernel/mock/src/idle.rs:34-40`、`kernel/mock/src/idle.rs:48-59` 在自己的端点表查流的编号，未核对实例。
- 证据：macOS arm64 上用本仓路径依赖的独立消费者，依照 `network/tcp/tests/idle.rs:57-70` 在独立 MockDriver A、B 上各建一对连接，按相同顺序分配端点。将 A 的服务端流交给 B 的 IdleTcpSet，`park_with` 成功。两个客户端分别发送 AA、BB，此键的 `try_recv` 读到 BB，`try_send` 发出的 XY 也被 B 的客户端收到。实际读写路径为 `network/tcp/src/idle.rs:129-140`、`kernel/slab/src/idle.rs:184-197`、`kernel/mock/src/idle.rs:129-140`。
- 影响：同一驱动类型的不同实例可以拥有相同端点编号，停泊键和元数据对应到另一条连接。读取会消耗无关连接的数据，写入会把字节插入另一条连接，已实测数据串流，按数据损坏定级。#414 解决了部分平台的挂起和恢复接口，本例为上层停泊契约，已在 Mock 复现，不推断其他后端也会串流。anydb 的 `net/src/idle/mod.rs:189`、`net/src/idle/mod.rs:243` 分别使用这两个停泊入口，未发现其主动混用实例。

## 目标
- 停泊只接收同一驱动实例的流，拒绝时原流和元数据可继续使用，集合与两个驱动均不发生变更。

## 改法
- 在 `IdleTcpSet` 为两个入口共用的拆流步骤中，用 `Rc::ptr_eq` 比较 `stream.net_core().driver_rc()` 和 `self.core.driver_rc()`（`network/tcp/src/stream.rs:577-579`、`network/net/src/sock.rs:207-222`）。比较底层驱动的 Rc 分配身份，允许同一 Rc 创建的独立 NetCore 和缓冲池。实例不同时原样返回流、元数据和 `hio_trait::foreign_handle(TXT_FOREIGN_HANDLE)`（`kernel/trait/src/error.rs:216`，错误种类为 InvalidInput），同实例继续使用现有 `into_raw_sock` 的缓冲窗口判定。保留原有公开路径，无需下游迁移或新增转发。

## 验收
- 在 `network/tcp/tests/idle.rs` 用上述两实例覆盖 `park_with` 和 `park_settled_with`。断言均拒绝、集合为空、返回流和 B 的原流分别读到自己的数据。两个不同 NetCore 包装同一个驱动仍应成功停泊。用本地路径消费者复验这两个 anydb 调用形式。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_tcp -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_tcp -p hio`、`bun tool/miriTest.js -p hio_tcp`、`bun tool/memAudit.js` 和 `(cd ../hix && cargo check --locked --workspace --all-targets --all-features)`。

标签: tcp, idle, ownership

## 结论
- 两个停泊入口在拆流前共用 `Rc::ptr_eq` 检查底层驱动身份，不要求 `NetCore` 相同。跨实例时返回原流、元数据与 `InvalidInput`。端点编号重叠的回归测试确认两条连接分别读到自己的数据。
- `cargo +nightly fmt --all -- --check` 和验收包的全特性全目标 `clippy` 通过。`./test.sh -p hio_mock -p hio_tcp -p hio_fs -p hio_dns -p hio_req -p hio_uds -p hio` 通过 603 项。Miri 由波末统一执行。
- 波末 `bun tool/miriTest.js -p hio_tcp`、hix 路径依赖检查及测试通过。`bun tool/memAudit.js -H sea` 的运行时、突发回收及跨核矩阵三项通过，普通 TCP 和 TLS 保活连接的进程常驻内存仍超预算。在 x86_64 GNU/Linux 同机对照，78413d9 与本轮分别为 TCP 239 / 239 字节每端点（上限 128），TLS 2850 / 2867 字节每端点（上限 2097）。基准保留普通流，没有调用本单修改的停泊入口。保留原预算并单列这项既有风险。
