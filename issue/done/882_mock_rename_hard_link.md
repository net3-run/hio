# 882 Mock 在同一 inode 的两个硬链接间重命名时误删源名称
优先级: P1
批次: R6
前置依赖: 无

## 现象
- `kernel/mock/src/fs_ext.rs:236-244` 经 `kernel/mock/src/driver/inner.rs:689` 调到 `kernel/mock/src/fs/tree.rs:264-286`，为同一个 inode 新建硬链接并增加 nlink。
- `kernel/mock/src/driver/fs.rs:197-205` 经 `kernel/mock/src/driver/inner.rs:481` 调到 `kernel/mock/src/fs/tree.rs:182-204,208-221`。#582 已修正同名路径的存在性检测，但两个不同名称指向同一文件时仍先 unlink 目标，再将源移到目标。`kernel/mock/src/fs/tree.rs:113-122,135-143` 会递减 nlink。
- 独立消费者以本仓 hio_mock 建立 /a 与 /b 两个硬链接，执行 rename(/a, /b) 成功后，/a 已不存在且 /b 的 nlink 变为 1。同机 macOS arm64 临时目录执行相同操作后两个名称都在，nlink 为 2。仿真会误报名称丢失。

## 目标
- 源和目标是同一普通文件的硬链接时，重命名成功且目录项、文件内容和链接数不变。

## 改法
- 保留源节点查询得到的引用，在已有目标的分支中匹配两个 MockNode::File，编号相等即返回成功，避免重复查表。其余路径沿用现有同名存在性、类型检查和替换流程。

## 验收
- 在 kernel/mock/tests/driver.rs 测试同目录与跨目录的两硬链接重命名，两路径仍有相同 inode、原内容和 nlink 2。不同 inode 的覆盖仍移除源名称，不存在的同名路径仍返回 NotFound。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_mock -p hio_fs --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock`。

标签: mock, fs, rename

## 结论
- 重命名时直接比较两个文件节点的 inode，相同则保留两个名称。替换其他文件时沿用原链接计数清理逻辑。测试覆盖跨目录和同目录硬链接、不同文件覆盖与源名称缺失。
- `cargo +nightly fmt --all -- --check` 和验收包的全特性全目标 `clippy` 通过。`./test.sh -p hio_mock -p hio_tcp -p hio_fs -p hio_dns -p hio_req -p hio_uds -p hio` 通过 603 项。Miri 由波末统一执行。
