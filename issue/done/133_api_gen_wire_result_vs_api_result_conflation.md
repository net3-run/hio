# 133 `hio_api_gen` 混淆线级 `core::result::Result` 与框架返回 `hio_api_core::Result`

优先级: P1
批次: R13
前置依赖: 无

## 甄别结论

有效，原 issue 的核心判断成立，但需要修正行号并把修复边界说清：

- `hio_api_core::Result<T, E = ()>` 是 `core::result::Result<T, ApiErr<E>>` 的
  别名；`ApiErr<E>` 没有实现 `icode::Encode` / `icode::Decode`
  （`api/core/src/error.rs:28`，同文件无 `derive`，`api/core/src/tx.rs:187-213`
  的 `reply` / `reply_stream` 只接受 `ApiResult`）。
- `hio_api_gen` 目前把 `hio_api_core::Result`、`std/core/裸 Result` 都解析成
  `TyTarget::Result`，随后在 `rust_type` 中一律渲染为 `hio_api_core::Result`，
  在 `qualify_path_mut` 中又一律渲染为 `::core::result::Result`。
- 现有测试 `result_typed_business_argument_uses_the_framework_result`
  （`api/gen/tests/scan.rs:991`）只做文本断言，没有编译生成的参数结构体，因此
  没暴露 `#[derive(icode::Decode)]` 对 `ApiErr` 的编译失败。
- 该问题只在业务签名使用框架 Result 作入参/`StreamTx` 元素，或让裸线级 Result
  作返回值时触发；普通 `use hio_api_core::Result;` 作返回值的现有用例不受影响。

## 现象
- 位置：`api/gen/src/model.rs:157-176`、`api/gen/src/scan/resolve.rs:134-140`、
  `api/gen/src/scan/resolve.rs:291-301`、`api/gen/src/schema/build.rs:373-385`、
  `api/gen/src/schema/build.rs:578-581`、`api/gen/src/schema/build.rs:801`、
  `api/gen/src/schema/api.rs:578-618`、`api/gen/tests/scan.rs:991-1015`
- 证据：
  - `api/gen/src/scan/resolve.rs:134-140` 把 `hio_api_core::Result` 直接映射为
    `TyTarget::Result`；`map_result_def`（同文件 291-301 行）把扫描到的
    `ext::hio_api_core::Result` 定义也映射为同一个变体。
  - `builtin_kind("Result")`（`scan/file.rs:390-398`）与 `resolve_std` 的
    `std::result::Result` 同样落到 `TyTarget::Result`，三者无法区分。
  - `schema_of_type`（`schema/build.rs:373-385`）把该变体当作线级
    `Schema::Res`，允许一个类型参数；`rust_type`（同文件 578-581 行）渲染为
    `hio_api_core::Result`；`qualify_path_mut`（同文件 801 行）渲染为
    `::core::result::Result`。
  - `parse_ret`（`schema/api.rs:578-618`）只检查 `TyTarget::Result`，因此裸
    `core::result::Result<T, E>` 返回值被放行，生成的 `tx.reply(result)` 与
    `FrameTx::reply` 的参数类型不符。
  - 现有测试只断言 `_a: Result<u32, MyErr>` 文本，没有调用 `cargo build`；把该
    参数结构体放进真实 fixture 会因 `ApiErr<MyErr>: !Decode` 编译失败。
- 影响：
  - 合法的线级 `core::result::Result<T, E>` / `std::result::Result<T, E>` 入参、
    结构体字段或 `StreamTx` 元素被改写成框架 Result，生成代码无法编译。
  - 业务入参误用 `hio_api_core::Result` 未被生成期拒绝，错误推迟到 `rustc`。
  - 裸线级 Result 作返回值会生成与 `FrameTx::reply` 不匹配的调用。

## 目标
- 在 `hio_api_gen` 中严格区分：
  - 线级 `TyTarget::Result`：`core::result::Result` / `std::result::Result` /
    预导入 `Result`，只允许出现在线级位置，必须有两个类型参数。
  - 框架 `TyTarget::ApiResult`：`hio_api_core::Result`，只允许作业务函数返回值，
    支持一个或两个类型参数（缺省 `E = ()`）。
- 合法的线级 Result 生成的 Rust 参数结构体必须能通过 `rustc`；非法混用在生成
  阶段给出带 `文件:行号` 的错误。

