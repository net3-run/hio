# 112 HPACK 超限后继续排空动态表时仍对索引字段执行拷贝分配
优先级: P2
批次: R11
前置依赖: 无

## 现象（针对 HEAD 0fddbae 核对）
`http/h2/src/hpack/codec.rs:155-202` 的 `HpackDecoder::decode_inner` 在 `block.oversize` 已经置位（超过 `max_list_size` 或 `max_field_cnt`）后，为保持连接级动态表与对端同步，会继续解析完整个 header block。但循环未区分 `block.oversize`：
1. 索引字段分支（`head & 0x80 != 0`，`codec.rs:157-169`）仍调用 `self.lookup(idx)?`，对动态表条目执行 `LocalBuf::copy_from_slice`（`codec.rs:242-245`，超过 `INLINE_CAP == 23` 时堆分配），随后 `accept()`（`codec.rs:264-284`）因 `block.oversize` 直接丢弃。
2. 非索引字面量分支（`head & 0x10`，即 `codec.rs:191-199` 的 `literal(..., 4, ...)` 路径）在 `idx != 0` 时经 `lookup_name`（`codec.rs:250-255`，拷贝在 253 行）拷贝动态表字段名，同样被丢弃。

恶意对端用 1 字节索引指令反复指向长动态表项时，排空阶段每字段仍产生 2 次堆分配与拷贝。

## 改法（唯一方案，已落地）
1. `codec.rs:157-172` 索引字段分支：`block.oversize` 为真时只调用 `self.source(idx)?` 校验索引非零且未越界，跳过 `lookup()` 与 `accept()`。
2. `codec.rs:196-199` 非索引字面量分支：`block.oversize` 为真时改走新增的 `drain_literal()`（`codec.rs:235-250`），索引名只做 `source()` 校验，索引为 0 时仍需解码名称串；名称与值串都保留长度、Huffman、NUL/CR/LF 控制字节校验。增量索引字面量（`head & 0x40`）必须把字段写入动态表，保持现有完整解码。
3. 不改变 `oversize` 判定与动态表同步语义，不新增分支到非排空路径。

## 验收
- `http/h2/tests/unit/hpack.rs` 新增 `oversize_drain_keeps_the_dynamic_table_in_step`：首字段触发超限后跟随 63 个动态表索引引用与 1 个按索引取名的非索引字面量，验证 `oversize`、`field_li` 清空、动态表项数与后续同索引解码一致。
- 同文件新增 `oversize_drain_still_rejects_bad_references`：排空阶段索引 0、越界索引、名称/值含 `\n`/`\r` 仍返回 `HpackError`。
- `http/h2/tests/alloc.rs` 新增 `oversize_drain_of_dynamic_indexes_stays_off_the_heap`：静态索引先触发超限，随后 256 个指向长动态表项的索引字段在计数分配器下解码，断言 0 次分配。
- `cargo +nightly clippy -p hio_h2 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_h2`

标签: perf, allocation, dos, h2, hpack

## 结论
`decode_inner` 在 `oversize` 后排空时不再物化被丢弃的字段：索引字段仅校验索引，非索引字面量按索引名仅校验索引，字符串语法/控制字节校验保持不变。新增功能与零分配回归。`cargo +nightly clippy -p hio_h2 ...` 通过；`./test.sh -p hio_h2` 32/32 通过。

## 结论（集成合入）

VALID。修正提交 `3b59507`（cherry-pick 自 `b572d07`）。

- `cargo +nightly clippy -p hio_h2 --tests --all-targets --all-features -- -D warnings`：通过。
- `./test.sh -p hio_h2`：通过（nextest 32 tests，32 passed，0 skipped）。
- 无额外修正；排空路径跳过被丢弃字段的拷贝分配，动态表同步与错误校验语义保持不变。
