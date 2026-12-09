# 003 hio_api_core 基于 icode 的流式批处理 RPC 内核

## 背景

在 `hio_api_srv` 之上构建定制化的 `PUT + icode` API 框架内核（`api/core`，crate 名 `hio_api_core`）：支持单次 HTTP PUT 请求中并发执行多个 RPC 调用，按完成顺序乱序流式返回，并支持单调用服务端持续推送（Server Streaming）以及写响应头屏障。

## 对标参考

- `/Users/z/i18n/host/hpc/rust/hpc`（`Hpc` trait、批量调度与运行日志）
- `/Users/z/i18n/host/hpc/rust/ctx_`（`Ctx` 请求上下文与按 `TypeId` 缓存提取器）
- `/Users/z/i18n/host/hpc/rust/ih`（状态码与错误载体）
- `/Users/z/i18n/rs/icode`（列式编解码与零拷贝借用解码）

## 设计规格

1. Workspace 接入：
   - 新建 `/Users/z/rs/io/hio/api/core`，加入根目录 `Cargo.toml` members，配置 `[lints] workspace = true`；`icode`（先检查 crates.io `0.1.0` 与 `/Users/z/i18n/rs/icode` 一致性）与其它依赖通过 `cargo add` 添加。
   - 严格遵守单核无锁原则与 `clippy.toml` 约束，禁止 `Arc`/`Mutex`/`Atomic*`/`std::collections::HashMap`。
2. 线协议与状态码：
   - 请求体解码 `CallLi`（`icode::Decode`）：`id_li: Vec<u32>`、`func_li: Vec<u32>`、`arg_li: Vec<Vec<u8>>`（校验三者长度一致且 `<= BATCH_LIMIT` 与体积上限）。
   - 响应流在 HTTP chunked / DATA 字节流内部采用显式帧格式：`[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]`（其中 `uvarint` 采用紧凑 LEB128 编码，边界溢出严格校验返回协议错误）。
   - `State` (`#[repr(u8)]`) 定义：`Ok = 0`、`StreamItem = 1`、`StreamEnd = 2`、`Err = 3`、`Captcha = 10`、`NeedSignin = 11`、`NoPermission = 12`、`RateLimit = 13`、`MissFunc = 100`、`ArgsInvalid = 101`、`BatchLimit = 102`、`Internal = 103`、`MiddlewareErr = 104`。
3. 错误模型与人体工学：
   - 定义 `Result<T, E = ()> = std::result::Result<T, ApiErr<E>>`。
   - `ApiErr<E>` 分为框架状态码变体（`Status(State, Vec<u8>)`）与强类型业务错误变体（`Biz(E)`）；为泛型 `E` 实现 `From<E> for ApiErr<E>` 与 `From<State> for ApiErr<E>`，支持业务代码直接用 `?` 透传业务错误或返回 `State::Captcha.with(&challenge)`、`State::NeedSignin.into()`。
4. 单核请求上下文与提取器：
   - `Ctx` 持有请求头、对端 IP、响应头写集合（单核 `RefCell`）以及基于 `ihash::HashMap<TypeId, Rc<dyn Any>>`（或类型擦除单核槽位，注意禁止公共 `dyn` 热路径但类型擦除提取缓存容器本身无跨核同步开销，按 `skill/rust.md` 评估最简安全存储）的按批次缓存。
   - 定义 `Extract` trait（`fn from_ctx(ctx: &Ctx) -> impl Future<Output = Result<Self>>`）与包装类型 `Ext<T>`，同一批次并发多个子调用提取同一 `T` 时仅计算一次（使用单核 async once 槽位避免并发重入重复执行）。
5. 编译期写头屏障（`WritesHead`）与并发调度：
   - 服务端生成的每个路由服务提供 `fn writes_head(func_id: u32) -> bool` 与 `fn call(&self, ctx: Rc<Ctx>, func_id: u32, call_id: u32, arg: Vec<u8>, tx: FrameTx) -> ...`。
   - 收到 `CallLi` 后单次遍历统计匹配 `writes_head(func_id) == true` 的子调用数量 `pending_head_cnt`。
   - 所有子调用通过 `hio_exec::spawn_local` 在当前核并发启动，结果帧通过 `hio_chan` 回传至响应写出协程：
     - `pending_head_cnt == 0`：立即刷出 HTTP 响应头，随后每到达一帧直接写回底层 `ChunkTx`。
     - `pending_head_cnt > 0`：未刷头前到来的普通调用帧暂存本地 `Vec<Frame>`；每当一个写头调用结束（无论是成功、错误还是状态码），`pending_head_cnt -= 1`；归零瞬间合并 `Ctx` 中的响应头刷出 HTTP 头，立刻按序排空暂存帧并切换为直通流式写入。
   - 提供 `StreamTx<T: icode::Encode>`：业务调用 `tx.send(&item).await` 发送 `State::StreamItem` 帧；当客户端关闭连接导致底层写入失败时，广播取消信号使 `tx.send` 立即返回 `Err(StreamClosed)` 终止业务流。

## 验收标准

- `cargo +nightly fmt --all -- --check` 与 workspace 全特征 `clippy` 通过。
- `tests/` 端到端单核测试覆盖：
  1. 多调用并发乱序返回（慢调用先启动、快调用先收到帧，验证耗时等于最慢调用而非串行之和）；
  2. `WritesHead` 写头屏障（批内同时存在慢速写 Cookie 调用与快速普通调用，验证普通调用结果暂存并在写头调用完成写入 `Set-Cookie` 后同一时间随响应头一起发出）；
  3. `StreamTx<T>` 多条流式输出与客户端中途断开连接后 `tx.send` 报错退出；
  4. `Ext<T>` 同批次并发去重缓存（同一批 3 个子调用同时提取仅触发 1 次 `from_ctx`）；
  5. `ApiErr<E>` 业务错误编码解码往返与协议异常状态（`MissFunc`、`ArgsInvalid`、`BatchLimit`）。
- `./test.sh -p hio_api_core` 通过。

## 标签

api, core, icode, rpc, streaming, writes-head, extractor