## 改法
- `api/gen/src/model.rs`：在 `TyTarget` 新增 `ApiResult`，`Result` 的文档改为
  “线级 `Result<T, E>`”；其余容器变体不动。
- `api/gen/src/scan/resolve.rs`：
  - `resolve_path_body` 中 `hio_api_core::Result`（134-140 行）返回
    `TyTarget::ApiResult`。
  - `map_result_def`（291-301 行）返回 `TyTarget::ApiResult`。
  - `builtin_kind("Result")` 与 `resolve_std` 的 `std::result::Result` 保持
    `TyTarget::Result`。
- `api/gen/src/schema/build.rs`：
  - `schema_of_type` 的 `TyTarget::Result` 分支要求恰好两个类型参数，生成
    `Schema::Res`；`TyTarget::ApiResult` 分支返回
    `GenErr::new("`hio_api_core::Result` is a function return type, not a wire type; use `core::result::Result<T, E>`")`，由调用方补 `文件:行号`。
  - `rust_type` 的 `Result` 分支改为 `import.add("::core::result::Result")`；
    `ApiResult` 分支用 `hio_api_core::Result`（供 `Ext<ApiResult>` 等非线级位置
    渲染）。
  - `qualify_path_mut` 的 `Result` 写 `::core::result::Result`，新增
    `ApiResult` 写 `hio_api_core::Result`。
  - 注意 `expand_alias` 会先对别名体调用 `qualify_path_mut`：本地别名
    `type R<T> = hio_api_core::Result<T>` 必须在展开后仍保留
    `hio_api_core::Result`，否则 `parse_ret` 会把它误判为线级 Result。
- `api/gen/src/schema/api.rs`：
  - `parse_ret` 只接受 `TyTarget::ApiResult`；遇到 `TyTarget::Result` 报错
    “return type must be `hio_api_core::Result<...>`; `core::result::Result` is
    a wire type”，并保留现有 `def.file/def.line`。
  - `ApiResult` 的参数个数允许 1 或 2；0 个仍报 “`Result` needs a success type”。
- 测试：
  - 把 `api/gen/tests/scan.rs:991` 的用例改为 `rejects_framework_result_argument`：
    用 `hio_api_core::Result<u32, MyErr>` 作参数，断言 `generate` 失败且错误指向
    该参数的 `文件:行号`。
  - 新增 `rejects_wire_result_return`：`-> core::result::Result<u32, MyErr>` 必须
    在生成期失败，错误文本包含 `hio_api_core::Result`。
  - 新增 `framework_result_alias_return_is_accepted`：本地
    `type R<T> = hio_api_core::Result<T>;` 作返回值应生成成功，覆盖别名展开路径。
  - 扩展 `api/gen/tests/fixture.rs` 的 route 源码：新增一个
    `core::result::Result<u32, MyErr>` 入参和一个
    `StreamTx<core::result::Result<u32, MyErr>>` 参数，沿用现有
    `cargo build --no-run` 验证生成的 `#[derive(icode::Decode)]` 参数结构体真正
    可编译；同时断言 `route.rs` 中该字段类型为 `::core::result::Result` 而非
    `hio_api_core::Result`。
  - 现有 `use hio_api_core::Result;` 的批量用例必须继续通过，证明框架返回路径
    没有回归。

## 验收
- `cargo +nightly clippy -p hio_api_gen -p hio_api_core --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_api_gen -p hio_api_core`
- `bun --cwd api/js test`
- `api/gen/tests/fixture.rs` 的真实 `cargo build --no-run` 通过；线级
  `core::result::Result` 入参与 `StreamTx` 元素生成的参数结构体可编译。
- 框架 Result 入参与裸线级 Result 返回值均在生成期失败，错误带源码位置；本地
  `hio_api_core::Result` 别名返回值生成成功。

标签: bug, api_gen, schema

## 结论

已在 `a6b5c32` 实现并验证：`TyTarget::ApiResult` 与线级 `Result` 分离；
线级 Result 必须两个参数并渲染为 `::core::result::Result`，框架 Result 只能作
返回值；本地框架 Result 别名展开后仍被接受。`./test.sh -p hio_api_gen
-p hio_api_core` 113 通过，`bun --cwd api/js test` 34 通过，fixture 的真实
`cargo build --no-run` 通过。
