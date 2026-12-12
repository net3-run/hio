# 141 过程宏解析带非 ASCII 后缀的原始字符串字面量时 split_at 触发 panic
优先级: P2
批次: R14
前置依赖: 无

## 结论（已按 HEAD 0fddbae 复核，有效）
`macro/src/parse/attr.rs` 的 `parse_str_lit`（函数体 61-122 行）在原始字符串分支
（101-116 行）按字节偏移切分尾部并调用 `str::split_at`（107-108 行）。带后缀的字面量
（如 `r#"each"#中`）在属性位置是合法的一个 `Literal` token，`Literal::to_string()`
原样保留后缀，因此过程宏会收到该文本并 panic。

已用真实 rustc 复现（旧代码）：
```
error: custom attribute panicked
  = help: message: end byte index 7 is not a char boundary; it is inside '中' (bytes 6..9 of string)
```
推导：`rest = "#\"each\"#中"`、`hash_cnt = 1`、`body = "each\"#中"`（9 字节）、
`split = 9 - 2 = 7`，落在 `'中'`（字节 6..9）内部。

## 目标
对落入多字节字符内部的切分位置返回 `ParseErr`（编译期 `compile_error!`，带 span），
不再 panic。

## 改法（唯一方案，已实现）
`macro/src/parse/attr.rs:107-115` 用 `split_at_checked` 替代裸 `split_at`：
```rust
      let split = body.len() - (1 + hash_cnt);
      // A literal suffix may put the closing-quote offset inside a multibyte
      // character; reject such tokens instead of panicking on the split.
      if let Some((inner, tail)) = body.split_at_checked(split)
        && tail.starts_with('"')
        && tail[1..].bytes().all(|b| b == b'#')
      {
        return Ok(inner.to_owned());
      }
```
非边界位置自然落到函数末尾的 `ParseErr("expected a UTF-8 string literal")`，保持单一错误出口。

## 回归
`macro/tests/parse.rs` 新增 `parse_raw_str_lit_rejects_suffix_inside_multibyte_char`：
直接构造 `mode = <Lit>` token 列表（真实 proc-macro 路径同样产出 `TokKind::Lit`），
输入 `r#"each"#中` 与 `r"all"中`，断言返回 `Err`、消息含 `string literal`、span 为值 token 起点。
旧代码在该测试中 panic。

## 验收（精确命令）
- `CARGO_TARGET_DIR=/Users/z/rs/io/hio/target cargo +nightly clippy -p hio_macro --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `CARGO_TARGET_DIR=/Users/z/rs/io/hio/target ./test.sh -p hio_macro`

标签: panic, utf8, proc-macro, boundary

## 结论（集成合入）

VALID。修正提交 `38c84f4`（cherry-pick 自 `3e5667f`）。

- `cargo +nightly clippy -p hio_macro --tests --all-targets --all-features -- -D warnings`：通过。
- `./test.sh -p hio_macro`：通过（nextest 9 tests，9 passed，0 skipped）。
- 无额外修正；`split_at_checked` 使非边界后缀落到统一 `ParseErr` 出口，不再 panic。
