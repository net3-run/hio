# 660 Sharded 线程退出时 DriverGuard 未释放 DRIVER_CACHE 导致驱动延后至 TLS 析构

优先级: P1
批次: R14
前置依赖: 无

## 现象
- 位置：
  - `hio/src/mesh.rs:61-75`（`Sharded::start_with_cfg` 向 `MeshSharded::start_with_enter_tick` 传入 `|driver| DriverGuard::enter(Rc::clone(driver))`）
  - `hio/src/rt/mod.rs:160-209`（`DriverGuard::enter` 与 `DriverGuard::drop`）
  - `hio/src/rt/runtime.rs:173-202`（`Runtime::release_ctx` 与 `Runtime::drop`）
  - 关联调用方：`kernel/mesh/src/sharded/worker.rs:89,105-106`（`WorkerCtx::run` 先建 `_done`，再建 `_enter_guard` 与 `exec`）
- 证据：
  - `Runtime::release_ctx`（`hio/src/rt/runtime.rs:173-182`）明确指出：`DRIVER_CACHE` 不能长于运行时生命周期，否则最后一份 `Rc<PlatDriver>` 会在线程退出时的 TLS 析构器中、`Executor` 销毁之后才释放。`Runtime` 通过 `Drop` 调用 `release_ctx` 清理 `DRIVER_CACHE`。
  - 然而 `hio::mesh::Sharded::start_with_cfg`（`hio/src/mesh.rs:71`）在每个 shard 线程上直接安装 `DriverGuard::enter(Rc::clone(driver))`，并未绑定 `Runtime`。当 shard 内部（`init` 或 `invoke_on`）调用 `hio::current_net_core()`、`hio::current_resolver()`、`hio::tcp::listen`、`hio::idle::idle_set` 等任意依赖线程局部网络/DNS 缓存的接口时，`DRIVER_CACHE` 会缓存持有 `Rc<PlatDriver>` 的 `NetCore`（及 `Resolver`）。
  - 在 `WorkerCtx::run` 退出时，`exec` 先 drop，随后 `_enter_guard`（`DriverGuard`）drop。但 `DriverGuard::drop`（`hio/src/rt/mod.rs:196-209`）仅将 `CURRENT_DRIVER` 恢复为 `prev`（`None`），且仅当 `self.swap` 为 `Some(...)`（嵌套切换过另一驱动）时才回写 `DRIVER_CACHE`；在顶层 shard 线程上 `self.swap` 为 `None`，`DRIVER_CACHE` 完全不会被清理。
- 影响：
  - `DoneGuard` 在 `_enter_guard` 之后随即 drop 并唤醒 `Sharded::stop()` 返回，但此时 shard 线程的 `DRIVER_CACHE` 仍持有 `NetCore`/`Resolver` 与最后一份 `Rc<PlatDriver>`（包括 OS event-loop fd/句柄与缓冲池内存）。
  - 这些驱动与句柄既在 `Sharded::stop().await` 返回时仍未释放，又会在线程退出阶段由 OS TLS 析构器（与其它 TLS 析构顺序无关地）被动销毁。

## 目标
- `Sharded` 退出并触发 `Sharded::stop()` 完成前，由该 shard 驱动建立的 `DRIVER_CACHE` 条目已在 shard 作用域结束时同步释放，不在 OS TLS 析构器中延迟释放 `PlatDriver`。

## 改法
- 在 `hio/src/rt/mod.rs` 为 `DriverGuard` 增加 `#[cfg(feature = "net")] release: Option<Rc<PlatDriver>>` 字段与 `pub(crate) fn enter_scoped(driver: Rc<PlatDriver>) -> Self` 构造器：
  - `hio/Cargo.toml:35` 的 `mesh` 特性不自动启用 `net`，而 `hio/src/mesh.rs:71` 在仅启用 `mesh`（无 `net`）时也会调用 `DriverGuard::enter_scoped`，因此 `enter_scoped` 须无条件提供：在 `#[cfg(feature = "net")]` 下设置 `release: Some(Rc::clone(&driver))` 并委托 `Self::enter(driver)`（`enter` 保持 `release: None`，以保留 `Runtime::block_on` 跨次复用缓存的语义）；在 `#[cfg(not(feature = "net"))]` 下直接委托 `Self::enter(driver)`。
