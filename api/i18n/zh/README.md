# hio_api

基于 hio 线程局部异步运行时与 [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) 列式二进制编解码的统一 HTTP（HTTP/1.1、HTTP/2、HTTP/3）、动态证书缓存与流式批处理框架。

RPC 请求统一采用 PUT，输入、输出与业务错误均使用 icode 编码，单个请求支持多路并发调用与服务端流式推送，并通过纯约定零宏扫描自动生成增量枚举与浏览器端调用模块。

## 设计目标

- 统一多协议服务端：默认提供 HTTP/1.1，通过特性按需启用 TLS、HTTP/2 与全自研 QUIC、HTTP/3，对外暴露一致的路由与流式响应抽象。
- 线程局部零锁架构：沿用 hio 每核独占事件循环模型，热路径不引入跨核锁、原子操作与动态分发装箱，中间件链在编译期单态化。
- 分组批处理与多路流式：支持在路由上挂载独立中间件，同一路由的并发调用打包为单次 PUT 发送，服务端并发执行并按完成顺序通过显式分帧流式写回，同时支持单调用服务端持续推送。
- 写头屏障机制：代码生成器在编译期扫描接口签名是否包含 SetCookie 或 SetHeader 并生成 RpcHandler::writes_head，服务端在所有写头调用结束前暂缓刷出响应头，待全部就绪后合并发头并恢复流式输出。
- 单核无锁动态证书缓存：按 SNI 按需加载并合并并发请求，支持通配符共享与过期回调，同一缓存实例分别按 ALPN 输出 TCP 与 QUIC 服务端配置。
- 纯约定零宏代码生成：使用 Rust 语法解析扫描约定目录与公开异步函数，增量维护编号永不复用的函数枚举与分发器，并对标 [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) 生成按需摇树的 JS 模块与完整类型声明。
- 无感自动合批与验证码重试：浏览器运行时按路由执行微任务自动合批，服务端流式调用独立发送且支持取消；触发验证码状态码时不合并弹窗，逐个调用独立重发并由请求头回传凭证。
- 零中断重启与优雅停机：集成 ShutdownFlag 信号停机排空，面向 Linux 提供配合 systemd 的零丢包热重启流程，覆盖 TCP 迁移与基于 DCID 编码的 QUIC 内核路由。

## 模块划分

api 目录只保留上层 RPC 套件：

- api/core（hio_api_core）：基于 icode 的流式批处理内核，定义显式响应分帧、State 状态码、Ctx 请求上下文与属性读取、同批提取器缓存、RpcHandler::writes_head 写头屏障与 StreamTx。
- api/cookie（hio_api_cookie）：设备 Cookie 中间件与 DeviceId 提取器，单个 i Cookie 携带定长标识与签发日。
- api/captcha（hio_api_captcha）：验证码重试凭证提取器，解码 c 头中的无填充 base64url。
- api/gen（hio_api_gen / hio-api-gen）：Rust 语法扫描与代码生成命令行工具，基于 clap_args 解析参数，产出增量稳定 Func 枚举、服务端分发器、前端编解码模块与类型声明。
- api/js：浏览器端运行时 _.js，提供微任务自动合批队列、流式分帧解析、验证码独立重试与状态码钩子。

## 后端人体工学

### 纯约定零宏接口定义

