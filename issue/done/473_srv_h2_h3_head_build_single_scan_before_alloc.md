# 473 H2/H3 合成 RequestHead 重复扫描字段且在 host/:authority 校验前预分配缓冲
优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：
  - `http/srv/src/h2/head.rs:34-106`（`build_request`）
  - `http/srv/src/h3/head.rs:25-68`（`build_request`）
  - `http/srv/src/h1/mod.rs:211-260`（`head_byte` 与 `HeadBuild::push_field`）
- 证据：
  - `http/srv/src/h2/head.rs:39-81` 对 `field_li` 执行了三轮遍历：第 1 轮 `scan_pseudo` 校验 `h2_request_field_ok` 并提取 `content_len`/`host`；第 2 轮 `head_byte(..., regular())` 再次过滤 `:` 并对每个字段调用 `trim_ows` 计算容量；第 3 轮 `for (name, val) in regular()` 再次过滤 `:` 并调用 `out.push_field`。
  - `http/srv/src/h2/head.rs:83-95` 在第 74-81 行已经完成 `HeadBuild::new`（堆分配 `LocalBufMut::with_shared_cap`）和全部常规字段拷贝之后，才校验 `method != b"CONNECT"` 下的 `:authority` 与 `host` 缺失或不一致。
  - `http/srv/src/h3/head.rs:31-62` 同样先调用 `head_byte` 遍历一遍并分配 `HeadBuild`，随后在写循环第 48-54 行及结尾第 58-62 行才校验重复/空 `host` 与 `:authority != host`；H2/H3 经 `h2_request_field_ok`/`hio_h3::validate_field` 已严格禁止首尾 OWS，但 `head_byte` 与 `HeadBuild::push_field` 仍逐字段重复执行 `trim_ows`。
- 影响：合法 H2 请求多一次全字段过滤遍历；缺失或冲突 `host`/`:authority` 的非法 H2/H3 请求在被拒绝前白白分配并拷贝整个合成 `RequestHead` 缓冲。

## 目标
- H2/H3 的 `build_request` 在任何 `HeadBuild` 缓冲分配之前一次遍历完成字段校验、`host`/`:authority` 一致性检查与容量累计，随后仅做一次无过滤拷贝写入。

## 改法
- 在 `http/srv/src/h1/mod.rs` 从 `head_byte` 抽出 `pub(crate) fn head_byte_from_fields(method: &[u8], target: &[u8], authority: Option<&[u8]>, field_byte: usize) -> usize`（保留原 `head_byte` 供既有测试 `http/srv/tests/unit/head_byte.rs` 使用），并新增跳过 `trim_ows` 的 `HeadBuild::push_clean_field`（保留 `push_field` 供 `http_ows.rs` 单元测试）。
- 在 `http/srv/src/h2/head.rs:34-106` 的 `scan_pseudo` 回调中记录 `pseudo_cnt`（首条常规字段之前的条目数，伪头与常规字段分界已由 `scan_pseudo` 保证）并直接累加 `field_byte += name.len() + val.len() + FIELD_LINE_OVERHEAD`；紧随 `validate_request_pseudo` 后立即执行 `host`/`:authority` 校验；全部通过后再用 `head_byte_from_fields` 分配 `HeadBuild` 并单次遍历 `&field_li[pseudo_cnt..]` 调用 `push_clean_field`。
- 在 `http/srv/src/h3/head.rs:25-68` 先用一轮遍历完成重复/空 `host` 校验与 `field_byte` 累加，并检查 `:authority` 与 `host` 一致性，通过后再分配 `HeadBuild` 并写入 `push_clean_field`。

## 验收
- `http/srv/tests/unit/head_byte.rs`、`http/srv/tests/unit/h2_head.rs`、`http/srv/tests/unit/http_ows.rs` 与 `http/srv/tests/unit/h3_field.rs` 全部通过；用 `test_alloc::alloc_in` 验证非法 `host`/`:authority` 冲突的 H2/H3 头在 `build_request` 拒绝路径上为 0 次堆分配。
- 执行：
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv`

标签: hio_srv, h2, h3, allocation, performance

## 甄别结论

核对成立：H2 `build_request` 三次遍历，且 `HeadBuild` 分配与字段拷贝发生在 host/:authority 校验之前；H3 同构。

## 完成情况

已修复：H2/H3 在任何 `HeadBuild` 分配之前完成一次校验与容量累计，随后只做一次无过滤拷贝。

改动文件：

- `http/srv/src/h1/mod.rs`：抽出 `head_byte_from_fields(method, target, authority, field_byte)`；`head_byte` 保留（仅供单元测试）并复用它；新增 `HeadBuild::push_clean_field`（不重复 `trim_ows`），与 `push_field` 共用 `push_span`。
- `http/srv/src/h2/head.rs`：`scan_pseudo` 的单次遍历中同时累计 `field_byte`；`validate_request_pseudo` 之后立即做 `host`/`:authority` 校验；通过后才 `HeadBuild::new(head_byte_from_fields(..))`，并对 `&field_li[pseudo_cnt..]` 调用 `push_clean_field`，去掉第二、三轮 `:` 过滤与 `trim_ows`。
- `http/srv/src/h3/head.rs`：先用一轮遍历完成重复/空 `host` 检查、`:authority` 一致性检查与 `field_byte` 累计，再分配并单次 `push_clean_field`；模块注释同步。
- `http/srv/tests/unit/h2_head.rs`：新增 `:authority`/`host` 冲突、缺失 authority 与 host 的 0 次分配测试，以及合法请求仅一次分配。
- `http/srv/tests/unit/h3_head.rs`（新增，`h3/head.rs` 内声明）：`authority` 冲突、重复/空 `host` 均为 0 次分配，合法请求一次分配。

验证：

- `cargo test -p hio_srv --all-features`：全部通过（含 `head_byte`、`h2_head`、`http_ows`、`h3_field`、`h3_head`）。
- `cargo clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无警告。

风险：H2/H3 语法均已在进入本层前拒绝首尾 OWS，`push_clean_field` 不再 `trim_ows` 与容量累计一致；`head_byte` 现仅 `cfg(test)` 编译。