- 在 `#[cfg(feature = "net")]` 下提取 `pub(super) fn release_driver_cache(driver: &Rc<PlatDriver>)` 供 `Runtime::release_ctx` 与 `DriverGuard::drop` 复用；在 `DriverGuard::drop` 恢复 `CURRENT_DRIVER` 与 `swap` 之后，若 `let Some(driver) = self.release.take()`（`#[cfg(feature = "net")]`），调用 `release_driver_cache(&driver)`。
- 修改 `hio/src/mesh.rs:71`，将 `DriverGuard::enter(Rc::clone(driver))` 改为 `DriverGuard::enter_scoped(Rc::clone(driver))`。

## 验收
- 在 `hio/tests/unit/driver_guard.rs`（由 `hio/src/rt/mod.rs` 通过 `#[cfg(all(test, feature = "net", not(miri)))] #[path = "../../tests/unit/driver_guard.rs"] mod tests;` 挂载）增加同线程单元测试：
  - 使用 `PlatPlatform::new_driver` 构造驱动 `drv`，进入 `DriverGuard::enter_scoped(Rc::clone(&drv))` 后调用 `current_net_core()`，保留 `weak = Rc::downgrade(&drv)` 并丢弃本地 `drv` 与 `NetCore`，在 `drop(guard)` 返回后立即断言 `weak.strong_count() == 0`（证明同步释放、不依赖 TLS 析构）；
  - 对照测试 `DriverGuard::enter(Rc::clone(&drv))` + `current_net_core()`：在 `drop(guard)` 后断言 `weak.strong_count() == 1`（保留供后续 `block_on` 复用，直到显式 `release_driver_cache` 后归零）。
- 在 `hio/tests/runtime.rs` 增加 `#[cfg(all(feature = "mesh", feature = "net"))]` 的 `Sharded` 端到端测试：在 `invoke_on` 内调用 `hio::current_net_core()` 并正常完成 `sharded.stop().await`。
- 运行 `cargo +nightly clippy -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`。
- 运行 `./test.sh -p hio`、`./test.sh -p hio --no-default-features --features mesh,net`（Linux 下配 `epoll,mesh,net`）、`bun tool/sliceCheck.js`、`bun tool/winCheck.js`。

标签: facade, mesh, driver-cache, lifecycle, resource-leak

## 甄别结论

**成立（P1）**。`hio/src/mesh.rs:71` 在 shard 线程安装顶层 `DriverGuard::enter(...)`；`hio/src/rt/mod.rs:167-201` 的 `enter` 只在"切到另一个驱动"时保存 `swap`，`drop` 只回填 `swap`，顶层守卫（`prev == None`、`swap == None`）完全不碰 `DRIVER_CACHE`。`hio/src/rt/runtime.rs:173-181` 的注释已写明缓存不能长于运行时、`Runtime::drop` 靠 `release_ctx` 清理，所以 shard 路径确实把最后一份 `Rc<PlatDriver>` 留到了线程 TLS 析构。

改法确认：`enter_scoped` + 共享 `release_driver_cache` 是正确形态；不要"顶层守卫一律清缓存"，那会毁掉 `Runtime::block_on` 跨次复用（`rt/mod.rs:171-176` 的设计意图）。`mesh` 不蕴含 `net`，`enter_scoped` 必须在无 `net` 时也能编译（字段/方法按特性裁剪）。验收里的 `weak.strong_count()` 断言依赖 `PlatPlatform::new_driver` 返回的 `Rc` 不被别处持有，落地时要确认测试内先 drop 本地句柄。

## 完成情况

- `hio/src/rt/mod.rs`：抽出 `release_driver_cache()`，新增 `DriverGuard::enter_scoped(...)`（作用域结束时必定释放 `DRIVER_CACHE`）；原有 `DriverGuard::enter` 行为不变，仍只在切换驱动时保存 / 回填 `swap`，保证 `Runtime::block_on` 跨次复用驱动。
- `hio/src/mesh.rs`：shard 线程改用 `enter_scoped`，线程退出前先释放最后一份 `Rc<PlatDriver>`，不再把它留到 TLS 析构。
- `hio/src/rt/runtime.rs`：`Runtime::drop` 保持 `release_ctx` 清理，注释与新的作用域语义对齐。
- `enter_scoped` 按特性裁剪：`mesh` 不蕴含 `net` 时同样可编译（无 `net` 时缓存本身不存在）。
- 回归测试 `hio/tests/unit/driver_guard.rs`：`scoped_guard_releases_driver_cache_on_drop`（`Weak::strong_count()` 归零）、`top_level_guard_keeps_driver_cache_for_reuse`（顶层守卫不清缓存）；`hio/tests/runtime.rs` 补 shard 退出后无残余驱动的用例。
- 验证：`cargo test -p hio --all-features` 通过；clippy 无警告。
