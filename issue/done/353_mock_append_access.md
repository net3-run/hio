# 353 Mock 拒绝仅以 append 打开的文件写入
优先级: P1
批次: R6
前置依赖: 无

## 现象
- `fs/src/opt.rs:81-86,132` 将 append 单独传入 `kernel/trait/src/fs.rs:60-78,132-137`。只启用 append 和 create 即可通过校验。`kernel/posix/src/fs.rs:159-185` 会选择可写模式并加 O_APPEND。
- `kernel/mock/src/driver/fs.rs:46-55` 经 `kernel/mock/src/driver/inner.rs:425` 进入 `kernel/mock/src/fs/file.rs:88-94,131`，再由 `kernel/mock/src/fs/mod.rs:293-302` 原样保存 write=false 的选项。
- 普通写、向量写、调长和预分配经 `kernel/mock/src/driver/inner.rs:436-449,637-649` 调用 `kernel/mock/src/fs/file.rs:155-169,198-212,251-256,271-276`，四处只检查 write。只启用 append 的文件打开成功，首次写入却返回 PermissionDenied，无法到达已有的末尾定位逻辑。
- `kernel/mock/tests/driver.rs:1802-1814` 同时开启 write 和 append，未覆盖此组合。

## 目标
- Mock 接受仅以 append 获取写权限的句柄，普通写和向量写始终落在末尾。显式读权限仍单独检查。

## 改法
- 在 MockFs::file_open 完成 OpenOpt 校验后将本地副本的写权限规范化为 `opt.write |= opt.append`。保留 append 位以决定写入位置，保留只读检查与禁止追加同时截断的校验。

## 验收
- 以 `OpenOpt::new().with_create(true).with_append(true)` 打开新文件，连续在零偏移普通写、向量写，另以只读句柄确认两段内容顺序拼接。验证追加句柄不可读取，可设置长度和预分配，纯只读句柄继续拒绝这四种修改。
- 执行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock -p hio_fs`。

标签: mock, fs, append

## 甄别结论（2026-12-14）

- 成立：`OpenOpt::validate` 允许仅 `append`（或 append+create）；POSIX 会加 `O_APPEND` 并授予写，但 Mock 原样保存 `write=false`，普通写、向量写、调长、预分配四处都只检查 `write`，导致打开成功但首次写入 PermissionDenied。
- 目标与改法采纳：`MockFs::file_open` 通过校验后执行 `opt.write |= opt.append`，保留 append 位决定写入位置，保留只读检查与 append+truncate 拒绝。
- 待实现（lane mock，与 #351/#352 同 crate，合并一个 lane 避免测试文件冲突）。

## 完成情况（2026-12-14）

- 实现：`MockFs::file_open` 校验后 `opt.write |= opt.append`，保留 append 位决定写入位置与 append+truncate 拒绝。
- 验证：`fs_open.rs` 覆盖仅 append 打开的普通写/向量写落末尾、不可读、可 set_len/alloc，只读句柄四路拒绝。
