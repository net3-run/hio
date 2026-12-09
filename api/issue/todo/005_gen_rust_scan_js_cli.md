# 005 hio_api_gen 纯约定零宏扫描与代码生成 CLI

## 背景

需要新建 `/Users/z/rs/io/hio/api/gen`（crate 名 `hio_api_gen`，二进制 `hio-api-gen`），用纯 Rust 实现对服务端业务模块的零宏 AST 扫描，增量生成 Rust 稳定枚举与分发胶水，以及完整对标 `icode.js` 的前端 JS 编解码、接口调用、结构体索引常量与 `.d.ts` 类型声明。

## 对标参考

- `/Users/z/i18n/rs/icode.js`（`const.js`、`gen.js`、`encode.js`、`decode.js`：组合子抽取 `_e.js`/`_d.js`、同线签名去重、位置数组与 `def`）
- `/Users/z/i18n/host/hpc/coffee/rust2proto`（零宏目录扫描与模块路由映射思路）

## 设计规格

1. Workspace 与 CLI 参数：
   - 新建 `/Users/z/rs/io/hio/api/gen`，加入根目录 `Cargo.toml` members，配置 `[lints] workspace = true`；命令行使用 `clap_args`，AST 解析使用 `syn`，哈希表使用 `ihash`。
   - 遵循 `clippy.toml`：CLI 输出使用 `std::io::Write` 写入 `stdout().lock()` / `stderr().lock()`（避免触发 `println!`/`eprintln!` 禁用规则），严禁 `#[allow]`。
   - 支持 CLI 参数：
     - `<api_dir>`：待扫描 Rust API 根目录
     - `--rs <out_dir>`：生成的 Rust `mod.rs` / 分组模块路径
     - `--js <out_dir>`：生成的 JS 与 `.d.ts` 输出目录
     - `--runtime <path>`：前端运行时导入路径（默认 `./_.js`）
     - `--icode-pkg <pkg>`：前端 `icode` 包名（默认 `@i18n.site/icode`）
     - `--bigint-type <name_li>`：可选指定映射到 `u64n`/`i64n` 的自定义类型别名列表
2. 纯约定零宏 Rust 扫描器：
   - 递归解析 `<api_dir>` 中的 `mod.rs`/`lib.rs` 及其公开子模块 `pub mod <route>`，模块名即路由分组名，组内所有 `pub async fn` 自动注册为 API。
   - 按参数类型自动区分：框架参数（`&Ctx`、`Ctx`、`Ip`、`DeviceId`、`SetCookie`、`SetHeader`、`CaptchaToken`、`StreamTx<T>` 以及 `Ext<T>`）不暴露到前端签名；其余参数为业务入参。
   - 编译期 `SETS_HEAD` 推导：若函数签名包含 `SetCookie` 或 `SetHeader`（或显式标记），生成路由分发元数据自动将其 `writes_head` 设为 `true`。
3. 跨模块可达性追踪与校验：
   - 从所有暴露 API 的入参、返回值、`StreamTx<Item>`、错误 `E` 出发，追踪跨模块及同 workspace crate 内引用的 `struct` / `enum` / `type` 别名，仅生成可达类型。
   - 支持泛型 `struct`/`enum` 按具体实参单态化生成独立 schema，支持 `type` 别名展开；正确处理同名类型跨模块路径消歧。
   - 同步字段上的 `#[icode(skip)]`、`#[icode(default)]` 与字面量默认值 `#[icode(default = ...)]`；对不可静态求值的复杂默认表达式或可达类型缺失 `#[derive(Encode/Decode)]` 在扫描期直接报出文件路径与行号。
4. 增量稳定 `Func` 枚举与隐藏 `__Args<'a>` 生成：
   - 生成文件顶部标注 `// DON'T EDIT , GEN BY hio_api_gen`。
   - 每次生成先读取旧 Rust 生成文件中已有 `#[repr(u32)] pub enum Func`：已有函数保留原 ID，新增函数从历史最大 ID（含已注释项）+ 1 顺延，已删除函数以 `// VariantName = ID,` 注释保留占位永不复用。
   - 入参包装规则：
     - 0 个业务参数：空载荷，不生成入参结构体；
     - 唯一业务参数本身是自定义 `struct`：直接复用该 `struct`；
     - 唯一业务参数为标量/容器/枚举/元组，或参数个数 `>= 2`：自动生成隐藏的 `#[derive(icode::Decode)] struct __<Route><Fn>Args<'a>`，函数接收 `&str` / `&[u8]` 时保留借用切片实现零拷贝解码，尾部连续 `Option<T>` 自动附加 `#[icode(default)]`。
   - 为每个路由分组生成零开销 `match` 分发器与 `pub fn service() -> ...` 构造器。
5. JS / `.d.ts` 代码生成与注释透传（纯 Rust 实现）：
   - 移植 `icode.js/src/gen.js` 的核心算法：生成共有原生组合子库 `_e.js` / `_d.js`，同线签名类型自动重导出复用。
   - 结构体生成位置数组编解码，并同步生成字段索引常量对象（如 `export const User = { id: 0, name: 1 }`）；无载荷枚举生成具名整数常量（`export const SigninErr = { BadPassword: 0, Locked: 1 }`）；带载荷枚举生成可辨识元组联合。
   - 每个路由分组生成对应 `.js` 文件，从 `--runtime`（默认 `./_.js`）导入 `req` / `stream`，绑定 `func_id`、入参编码器、出参解码器与错误解码器；流式接口（含 `StreamTx<T>`）自动生成调用 `stream(...)` 的导出函数，支持可选 `{ signal }` 参数。
   - 同步生成完整 `.d.ts` 文件，使用 TS 具名元组保留字段名、索引常量类型与强类型返回值/流式返回类型。
   - 完整提取 Rust 源码 `///` 文档注释（函数、结构体、字段、枚举及变体），自动转换为 JSDoc / TSDoc 注释写入生成的 `.js` 与 `.d.ts`。

## 验收标准

- `cargo +nightly fmt --all -- --check` 与 workspace 全特征 `clippy` 通过。
- `tests/` 完整测试集覆盖：
  - 零参 / 单自定义 struct / 单标量 / 多参数（含 `&str`、`&[u8]` 与尾部 `Option`）入参结构生成；
  - 增量运行稳定性测试（新增、重命名、删除函数后旧 ID 不变、已删变体保留注释占位、ID 永不复用）；
  - 跨模块类型引用、泛型单态化、`#[icode(skip)]` / `#[icode(default)]`、漏派 `Encode`/`Decode` 报错测试；
  - 用 `bun` 执行生成的 JS 编解码模块，验证与 Rust `icode` 字节级双向互通、结构体字段索引常量正确性、`tsc --noEmit` 对 `.d.ts` 类型校验通过、以及源码文档注释透传检查。
- `./test.sh -p hio_api_gen` 通过。

## 标签

api, gen, cli, syn, clap_args, icode, codegen, typescript
