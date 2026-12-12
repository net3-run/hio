# 155 下沉 H2 请求伪头语义校验到 hio_http_base

优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/h2/head.rs:138-175`（`valid_request`）、
  `http/srv/src/h2/head.rs:36-100`（`build_request`）
- 证据：`http_base::field::scan_pseudo` 已经共享伪头顺序、重复与未知名扫描，
  但两端随后各自重复校验：`:method` 非空且 `is_token`、`:scheme` 非空且
  `is_token`、`:path` 非空且 `valid_path`、可选 `:authority` 的
  `valid_authority`，以及 CONNECT 的「必须有 `:authority`、不得有
  `:scheme`/`:path`」规则。客户端把错误映射为具体 `ReqError` 文本，服务端
  全部折叠为 `None`。
- 影响：RFC 9113 第 8.3 节的请求伪头规则存在两份；客户端发送与服务端接收
  可能对同一伪头集合给出不同结论。

## 目标
- 请求伪头的语义校验只在 `hio_http_base::field` 实现一次，并返回已校验的
  method；客户端与服务端只做各自的错误映射。

## 改法
- 在 `http/http_base/src/field.rs` 新增：
  - `pub enum PseudoReqErr { MissingMethod, BadMethod, MissingScheme,
    BadScheme, MissingPath, BadPath, MissingAuthority, BadAuthority, BadConnect }`。
  - `pub fn validate_request_pseudo<'a>(pseudo: &Pseudo<'a>) -> Result<&'a [u8], PseudoReqErr>`：
    校验 method token；CONNECT 走 authority-only 分支；其余校验 scheme、
    path 与可选 authority。
- `hio_req::h2::valid_request` 删除本地规则，调用共享函数并把
  `PseudoReqErr` 映射回既有 `ReqError` 文本（`BadMethod` 仍为
  `InvalidMethod`）。
- `hio_srv::h2::build_request` 删除本地 method/scheme/path/authority 与
  CONNECT 分支，调用共享函数；保留 `Host` 与 `:authority` 一致性、`Host`
  替代规则及合成头的构建。

## 验收
- `cargo +nightly clippy -p hio_http_base -p hio_req -p hio_srv -p hio_h2 -p hio_h3 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_http_base -p hio_req -p hio_srv -p hio_h2 -p hio_h3`
- 回归覆盖：缺失/非法 method、scheme、path、authority；CONNECT 带 scheme 或
  path 被拒；CONNECT 缺 authority 被拒；`:path` 为 `*` 与 absolute-form 的
  接受；错误优先级与现有测试一致。
- `hio_http_base` 单测直接构造 `Pseudo` 覆盖全部分支，不依赖 req/srv。

标签: refactor, http
