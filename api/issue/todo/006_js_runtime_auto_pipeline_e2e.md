# 006 api/js 浏览器运行时与 Rust ⇄ Bun 全链路端到端测试

## 背景

需要实现前端核心运行时 `api/js/_.js`（及其 TypeScript 类型声明 `api/js/_.d.ts`），并与 `hio_api_srv`、`hio_api_core`、`hio_api_gen` 联调跑通 Rust 后端 ⇄ Bun/浏览器客户端全链路端到端集成测试。

## 对标参考

- `/Users/z/rs/io/hio/api/i18n/zh/README.md`
- `/Users/z/i18n/rs/icode.js`
- `/Users/z/i18n/host/hpc/rust/hpc/README.md`（`@3-/ireq` 思路与增强）

## 设计规格

1. 前端运行时 `api/js/_.js` 与 `_.d.ts`：
   - 导出配置与钩子：`setBase(base)`、`setCaptcha(fn)`、`onStatus(code, fn)`、`State` 常量枚举、`req(...)`、`stream(...)`。
   - Redis auto-pipeline 风格按路由自动合批：
     - 按 `route` 维护待发队列 `[id, funcId, encodedArgs, resolve, reject, errDecode]`。
     - 队列长度从 0 变为 1 时通过 `queueMicrotask` 调度 flush（0ms 额外等待，自动合并同一事件循环内的 `Promise.all` 与并发组件挂载）。
     - 队列条目达到 `MAX_BATCH_LEN` 或总编码字节达到 `MAX_BATCH_BYTES` 时立即提前 flush。
   - 显式分帧增量解析器：
     - 基于 `fetch` 返回的 `response.body.getReader()` 实现状态机字节流解析器，能够抗任意 TCP / HTTP chunk 边界切分（单字节拆包、多帧粘包、空载荷帧等）。
     - 每解析完一个完整 `[uvarint call_id][u8 state][uvarint len][payload]` 帧立即按 `call_id` 派发兑现或触发钩子。
   - 验证码不合并弹窗与独立重试：
     - 任一 `call_id` 收到 `State.Captcha` 时，独立调用用户注册的 `setCaptcha(challenge)` 异步函数；多个调用同时触发时各自独立弹窗，互不合并。
     - 拿到 token 后绕过合批队列，单独发起一次 `PUT` 请求，并在 HTTP Header `c` 中携带 base64url（无填充）凭证；网络传输时默认携带 `credentials: 'include'`。
   - 服务端流式推送与取消：
     - `stream(route, funcId, argBytes, itemDec, errDec, opts)` 独立发起 `PUT` 请求并返回 `AsyncIterable<T>`，支持传入 `opts?.signal`（`AbortSignal`），取消时立即中断 `fetch` 并释放阅读器，通知服务端 `StreamTx` 退出，不误伤同批短请求。
   - 强类型错误与状态钩子：
     - `State.Err` 使用对应调用生成的 `errDec` 解码并 `reject`；其它框架状态码（`NeedSignin`、`NoPermission`、`RateLimit` 等）触发对应 `onStatus` 钩子并 `reject`。
2. Rust ⇄ Bun 全链路端到端集成测试：
   - 在集成测试或联合测试套件中自动启动真实 `hio_api_srv` 监听回环端口，调用 `hio-api-gen` 扫描测试 Rust API 模块生成 Rust 分发与 JS/TS 代码，由 `bun test` 启动真实 HTTP 客户端测试全流程：
     - 并发自动合批乱序流式返回；
     - `WritesHead` 屏障：同时发起写 `Set-Cookie` 的登录调用与普通快速调用，验证浏览器收到响应头包含 `Set-Cookie` 且两条结果正常返回；
     - `CookieI` 自动下发与续期、`RealIp` 解析；
     - 多个调用同时触发验证码弹窗，独立先后重试成功；
     - 服务端流式推送逐条实时消费与 `AbortController.abort()` 提前中断服务端生成器；
     - 强类型业务错误解码与 `onStatus` 钩子触发。

## 验收标准

- `bun test` 在 `api/js` 全量通过（包含纯单测拆包/粘包边界与连接真实 `hio_api_srv` 的全链路 e2e 测试）。
- `cargo +nightly fmt --all -- --check`、workspace 全特征 `clippy` 与 `./test.sh` 全量通过。

## 标签

api, js, auto-pipeline, streaming, e2e, bun
