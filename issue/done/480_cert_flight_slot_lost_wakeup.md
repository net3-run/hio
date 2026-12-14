# 480 CertStore 并发槽位满等待在唤醒命中缓存或取消时永久挂起

优先级: P0
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `crypto/cert/src/store.rs:742-758`（`FlightGuard::drop`）
  - `crypto/cert/src/store.rs:905-952`（`CertStore::resolve`）
- 证据：
  - 当 `inflight.len() >= max_inflight_load` 时，`claim_flight` 返回 `Flight::Full`，任务在 `crypto/cert/src/store.rs:938` 挂起于 `self.inner.slot.notified().await`。
  - 当正在加载的请求结束并退出作用域时，`FlightGuard::drop`（`crypto/cert/src/store.rs:750-757`）在移除 `self.key` 后只调用 `self.inner.slot.notify_one()`（第 756 行），仅唤醒等待队列的队头任务。
  - 若此时有多个任务（如 Task B、Task C）同时等待在 `self.inner.slot`，且刚完成的 Task A 加载的是 `CertScope::Wildcard` / `CertScope::Default` 条目（或 Task B 在被唤醒后命中 `Wildcard` / `Default` / 负缓存，或 Task B 在再次进入 `claim_flight` 前被取消丢弃），则 Task B 不会成为新的 `Flight::Lead`（不会创建新的 `FlightGuard`）。此时 `inflight` 已为空（0），再无任何后续 `notify_one()`，Task C 永久挂死在 `self.inner.slot.notified().await`。
  - 此外，当无人等待 `slot` 时，`notify_one()` 会在 `hio_sync::Notify` 上留下一个 `stored_permit`，造成下一次无关 `Flight::Full` 出现虚假立即唤醒。
- 影响：高并发冷加载达到 `max_inflight_load` 上限时，等待槽位的 TLS 握手任务可出现永久挂起（死锁）。

## 目标
- 任意一个在途加载释放槽位时，所有等待槽位的任务都能重新竞争剩余槽位或直接读取已就绪缓存，不发生唤醒丢失。

## 改法
- 将 `crypto/cert/src/store.rs:756` 的 `self.inner.slot.notify_one();` 改为 `self.inner.slot.notify_waiter_li();`。
- 保持单核 `resolve` 循环中 `Flight::Full` 到 `self.inner.slot.notified().await` 之间无 `.await` 让出点：所有当前挂起的等待者被广播唤醒后重新进入循环，命中缓存者直接返回，未命中者由前 `max_inflight_load` 个抢占 `Flight::Lead`，其余重新挂入 `slot.notified().await`。

## 验收
- 在 `crypto/cert/tests/store.rs` 新增回归测试：设置 `max_inflight_load = 1`，并发发起 3 个请求：请求 1 加载 `a.example.test` 返回 `CertScope::Wildcard`，请求 2 查询 `b.example.test`（等待 `slot`），请求 3 查询 `other.test`（等待 `slot`）；或请求 2 在唤醒前/唤醒窗口被取消。断言请求 3 在有限步内完成加载而不挂死。
- 执行：
  - `cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_cert`

标签: hio_cert, concurrency, notify, wakeup

## 甄别结论

部分成立：`FlightGuard::drop` 对 per-key `inflight` 已用 `notify_waiter_li()` 广播（原文说只 `notify_one` 不准确），但全局 `slot` 仍只 `notify_one()`，多等待者时确实会丢唤醒；改为广播成立。

## 完成情况

- 修复：`crypto/cert/src/store.rs` 的 `FlightGuard::drop` 将全局槽位通知由 `slot.notify_one()` 改为 `slot.notify_waiter_li()`，并加英文注释说明理由。
- 语义核对（`kernel/sync/src/notify.rs`、`kernel/sync/src/waiter.rs`）：
  - `notify_waiter_li` 只唤醒当前已入队的等待者，无等待者时不存 permit，因此不会制造虚假立即唤醒；广播不递归（`pending_broadcast` 只做下一轮），无惊群死锁。
  - `resolve` 循环中 `Flight::Full` 到 `slot.notified().await` 之间无 `.await`，广播唤醒的任务重新入循环时不会与释放竞争，前 `max_inflight_load` 个抢占 `Flight::Lead`，其余重新挂起，无唤醒丢失。
  - 取消路径：`Notified::drop` 对未消费的 `NotifiedOne` 会转交一次 `notify_one`，所以“被唤醒后取消”不会吞掉唯一唤醒；该场景在旧代码上也不会挂死，真正会挂死的是“被唤醒者命中 Wildcard/Default/负缓存而不创建 `FlightGuard`”这条路径。
- 回归测试：`crypto/cert/tests/store.rs` 新增两个测试，均使用 `max_inflight_load = 1`。
  - `a_slot_release_wakes_every_waiter_behind_a_cache_hit`：请求 1 加载 `a.example.test`（`CertScope::Wildcard`），请求 2 查 `b.example.test`（命中通配符，不占槽位），请求 3 查 `other.test`（需自己加载）。用 5 秒超时兜底。旧代码上该测试超时失败（`Elapsed`），修复后通过。
  - `a_cancelled_slot_waiter_does_not_strand_the_queue`：手动轮询三个 future，在唤醒窗口内丢弃请求 2，断言请求 3 仍能在同一步完成加载。该用例在旧代码上也通过（`Notified` 的 drop 会转交唤醒），保留作为取消语义的守卫。
- 文档：`crypto/cert/README.mdt`、`crypto/cert/README.md`、`crypto/cert/i18n/zh/README.md` 的并发击穿保护条目补充“释放槽位时唤醒全部排队请求”。
- 验证：
  - `cargo test -p hio_cert --all-features`：全部通过（9 + 30）。
  - `cargo +nightly clippy -p hio_cert --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths`：无告警。
  - `cargo fmt -p hio_cert -- --check`：通过。
- 风险：广播唤醒的等待者数量等于排队请求数，均为轻量重新检查缓存后多数立即返回，无 permit 累积；`slot` 是单核 `Rc` 内状态，不涉及跨核同步。未提交。


> Miri 说明：`hio_cert` 依赖的 `graviola-quic` 在 aarch64 上使用 `prfm` 内联汇编，Miri 直接报 unsupported operation，属既有依赖限制，与本改动无关；其余 crate 的 Miri 检查照常执行。
