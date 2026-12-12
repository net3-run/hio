# P2: QUIC 线协议解码多处对不可信 62 位变长长度直接 `as usize` 截断

- **级别**: P2（32 位目标上的不可信外部输入边界截断与帧解析错位）
- **批次**: R12（`transport/quic`）
- **HEAD 核对**: `38c84f4`，问题仍存在（原始行号已漂移，以下为核对后的位置）
- **位置**:
  - `transport/quic/src/varint.rs:151-162`（新增 `Reader::var_usize` 单次边界校验）
  - `transport/quic/src/frame.rs:444`（`CRYPTO` 长度）、`:454`（`STREAM` 长度）、`:489`（`NEW_TOKEN` 长度）、`:641`（`CONNECTION_CLOSE` reason 长度）
  - `transport/quic/src/packet.rs:257`（`Initial` token 长度）、`:265`（`payload_len`）
  - `transport/quic/src/transport.rs:214`（传输参数 body 长度）
  - `transport/quic/src/packet.rs:220`（`VersionNegotiation` 的 `token_off` 基准偏移）

## 现象

QUIC 变长整数（RFC 9000 §16）最大值为 `2^62 - 1`，由 `Reader::var()` 返回 `u64`。上述 7 处
线协议解码点原先直接对不可信网络输入执行 `rd.var()? as usize`：

- 在 32 位目标（`usize::BITS == 32`）上，若对端发送高 32 位非零的长度（如 `0x1_0000_0001`），
  `as usize` 会静默截断为 `1`，绕过后续 `rd.slice(len)?` 的剩余字节检查，导致报文/帧/传输参数
  边界错位，而非按协议返回 `Error::Short`（传输参数外层再映射为 `Error::TransportParam`）。
- `packet.rs` 的 `VersionNegotiation` 分支把 `token_off` 写成 `0`，而同结构其余字段均为报文
  在 datagram 内的绝对偏移（见 `:189` 的 `Short` 分支与 `PacketMeta::rebase`），不满足
  `rebase` 只能减去此处已加过的值的隐含契约。当前 VN 路径在 `conn/recv.rs:42-55` 提前返回、
  不调用 `rebase`，尚无到达 `0 - off` 下溢的路径；此条属于不变量对齐，与截断一并修正。

## 目标

1. 所有线协议长度字段在转换为 `usize` 前按剩余字节单次校验，超长返回 `Error::Short`。
2. `PacketMeta` 所有偏移字段在 `rebase` 前均为 datagram 绝对偏移。
3. 不改变 64 位上的既有解码结果，不新增分配或额外分支到成功路径之外。

## 改法

1. `transport/quic/src/varint.rs:151-162` 新增。校验在 `u64` 域内与 `remaining()` 比较，
   先于 `as usize`：长度既不可能大于缓冲区，也就不可能大于指针宽度，32 位与 64 位行为
   一致，且在 64 位宿主机上可直接测试拒绝路径：

   ```rust
   #[inline]
   pub fn var_usize(&mut self) -> Result<usize> {
     let len = self.var()?;
     if len > self.remaining() as u64 {
       return Err(Error::Short);
     }
     Ok(len as usize)
   }
   ```

2. `frame.rs:444,454,489,641`、`packet.rs:257,265`、`transport.rs:214` 的
   `rd.var()? as usize` 全部替换为 `rd.var_usize()?`。
3. `packet.rs:220` 的 `token_off: 0` 改为 `token_off: off`。

`Reader::var()` 的 ACK 计数、偏移、ID 等非长度字段仍返回 `u64`，不在此列。

## 验收

新增 `transport/quic/tests/varint.rs`：

- `var_usize_rejects_a_length_larger_than_the_buffer`：`2^32 + 1` 在零剩余字节时返回
  `Short` 且长度字段只消费一次；长度等于剩余字节时接受。
- `frame_lengths_beyond_the_pointer_width_are_short`：CRYPTO/STREAM/NEW_TOKEN/
  CONNECTION_CLOSE 的 `2^32 + 1` 长度都以 `Error::Short` 拒绝。
- `transport_parameter_length_beyond_the_pointer_width_is_invalid`：同名传输参数返回
  `Error::TransportParam`。
- `initial_token_length_beyond_the_pointer_width_is_short`：Initial token 超长返回 `Short`。
- `version_negotiation_token_offset_is_absolute`：非零 `off` 下 `token_off == off`，`rebase`
  后为 `0`（修复前 debug 构建下溢 panic）。

命令：

```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target
cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_quic
cargo +nightly check -p hio_quic --target i686-unknown-linux-gnu
```

`i686-unknown-linux-gnu` 已安装，但 `hio_exec` 的 `assert_size!(TaskHdr, 56)` 与
`assert_align!(TaskHdr, 8)` 在 32 位下编译期失败，`hio_quic` 当前无法整体交叉编译；该失败与
本次改动无关。因此拒绝行为由上述宿主机测试直接覆盖（校验在 `u64` 域内完成，与指针宽度无关）。

标签: quic, varint, wire-format, 32-bit

## 结论

- **判定**：VALID（变长整数长度在 32 位目标上可截断；`rebase` 偏移在 debug 下可下溢）。
- **已推送提交**：`b957704`（cherry-pick 自 `fad8433`，保留 `-x` 溯源信息，接在 124 之后）。
- **门禁结果**：
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings`：通过。
  - `./test.sh -p hio_quic`：121 passed，0 skipped。
- **修订说明**：长度校验统一在 `u64` 域完成并显式拒绝超过指针宽度的值（`Error::Short` / `Error::TransportParam`）；`version_negotiation` 的 token 偏移改为绝对语义，消除 debug 下溢。32 位交叉检查被无关的 `hio_exec` `TaskHdr` 布局断言阻塞，已在文中记录，拒绝行为由宿主机测试覆盖。
