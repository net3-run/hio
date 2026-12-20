# 988 补充 hio_fs 注册固定缓冲池与分区溢写复用原语
优先级: P1
批次: R6
前置依赖: 987

## 现象
- `hio_fs` 与 `hio_uring` 已经内置 `FixedFdTable`（`IORING_REGISTER_FILES2`）、`FixedBuf`（`IORING_REGISTER_BUFFERS`）、`IoSched` 与 `O_DIRECT`，但缺少面向数据库溢写场景的每核 `FixedBuf` 池与分区单文件顺序追加 + 偏移分块读封装。
- 上层数据库（如 AnyDB `HioSpillDevice`）因此仍按每个 run 独立创建文件、每次 `read_range` 重复 `open/read/close`，且每次 `write` 都要额外整块拷贝进临时 `AlignedBuf`，无法充分发挥 `io_uring` 固定文件表与固定缓冲区的零拷贝优势。

## 目标
- 在 `hio_fs` 提供简洁的每核注册固定缓冲池（`FixedBufPool`）借还接口。
- 提供支持显式 `O_DIRECT` 与 `FixedFd` 持久复用的顺序追加/偏移分块读辅助，消除页表重复 pin、fd 引用计数与临时内存拷贝。

## 改法
- 在 `hio_fs` 增加 `FixedBufPool`（基于每核单线程 `Rc<RefCell<...>>` 与既有 `FixedBuf` 注册槽位，零原子竞争），支持按对齐块大小借出、归还以及显式容量上限控制。
- 提供分区溢写文件句柄封装（如 `SpillFile` / 扩展 `File` 方法）：支持创建时打开一次并常驻 `FixedFdTable`，按顺序追加对齐块（返回 `(offset, len)` 句柄）及按偏移随机定位读入借出的 `FixedBuf`，避免重复 `open/close` 与额外拷贝。
- 严格校应对齐与越界条件，失败直接返回 `IoError`，不内置 `std::fs` 阻塞回退。

## 验收
- 在 `hio_fs` 与 `hio_uring` 新增 `FixedBufPool` 借还上限、大块顺序追加与偏移定位读、非对齐请求显式报错单测。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_fs -p hio_uring` 与 `bun tool/sliceCheck.js`。

标签: fs, uring, fixed-buf, fixed-fd, direct-io, spill
