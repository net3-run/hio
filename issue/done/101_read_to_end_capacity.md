# 101 read_to_end 在预分配和增长时漏检 Vec 容量上限

优先级: P1
批次: R10
前置依赖: 无

## 甄别结论
- 成立：`fs/src/op.rs` 的 `read_to_end` 用 `Vec::with_capacity(hint.saturating_add(READ_CHUNK))` 做首次分配，循环内用 `out.reserve(READ_CHUNK)` 增长。两者都不检查 `Vec<u8>` 的 `isize::MAX` 字节上限，也不把分配失败转成 `IoResult`。
- 触发成立：32 位平台读取 2 GiB 文件、`prealloc_max = u64::MAX` 时提示能转成 `usize`，但已超过 `Vec<u8>` 的容量上限，首次读取前即 panic。64 位平台需要 `isize::MAX` 的元数据，同样可在不实际分配的情况下复现。
- 既有承诺：`fs/src/file.rs` 的 `read_to_end` 文档已写明“提示不适应地址空间时返回 `InvalidData`”，当前实现只覆盖 `usize` 转换失败，未覆盖 `Vec` 容量上限。
- 修订：原文只说 `with_capacity` 与 `reserve` 会 panic；补充分配失败也应映射为 `OutOfMemory`，并把两处上限判断合并成一个纯函数以便单测。

## 现象
- 元数据撒谎或稀疏文件返回超大尺寸时，整文件读取在第一次分配就 panic。
- 文件在读取过程中增长并跨过容量上限时，循环内的 `reserve` 同样 panic。
- 分配失败无法通过 `IoResult` 返回。

## 目标
- 首次预分配与后续增长都先检查目标长度，超出可表示范围返回 `InvalidData`。
- 分配失败返回 `OutOfMemory`。
- 正常分块读取继续复用同一缓冲，不引入额外拷贝。
- `prealloc_max` 仍先于上限检查生效。

## 改法
- 在 `fs/src/op.rs` 增加私有常量与纯函数：
  - `const VEC_MAX: usize = isize::MAX as usize;`
  - `fn cap_after(len: usize) -> IoResult<usize>`：`len.checked_add(READ_CHUNK)`，结果不超过 `VEC_MAX` 时返回，否则 `InvalidData`。
- 首次分配改为 `Vec::new()` 加 `try_reserve_exact(cap)`，失败映射为 `OutOfMemory`。
- 循环内容量不足时先用 `cap_after(out.len())` 校验，再用 `try_reserve(READ_CHUNK)` 保持摊销增长，失败映射为 `OutOfMemory`。
- 更新 `read_to_end`（`fs/src/op.rs` 与 `fs/src/file.rs`）的错误文档，补上容量与分配失败。

## 验收
- 在 `fs/tests/file.rs` 增加只覆盖元数据的 `StatDriver`：包装 `MockDriver`，`file_stat` 返回超大的 `size`，其余方法转发。用 4 字节内容验证：
  - `read_to_end(0, u64::MAX)` 返回 `InvalidData`。
  - `read_to_end(0, 8)` 返回 4 字节内容并正常到达 EOF。
- 在 `fs/tests/unit/cap.rs` 增加 `cap_after` 的边界用例（用 `#[path]` 挂到 `fs/src/op.rs`）：
  - `0` 与 `VEC_MAX - READ_CHUNK` 成功，后者得到 `VEC_MAX`。
  - `VEC_MAX - READ_CHUNK + 1`、`VEC_MAX`、`usize::MAX` 返回 `InvalidData`。
- 运行 `./test.sh -p hio_fs`、`bun tool/miriTest.js -p hio_fs`、`bun tool/sliceCheck.js`。

标签: fs, capacity, portability
