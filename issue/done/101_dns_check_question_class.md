# 101 DNS 响应解码未校验问题段 QCLASS
优先级: P2
批次: R10
前置依赖: 无

## 现象
`network/dns/src/codec.rs:250-254` 的 `parse_header_answer` 校验了问题名与 `qtype`，但读取 `qclass` 后直接丢弃：
```rust
let mut pos = check_question_name(pkt, HEADER_LEN, expected_name)?;
let qtype = take_u16(pkt, &mut pos)?;
take_u16(pkt, &mut pos)?;
if qtype != qtype_code {
  return Err(DnsError::MalformedPkt);
}
```
编码端 `encode_query` 始终发送 `CLASS_IN`，应答与权威段记录也均校验 `class == CLASS_IN`，问题段忽略 `qclass` 会放行畸形或非 IN 类伪造响应。

## 目标
在外部不可信 DNS 线格式边界严格校验问题段 `qclass == CLASS_IN`。

## 改法
在 `network/dns/src/codec.rs:251-254` 将 `take_u16(pkt, &mut pos)?;` 改为 `let qclass = take_u16(pkt, &mut pos)?;`，并将校验条件改为 `if qtype != qtype_code || qclass != CLASS_IN { return Err(DnsError::MalformedPkt); }`。

## 验收
- 在 `network/dns/tests/` 补充非 `CLASS_IN` 问题段返回 `DnsError::MalformedPkt` 的测试。
- `./test.sh -p hio_dns` 与 `bun tool/miriTest.js -p hio_dns` 通过。

标签: security, dns, boundary-check

## 结论

- 结论: VALID
- 提交: c902bba（cherry-pick 自 67f7d72，保留 -x 来源）
- 门禁结果:
  - `cargo +nightly clippy -p hio_dns --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_dns`：通过（67 passed, 0 skipped）
- 对原始判断的修正: 无。问题段 `qclass != CLASS_IN` 现返回 `DnsError::MalformedPkt`，并新增对应回归测试。