参考 [hpc](https://github.com/i18n-site/hpc) 的目录约定，扫描根目录下的公开子模块即对应路由分组，子模块内的公开异步函数直接暴露为接口，无需在业务函数上标注过程宏。

例如目录映射如下：

- api/mod.rs 中的 pub mod pub_api 暴露为路由模块 gen::pub_api
- api/auth.rs 中的 pub async fn signin 暴露为该分组下的接口

参数按类型在语法解析阶段自动区分：

- 框架原语与句柄，包括 &Ctx、SetCookie、SetHeader 与 StreamTx，不进入前端参数列表。
- 提取器统一通过 Ext 声明，例如 Ext(user): Ext<AuthUser>；业务类型写完整路径，如 Ext<hio_srv_mw::Ip>、Ext<hio_api_cookie::DeviceId>，由服务端上下文自动提取。
- 其余全部参数按声明顺序映射为前端调用入参，整体以 icode 编码传输。

业务函数写法示例：

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// 一元调用：无需自定义错误类型时省略第二个泛型参数
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// 自定义提取器与强类型业务错误
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// 写响应头接口：签名包含 SetCookie 或 SetHeader 时在生成代码的 writes_head 中标记为 true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // 返回验证码状态码并附带可选 challenge 载荷
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // 业务错误通过 ? 自动转换为强类型错误帧
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// 服务端流式推送：通过 StreamTx 持续发送条目
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // 客户端断开时 send 返回错误，立即退出并释放上游任务
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### 提取器与同批次缓存

同一批并发调用共享请求上下文 Ctx，自定义提取器实现 Extract 后，在同一批次内按 TypeId 缓存于线程局部上下文中，避免多个并发子调用重复查询登录态或数据库。

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // 直接以框架状态码中止当前子调用
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### 写头屏障与并发执行

HTTP 响应头必须在首个响应体分块之前发出，否则服务端无法再下发 Set-Cookie。

代码生成器根据业务函数签名生成 RpcHandler::writes_head(&self, func_id: u32) -> bool，服务端按批次内是否包含写头调用切换输出模式：

- 普通批次不含写头接口时，外层中间件写完头后立即刷出 HTTP 响应头，子调用并发执行并按完成顺序写回帧。
- 批次包含写头接口时，所有子调用仍同时并发启动，但在所有写头接口全部结束前暂缓刷出 HTTP 响应头；先完成的普通调用帧暂存内存缓冲，最后一个写头接口完成或提前退出时合并响应头并立即发头，随后排空缓冲并恢复直通流式输出。

### 路由、中间件与启动

路由采用链式泛型装配，支持普通 HTTP 路由与分组批处理路由共存；所有路由与中间件均在编译期单态化组合，无动态分发开销。层按注册顺序从内向外包裹，后注册的层位于外层并最先收到请求。

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // 公开分组：挂载设备标识 Cookie 中间件
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // 鉴权分组：可按需挂接独立中间件后再并入主路由
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // 普通 HTTP 路由
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // 公共外层中间件
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // 设备 Cookie 跨域需要显式开启凭据
        .with_credential(true)
        // 验证码重试头需要显式放行
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

底层 hio_srv::Server 提供驱动显式入口 Server::on(core, addr) 与 Server::with_listener(listener)；启用 h3 特性时，可通过 with_alt_svc 与 serve_h3(app, h3_cfg) 在同端口同时服务 HTTP/1.1、HTTP/2 与 HTTP/3，共享同一套路由、中间件与停机标志。

### 中间件与请求工具

参考 [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) 与 [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) 提炼为线程局部中间件与提取器。设备 Cookie 由 `hio_api_cookie` 提供，通用 HTTP 中间件由 `hio_srv_mw` 提供，验证码凭证由 `hio_api_captcha` 提供：

- CookieI：只使用一个 i Cookie，值为十六字节设备标识加定长四字符的签发日；缺失或非法时生成随机字节并编码为 base64url 下发，属性为 HttpOnly、Secure、Path=/、Partitioned，有效期设为四百天上限。
- 自动续期：签发日超过默认约十二天的续期间隔，或位于未来时，重发同一个 i 并更新签发日；间隔内的请求不写响应头。边缘代理取前 22 个字符作为稳定路由键。
- 域名策略：默认使用 CookieDomain::AUTO_TLD 根据请求 Host 提取末尾主域标签（可通过 with_tld_level 调整标签数），也支持 CookieDomain::fixed 指定固定域名或 CookieDomain::HOST_ONLY 仅作用于当前 Host。
- RealIp：默认不信任代理请求头，调用 .trusted() 后按 CF-Connecting-IP、X-Real-IP、X-Forwarded-For 的优先顺序解析客户端真实地址，未命中或未启用信任时回退到连接对端地址。
- CaptchaToken：读取重试请求头 c 中的 base64url 验证码凭证并注入上下文，供接口核验。
- Cors：支持 CorsOrigin::Any、CorsOrigin::Echo 与 CorsOrigin::Fixed，自动拦截 OPTIONS 预检返回 204；默认只允许 content-type，验证码头通过 allow_header(hio_api_captcha::CAPTCHA_HEADER) 追加。
- BodyLimit：在中间件阶段校验请求体字节长度上限，超出时返回 413 Payload Too Large。
- TraceLog：在启用对应 Info 日志目标时记录每次请求的方法、路径、状态码、对端地址与微秒耗时。

## 线协议与状态码

### 请求与响应分帧

请求方法固定为 PUT，请求体为单个 icode 编码的 CallLi：

- id_li：调用序号列表，同一批次内序号互不重复
- func_li：函数枚举编号列表
- arg_li：对应入参的 icode 编码字节列表

响应返回 HTTP 200，在 HTTP/1.1 Transfer-Encoding: chunked 或 HTTP/2、HTTP/3 的 DATA 流内部使用显式长度分帧，解析独立于传输层切包边界：

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

同一批次内不同 call_id 按实际完成顺序写回；服务端流式接口会对同一 call_id 连续发出多帧 StreamItem，最后发送 StreamEnd 或错误帧。当 call_id 为 0 时，表示整批解码失败、数量或体积超限等批次级框架错误。

### 状态码定义

底层采用 u8 表示单条调用状态，框架保留以下语义：

- Ok：一元调用成功，载荷为返回值的 icode 字节
- StreamItem：流式推送单条数据，载荷为条目类型的 icode 字节
- StreamEnd：流式推送正常结束，载荷为空
- Err：业务层返回错误，载荷为接口错误类型的 icode 字节
- Captcha：需要人机验证，载荷为可选验证码挑战数据
- NeedSignin：未登录或登录态失效
- NoPermission：权限不足
- RateLimit：触发限流
- MissFunc：函数编号不存在或已下线
- ArgsInvalid：请求体、入参或验证码请求头解码失败
- BatchLimit：单批调用数量或载荷体积超出上限
- Internal：服务端未预期内部错误
- MiddlewareErr：中间件拒绝或执行失败

### 验证码重试机制

多个并发子调用同时触发 Captcha 时，前端不合并验证码弹窗，而是按每个 call_id 独立触发用户注册的异步验证码函数，获取凭证后单独重发一次 PUT 请求，并通过 HTTP 请求头 c 携带 base64url 凭证直达服务端。

## 代码生成与增量演进

### 扫描与命令参数

命令行工具基于 clap_args 解析参数，扫描指定源码目录下的公开模块与函数：

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- 位置参数：Rust API 源码目录路径（包含 mod.rs 或 lib.rs）
- --rs：生成的 Rust 枚举、路由绑定与分发器输出目录
- --js：生成的前端编解码、接口函数与类型声明输出目录
- --runtime：生成代码中导入前端运行时的路径，默认为 ./_.js
- --icode-pkg：生成代码中导入 icode 基础运行时包名，默认为 @i18n.site/icode
- --bigint-type：将指定的类型别名映射为 BigInt 编解码（u64n 或 i64n），支持逗号分隔或重复传入

### 增量稳定枚举与入参结构生成

每次扫描都会先读取已有的生成文件，按函数全名对齐原有编号；新增函数顺延分配编号，已删除的函数以注释保留编号占位永不复用，若日后恢复同名函数则继续沿用原编号，确保灰度发布与热重启期间前后版本协议兼容：

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

对于业务函数除框架参数之外的入参，按以下规则自动处理：

- 零个业务参数时直接发送空载荷，不额外生成结构体。
- 唯一业务参数本身已是自定义结构体时直接复用该结构体。
- 单个标量、容器或枚举入参，以及多参数函数，均自动在生成文件中合成隐藏的入参结构体，从而携带 icode 元数据尾注，方便日后在尾部追加可选参数而不破坏旧客户端兼容。
- 业务函数若以 &str 或 &[u8] 接收参数，生成的入参结构体自动携带生命周期参数并从请求缓冲零拷贝借用解码；尾部连续的 Option 参数自动附加 icode 默认值标记。

### 类型可达性追踪与校验

扫描器从各路由暴露的接口根类型出发，沿入参、返回值、StreamTx 条目与业务错误向下追踪跨模块与工作区引用的自定义结构体、枚举与类型别名：

- 仅生成接口实际可达的类型，内部私有数据结构不会暴露给前端。
- 泛型结构体按接口实参单态化展开；type 别名自动穿透映射。
- 同步字段上的 skip 与常量 default 属性；若默认值包含无法在静态端求值的复杂表达式则在扫描期报错。
- 针对需要完整六十四位精度的整数类型，支持通过 --bigint-type 将指定别名映射为 BigInt 编解码，避免浏览器双精度浮点精度丢失。
- 若可达的自定义类型缺少 icode 的 Encode 或 Decode 派生，扫描阶段直接定位文件路径并报错。

### JS 产物结构与注释透传

参考 [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) 的静态编译风格，由纯 Rust 实现前端代码生成，无需宿主 Node 或 Bun 运行时依赖：

- 结构体与元组沿用紧凑位置数组表达，在编译期将重复使用的原生组合子抽取至共享的 _e.js 与 _d.js，同线签名类型自动重导出复用，配合打包器按需摇树。
- 为结构体同步生成字段索引常量对象，既支持数组解构，也支持通过索引常量按名称访问字段而保持零对象包装开销。
- 无载荷枚举生成具名整数常量对象，带载荷枚举生成可辨识元组联合，业务错误枚举与结构体自动绑定到对应调用的错误解码器。
- 每个接口文件从 ./_.js 导入基础调用原语，自动绑定函数编号、入参编码器、出参解码器与错误解码器。
- 同步产出完整 .d.ts 声明文件，利用 TypeScript 具名元组保留所有字段名、字段索引常量类型与枚举变体定义。
- 提取 Rust 源码中的文档注释，自动透传到生成的 .js 与 .d.ts 中的函数、参数、结构体、字段与枚举变体上。

## 前端人体工学

### 运行时配置

前端运行时 ./_.js 导出 State、StatusError 与以下环境配置钩子：

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// 设置接口基地址或路由前缀
setBase('/api')

// 可选：调整合批上限（默认单批最多六十四条、二百五十六 KiB）
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// 注册异步验证码弹窗逻辑，每次触发单独调用，互不合并
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// 注册全局状态码钩子，返回值可用于取消订阅
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### 业务调用与自动合批

生成的前端函数与普通异步函数一致，运行时按路由维护待发队列，并支持通过末位可选参数传入 signal 与 headers：

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// 同一事件循环内发往同路由的调用通过微任务自动合并为单次 PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// 可通过解构或结构体索引常量访问字段，无额外包装对象
const [uid, name] = user
console.log(uid, name, user[User.name])

// 强类型业务错误自动解码后抛出
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('密码错误')
  }
}

