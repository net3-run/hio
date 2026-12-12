[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/i18n/zh/README.md)

# hio_api_gen

hio API 技术栈的零宏扫描与代码生成工具。

它读取约定目录下的 Rust 源码，解析公开异步函数可达的全部线格式类型，输出稳定的 Rust 分发器，以及与 Rust icode 字节级一致的浏览器编解码模块。

## 安装

```sh
cargo install --path api/gen
```

## 使用

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

参数：

- `<api_dir>`：包含 `mod.rs` 或 `lib.rs` 的目录，其下每个公开子模块对应一个路由分组。
- `--rs`：输出的 `func.rs`、`mod.rs` 与各路由分发器目录。
- `--js`：输出的编解码模块、常量与 `.d.ts` 声明目录。
- `--runtime`：前端运行时的导入路径，默认 `./_.js`。
- `--icode-pkg`：前端 icode 运行时的包名或源码路径，默认 `@i18n.site/icode`。
- `--bigint-type`：需要映射到 `u64n` 或 `i64n` BigInt 编解码的类型别名，可重复传入或用逗号分隔。

## 扫描约定

路由是 `api_dir` 下的公开子模块，模块内的每个公开 `async fn` 都是一个接口，参数顺序即线格式顺序。路由下嵌套的公开模块仍归入该路由分组。

框架参数不会进入前端签名：

- `&Ctx`。
- `SetCookie` 与 `SetHeader`，出现任一即把接口标记为写响应头。
- `Ext<T>`，从请求上下文提取后以 `Ext(Rc<T>)` 传入。
- `StreamTx<T>`，把接口标记为服务端流式调用，条目类型为 `T`。

其余参数都是业务入参。函数返回 `hio_api_core::Result<T>` 或 `hio_api_core::Result<T, E>`，流式函数返回 `hio_api_core::Result<()>` 或 `hio_api_core::Result<(), E>`。线级的 `Result<T, E>` 入参或流元素必须写明两个类型参数，并渲染为 `core::result::Result`。

生成产物的路径必须为 ASCII。路径按 ASCII 大小写折叠后，与内置文件及彼此查重；非 ASCII 路径或冲突都会在写出任何文件之前中止。

## 稳定函数编号

生成前会读取上一次的 `Func` 枚举。已有变体保留编号，已删除的变体以 `// Variant = Id,` 注释保留，新变体从历史最大编号之后顺延。编号不会改分配给其他函数，灰度升级期间旧客户端仍然兼容。编号只来自输出目录中的 `func.rs`：它缺失而其他生成文件仍在、不可读或不可解析时，生成直接失败而不是重新编号；删除整个输出目录才是显式重编号。

## 入参包装

业务入参统一在一处解码：

- 没有业务入参：请求载荷为空。
- 唯一业务入参是结构体：直接解码该结构体。
- 唯一业务入参是标量、容器、元组或枚举，或存在多个入参：生成隐藏的 `#[derive(icode::Decode)] struct __<Route><Fn>Args`。
- `&str` 保留借用，包装结构体因此带上生命周期；`&[u8]` 以 `Vec<u8>` 存储，调用时再借用。
- 尾部连续的 `Option<T>` 自动附加 `#[icode(default)]`，旧客户端可以省略。

每个路由还会生成实现 `RpcHandler` 的 `Service` 与供 `Router::put` 使用的 `service()` 构造器。

## 类型可达性

扫描器沿入参、返回值、流式条目与业务错误追踪 `mod`、`use` 与 `pub use`，覆盖所在工作区的路径依赖，只生成真正可达的类型。

- 泛型结构体与枚举按具体实参单态化。
- `type` 别名自动展开；`--bigint-type` 指定的别名不生成文件，直接使用 BigInt 编解码。
- 字段上的 `#[icode(skip)]`、`#[icode(default)]` 与字面量 `#[icode(default = ...)]` 会同步进 schema；裸 `#[icode(default)]` 只按能静态复现的 `Default::default()` 推导。
- 容器级与字段级的 `#[icode(...)]` 都严格解析，未知属性与 `default = ...` 一律报错。
- 手写 `Default`、枚举缺少或存在多个 `#[default]`、`Result` 字段、默认值不是字面量、默认字段之后还有未标记默认的字段，或可达类型缺少 `Encode`、`Decode` 派生时，生成失败并给出来源文件与行号。

## 前端产物

前端产物对标 `icode.js`：

- 重复的复合表达式抽取到 `_e.js` 与 `_d.js`，以 `/*#__PURE__*/` 标记；同一命名空间内线格式相同的类型直接重导出第一个编解码器。
- 每个具名类型生成 `<Name>E.js` 与 `<Name>D.js`。
- 结构体字段索引导出为 `export const Name = { field: 0 }`；枚举变体编号同样导出。
- 每个路由生成 `<route>.js`，从 `--runtime` 导入 `req` 与 `stream`，绑定函数编号、入参编码器、结果解码器与错误解码器。
- `ty.d.ts` 声明结构体具名元组、只读索引常量、枚举联合与带载荷变体。
- `///` 注释透传到 JS 与 `.d.ts`，转换为 JSDoc。

## 限制

- `HashMap` 与 `HashSet` 没有 icode 编解码，请改用 `BTreeMap` 与 `BTreeSet`。
- 递归类型会被拒绝，因为生成的 JS 编解码无法表达循环。
- `&[u8]` 入参在包装结构体中按 `Vec<u8>` 解码，调用时再借用，因为 icode 没有借用字节切片的解码器。
- `Cow` 仅支持 `str`；显式生命周期只允许 `'_`，`'static` 与命名生命周期会被拒绝；可变借用入参不支持。
- `cfg` 与 `cfg_attr` 不能门控 API 项、结构体字段与枚举变体；生成器无法在命令行求值目标 feature，会带源码位置报错。
