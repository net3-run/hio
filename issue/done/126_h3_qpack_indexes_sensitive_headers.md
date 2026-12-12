# [P2] HTTP/3 QPACK 编码器未屏蔽敏感头字段的动态表索引与 Never-Indexed 标记

## 元信息
- **层级**：R12 (`http/h3`, `http/http_base`)
- **严重度**：P2（安全硬化 / 协议一致性，RFC 9204 §7.1.3、§4.5.4、§4.5.6）
- **位置**（HEAD 38c84f4）：
  - `http/h3/src/qpack/encoder.rs:127-172`（`Encoder::encode` 字段决策循环）
  - `http/h3/src/qpack/encoder.rs:36-43`（`Repr` 变体）
  - 对比实现：`http/h2/src/hpack/codec.rs:483`（原 `is_sensitive` 已内联于 codec.rs:382）

## 现象
`http/h2` 已按 RFC 7541 §7.1.3 禁止 `authorization`、`proxy-authorization`、`cookie`、`set-cookie` 进入 HPACK 动态表并以 Never-Indexed 表示发送（`codec.rs:483`）。`http/h3` 的 `Encoder::encode` 完全没有同等保护：

1. `encoder.rs:137` 对所有字段执行 `allow_dyn` 分支，敏感字段会走 `self.table.find_exact` 与 `self.table.insert_protected`，凭据被写入 QPACK 动态表并经编码器流广播；
2. 敏感字段回退为字面量时未置位 RFC 9204 的 Never-Indexed bit：`StaticName` 固定前缀 `0x50`（§4.5.4 `01NTxxxx`，N=0x20），`Literal` 固定前缀 `0x20`（§4.5.6 `001NHxxx`，N=0x10）；
3. 敏感字段还会命中 `find_name` 得到 `DynamicName`（`encoder.rs:162`），引用旧动态表项。

解码侧无需改动：`decoder.rs:289` 用 `T=0x10` 区分静态/动态名称，`decoder.rs:306` 的 `first & 0x20` 分支天然接受 N=1（`0x30`），`0x70` 的 N 位同样被忽略并正常解析。

## 根因
敏感头判断仅以私有 `fn is_sensitive` 存在于 `http/h2`，实现 `http/h3` QPACK 编码器时遗漏，跨 crate 无单一真源。

## 改法
1. 在 `http/http_base/src/grammar.rs` 新增唯一真源：
   `pub fn is_sensitive_field_name(name: &[u8]) -> bool`，用 `matches!` 覆盖四个字段名；`#[inline]` 常量长度比较，热路径零分配。
2. `http/h2/src/hpack/codec.rs` 删除本地 `is_sensitive`，改调 `is_sensitive_field_name(name.as_bytes())`。
3. `http/h3/src/qpack/encoder.rs`：
   - 循环内先算 `sensitive`；`allow_dyn && !sensitive` 才做动态精确查找、插入；`find_name` 同样加 `!sensitive`；
   - `Repr` 增加 `StaticNameNever(usize, &[u8])` 与 `LiteralNever(&[u8], &[u8])`，发射时分别用前缀 `0x70`、`0x30`（N=1），无运行期分支；
   - 静态表精确匹配（`Repr::Static`）保持优先，与 h2 一致（静态项值为空，不含凭据）。
4. `http/h3/tests/qpack.rs` 新增 `sensitive_fields_never_index`：四个字段名逐一断言无动态引用（`protected == false`、RIC=0、`take_pending` 无插入指令）、首字节 N=1、解码往返无损。

## 验收
- `cargo +nightly clippy -p hio_h3 --tests --all-targets --all-features -- -D warnings`
- `./test.sh -p hio_h3`
- `cargo +nightly clippy -p hio_http_base -p hio_h2 --tests --all-targets --all-features -- -D warnings`
- `./test.sh -p hio_http_base -p hio_h2`
- 导出 `CARGO_TARGET_DIR=/Users/z/rs/io/hio/target`。

标签: qpack, sensitive-header, never-indexed, rfc9204

## 结论

- **判定**：VALID（`http/h3` QPACK 编码器未识别敏感字段，会写入动态表）。
- **已推送提交**：`623a74b`（cherry-pick 自 `1cf980c`，保留 `-x` 溯源信息）。
- **门禁结果**：
  - `cargo +nightly clippy -p hio_h3 -p hio_http_base -p hio_h2 --tests --all-targets --all-features -- -D warnings`：通过。
  - `./test.sh -p hio_h3`：90 passed；`./test.sh -p hio_http_base`：8 passed；`./test.sh -p hio_h2`：34 passed。
- **修订说明**：把敏感字段判定上移为 `http/http_base/src/grammar.rs::is_sensitive_field_name` 单一真源，`h2` 与 `h3` 共用；`h3` 编码器加入 `StaticNameNever`/`LiteralNever` 两种 N=1 表示；新增 `sensitive_fields_never_index` 回归；解码侧确认无需改动。
