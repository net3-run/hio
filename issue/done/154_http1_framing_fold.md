# 154 下沉 H1 连接与 framing 字段折叠到 hio_http1

优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h1/scan.rs:198-253`（`take_content_len` /
  `take_transfer_encoding` / `take_connection`）、
  `http/srv/src/h1/scan.rs:322-370`（同三函数）
- 证据：`take_connection` 在两处逐字相同，仅错误构造器不同（形态相似度
  0.97）；`take_content_len`（0.77）与 `take_transfer_encoding`（0.86）共享
  同一套 `trim_ows` + `is_token` + `parse_decimal_u64` 折叠，只在重复
  `Content-Length` 与未知 coding 的策略上不同。两端各维护
  `content_len` / `te_present` / `te_chunked` / `te_other` / `conn_close` /
  `conn_keep_alive` 六个字段与相同的 keep-alive 分支。
- 影响：RFC 9112 的连接与 framing 规则复制在客户端与服务端；任一侧修改
  token 切分或 `chunked` 顺序校验时，另一侧容易漏改。

## 目标
- 连接、`Content-Length`、`Transfer-Encoding` 的 token 折叠与字段状态只在
  `hio_http1` 实现一次；两端只保留错误类型映射和方向特有的策略选择。

## 改法
- 新增 `http/http1/src/framing.rs`：
  - `FramingErr { BadContentLen, DuplicateContentLen, ContentLenMismatch,
    BadTransferEncoding, DuplicateChunked, UnsupportedCoding, BadConnection }`。
  - `ContentLenPolicy { MergeEqual, Reject }`。
  - `Framing` 持六个状态位，提供 `fold_content_len(val, policy)`、
    `fold_transfer_encoding(val, allow_other)`、`fold_connection(val)`、
    `content_len()`、`te_present()`、`te_chunked()`、`te_other()`、
    `has_cl_te_conflict()`、`keep_alive(http11)`。
  - `fold_transfer_encoding`：`chunked` 重复报 `DuplicateChunked`；非
    `chunked` 在 `allow_other == false` 时报 `UnsupportedCoding`，在
    `allow_other == true` 且已见 `chunked` 时报 `BadTransferEncoding`，
    否则记 `te_other`。
- `hio_http1` 导出 `Framing` / `FramingErr` / `ContentLenPolicy`。
- 客户端用 `MergeEqual` + `allow_other = true`（保留「未知 coding 先记录、
  `finish` 再报 Unsupported」的语义）；服务端用 `Reject` +
  `allow_other = false`。两端各自的 `take_*` 只做 `map_err`，`finish` 改用
  共享 getter，删除重复状态字段。

## 验收
- `cargo +nightly clippy -p hio_http1 -p hio_req -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http1 -p hio_req -p hio_srv`
- 回归覆盖：客户端重复且相等的 `Content-Length` 接受、不等拒绝；服务端任意
  重复拒绝；`chunked, gzip` 与 `gzip, chunked` 的方向差异；重复 `chunked`、
  非 token、空值 token；`Connection: close/keep-alive` 大小写与逗号列表；
  HTTP/1.0 与 HTTP/1.1 keep-alive 结果不变。
- `hio_http1` 的 `framing` 单测直接覆盖三组 token 折叠，不依赖 req/srv。

标签: refactor, http
