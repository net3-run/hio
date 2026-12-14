# 380 消除跨进程共享内存 attach 路径上的头部字段 TOCTOU

优先级: P0
批次: R2
前置依赖: 无

## 现象
- 位置：
  - `kernel/queue/src/shm_ring.rs:359-395`（`validate_ring_hdr`，由 `ShmSpscRing::attach_raw` / `attach_shm` 与 `ShmMpscRing::attach_raw` / `attach_shm` 调用）
  - `kernel/queue/src/shm_slab.rs:406-445`（`ShmPagedSlab::attach_raw`，由 `attach_shm` 调用）
- 证据：
  - `validate_ring_hdr` 通过 `&*cast_aligned_const::<ShmRingHdr>(...)` 直接借用共享内存中的头部，并在校验与返回之间三次重复读取 `hdr.cap`：第 376 行传给 `ring_geometry::<T, S>(hdr.cap)` 计算 `exp_buf_cap` 与 `exp_total`，第 381 行传给 `compute_layout_hash(..., hdr.cap, exp_buf_cap)` 校验指纹，校验 `byte_len < exp_total` 之后又在第 394 行再次读取 `hdr.cap` 返回给 `ShmRingCtx`：
    ```rust
    let hdr = unsafe { &*cast_aligned_const::<ShmRingHdr>(base.as_ptr().cast_const()) };
    ...
    let (exp_buf_cap, exp_mask, exp_data_off, req_align, exp_total) = ring_geometry::<T, S>(hdr.cap)?;
    ...
    let exp_hash = compute_layout_hash(expected_kind, elem_size, elem_align, hdr.cap, exp_buf_cap);
    ...
    Ok((hdr.cap, exp_buf_cap, exp_mask, exp_data_off))
    ```
  - `ShmPagedSlab::attach_raw` 同理通过 `&*cast_aligned_const::<ShmSlabHdr>(...)` 直接借用共享内存头部，第 417 行读取 `hdr.page_cnt, hdr.slot_per_page` 传给 `slab_geometry`，第 425 行再次读取传给 `compute_slab_hash`，在检查 `byte_len < exp_total` 之后第 438-439 行又一次直接从共享内存读取 `hdr.page_cnt` 和 `hdr.slot_per_page` 写入返回的 `ShmPagedSlab` 实例：
    ```rust
    let hdr = unsafe { &*cast_aligned_const::<ShmSlabHdr>(base.as_ptr().cast_const()) };
    ...
    let (word_per_page, exp_bmp_off, exp_slot_off, req_align, exp_total) =
      slab_geometry::<T>(hdr.page_cnt, hdr.slot_per_page)?;
    ...
    if hdr.layout_hash != compute_slab_hash(elem_size, elem_align, hdr.page_cnt, hdr.slot_per_page)
    ...
    Ok(Self {
      base,
      page_cnt: hdr.page_cnt,
      slot_per_page: hdr.slot_per_page,
      ...
    })
    ```
- 影响：
  - 共享内存页对持写权限的对端进程可并发修改（如 `ShmSpscRing` 所服务的非受信多进程 worker）。对端在哈希校验/`byte_len` 检查通过之后、返回值构造之前改写 `hdr.page_cnt` / `hdr.slot_per_page` / `hdr.cap`（TOCTOU），可使 `ShmPagedSlab` 持有大于 `byte_len` 实际覆盖范围的 `page_cnt` / `slot_per_page`，后续 `alloc`、`update`、`free`、`try_read_snapshot`、`for_each_live` 中的 `slot_ptr`/`bitmap_word` 将越界访问未映射内存（SIGSEGV 或越界读写）；使 `ShmSpscRing` / `ShmMpscRing` 持有超过 `buf_cap` 的 `cap`，破坏容量与游标距离约束。

## 目标
- `validate_ring_hdr` 与 `ShmPagedSlab::attach_raw` 对共享内存头部每个字段只做一次读取快照，所有几何计算、指纹校验、`byte_len` 检查以及最终构造 `ShmRingCtx` / `ShmPagedSlab` 均严格使用该同一份栈上快照，消除头部 TOCTOU 越界窗口。

## 改法
- 在 `kernel/queue/src/shm_ring.rs` 的 `validate_ring_hdr` 中，通过 `check_region_bound` 验证 `HDR_END` 与 128 字节对齐后，使用 `ptr::read_volatile(&raw const (*hdr_ptr).<field>)` 逐字段一次性读取 `ShmRingHdr` 的全部字段（`magic`、`version`、`kind`、`cap`、`layout_hash`、`buf_cap`、`mask`、`elem_size`、`elem_align`、`data_off`，不接触结构体填充字节）到栈上局部变量，后续全部校验及最终 `Ok((cap, exp_buf_cap, exp_mask, exp_data_off))` 只使用这组局部变量，不再保留直接指向共享内存的 `&ShmRingHdr` 引用。
- 在 `kernel/queue/src/shm_slab.rs` 的 `ShmPagedSlab::attach_raw` 中，通过 `check_region_bound` 验证 `size_of::<ShmSlabHdr>()` 与 128 字节对齐后，使用 `ptr::read_volatile(&raw const (*hdr_ptr).<field>)` 逐字段一次性读取 `ShmSlabHdr` 的全部字段（`magic`、`version`、`layout_hash`、`elem_size`、`elem_align`、`page_cnt`、`slot_per_page`、`bitmap_off`、`slot_off`）到栈上局部变量，后续全部校验及最终 `Ok(Self { page_cnt, slot_per_page, ... })` 只使用这组局部变量，不再保留直接指向共享内存的 `&ShmSlabHdr` 引用。

## 验收
- 在 `kernel/queue/tests/unit/shm_ring_hdr.rs` 与 `kernel/queue/tests/shm_slab.rs` 增加 `#[cfg(not(miri))]` 并发头部篡改回归测试：后台线程持续在合法值与放大值（如将 `cap` 或 `page_cnt` 改为超出映射长度的值）之间翻转共享头部字段，主线程循环调用 `attach_raw`；断言每次返回 `Ok` 的实例其 `cap()` / `capacity()` 严格等于已验证的合法容量，且遍历/快照操作不发生越界。
- 执行基线检查与门禁：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_queue --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_queue`
  - `bun tool/miriTest.js -p hio_queue`
  - `bun tool/sliceCheck.js`

标签: shm, security, toctou, boundary

## 甄别结论（2026-12-14）

- 成立：`validate_ring_hdr` 与 `ShmPagedSlab::attach_raw` 都保留指向共享内存的 `&ShmRingHdr` / `&ShmSlabHdr`，校验与返回之间多次从共享内存读 `cap` / `page_cnt` / `slot_per_page`；持有写权限的对端可在校验后改写，令返回的容量大于 `byte_len` 覆盖范围，后续越界。
- 目标与改法采纳：在 `check_region_bound` 之后用 `ptr::read_volatile` 逐字段一次性读入栈上快照，所有几何、指纹、长度校验与最终构造只用快照；不再保留共享头引用。补 `#[cfg(not(miri))]` 并发篡改回归。
- 待实现（lane shm_snapshot，P0）。

## 完成情况（2026-12-14）

- 实现：`validate_ring_hdr` 与 `ShmPagedSlab::attach_raw` 在 `check_region_bound` 后用 `ptr::read_volatile` 逐字段读入栈上快照，几何、指纹、长度校验与最终构造只用快照，不再保留共享头引用。
- 验证：`hio_queue` 111 项测试通过（新增 3 个 `cfg(not(miri))` 并发篡改回归），clippy 通过。
