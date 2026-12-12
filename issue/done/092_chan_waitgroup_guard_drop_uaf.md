# P0: `WaitGuard::drop` 先减引用计数再调用 `wake_if_ready` 导致并发 Use-After-Free

- **级别**: P0（并发 Use-After-Free / 堆内存破坏）
- **批次**: R9（`kernel/chan`）
- **位置（HEAD 38c84f4）**:
  - `kernel/chan/src/wg.rs:862-874`（`WaitGuard::drop`，原 `fetch_sub` 路径）
  - `kernel/chan/src/wg.rs:824-839`（原 `WaitGuard::drop_slow`）
  - `kernel/chan/src/wg.rs:787-799`（`WaitGroup::drop`）
  - `kernel/chan/src/wg.rs:568-599`（`WaitGroupInner::wake_if_ready`）

## 问题描述（VALID，已在 Miri 下复现）

`WaitGroup<T>` 用单个 `AtomicU64` 打包 `guard` 计数（bit 3..32）、`owner` 计数（bit 33..63）与等待位
（`WGI_FUTEX_BIT | WGI_ASYNC_BIT | WGI_UI_BIT`）。`WaitGroup::drop` 在
`(prev >> WGI_OWNER_SHIFT) == 1 && (prev & WGI_GUARD_MASK) == 0` 时释放
`Box<WaitGroupInner<T>>`。

原 `WaitGuard::drop` 先执行 `fetch_sub(WGI_GUARD_UNIT, AcqRel)`，再在 `drop_slow` 中解引用
`self.ptr` 并调用 `inner.wake_if_ready(new_cnt)`。从 `fetch_sub` 完成到 `wake_if_ready`
返回之间，本 guard 不再贡献任何引用计数：若此时唯一 `WaitGroup` owner 在另一线程被唤醒并
drop，`WaitGroup::drop` 看到 `owners: 1 -> 0` 且 `guards == 0`，立即释放
`WaitGroupInner<T>`，而唤醒线程仍在使用 `park.waker_li` / `park.futex` / `ui_hook`。

唤醒路径在 `wake_futex()` 之后仍会访问内部状态：`prev & WGI_ASYNC_BIT` 时进入
`wake_wakers`（`wg.rs:407`，其 `&self` 是受保护的函数实参），`WGI_UI_BIT` 时还会锁
`ui_hook`。因此被唤醒 owner 可在该窗口内释放内存并触发 UAF。

**证据**：修复前用新回归测试在 Miri 下得到

```
Undefined Behavior: not granting access to tag <...> because that would remove
[SharedReadOnly for <...>] which is strongly protected
  --> Box::<WaitGroupInner<()>>::from_raw_in
  --> <hio_chan::WaitGroup as Drop>::drop at kernel/chan/src/wg.rs:796
help: <...> is this argument at kernel/chan/src/wg.rs:407   // WgPark::wake_wakers
```

即 `WaitGroup::drop` 在 `drop_slow` 仍持有 `&WgPark` 实参时释放了 `WaitGroupInner`。

## 修复方案（已实现）

`WaitGuard::drop` 改为对 `state` 做 CAS 循环，在单次原子操作内同时完成「扣减 guard」与
「按需获取临时 owner 引用」，热路径仍只有一次 RMW、零分配：

- `cur & WGI_ANY_WAIT_MASK == 0`：CAS 为 `cur - WGI_GUARD_UNIT`。成功后若
  `(cur >> WGI_OWNER_SHIFT) == 0 && (next & WGI_GUARD_MASK) == 0` 则由本线程释放
  `Box::from_raw`；否则直接返回，不再触碰 `self.ptr`。
- 存在等待位：CAS 为 `cur - WGI_GUARD_UNIT + WGI_OWNER_UNIT`，把 guard 引用原地转换为临时
  owner 引用。成功后调用 `drop_wake`（`wg.rs:826`）：`wake_if_ready(new_cnt)`，随后
  `fetch_sub(WGI_OWNER_UNIT, AcqRel)`，当该次扣减使 `owners: 1 -> 0` 且无 guard 时才释放。
- CAS 失败重读，因此等待者并发置位时必然进入带临时 owner 的分支；guard 先完成且无等待位时，
  等待者 `publish` 后的 readiness 重检保证不会漏唤醒。

## 验收命令

```
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target
cargo +nightly clippy -p hio_chan --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_chan
env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER cargo miri test -p hio_chan
```

回归测试：`kernel/chan/tests/wg.rs::last_guard_drop_races_owner_wake`。它在 owner 线程完整走完
一次 async 唤醒以扩大 `wake_buf`，再留下 stale `WGI_ASYNC_BIT` 与空但已复用的缓冲，把最后的
`WaitGuard` 交给另一线程后进入 futex 等待；另一线程 drop guard 时触发 `wake_if_ready` 在唤醒
futex 之后回收缓冲，与 owner 线程释放 `WaitGroupInner` 竞争。修复前 Miri 报 UAF，修复后通过。

## 结论

- **判定**：VALID（已在修复前用 Miri 复现 UAF，修复后通过）。
- **已推送提交**：`9ff17fb`（cherry-pick 自 `e213c09`，保留 `-x` 溯源信息）。
- **门禁结果**：
  - `./test.sh -p hio_chan`：80 tests passed，0 skipped。
  - `env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER cargo miri test -p hio_chan`：全部通过（含新增回归 `last_guard_drop_races_owner_wake`）。
- **修订说明**：行号按 HEAD `38c84f4` 重新核对（原 `wg.rs:555-628` 已漂移至 `787-874` 区间）；修复实现为 `WaitGuard::drop` 单次 CAS 在扣减 guard 的同时间接获取临时 owner 引用，唤醒后 `drop_wake` 再释放，热路径仍为一次 RMW、零分配；新增并发回归测试。
