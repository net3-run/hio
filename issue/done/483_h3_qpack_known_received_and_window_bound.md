# 483 QPACK Encoder 未按 SectionAck 更新 KnownReceivedCount 且未受限于编码窗口导致解码端插表计数回绕失败

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `http/h3/src/qpack/encoder.rs:64-72`（`Encoder::known_received` 与 `protected`）
  - `http/h3/src/qpack/encoder.rs:116-229`（`Encoder::encode`）
  - `http/h3/src/qpack/encoder.rs:251-298`（`Encoder::feed_decoder` 与 `ack_section`）
  - `http/h3/src/qpack/decoder.rs:413-440`（`decode_insert_count`）
- 证据：
  - `Encoder::known_received`（`encoder.rs:65`）仅在收到 `InsertIncrement`（第 256-265 行）时递增，在 `ack_section`（第 286-298 行）处理 `SectionAck` 时**从未更新**，违反 RFC 9204 §2.1.4（对未发送显式 `InsertCountIncrement`、仅依赖 `SectionAck` 的标准对端，`known_received` 永远停留在 0）。
  - 更严重的是，`Encoder::known_received` 在整个 `Encoder::encode` 中**从未被读取**：`encode` 仅依赖 `protected` 防止在途条目被覆盖，但在对端发送 `StreamCancel(stream_id)` 时（第 253-255 行），`self.protected.remove(&stream_id)` 会立刻解除保护，即便对端解码器尚未处理完编码器流上的插入指令（即对端 `TotalNumberOfInserts` 仍落后）。
  - 当动态表插入推进使 `insert_cnt - known_received > max_entry`（`max_entry = max_cap / ENTRY_OVERHEAD`）时，编码端会写出 `Required Insert Count > peer_total + max_entry`。对端在 `decode_insert_count`（`decoder.rs:425-434`）计算 `ric > max_value && ric <= full_range` 后直接返回 `Err(Error::Qpack("required insert count below zero"))`，以 `QPACK_DECOMPRESSION_FAILED` 断开整条 HTTP/3 连接。
- 影响：在发生 `StreamCancel` 或高频插表快于 `InsertCountIncrement` 回传时，QPACK 编码端会触发解码端 `Required Insert Count` 回绕校验失败并切断整条连接。

## 目标
- `Encoder` 严格按照 RFC 9204 §2.1.4 随 `SectionAck` 与 `InsertIncrement` 单调推进 `known_received`，并在 `insert_cnt - known_received >= max_entry` 时禁止新增动态表插入与超出窗口的动态引用，从根因消除 `Required Insert Count` 解码回绕失败。

## 改法
- 在 `http/h3/src/qpack/encoder.rs` 中将 `protected: HashMap<u64, (u64, u32)>` 改为记录每条流尚未确认的各节信息（如 `VecDeque<(u64, u64)>` 存储 `(section_min, ric)`，或保留 `(min, VecDeque<u64>)` 记录各未确认节的 `ric`）：
  - 在 `Encoder::encode`（第 176-185 行）记录本节 `ric = self.table.insert_cnt()`；
  - 在 `Encoder::ack_section`（第 286-298 行）按 FIFO 弹出该流最早一节的 `ric` 并推进 `self.known_received = self.known_received.max(ric)`（与 RFC 9204 §2.1.4 / §4.4.1 一致）；`abandon_section` 从队列尾部弹出未发送成功的本节记录。
- 在 `Encoder::encode`（第 137-155 行）计算 `max_entry = (self.max_cap / super::ENTRY_OVERHEAD) as u64`，在执行 `insert_protected` 之前增加窗口判断 `self.table.insert_cnt() - self.known_received < max_entry`；若未满足则不插入动态表（对动态表已有且已满足当前 `insert_cnt - known_received <= max_entry` 的条目仍可引用，否则退回静态/字面量编码），确保 `ric <= self.known_received + max_entry` 恒成立。

## 验收
- 在 `http/h3/tests/qpack.rs` 增加回归测试：
  1. 仅向 `Encoder` 投递 `SectionAck`（不投递 `InsertIncrement`），验证 `enc.known_received()` 按该节的 `Required Insert Count` 前进，且跨多轮插入淘汰后仍可正常编解码。
  2. 使用小容量表（如 `max_cap = 128`，`max_entry = 4`），对流 0 编码并触发 `StreamCancel(0)` 而不投递任何 `InsertIncrement`，随后继续对新流编码，验证编码器在窗口耗尽时退回字面量/静态编码而不发出超过 `known_received + max_entry` 的 `Required Insert Count`，尚未处理完插入的解码端不会报 `required insert count below zero`。
- 执行：
  - `cargo +nightly clippy -p hio_h3 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_h3`

标签: hio_h3, qpack, rfc9204, protocol

## 甄别结论

核对成立：`known_received` 仅在 `InsertIncrement` 更新，`ack_section` 不更新，且 `encode` 从不读取它做窗口约束。

## 完成情况

- `http/h3/src/qpack/encoder.rs`：
  - `protected` 由 `HashMap<u64, (u64, u32)>` 改为 `HashMap<u64, SectionRef>`，按流记录 `min`（未确认段引用的最低绝对索引）与 `ric_li: VecDeque<u64>`（各未确认段的 Required Insert Count，按发送顺序）。
  - `encode` 记录本节 `ric = table.insert_cnt()`；新增插入窗口判断 `insert_cnt - known_received < max_entry`（`max_entry = max_cap / ENTRY_OVERHEAD`），窗口用尽后不再新增动态插入，只保留已有条目的动态引用或退回静态/字面量编码，从而恒有 `ric <= known_received + max_entry`。
  - `ack_section` 从队首弹出该流最早一节并按 `known_received = max(known_received, ric)` 推进；`abandon_section` 从队尾弹出未送达的一节（未送达段不推进计数）。
  - `StreamCancel` 仅释放该流未确认段的保护，不推进 `known_received`；已排队的插入指令绝对索引不变，不会与对端动态表失步。
  - `protect_floor` 改读 `SectionRef::min`。
- 测试 `http/h3/tests/qpack.rs`：
  - `section_ack_advances_known_received_across_eviction`：128 字节表（三条约 38 字节条目，必发生淘汰）连续 8 轮，仅向编码器投递 `SectionAck`（过滤掉 `InsertCountIncrement`），逐轮断言 `known_received()` 等于本节 RIC，且解码正常。
  - `cancelled_stream_never_exceeds_the_insert_count_window`：每轮先让解码端在插入到达前解块（动态引用应 `Blocked`，字面量应成功），再投递插入并解码，随后投递 `StreamCancel` 释放保护而不推进计数；断言共 4 次插入填满窗口、其余 3 节退回字面量。关闭窗口判断后该测试失败（解码端报 required insert count 回绕），确认是有效回归测试。
- 文档：`http/h3/README.mdt` 与 `http/h3/i18n/zh/README.md` 补充编码器按段确认推进计数、窗口用尽停止插入的说明。
- 验证：`cargo test -p hio_h3 --all-features` 全部通过；`cargo +nightly clippy -p hio_h3 --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警。
- 风险：`known_received` 严格按 FIFO 段确认推进，若对端乱序确认（RFC 不允许）会少算而非多算，只影响压缩率不影响正确性；`SectionRef::min` 在某段确认后不重算，属保守过度保护，可能让部分可淘汰条目延迟回收。未提交。
