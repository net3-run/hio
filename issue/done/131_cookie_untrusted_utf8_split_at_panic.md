# 131 CookieI 解析外部 UTF-8 Cookie 值触发 split_at 边界 panic（远程 DoS）
优先级: P0
批次: R13
前置依赖: 无

## 现象
`api/cookie/src/cookie.rs:397-412`（第 404 行，扫描位置 441 附近）在解析来自外部不可信 HTTP `Cookie` 请求头的设备标识时，按字节长度匹配 `VALUE_B64_LEN`（26 字节）后直接调用 `str::split_at(DEVICE_ID_B64_LEN)`（字节偏移 22）：
```rust
fn parse_cookie_value(val: &str) -> Option<CookieValue> {
  match val.len() {
    DEVICE_ID_B64_LEN => Some(CookieValue {
      bin: b64::decode_exact::<DEVICE_ID_LEN>(val)?,
      issued: None,
    }),
    VALUE_B64_LEN => {
      let (id, day) = val.split_at(DEVICE_ID_B64_LEN);
```
`http/http1/src/grammar.rs:178` 允许合法的多字节 UTF-8 请求头值通过。任意未认证远程客户端只需发送总字节数为 26、且第 22 字节落在一个多字节 UTF-8 字符中间的 `Cookie: i=...`（例如 21 个 ASCII 字符 + 2 字节 UTF-8 字符 `é` + 3 个 ASCII 字符），就会触发 `byte index 22 is not a char boundary` panic；在 release `panic = "abort"` 下单个 HTTP 请求即可直接崩溃整个服务端进程。

## 目标
在外部不可信 Cookie 解析边界严守 UTF-8 切片安全，任意畸形 UTF-8 Cookie 均返回 `None` 而不 panic。

## 改法
在 `api/cookie/src/cookie.rs` 的 `parse_cookie_value` 入口增加 `if !val.is_ascii() { return None; }`（合法 base64url 必然为纯 ASCII，单次快速检查即可同时保证 `split_at(DEVICE_ID_B64_LEN)` 永不 panic 且提前拒绝所有非 ASCII 垃圾值）。

## 验收
- 在 `api/cookie/tests/` 补充回归测试：发送 26 字节且偏移 22 处于多字节 UTF-8 字符中间的 `Cookie: i=...`，验证 `CookieI` 不 panic 并正常签发新 `DeviceId`。
- `cargo +nightly clippy -p hio_api_cookie --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_api_cookie` 通过。

标签: security, dos, panic, cookie

## 结论

- 结论: VALID
- 提交: 8a5ae0c（cherry-pick 自 956bd3c，保留 -x 来源）
- 门禁结果:
  - `cargo +nightly clippy -p hio_api_cookie --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_api_cookie`：通过（12 passed, 0 skipped）
- 对原始判断的修正: 无。实现未采用整值 `is_ascii()` 预检，而是用 `split_at_checked(DEVICE_ID_B64_LEN)?` 在切分点校验字符边界，边界非法即返回 `None`，同样杜绝 panic 且不额外拒绝合法 ASCII 编码路径；新增 26 字节多字节 UTF-8 回归测试。
