# 883 MockDriver 接收其他驱动的文件句柄会误写或关闭同号文件
优先级: P0
批次: R6
前置依赖: 无

## 现象
- 基线 78413d9 的 `kernel/mock/src/fs/mod.rs:179` 中 MockFile 只有局部编号。`kernel/mock/src/driver/fs.rs:53,67,84,94` 创建和使用句柄时都没有校验驱动归属。
- 用本地路径依赖分别在 A、B 驱动新建第一个文件。B.file_write_at(&a, vec![1,2,3], 0) 返回 Ok(3)，B 文件长度变为 3。B.file_close(a) 返回成功，B 原本有效的文件失效，A 删除路径后 inode_cnt 仍为 1。

## 目标
- 所有 Mock 文件操作按所属驱动隔离，失败时保留租借缓冲，消耗型关闭不能泄漏原文件。

## 改法
- 记录创建文件的驱动身份，统一在取出文件编号前检查归属。跨驱动时返回输入错误，消耗型关闭通过原属主释放句柄，不访问当前驱动的同号文件。

## 验收
- 两驱动同号文件的读写、元数据、扩展操作与关闭回归中，B 的文件保持可用且未更改，A 删除路径后无残留。运行 hio_mock 定向 clippy、`./test.sh -p hio_mock -p hio_fs` 和 Miri。

标签: mock, fs, ownership

## 结论
- `MockFile` 用弱引用保留所属驱动的分配身份，统一在取出局部编号前校验。转交错误驱动的关闭请求由原驱动回收，拒绝读取和写入时原样返还缓冲。发送文件也检查目标套接字归属。
- 两驱动同号句柄误写回归修复前失败，修复后通过。`cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_mock -p hio_fs --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。`./test.sh -p hio_mock -p hio_fs` 通过 185 项，`bun tool/miriTest.js -p hio_mock --test fs_open` 通过 6 项。
