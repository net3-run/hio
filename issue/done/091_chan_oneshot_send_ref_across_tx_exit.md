# 091 OneshotTx::send 跨 tx_exit 发布点保留 &Inner<T> 导致潜在悬垂引用
优先级: P1
批次: R9
前置依赖: 无

## 现象（已按 HEAD 0fddbae 核对）
`kernel/chan/src/oneshot.rs:423-446` 的 `OneshotTx::send` 在 `Inner::tx_exit(inner, true)`
（`oneshot.rs:431`）之前通过 `NonNull::as_ref` 构造了共享引用 `kernel: &Inner<T>`
（`oneshot.rs:430`），并在 `tx_exit` 之后继续使用它（`oneshot.rs:438-439`）：
```rust
// kernel/chan/src/oneshot.rs:427-441
    let inner = this.inner;
    // SAFETY: exclusive sender access to `val` until `tx_exit` publishes it.
    unsafe { (*(*inner.as_ptr()).val.get()).write(val) };
    // SAFETY: `inner` keeps the shared oneshot kernel alive until `tx_exit` releases it.
    let kernel = unsafe { inner.as_ref() };
    // SAFETY: `inner` still holds the sender side of the kernel here.
    let prev = unsafe { Inner::tx_exit(inner, true) };
    if (prev & OS_RX_EXIT) != 0 {
      // SAFETY: the receiver exited before `OS_EXIST` was published, so it never took `val`.
      let val = unsafe { (*kernel.val.get()).assume_init_read() };
      kernel.taken.set(true);
      release_slow(inner);
      return Err(SendErr(val));
    }
```
同文件 `Inner::tx_exit` 的安全文档（`oneshot.rs:166-177`，函数体 `oneshot.rs:178-186`）已指出：
> The transition goes through a raw pointer instead of a `&self` method: the receiver frees the kernel as soon as it observes this exit, and a protected borrow still alive on this stack would make that free undefined under Tree Borrows.

`tx_exit` 以单次 `fetch_or(OS_TX_EXIT | OS_EXIST)` 发布（`oneshot.rs:178-186`）。在无等待者的
快速路径（`OS_ARMED == 0`）下，接收端观察到 `OS_TX_EXIT | OS_EXIST` 后会走
`OneshotRx::take_published`（`oneshot.rs:542-561`）的 `can_rx_free` 内联分支，直接
`dealloc`（`oneshot.rs:551-554`）。该 `dealloc` 与发送端栈上仍存活的 `kernel: &Inner<T>`
并发发生时，引用在整个借用区间内不再有效：既违反 Rust 引用有效性不变量，也违反
`tx_exit` 文档要求的“发布点不得存在活跃借用”约束，属于潜在悬垂引用。
反之在 `prev & OS_RX_EXIT != 0` 分支中接收端先于 `OS_EXIST` 退出、`can_rx_free` 为假，
不会释放，因此该分支内借用是安全的。

现有 `oneshot_race` 在修复前的 Miri（Stacked/Tree Borrows）下仍会通过：快速路径
不会执行 `kernel` 的使用，而 Miri 只在真实访问指针时报告别名错误，因此这是潜伏违规。
修复以构造方式消除跨越发布点的引用，不依赖运行时调度。

## 目标
确保 `Inner::tx_exit(inner, true)` 调用点之前不存在指向 `Inner<T>` 的活跃 Rust 引用；
仅在确认接收端已退出、发送端独占所有权之后才借用 `inner`。

## 改法（单一最佳修复）
将 `let kernel = unsafe { inner.as_ref() };` 从 `tx_exit` 之前移入
`if (prev & OS_RX_EXIT) != 0` 分支内部（`kernel/chan/src/oneshot.rs:430-436`）：
```rust
    // SAFETY: `inner` still holds the sender side of the kernel here.
    let prev = unsafe { Inner::tx_exit(inner, true) };
    if (prev & OS_RX_EXIT) != 0 {
      // The receiver exited before `OS_EXIST` was published, so it could not
      // free the kernel; the sender exclusively owns it until `release_slow`.
      // SAFETY: the sender exclusively owns the kernel in this branch.
      let kernel = unsafe { inner.as_ref() };
      // SAFETY: the receiver exited before `OS_EXIST` was published, so it never took `val`.
      let val = unsafe { (*kernel.val.get()).assume_init_read() };
      kernel.taken.set(true);
      release_slow(inner);
      return Err(SendErr(val));
    }
```
不改动热路径：`as_ref` 只在接收端已退出的冷分支执行，快速路径反而少一次借用/retag。

## 验收（精确命令）
```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target
env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER cargo miri test -p hio_chan
cargo +nightly clippy -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths
./test.sh -p hio_chan
```
- Miri 默认 Stacked Borrows 下全量通过；并额外以 `MIRIFLAGS=-Zmiri-tree-borrows`
  跑 `kernel/chan/tests/oneshot_race.rs` 全量通过无 UB 报错。
- 代码审查确认 `send` 中 `tx_exit` 之前不再存在 `&Inner<T>`。

标签: soundness, aliasing, tree-borrows, chan, oneshot

## 结论（集成合入）

VALID。修正提交 `9e50d8d`（cherry-pick 自 `d0c18f9`）。

- `./test.sh -p hio_chan`：通过（nextest 79 tests，79 passed）。
- `env -u CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER cargo miri test -p hio_chan`：通过（miri 0.1.0，全部测试 0 failed，含 doctests）。
- 无额外修正；`send` 中 `tx_exit` 之前已不再存在 `&Inner<T>` 借用。
