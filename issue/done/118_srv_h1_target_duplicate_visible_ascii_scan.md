# 118: HTTP/1.1 origin-form 请求目标在 start-line 中被可见 ASCII 预扫描两遍

优先级: P2
批次: R11
前置依赖: 无

## 结论（HEAD `e938c89` 复核）

有效，但原 issue 的范围需要收窄。`http/srv/src/h1/scan.rs:199-203` 先对整个
`target` 遍历一遍 `0x21..=0x7e`，随后 `valid_path(target)` 对 origin-form
目标再遍历一遍同一区间，确实构成每请求两次全量扫描。但“删除预扫描”不能
无条件执行：

- `absolute_target`（`scan.rs:378-388`）先用 `memchr(b'?')` 丢掉查询串，
  再拆分 authority 与 path；`strip_scheme`（`h1/mod.rs:381`）只匹配字面
  `http://` / `https://`。因此查询串的字节只被第 199 行的预扫描覆盖。
- 若整段删除，`GET http://x/a?\x80` 会通过 form 校验并进入
  `Span::text_unchecked`，破坏其 UTF-8 契约。现有
  `request_target_form_is_validated` 中的 `?\x80` 与 `?\xff` 用例正会失败。
- CONNECT 的 `valid_authority` 与 asterisk-form 的 `*` 本身只接受可见
  ASCII，不需要额外扫描。原 issue 提出的 token / `valid_path` SIMD 化没有
  实测收益支撑（头名通常不足一个向量宽度），不纳入本 issue。

## 触发条件

每个 HTTP/1.1 请求的 start-line 解析，origin-form 占绝大多数。

## 影响

长 URL 与查询串在每次请求解析中被完整遍历两次，位于每请求必经路径。

## 修复方案

`http/srv/src/h1/scan.rs` 删除无条件的整目标预扫描，按 form 分派：

- CONNECT：`valid_authority(target)`。
- `*`：仅接受 `OPTIONS`。
- origin-form：`valid_path(target)` 单次覆盖可见 ASCII 与前缀。
- absolute-form：保留一次整目标 `0x21..=0x7e` 扫描以覆盖被
  `absolute_target` 丢弃的查询串，再做 authority/path 校验。

所有失败仍统一返回 `BadRequest(TXT_BAD_TARGET)`，错误码不变。

## 验收标准

- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings`
- `./test.sh -p hio_srv -p hio_req -p hio`
- `request_target_form_is_validated` 覆盖 11 条非法 target（新增 origin-form
  查询中的 `0x00`/`0x7F` 与 absolute-form 查询中的 `0x1F`/`0x7F`）全部返回
  400；origin-form、absolute-form、CONNECT、`*` 的合法 target 继续通过。

## 开发记录

- 2026-12-12：删除 origin-form 的重复预扫描，absolute-form 保留查询串覆盖；
  新增 4 条控制字节查询回归用例，聚焦测试通过。

## 修复记录

- `http/srv/src/h1/scan.rs`：删除 start-line 中无条件的整目标可见 ASCII
  预扫描，按 form 分派：CONNECT 走 `valid_authority`，`*` 只接受 `OPTIONS`，
  origin-form 由 `valid_path` 单次覆盖；absolute-form 保留一次整目标扫描，
  覆盖 `absolute_target` 丢弃的查询串后再校验 authority/path。
- `http/srv/tests/http1.rs`：`request_target_form_is_validated` 的非法用例
  从 7 条增至 11 条，补充 origin-form 查询中的 `0x00`/`0x7F` 与 absolute-form
  查询中的 `0x1F`/`0x7F`。
- 验证：`cargo +nightly clippy -p hio_srv --tests --all-targets
  --all-features -- -D warnings` 通过；`./test.sh -p hio_srv -p hio_req -p hio`
  为 319 passed、0 failed。
