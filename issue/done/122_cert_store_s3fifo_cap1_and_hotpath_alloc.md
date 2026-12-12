# 122 CertStore S3-FIFO 单槽位淘汰失效、热路径双堆分配、时间溢出与测试用公开 API
优先级: P1
批次: R12
前置依赖: 无

## 现象
`crypto/cert/src/store.rs` 存在四处集中在 `State`/`CertStore` 的问题：
1. **正确性（S3-FIFO `max_cert_cnt == 1` 失效）**：`store.rs:143-145` 中 `small_cap = (cfg.max_cert_cnt / 10).max(1)`、`main_cap = cfg.max_cert_cnt.saturating_sub(small_cap)`。当 `max_cert_cnt == 1` 时 `small_cap = 1, main_cap = 0`；任何晋升或命中 `ghost_set` 进入 `main` 的证书会在 `trim_main` 中因 `main.len() > 0` 被立即淘汰，导致热证书无法驻留。
2. **热路径双堆分配**：`store.rs:583` `CertStore::resolve` 在查缓存前先调用 `norm_key(host)`（`store.rs:483-488`：`Rc::from(host.to_ascii_lowercase())`），每次 TLS 握手即使命中缓存也会先分配一个 `String` 再分配一个 `Rc<str>`。
3. **时间加法未防溢出**：`store.rs:254` `neg_insert` 使用 `until: now + ttl`（同文件 `classify:428` 已使用 `checked_add`），大 `neg_ttl`/`err_ttl` 可触发 `SystemTime` 溢出 panic。
4. **仅服务测试的生产 API**：`store.rs:527-532` 暴露 `#[doc(hidden)] pub fn neg_queue_len(&self) -> usize`，注释明写 `/// Negative-answer queue items, for eviction tests.`，违背全局铁律。

## 目标
修复 S3-FIFO 单容量边界行为，实现 TLS 握手命中路径零堆分配，`neg_insert` 防时间溢出，并移除仅服务测试的 `pub` 生产 API。

## 改法
1. 当 `cfg.max_cert_cnt <= 1` 时，S3-FIFO 直接将 `small_cap = cfg.max_cert_cnt, main_cap = 0` 且在 `policy_insert`/`trim_small` 中仅当 `self.main_cap > 0` 时才向 `main` 晋升或从 `ghost` 直入 `main`。
2. `CertStore::resolve` 热路径先用 `Cow<'_, str>` 零分配规范化（全小写 ASCII 或 `None` 直接借用 `&str`，仅含大写时才转小写），先执行 `lookup`/`neg_active` 借用查询，仅在 cache miss 需要写入 `inflight`/`neg`/`exact` 时才构造 `Rc<str>`。
3. `neg_insert` 改用 `now.checked_add(ttl)`，溢出时跳过负缓存写入或饱和至最大可用时间而不 panic。
4. 将 `neg_queue_len` 从 `pub` 改为 `#[cfg(test)] pub(crate) fn`（或直接由 `tests/unit/store.rs` 通过模块内 `self.inner.state.borrow().neg_queue.len()` 断言）。

## 验收
- 补充 `max_cert_cnt == 1` 下 S3-FIFO 命中与重入不立即淘汰的测试。
- `cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_cert` 通过。

标签: correctness, perf, zero-alloc, cert

## 结论

- 结论: VALID
- 提交: a5c004a（cherry-pick 自 7b8f713，保留 -x 来源）
- 门禁结果:
  - `cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_cert`：通过（36 passed, 0 skipped）
- 对原始判断的修正: 无。`max_cert_cnt <= 1` 时 `main_cap` 为 0 且不再向 `main` 晋升；`resolve` 命中路径以借用 `Cow` 查询、miss 时才分配；`neg_insert` 使用 `checked_add`；测试专用 API 已收窄到 `#[cfg(test)] pub(crate)`。
