# 115: `hio_srv` 请求头 `known_field` 中 `"cookie"` 长度误写为 5 导致 O(1) 缓存分支永远不可达

- **状态**: VALID（已在 HEAD 4f9a3a4 复核，未修复）
- **严重级别**: P2（性能退化 / 不可达死分支）
- **审查层级**: R11（`http/srv`）
- **定位**（HEAD 4f9a3a4）:
  - `http/srv/src/h1/scan.rs:71-84`（`known_field`，错误分支在 `:74`）
  - 调用方：`http/srv/src/h1/scan.rs:241`（HTTP/1.1 扫描 field 折叠）、`http/srv/src/h1/mod.rs:141-152`（`RequestHead::header`）与 `http/srv/src/h1/mod.rs:268-272`（HTTP/2 & HTTP/3 `HeadBuild::push_field`）

## 问题描述

`known_field` 按 `name.len()` 分发 7 个已知请求头，填充
`RequestHead.known: [Option<HeaderSpan>; KNOWN_FIELD_CNT]`（`KNOWN_FIELD_CNT = 7`，
槽位常量见 `scan.rs:34-58`）：

```rust
4 if name.eq_ignore_ascii_case(b"host") => (HOST, Known::Host),
5 if name.eq_ignore_ascii_case(b"cookie") => (COOKIE, Known::Other), // 长度错
6 if name.eq_ignore_ascii_case(b"origin") => (ORIGIN, Known::Other),
6 if name.eq_ignore_ascii_case(b"expect") => (EXPECT, Known::Other),
10 if name.eq_ignore_ascii_case(b"connection") => (CONNECTION, Known::Connection),
14 if name.eq_ignore_ascii_case(b"content-length") => (CONTENT_LEN, Known::ContentLen),
17 if name.eq_ignore_ascii_case(b"transfer-encoding") => (TRANSFER_ENCODING, Known::TransferEncoding),
```

`b"cookie"` 实际长度是 6 字节。逐字段核对字节长度（全部逐字节计数）：

| 名称 | 长度 | 分支 |
| --- | --- | --- |
| `host` | 4 | 4 ✓ |
| `cookie` | 6 | 5 ✗ |
| `origin` | 6 | 6 ✓ |
| `expect` | 6 | 6 ✓ |
| `connection` | 10 | 10 ✓ |
| `content-length` | 14 | 14 ✓ |
| `transfer-encoding` | 17 | 17 ✓ |

因此：
1. `5 if ... b"cookie"` 是永久不可达的死分支（只有 `"cooki"` 之类非 token 名才可能进该长度）。
2. HTTP/1.1、HTTP/2、HTTP/3 构造的每个 `RequestHead` 中 `known[COOKIE]` 恒为 `None`，白占一个槽位。
3. 每次 `ctx.header("cookie")`（鉴权/会话中间件热路径）退化到遍历 `field_li` 的 O(N) 扫描，而非 O(1) 槽位读取。

## 唯一最优修复方案

`http/srv/src/h1/scan.rs:74` 的长度常量 `5` 改为 `6`（无兼容层、无额外分支）：

```rust
6 if name.eq_ignore_ascii_case(b"cookie") => (COOKIE, Known::Other),
```

## 测试

新增 `http/srv/tests/unit/known_field.rs`，由 `scan.rs` 以
`#[cfg(test)] #[path = "../../tests/unit/known_field.rs"] mod tests;` 挂载：

- 表驱动覆盖全部 7 个已知字段的 slot 与语义类，每个名字覆盖原样、全大写、首字母大写三种大小写变体；表长度等于 `KNOWN_FIELD_CNT`，新增字段漏登记即编译失败；并断言 7 个 slot 全部可达。
- 断言与已知名同长度但不同名的字节串（`cooki`、`hosts`、`connexion`、`content-lengt` 等）返回 `None`。

## 验收命令

```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target CARGO_INCREMENTAL=0
cargo +nightly test -p hio_srv --lib known_field
cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_srv
```

## 结论（集成合入）

- 判定：**VALID**。`known_field` 的 `cookie` 分支长度由 5 改为 6，`b"cookie"` 现能命中 `COOKIE` slot，此前因长度不匹配被当作未知字段丢弃；同长度异名（`cooki`）仍返回 `None`。`HeadMeta::known` 的索引注释同步改为 `KNOWN_FIELD_CNT`。
- 合入方式：`git cherry-pick -x e146f17`，产生提交 `3077845`，已推送到 `origin/main`。
- 门禁结果：
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings`：通过（exit 0，无告警）。
  - `./test.sh -p hio_srv`：通过，83 个测试全部通过（0 跳过），新增的 `known_field` 表驱动测试计入其中。
- 修正：无，按原方案合入。
