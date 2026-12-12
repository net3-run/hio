# 041 PbufRing::view_consumed 的 u16 视图计数饱和溢出导致 Use-After-Free
优先级: P0
批次: R4
前置依赖: 无

## 结论（HEAD 0fddbae 复核）
有效。`IncSlot::view_cnt` 是 `u16`（`kernel/uring/src/bufring.rs:96-102`），而
`PbufRing::view_consumed`（`kernel/uring/src/bufring.rs:636-663`，问题行
`:657`）用 `saturating_add(1)` 累加。`UringBufPoolInner::buf_len` 是 `u32`
（`kernel/uring/src/net/pool.rs:28`，由 `buf_pool_new(buf_cap, buf_len)`
（`kernel/uring/src/net/driver.rs:220`）接收），可配置为 64 KiB（
`kernel/win/tests/tcp.rs` 已用 65_536）。`VIEW_BYTE_MAX` 为 1024
（`bufring.rs:77`），一个 65_536 字节增量块可容纳 65_536 个 1 字节完成，
每个完成都经 `take_selected` -> `consume_inc` -> `view_consumed` 出租一个
零拷贝视图。第 65_536 个完成时 `view_cnt` 停在 65_535，但 `inc.consumed`
仍前进并返回指向块内最后一字节的视图。

`release_view`（`bufring.rs:718-733`，问题行 `:724-725`）对每次视图释放做
`saturating_sub(1)`，并在归零时依据 `inc.retire` 调用 `recycle_bid`
（`bufring.rs:736-754`）。因此释放前 65_535 个视图后计数为 0，若该块已被
`retire_bid`（`bufring.rs:702-715`）标记退役，块会立即经
`recycle_store` 重新发布给内核或归还堆；第 65_536 个仍存活的
`PbufViewSlot`（`kernel/uring/src/net/pool/store.rs:208-245`）继续通过
`from_raw_parts` 读取该块，构成确定性的 Use-After-Free / 内核并发覆写活跃
`&[u8]`。

`discard_completion` 的增量分支只推进游标、不增加视图计数，因此不能触发该
问题；触发路径必须是真正把完成交给调用方的 `take_selected`（
`kernel/uring/src/tcp_zc.rs:147`、`kernel/uring/src/recvm.rs:215`）。

## 目标
视图计数达到 `u16` 上限时不再产生新的零拷贝视图，改为无损回退到拷贝路径，
保证每个存活视图都能在块回收前被计数并在释放时抵消。

## 改法（唯一方案）
在 `PbufRing::view_consumed` 中、通过边界校验且取到块指针之后、
推进 `inc.consumed` 之前，把 `saturating_add(1)` 换成受检加法：

```rust
inc.view_cnt = inc.view_cnt.checked_add(1)?;
```

`view_consumed` 返回 `None` 后，`consume_inc`（`bufring.rs:592-599`）按既有
逻辑无损回退到 `copy_consumed`（`bufring.rs:606-629`）；拷贝内容不引用块，
因此块随后的回收不会留下悬垂视图。不要在 `IncSlot` 上加宽字段、不要保留
`saturating_add`，也不要在 `release_view` 里加防御分支。

## 验收
- 在 `kernel/uring/tests/unit/bufring.rs` 增加回归测试：用
  `PbufRing::inert_inc(pool, 65_536)` 构造增量块，连续 65_535 次
  `consume_inc(0, 1)` 得到零拷贝视图且 `view_cnt == u16::MAX`；第 65_536 次
  （`take_selected(0, 1, false)`）必须返回拷贝而非新视图，`view_cnt` 保持
  65_535。保留该拷贝，释放前 65_535 个视图后块仍被 `slot_li[0]` 持有；
  释放最后一个视图后块才回收，且拷贝内容仍为最后一字节。修复前该测试在
  第 65_536 次仍返回视图、释放视图后块提前回收而失败。
- `cargo +nightly clippy -p hio_uring --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`（macOS 上加
  `--target x86_64-unknown-linux-musl` 才能编译 `bufring.rs`）通过。
- `./test.sh -p hio_uring` 通过；Linux 真机上
  `bun tool/testRun.js -H n1 -p hio_uring -- bufring` 通过（macOS 主机只
  编译，不执行 Linux 专用单元测试）。

标签: soundness, uaf, overflow, uring, bufring

## 结论（集成合入）

VALID。修正提交 `d7e6285`（cherry-pick 自 `18b27ef`，原始提交保持不变）。

- `cargo +nightly clippy -p hio_uring --target x86_64-unknown-linux-musl --all-targets --all-features -- -D warnings`：通过。
- `bun tool/testRun.js -H n1 -p hio_uring`：通过（n1, 1 台主机，1 分 51 秒，退出码 0），含 bufring 回归测试。
- 无额外修正；`view_cnt` 溢出时 `view_consumed` 返回 `None` 并由 `consume_inc` 回退 `copy_consumed` 的逻辑与复核结论一致。
