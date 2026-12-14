# 355 Mock 创建文件忽略调用方指定的权限位
优先级: P1
批次: R6
前置依赖: 无

## 现象
- `fs/src/opt.rs:107-110,132` 将 mode 传给驱动。`kernel/trait/src/fs.rs:24-27,52-53,153-158` 规定创建文件时使用指定权限，系统可以再应用掩码。`kernel/posix/src/fs.rs:188-193` 传入低十二位。
- `kernel/mock/src/driver/fs.rs:46-55` 经 `kernel/mock/src/driver/inner.rs:425` 到达 `kernel/mock/src/fs/file.rs:119-128`，创建时只传时间戳。`kernel/mock/src/fs/mod.rs:18-19,107-119` 将 inode.mode 固定为 0o100644。
- 指定 0o600 创建普通文件后，`kernel/mock/src/driver/inner.rs:459-461` 经 `kernel/mock/src/fs/file.rs:303-320` 和 `kernel/mock/src/fs/tree.rs:14-32,62-68` 查询句柄和路径，都得到 0o644 的权限位。掩码只能去掉权限，不能补出额外的组读和其他用户读权限。
- `fs/tests/file.rs:305-329` 检查了构造选项包含自定义 mode，却未校验新文件的实际元数据。

## 目标
- Mock 创建普通文件时保留普通文件类型位并应用传入的权限位，重新打开已有文件不改变其权限。

## 改法
- 在 `kernel/mock/src/fs/mod.rs` 将普通文件类型位与权限掩码拆为常量。由 MockFs::file_open 唯一的新建分支向 MockInode::new 传入 opt.mode，用普通文件类型位与传入权限的低十二位组合，不读取宿主进程的 umask。保留目录和符号链接原有模式。

## 验收
- 分别以 create 和 create_new 创建模式 0o600、0o640 的文件。核对 file_stat 和 fs_stat 的类型位、权限位一致。另用不同模式重新打开原文件，断言已有权限没有改变。
- 执行 `./test.sh -p hio_mock -p hio_fs` 和 `bun tool/miriTest.js -p hio_mock -p hio_fs`。

标签: mock, fs, mode

## 甄别结论（2026-12-14）

- 成立：`MockInode::new` 固定 `mode = 0o100_644`，`file_open` 的新建分支没有传入 `opt.mode`；`OpenOpt::mode` 在 mock 中被丢弃，查询 `file_stat` / `fs_stat` 得到 0o644，调用方无法收窄权限。
- 目标与改法采纳：拆出普通文件类型位与权限掩码常量，新建时用类型位 | `opt.mode & 0o7777` 组合，不读宿主 umask；重新打开已有文件不改变模式。
- 与 #351–#354 同属 mock，合并一个 lane。

## 完成情况（2026-12-14）

- 实现：拆出 `MODE_FILE_TYPE` / `MODE_PERM_MASK`，新建文件用类型位与调用方权限位组合，不读宿主 umask；重开不改变已有模式。
- 验证：`fs_open.rs` 覆盖 0o600/0o640 的 create 与 create_new，`file_stat`/`fs_stat` 类型位与权限位一致，重开模式不变。
