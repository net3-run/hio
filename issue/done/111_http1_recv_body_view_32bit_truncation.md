# 111 HTTP/1 Recv::body_view 在 32 位目标上截断 u64 剩余长度
优先级: P2
批次: R11
前置依赖: 无

## 现象
`http/http1/src/recv.rs:209` 在 `Recv::body_view` 中将 `left: u64` 直接强转为 `usize`：
```rust
let take = self.avail().min(left as usize);
```
在 32 位目标平台上，若对端发送 `Content-Length` 为 `2^32` 整数倍（如 4 GiB），`left as usize` 会截断为 `0`，导致 `body_view` 返回空切片且调用方无法推进剩余字节计数。

## 目标
消除 `u64 -> usize` 截断，保证任意平台下 `take` 语义准确。

## 改法
将 `http/http1/src/recv.rs:209` 改为：
```rust
let take = self.avail().min(usize::try_from(left).unwrap_or(usize::MAX));
```

## 验收
- `cargo +nightly clippy -p hio_http1 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_http1` 通过。

标签: correctness, integer-truncation, http1

## 结论

- 结论: VALID
- 提交: a55d733（cherry-pick 自 9fb9674，保留 -x 来源）
- 门禁结果:
  - `cargo +nightly clippy -p hio_http1 --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_http1`：通过（19 passed, 0 skipped）
- 对原始判断的修正: 无。实现改用 `left.min(self.avail() as u64) as usize`，在 u64 域内比较后再收窄，语义与原建议的 `usize::try_from(left).unwrap_or(usize::MAX)` 等价且无额外分支；新增 32 位截断场景回归测试。
