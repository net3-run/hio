# 223 Mock 追加测试无法识别逐字节精确扩容
优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：`kernel/mock/src/fs/file.rs:19-31,165-181,406-435`。提交 `30d7fb4` 已修复 #221 的生产路径，普通写改用 try_reserve，显式预分配保留 try_reserve_exact。此单针对该提交新增的回归测试。
- 证据：append_growth_is_amortized 从空文件连续追加 4096 个单字节，只检查最终长度等于 4096、容量不超过 8192。若恢复旧实现，每次对长度 n 的缓冲精确申请 n + 1 字节，在容量按请求大小返回时，4096 次扩容后的长度和容量均为 4096，两个断言仍成立。
- 影响：该测试不能发现追加路径重新退化为逐字节扩容，也未覆盖共用 reserve_target 的向量写和递增 set_len（`kernel/mock/src/fs/file.rs:223-225,261-262`）。

## 目标
- 测试能区分线性次数的扩容与摊销增长，并验证三种增长路径的内容语义。

## 改法
- 将内联测试移入 `kernel/mock/tests/unit/file_growth.rs`，在 file.rs 用 cfg(test) 与 path 引入，保持私有访问。对普通追加、向量追加和递增 set_len 分别使用空文件，每步增长一字节，记录 inode.data.capacity() 相对上一步的变化次数。用次数上限替代最终容量上限，并核对写入的数据和扩展的零字节。无需增加生产接口。

## 验收
- 三种路径各增长 4096 次，容量变化各不超过 16 次。用旧精确预留逻辑做对照时，按请求大小返回容量的逐次增长必须触发次数断言。
- 执行 `./test.sh -p hio_mock -p hio_fs`、`bun tool/miriTest.js -p hio_mock`、`bun tool/sliceCheck.js`。

标签: mock, fs, test, allocation

## 甄别结论（2026-12-14）

- 成立：原测试只断言最终容量不超过 8192；在容量按请求大小返回时，逐字节精确扩容同样以 4096 容量通过，无法发现退化。
- 已修复：commit `ae76bab`。普通追加、向量追加、递增 `set_len` 三条路径各做 4096 次单字节增长，统计容量变化次数并要求不超过 16；同时核对内容（1、2、扩展零字节）。旧精确预留实现每次增长都会改变容量，必然触发断言。
- 测试：`cargo +nightly test -p hio_mock --lib` 3 项通过；`cargo +nightly clippy -p hio_mock --all-targets --all-features` 通过。
