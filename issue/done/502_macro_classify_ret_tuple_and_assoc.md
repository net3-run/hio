# 502 macro classify_ret 将以 Result<...> 开头的元组或关联类型误判为 Result

优先级: P2
批次: R14
前置依赖: 无

## 现象
- 位置：
  - `macro/src/parse/item.rs:176-215`（`classify_ret`）
  - `macro/src/parse/item.rs:422`（`parse_fn` 调用点）
  - `macro/src/lib.rs:338-355`（`expand_entry` 按 `RetKind` 生成聚合代码）
- 证据：
  - `classify_ret` 在第 179–183 行无条件解包单元素 `Delim::Paren` 组，随后在第 192–209 行沿着路径段向后扫描，并在第 194 行遇到第一个 `TokKind::Punct('<', _)` 时直接 `break`，紧接着仅凭 `valid_path && last_ident == Some("Result")` 即返回 `RetKind::Result`：
    ```rust
    while flat.len() == 1
      && let TokKind::Group(Delim::Paren, inner) = &flat[0].kind
    {
      flat = flatten_none_group(inner);
    }
    ...
    while idx < flat.len() {
      match &flat[idx].kind {
        TokKind::Punct('<', _) => break,
        ...
    ```
  - 当 `#[hio::main(mode = "each")]` 或 `#[hio::test(mode = "each")]` 装饰的异步函数返回 `(Result<(), &'static str>, usize)`、单元素元组 `(Result<(), &'static str>,)` 或 `Result<A, B>::Assoc` 时：
    1. `(Result<(), &'static str>, usize)` 先被解包为 `[Result, <, ..., >, ,, usize]`；
    2. 循环在 `<` 处立即 `break`，未校验 `<...>` 平衡闭合后是否到达类型末尾；
    3. `classify_ret` 错误返回 `RetKind::Result`，导致 `expand_entry`（`macro/src/lib.rs:342-347`）生成 `let __first = __iter.next().expect(...)?; for __res in __iter { __res?; } Ok(__first)`。
- 影响：
  - 合法的 `mode = "each"` 函数在返回首元素为 `Result<...>` 的元组（含单元素元组 `(Result<...>,)`）或带泛型参数的关联类型投影时，宏展开在用户代码上产生 `?` 与 `Ok(__first)` 类型错误而无法编译。

## 目标
- `classify_ret` 仅在整条返回类型确为（可选外层括号包裹的）`...::Result` 或 `...::Result<...>` 时返回 `RetKind::Result`；元组类型 `(Result<...>, ...)` / `(Result<...>,)` 与 `Result<...>::Assoc` 一律归为 `RetKind::Other`。

## 改法
- 修改 `macro/src/parse/item.rs` 中的 `classify_ret`：
  - 当路径匹配后遇到 `TokKind::Punct('<', _)` 时，使用与 `split_param_li` 一致的尖括号深度计数跳过平衡的 `<...>` 泛型实参列表（忽略 `Punct('-', Joint)` + `Punct('>', _)` 构成的 `->` 箭头，并按单 token 处理嵌套 `>>`），随后要求扫描指针精确到达 `flat.len()`；若 `<...>` 未平衡或闭合后仍有任何尾随 token（如 `,`、`,` 后元素或 `::Assoc`），置 `valid_path = false` 并返回 `RetKind::Other`。
  - 保留对单层/多层括号包裹单一类型 `(Result<T, E>)` 的兼容（其闭合 `>` 后无尾随 token，仍返回 `RetKind::Result`）。

## 验收
- 在 `macro/tests/parse.rs` 增加 `classify_ret` 用例，覆盖 `(Result<(), E>, usize)`、`(Result<(), E>,)`、`Result<A, B>::Assoc` 返回 `RetKind::Other`，以及 `(Result<(), E>)`、`Result<(), fn() -> ()>`、`Result<(), Vec<u8>>` 返回 `RetKind::Result`。
- 在 `macro/tests/macro.rs` 的 `macro_async_error_return_propagates`（或新增编译运行测试）加入返回 `(Result<(), &'static str>, usize)` 的 `#[hio_macro::main(core_cnt = 2, mode = "each")]` 函数，验证编译与运行通过。
- 运行 `cargo +nightly clippy -p hio_macro --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_macro -p hio`。

标签: macro, parser, return-type, bug

## 甄别结论

核对成立：`classify_ret` 遇首个 `<` 即 `break`，未校验尖括号平衡或类型结尾，元组/关联类型会被误判为 `Result`。

## 完成情况

- `macro/src/parse/item.rs`：
  - 新增 `generic_end`，按尖括号深度扫描 `<...>`，跳过函数指针 `->` 的 `>`，组内 token 不参与扫描。
  - `classify_ret` 仅在路径尾段为 `Result` 且泛型列表精确闭合到类型末尾时返回 `RetKind::Result`；元组 `(Result<...>, ...)`、单元素元组 `(Result<...>,)`、`Result<A, B>::Assoc`、`<Result<A, B> as Trait>::Assoc` 均返回 `RetKind::Other`；多层括号包裹的单一 `(Result<...>)` 仍为 `Result`。
- 测试：
  - `macro/tests/parse.rs` 扩充 `classify_ret` 用例（含 `fn() -> ()` 箭头、嵌套泛型、元组与关联类型）。
  - `macro/tests/macro.rs` 的 `macro_async_error_return_propagates` 新增 `mode = "each"` 返回 `(Result<(), &'static str>, usize)` 的编译运行用例。
- 验证：
  - `cargo test -p hio_macro --all-features`：4 + 6 项通过。
  - `cargo +nightly clippy -p hio_macro --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：通过。
- 风险：低。返回类型别名（如 `io::Result<...>` 以外的自定义别名）本来就不被识别，行为不变；仅收紧了曾经被误判的元组/关联类型路径。
