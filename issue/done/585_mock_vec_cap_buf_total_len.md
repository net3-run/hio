# 585 VecCapBuf::total_len 与 total_cap 未按 cap 截断导致混合混沌短写计数失真

优先级: P3
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/fs_ext.rs:34-54,91-94`（`VecCapBuf::total_len`、`VecCapBuf::total_cap`）
  - `kernel/mock/src/driver/fut.rs:541-552`（`MockDriver::future_vec_write_with`）
  - `kernel/mock/src/driver/inner.rs:406-420`（`MockInner::transfer_len`）
- 证据：
  - `file_writev_at`（`fs_ext.rs:169-177`）先算出扩展混沌截断上限 `cap = self.vec_fault_cap(VecDir::Write, buf.total_len())`，再用 `VecCapBuf { inner: buf, cap }` 包装传给 `future_vec_write_with`。
  - `future_vec_write_with`（`fut.rs:546-550`）读取 `let total = buf.total_len();` 作为 `op.len` 存入 `PendingOp`，同时 `VecCapBuf::into_raw_vec`（`fs_ext.rs:56-63`）已将 `slice_li` 截断至 `cap`。
  - 然而 `VecCapBuf::total_len`（`fs_ext.rs:51-54`）直接转发 `self.inner.total_len()` 而未 `.min(self.cap)`（`VecCapBuf::total_cap` 同理）。当同时开启 `ExtChaosCfg::{vec_short_write_pct, torn_write_pct}` 与 `ChaosCfg::short_io_pct` 时，`transfer_len`（`inner.rs:415-418`）以未截断的 `op.len` 计算并比较 `short < op.len`，导致即使未对真实 `slice_li` 造成进一步截断也会错误递增 `chaos.stat.short_io_cnt`。
- 影响：同时启用向量混沌与通用短 I/O 混沌时，`ChaosStat::short_io_cnt` 统计失真。

## 目标
- `VecCapBuf::total_len` 与 `VecCapBuf::total_cap` 返回按 `self.cap` 截断后的有效总字节数，与 `into_raw_vec` / `into_raw_mut_vec` 暴露给驱动的切片总长一致。

## 改法
- 修改 `kernel/mock/src/fs_ext.rs:52-54` 与 `92-94`：
  - `VecCapBuf::total_len`: `self.inner.total_len().min(self.cap)`
  - `VecCapBuf::total_cap`: `self.inner.total_cap().min(self.cap)`

## 验收
- 在 `kernel/mock/tests/ext_chaos.rs` 补充回归测试：启用 `ExtChaosCfg::new().with_vec_short_write_pct(100).with_vec_short_max_len(4)` 且搭配 `ChaosCfg::new(seed).with_short_io_pct(100).with_short_max_len(1024)` 对较大向量缓冲写入，确认不会因 `op.len` 虚高而错误计入额外的 `short_io_cnt`。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, chaos, fs_ext

## 甄别结论

核对成立：`VecCapBuf::total_len`/`total_cap` 未 `.min(self.cap)`，而 `into_raw_vec` 已按 cap 截断，`transfer_len` 会用虚高 `op.len` 误计 `short_io_cnt`。

## 完成情况（2026-12-14）

- 修复：`kernel/mock/src/fs_ext.rs` 的 `VecCapBuf::total_len` 改为 `self.inner.total_len().min(self.cap)`，`total_cap` 改为 `self.inner.total_cap().min(self.cap)`，与 `into_raw_vec` / `into_raw_mut_vec` 暴露给驱动的截断切片总长一致。
- 回归测试：`kernel/mock/tests/ext_chaos.rs` 新增 `vec_cap_write_keeps_short_io_cnt_honest`。用 `MockDriver::with_chaos(ChaosCfg::new(11).with_short_io_pct(100).with_short_max_len(1024))` 搭配 `ExtChaosCfg::new().with_vec_short_write_pct(100).with_vec_short_max_len(1)`，向 13 字节双切片缓冲循环写入 512 次。
  - 说明：把向量短写上限固定为 1 字节，使截断后 `op.len == 1` 完全确定；这样任何 `short_io_cnt` 增量都只能来自未截断的虚高 `op.len`，断言 `short_io_cnt == 0` 才是精确而非概率性的（若用 `vec_short_max_len(4)`，合法的短传输本身会以约 3/1024 的概率真实计入，无法与虚高计数区分）。
  - 断言每次写返回 1、`vec_short_write_cnt == 512`、`short_io_cnt == 0`、文件大小为 1。
- 已用临时回退 `min(self.cap)` 复现：该测试在旧实现下 `short_io_cnt` 被虚增而失败，恢复修复后通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
