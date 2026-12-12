# 119 用 Fearless SIMD 向量化 Base64URL 无填充编解码

优先级: P2
批次: R11
前置依赖: #117

## 现象
- 位置：`http/http_base/src/b64.rs:35-76`
- 证据：
  - `encode`（`b64.rs:35-51`）按 3 字节标量循环并调用 `out.push(ALPHABET[...] as char)` 逐字符写入 `String`，每次写入都带标量查表与 `char` UTF-8 编码开销。
  - `decode_into`（`b64.rs:54-76`）逐字节分支匹配 `decode_byte(ch)` 并通过位累加器循环解包。
- 影响：`hio_api_cookie` 与 `hio_api_captcha` 在鉴权和验证码校验热路径中高频调用无填充 Base64URL 编解码，标量实现吞吐较低。

## 目标
- 复用 `#117` 的 `fearless_simd` 调度底座，实现安全零 `unsafe`（或仅保留 `String::from_utf8_unchecked`）的向量化无填充 Base64URL 编解码，同时严格保持非法字符、填充符与非零尾比特的拒绝语义。

## 改法
- 在 `http/http_base/src/b64.rs` 基于 `fearless_simd` 实现 Muła-Lemire 向量化 Base64URL 编解码核心：
  - 编码：分配精确容量 `Vec<u8>`，按 12B -> 16B（或 24B -> 32B）向量块拆分 6-bit 索引并映射至 URL-safe 字母表（`A-Z`、`a-z`、`0-9`、`-`、`_`），不足一块的尾部按 3 字节标量直接写 `Vec<u8>`，最后通过 `String::from_utf8_unchecked` 转为 `String`（全输出来自 ASCII 常量表，天然满足 UTF-8）。
  - 解码：按 16B -> 12B（或 32B -> 24B）向量块并行校验 URL-safe 字符范围并合并 6-bit 组为字节，任一非法字符立即返回 `None`；不足一块的尾部沿用严格标量解码并校验非零尾比特与精确输出长度。

## 验收
- `cargo +nightly clippy -p hio_http_base -p hio_api_cookie -p hio_api_captcha --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http_base -p hio_api_cookie -p hio_api_captcha`
- `bun tool/miriTest.js -p hio_http_base`
- 补齐跨 12/16/24/32/48/64 字节边界的往返编码测试、全 256 字节非法字符拒绝测试、标准 Base64 `+`/`/`/`=` 拒绝测试与非零尾比特拒绝测试。

## 归档原因
- 实测调用规模不支持 SIMD：`api/cookie/src/cookie.rs:83-97` 的设备 ID 为 16 字节
  （编码 22 字符、解码 22 字符），日期为 3 字节（编码 4 字符）。12B→16B 的向量块
  在 22 字符输入中至多命中一块，其余仍走标量尾；相对一次请求的 TLS、解析与业务
  开销无法测出收益。
- `api/captcha/src/captcha.rs:42` 的 token 来自请求头，长度受头部上限约束；标量
  解码每字符常数时间，8 KiB 上限也只有数千次迭代，不构成 DoS 或可量化热点。
- 方案需要引入 Muła-Lemire 向量内核并新增 `unsafe`（`from_utf8_unchecked`），
  同时保持非法字符、填充符与非零尾比特的拒绝语义；在无基准证据的前提下违背
  “宁缺毋滥”与最小复杂度取舍。
- 若后续出现大块 Base64 编解码（如 multipart 或大 token）并有基准数据，
  再按当时输入规模重新立项。

标签: perf, simd, codec
