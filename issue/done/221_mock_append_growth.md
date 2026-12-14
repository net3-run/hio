# 221 Mock 文件连续追加退化为逐次精确扩容
优先级: P1
批次: R6
前置依赖: 无

## 现象
- #061 修复了越界扩容和空写，新增的 `kernel/mock/src/fs/file.rs:17-27` 却将所有增长统一为 `try_reserve_exact(need - inode.data.len())`。基线 `b5410ed` 仅显式预分配使用精确容量，普通写在该文件原第 151-152、192-193 行直接通过 resize 摊销扩容。
- `kernel/mock/src/driver/fs.rs:75-90,99-118` 和 `kernel/mock/src/fs_ext.rs:159-180` 经 `kernel/mock/src/driver/inner.rs:436-449,637-649` 分派。普通写、向量写、set_len 分别在 `kernel/mock/src/fs/file.rs:160-176,208-222,251-258` 先精确预留再 resize，resize 已无机会预留后续空间。显式 file_alloc 也在第 279 行调用此函数。
- `kernel/mock/tests/driver.rs:1802-1818` 已有连续追加路径。以空文件逐次追加一个字节，按请求精确返回容量时，N 次追加会申请 N 次容量。若每次重分配搬迁，累计复制 N×(N−1)/2 字节，原有几何增长只需线性总搬迁量。这里统计容量请求，不假设每次分配都会搬迁。

## 目标
- 追加写、向量写和递增 set_len 恢复摊销增长，继续保持 #061 的错误传播、零字节写和预分配语义。

## 改法
- 将共同的上限检查和所需增量计算保留在 `kernel/mock/src/fs/file.rs`，普通写、向量写、set_len 共用 try_reserve 后再 resize。仅显式 file_alloc 使用 try_reserve_exact 并保持长度不变。分配失败时不改内容或时间戳。

## 验收
- 在 `kernel/mock/tests/unit/` 通过私有模块测试统计同一 inode 逐字节增长 4096 次的容量变化，普通写、向量写和 set_len 各自应不超过 16 次，校验追加内容、空写不变及扩展零填充。显式预分配仍不增加长度，无需新增生产 API。
- 执行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock` 和 `bun tool/sliceCheck.js`，保留现有越界与空写回归。

标签: mock, fs, allocation

## 甄别结论（2026-12-14）

- 成立：#061 把所有增长统一成 `try_reserve_exact(need - len)`，逐字节追加退化为每次精确扩容，总复制量 O(N²)。
- 已修复：commit `30d7fb4`。写、向量写、递增 `set_len` 改用摊销的 `try_reserve`；显式 `file_alloc` 保留精确容量语义。新增单测 `append_growth_is_amortized`（4096 次单字节追加后容量不超过下一次倍增）。
- 测试：`cargo +nightly test -p hio_mock --all-features` 通过。