// 服务端流式推送返回 AsyncIterable，支持 AbortSignal 主动中断
const ac = new AbortController()
for await (const chunk of complete('你好', { signal: ac.signal })) {
  processChunk(chunk)
}
```

合批与直发规则：

- 同一路由的一元调用入队并在首个条目加入时调度微任务统一冲刷；当队列条目数或编码字节数达到上限时立即提前发送。
- 携带验证码请求头 c 的重试调用、超出单批字节阈值的超大载荷以及服务端流式调用自动绕过合批队列，独立发起 PUT 请求，避免前端取消流式请求时误断同批短调用。

## 动态证书缓存

针对多域名 TLS 与 QUIC 场景，提供证书加载契约与单核无锁缓存：

- 解耦存储适配：hio_cert_trait::CertLoader 不要求 Send 约束，底层可直接持有线程局部连接池；load 接收可选 SNI（无 SNI 时可返回 CertScope::Default），并支持 Exact 与 Wildcard 范围。
- 并发合并与淘汰：hio_cert::CertStore 按单核 Rc 共享，并发到来的同域名冷加载合并为一次回源并受超时控制；支持 S3-FIFO 与 LRU 淘汰策略、空结果与错误负缓存以及后台定时清理。
- 过期安全删除：检测到证书过期时向 CertLoader::remove 传入包含叶证书 SHA-256 指纹的 ExpiredCert，避免并发续签场景下误删新证书。
- 跨协议复用：同一 CertStore 通过 resolve_tcp 与 resolve_quic 分别按配置好的 ALPN 列表生成并缓存 TCP 与 QUIC 服务端配置，并实现 SniResolve 接口直接对接 TLS 握手。

## 优雅关闭与零中断重启

### 停机信号与连接排空

服务端通过 hio_signal::ShutdownFlag（Server::with_shutdown_flag 或门面 Server::with_ctrl_c）监听中断与终止信号：

- 收到信号后立即停止接入新连接，唤醒空闲长连接并关闭；同时向活跃 HTTP/2 与 HTTP/3 连接发送 GOAWAY 帧通知客户端迁移。
- 等待在途请求与活跃流在 drain_timeout 窗口内自然完成，超时后有序回收剩余连接并退出进程。

### Linux 热重启与 systemd 配合

面向 Linux 每核独立事件循环架构，由 hio_restart 与 hio_quic_dcid 协同实现零丢包热重启：

- 内核分流与 TCP 迁移：各工作核通过 SO_REUSEPORT 监听端口，Linux 下由 KernelRouter 创建共享映射表并挂载 BpfProg（BPF_PROG_TYPE_SK_REUSEPORT）；新实例就绪后切换 active_gen 代次使新连接进入新进程，配合 net.ipv4.tcp_migrate_req 迁移尚未被 accept 取出的握手连接。
- 基于 DCID 的 QUIC 路由：QUIC 服务端将魔数版本、代次编号与工作核号编码进目标连接标识符 DcidRoute 中；升级窗口内，eBPF 程序将长头握手包投递给新代次，将携带旧代次的短头数据包投递回旧进程对应核，旧进程配合下发 HTTP/3 GOAWAY 引导客户端迁移。
- systemd 协同流程：服务单元采用 Type=notify 模式，由 SdNotify 向 systemd 上报 Ready、Reloading 与 Stopping 状态，并通过 Unix 域套接字交接 BPF 映射表文件描述符后再通知旧实例排空。
- 开发机与受限环境回退：在 macOS 或缺少 CAP_BPF / CAP_NET_ADMIN 权限的环境，自动降级为经由 Unix 域套接字 SCM_RIGHTS（handoff_listener）交接监听文件描述符，并结合 GOAWAY 完成连接排空。
