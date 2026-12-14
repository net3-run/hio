# 881 Mock 文件关闭未完成时取消会永久保留句柄和区间锁
优先级: P0
批次: R6
前置依赖: 无

## 现象
- `fs/src/file.rs:226-236` 把句柄所有权移入 file_close。`kernel/mock/src/fs/mod.rs:177-181` 的 MockFile 仅有编号。`kernel/mock/src/driver/fs.rs:139-149` 的异步关闭只提交 Close，取消不会走 file_drop。
- `kernel/mock/src/driver/fut.rs:136-153` 调用 abandon，`kernel/mock/src/driver/inner.rs:835-850,353-357` 直接移除尚未提交的操作，已提交的则以 Interrupted 完成。两者都跳过 `kernel/mock/src/driver/inner.rs:475` 唯一的 Close 执行点，导致 `kernel/mock/src/fs/file.rs:336-358` 的句柄回收、解锁及 open_cnt 递减都未发生。直接通过 FsDriver 在首次 poll 前丢弃 file_close 也没有释放路径。
- 本地路径消费者实测打开 /a，首次 poll 关闭得到 Pending 后丢弃 future，tick、unlink 再 tick，live_slot_cnt 为 0，inode_cnt 仍为 1。这里取消的是尚未执行的关闭操作，和已完成的 open 结果无人领取属于不同阶段。

## 目标
- MockDriver 接手关闭请求时即承担释放责任，调用者取消等待不会遗留句柄或锁。

## 改法
- 仿照 `kernel/mock/src/driver/net.rs:70-74` 的同步释放方式，将 file_close 改成返回 impl Future 的普通函数，在构造 future 前执行 MockFs::file_close 并用 ready 返回原结果。删除 `kernel/mock/src/driver/mod.rs:125-127` 的 Close 变体和对应 exec_op 分支，保留 file_drop 的同步释放路径。

## 验收
- 在 kernel/mock/tests/fs_open.rs 覆盖未 poll 就丢弃关闭 future、正常 await 关闭和新句柄复用相同槽位三种路径。新句柄应能立即锁住原区间，删除最后文件名并关闭全部句柄后 inode_cnt 回到基线，后续 tick 不得误关新句柄。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_mock -p hio_fs --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock -p hio_fs`。

标签: mock, fs, cancellation

## 结论
- `file_close` 在接收句柄时同步释放文件与锁，返回就绪结果，删除异步关闭操作。测试覆盖首次轮询前丢弃、锁区间重用、句柄槽位重用和正常关闭。
- `cargo +nightly fmt --all -- --check` 和验收包的全特性全目标 `clippy` 通过。`./test.sh -p hio_mock -p hio_tcp -p hio_fs -p hio_dns -p hio_req -p hio_uds -p hio` 通过 603 项。Miri 由波末统一执行。
