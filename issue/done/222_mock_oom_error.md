# 222 Mock 文件分配失败后构造错误仍需堆分配
优先级: P1
批次: R6
前置依赖: 无

## 现象
- #061 规定扩容失败返回 OutOfMemory。`kernel/mock/src/driver/inner.rs:436-449,637-649` 分派普通写、设置长度、预分配及向量写，分别在 `kernel/mock/src/fs/file.rs:172,256,279,218` 调用 reserve_target。
- `kernel/mock/src/fs/file.rs:21-25` 捕获 try_reserve_exact 失败后调用 err。`kernel/mock/src/error.rs:12-13` 用 `io::Error::new(kind, msg)` 为自定义错误创建堆对象。如果分配器仍拒绝分配，错误构造本身会触发分配失败处理，无法返回约定的 IoResult。
- `kernel/trait/src/error.rs:382-391` 对无系统码的标准错误仅保留错误种类，`kernel/mock/src/fs/mod.rs:37-38` 的 TXT_ALLOC_FAIL 在转换后不可见。既有 `kernel/mock/tests/driver.rs:1750-1799` 的越界用例在尝试分配前就返回，未覆盖这个失败分支。

## 目标
- inode 容量申请失败后，错误映射不再申请内存，原文件保持不变。

## 改法
- 在 `kernel/mock/src/fs/file.rs` 的存储分配失败分支直接用 `IoError::from(io::ErrorKind::OutOfMemory)`，复用 `kernel/trait/src/error.rs:359-367` 的无分配转换，删除仅供该处使用的 TXT_ALLOC_FAIL 及导入。该变更独立于 #221 的容量增长策略。

## 验收
- 在独立测试进程中先构造文件并预热驱动，通过计数分配器仅拒绝目标大小的 inode 扩容申请，记录失败后至该操作返回前的新分配。核实错误映射没有发生额外分配，操作返回 OutOfMemory，检查长度、内容和时间戳不变。
- 运行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock`、`bun tool/sliceCheck.js`。

标签: mock, fs, error

## 甄别结论（2026-12-14）

- 部分成立：`IoError` 本身只有 8 字节，但 `err()` 经由 `io::Error::new(kind, &'static str)` 构造，会为消息分配堆对象；分配器已拒绝时构造错误仍可能失败。
- 已修复：commit `6bbfdb4`。扩容失败改为 `IoError::new(ErrorKind::OutOfMemory)`，不分配；删除已无可见性的 `TXT_ALLOC_FAIL`。`try_reserve*` 失败时原 `Vec` 保持不变。
- 未覆盖：无法在稳定 Rust 中确定性触发分配失败，故没有失败路径单测，只验证语义与编译。
