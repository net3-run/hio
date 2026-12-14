# 921 DNS 回收套接字时耗尽排空预算仍将其入池
优先级: P1
批次: R10
前置依赖: 无

## 现象
- 位置：`network/dns/src/resolver/udp.rs:26-32` 定义排空上限。`network/dns/src/resolver/udp.rs:173-175` 解码后调用 `release_udp`，在 `network/dns/src/resolver/udp.rs:101-126` 经过随机轮换判定后，循环读到空队列与循环自然耗尽都会执行同一入池逻辑。
- 证据：按 `network/dns/tests/unit/udp_drain.rs:19-55` 固定保留套接字的种子，若释放前排队的数据报比上限多一个，每次 `Some(Ok(_))` 只消费一条（`kernel/mock/src/driver/udp.rs:164-177`、`kernel/mock/src/net/udp.rs:314-324`）。连续成功八次就结束循环，池有空间时仍保存带有第九条旧数据报的套接字。
- 实测：macOS arm64 上在临时项目链接当前 DNS 源码，仅将上述单测副本中的发送次数改为 `UDP_DRAIN_MAX + 1`，离线运行该用例。回池数量断言通过，重新租用后检测空队列的断言失败，退出码 101。
- 影响：`network/dns/src/resolver/udp.rs:72-80` 再次租用时会把旧数据报带入下次查询。不同来源或编号会在 `network/dns/src/resolver/udp.rs:151-166` 额外排队读取，若同一服务器、同一问题再次使用相同事务编号，旧应答会参与本轮解码。

## 目标
- 仅在限定次数内实际观察到队列为空时复用套接字，耗尽预算不延长排空循环。

## 改法
- 将当前有容量限制的入池逻辑移入 `try_recv_from` 返回 `None` 的分支，完成后立即返回。硬错误和全部尝试均收到数据时直接释放该 slot。

## 验收
- 扩展 `network/dns/tests/unit/udp_drain.rs`，保持轮换种子确定，覆盖排队量为零、上限减一、恰为上限、上限加一的情况。前两种应回池且再次租用时无旧数据，后两种不得回池。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_dns -p hio_req -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_dns -p hio_req -p hio`、`bun tool/miriTest.js -p hio_dns`。

标签: dns, udp, pool

## 结论
- 回收 UDP 套接字时只有在预算内实际读到空队列才允许入池。测试固定轮换种子，验证空队列、上限减一、恰好上限和上限加一。
- `cargo +nightly fmt --all -- --check` 和验收包的全特性全目标 `clippy` 通过。`./test.sh -p hio_mock -p hio_tcp -p hio_fs -p hio_dns -p hio_req -p hio_uds -p hio` 通过 603 项。Miri 由波末统一执行。
