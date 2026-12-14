# 061 Mock 文件写入与扩容缺少容量上限校验，零字节写会扩文件

优先级: P1
批次: R6
前置依赖: 无
合并: 原 061（容量上限）与原 062（零字节写）

## 甄别结论
- 容量问题成立：`kernel/mock/src/fs/file.rs` 的 `file_write_at`、`file_write_vec`、`file_set_len`、`file_alloc` 只检查能否转成 `usize` 与加法溢出，随后直接 `resize` / `reserve_exact`。目标长度超过 `isize::MAX` 字节时转换成功但 `Vec<u8>` 无法表示，触发 capacity overflow panic，调用方拿不到 `IoResult`。
- 零字节写问题成立：`file_write_at` 在 `data.is_empty()` 时仍用偏移计算末尾并 `resize`，还更新 `mtime_ns` / `ctime_ns`。对长度 3 的非追加文件从偏移 8 写空缓冲返回 `Ok(0)`，长度却变成 8 并补 5 个零字节。向量写在裁剪后 `total == 0` 时同样扩文件。
- 两条问题改同一文件、共用同一容量准备函数，合并为一个任务，避免两个代理并发编辑同一文件。
- 修订：原文行号已漂移，按符号定位；改法统一为“先校验目标长度，再扩容，最后按语义改内容”。

## 现象
- 大文件错误处理无法通过 Mock 验证：越界长度直接 panic，而不是返回 `InvalidInput`。
- 下游用 Mock 测试文件尾部与短写重试时会观察到虚假的文件增长。
- 扩容分配失败同样以 panic 结束。

## 目标
- 可写文件的零字节写返回 `Ok(0)`，长度、内容和时间戳不变。
- 不可表示的文件长度返回 `InvalidInput`，分配失败返回 `OutOfMemory`，原内容与时间戳不变。
- 正常预分配只改容量，不改变文件长度。
- 非零写入在偏移超过 `isize::MAX` 时同样被拒绝，不产生部分修改。

## 改法
- 在 `kernel/mock/src/fs/file.rs` 增加私有函数 `reserve_target(inode: &mut MockInode, need: usize) -> IoResult<()>`：
  - `need > isize::MAX as usize` 时返回 `InvalidInput` 与 `TXT_TOO_LARGE`。
  - `need > inode.data.capacity()` 时用 `try_reserve_exact(need - inode.data.len())` 扩容，任何失败映射为 `OutOfMemory`（容量上限已被上一条排除）。
- `file_write_at`：保留句柄、权限与 `start` 转换校验；`data.is_empty()` 时直接返回 `Ok(0)`，不计算末尾、不改 inode。
- `file_write_vec`：保留同样的校验；裁剪后的 `total == 0` 时直接返回 `Ok(0)`。
- `file_set_len`：转换后调用 `reserve_target`，成功后再 `resize` 并更新时间戳。
- `file_alloc`：转换后调用 `reserve_target`，不改变长度与时间戳。
- 在 `kernel/mock/src/fs/mod.rs` 补充分配失败的静态错误文本（如 `TXT_ALLOC_FAIL`），与现有 `TXT_TOO_LARGE` 同风格。

## 验收
- 在 `kernel/mock/tests/driver.rs` 增加：
  - `fs_empty_write_keeps_size_and_mtime`：写入 `abc` 后推进虚拟时钟，从偏移 8 提交空缓冲与全空向量，断言返回 `Ok(0)`、`stat.size == 3`、内容仍为 `abc`、`mtime_ns` 未变。随后在偏移 8 写入 1 字节，断言 `size == 9`、`data[3..8]` 全零、第 9 字节正确。
  - `fs_length_overflow_is_rejected`：对含 3 字节的可写文件分别调用 `file_set_len((isize::MAX as u64) + 1)`、`file_alloc(0, (isize::MAX as u64) + 1)`、`file_write_at(b"x", isize::MAX as u64)`、跨越上限的向量写，断言 `InvalidInput`、缓冲区归还、内容与时间戳不变。
  - `file_alloc(0, 8192)` 后 `stat.size` 保持不变。
- 运行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock`、`bun tool/sliceCheck.js`。

标签: mock, fs, capacity, zero_write
