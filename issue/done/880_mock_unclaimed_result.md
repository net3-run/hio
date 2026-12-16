# 880 Mock 完成 open 或 accept 后取消领取会泄漏文件句柄或连接端点
优先级: P0
批次: R6
前置依赖: 无

## 现象
- `kernel/mock/src/driver/inner.rs:440,484-489` 执行 open 或 accept。`kernel/mock/src/fs/file.rs:143`、`kernel/mock/src/fs/mod.rs:295-298` 已分配句柄并增加 open_cnt，或 `kernel/mock/src/net/stream.rs:162-181` 已从监听队列弹出连接端点。`kernel/mock/src/driver/inner.rs:385-391` 把裸编号保存在 side_res_map 内。
- `kernel/mock/src/driver/fs.rs:46-55`、`kernel/mock/src/driver/tcp.rs:37-56`、`kernel/mock/src/driver/uds.rs:21-40` 要等下一次 poll 才交付句柄。在此之前丢弃 future 时，`kernel/mock/src/driver/fut.rs:136-153` 进入 `kernel/mock/src/driver/inner.rs:864-870`，只移除结果并回收槽位，未释放结果持有的资源。
- 在 macOS arm64 用本仓路径依赖的独立消费者复现。首轮 poll 得到 Pending，tick 完成后直接 drop。open 后 unlink 唯一路径，live_slot_cnt 为 0，inode_cnt 仍为 1。TCP accept 后释放客户端、监听端再 tick，live_slot_cnt 为 0，live_ep_cnt 仍为 1。反复执行会在同一驱动内持续累积。

## 目标
- 每份已完成的 open 或 accept 结果只转移一次所有权，未领取就取消时由驱动回收资源。

## 改法
- 在 MockInner 的 Completed 放弃路径消费移出的 SideResult。成功的 OpDone::File 交给 MockFs::file_close，成功的 OpDone::Accept 交给 MockInner::close_ep，沿用其端点统计和清理逻辑。正常 poll 领取的结果仍由接收方持有。

## 验收
- 在 kernel/mock/tests/driver.rs 分别覆盖 open、TCP accept、UDS accept 的完成后未领取取消。重复操作并释放外部持有的句柄后，inode_cnt、live_ep_cnt、live_slot_cnt 都回到起点。正常领取的文件可读写，已接管的连接可收发。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_mock -p hio_fs -p hio_tcp -p hio_uds`、`bun tool/miriTest.js -p hio_mock`。

标签: mock, cancellation, resource

## 结论
- 放弃已完成的 `open` 和 `accept` 时消费未交付的结果，关闭文件或端点。释放驱动可变借用后再执行唤醒。重复取消文件、TCP 和 UDS 请求后，资源计数回到起点。
- `cargo +nightly fmt --all -- --check` 和验收包的全特性全目标 `clippy` 通过。`./test.sh -p hio_mock -p hio_tcp -p hio_fs -p hio_dns -p hio_req -p hio_uds -p hio` 通过 603 项。Miri 由波末统一执行。
