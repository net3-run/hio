# 352 Mock 原始文件句柄移交期间丢失打开模式和 inode 引用
优先级: P1
批次: R6
前置依赖: 无

## 现象
- `kernel/trait/src/fs.rs:494-501` 和 `fs/src/ext.rs:99-105` 约定接管一个已经打开的句柄。`kernel/mock/src/fs_ext.rs:130-133,258-263` 的注册和接管入口调用 `kernel/mock/src/fs/file.rs:38-63`，注册时却立即关闭原句柄，只存 inode 编号，接管时再创建读写均开启且非追加的句柄。
- 对已有文件以只读模式注册再接管，`kernel/mock/src/fs/file.rs:155-160,198-202,251-255` 的权限检查会允许写和截断。以追加模式注册也会丢失追加位置语义。
- 原句柄关闭时 `kernel/mock/src/fs/file.rs:324-345` 将 open_cnt 减一。注册后若经 `kernel/mock/src/driver/fs.rs:179-186`、`kernel/mock/src/driver/inner.rs:464`、`kernel/mock/src/fs/tree.rs:113-120,134-142` 删除唯一文件名，inode 被释放，未接管的有效原始句柄随后返回 NotFound。
- `kernel/mock/tests/ext_chaos.rs:128-145` 只验证立即接管读写句柄与拒绝重复接管。

## 目标
- 注册和接管之间持续持有同一个打开句柄，接管后权限、追加模式和文件身份不变，每个原始编号仅可成功接管一次。

## 改法
- 将 `kernel/mock/src/fs/mod.rs:187-190` 的 raw_map 值改为登记时 file_open 返回的 file_id。注册不关闭它，接管直接移除并返回该编号，不创建第二个句柄。由接管后的正常关闭路径释放原有 open_cnt。保留 register_raw_file 和 file_from_raw 的签名。

## 验收
- 在 ext_chaos 中分别用只读和追加模式接管，验证前者拒绝写与截断，后者在偏移零写入仍追加。另在注册后删除并重建同名文件，接管后仍能读到原数据和原 inode，关闭后旧 inode 被释放。保留重复接管失败断言。
- 执行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock -p hio_fs`。

标签: mock, fs, raw_handle

## 甄别结论（2026-12-14）

- 成立：`register_raw_file` 打开后立即 `file_close`，`raw_map` 只存 inode；`file_from_raw` 重建 `read+write`、非追加的新句柄。只读变可写、追加语义丢失，注册后删除文件名会释放 inode 使有效原始句柄失效。
- 目标与改法采纳：`raw_map` 改存注册时的 `file_id`，注册不关闭；接管移除并返回同一编号，由正常关闭释放原 open_cnt。签名不变，每个编号只能接管一次。
- 待实现（lane mock）。

## 完成情况（2026-12-14）

- 实现：`raw_map` 改存注册时的 `file_id`，注册不再关闭；接管移除并返回同一编号、校验句柄仍活，签名不变，单次接管。
- 验证：`fs_open.rs` 覆盖只读拒绝写/截断、追加语义、删除重建后原 inode 数据、单次接管、关闭释放 inode。
