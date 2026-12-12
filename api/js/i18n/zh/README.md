[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/js/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/js/i18n/zh/README.md)

# hio_api

hio 批处理 RPC 协议的浏览器运行时。

生成器按路由产出调用模块，导出的函数与普通异步函数用法一致。运行时在同一个微任务内合并发往同一路由的调用，以单次 PUT 发送，并解析显式分帧的响应流。流式调用返回异步可迭代对象，验证码帧则为每个调用独立弹出一次验证。

## 使用

```js
import { onStatus, setBase, setCaptcha, State } from './_.js'

// 设置接口基地址或路由前缀
setBase('/api')

// 注册异步验证码弹窗，每次触发单独调用
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// 监听登录态失效等框架状态
onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

生成的模块已绑定函数编号与编解码器，业务代码不接触线协议。

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// 同一事件循环内发往同一路由的调用合并为一次 PUT
const [user, userProfile] = await Promise.all([info(1), profile()])
const [id, name] = user
console.log(id, name, user[User.name])

// 强类型业务错误解码后原样抛出
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('密码错误')
  }
}

// 流式调用返回异步可迭代对象，支持中断信号
const ac = new AbortController()
for await (const item of complete('你好', { signal: ac.signal })) {
  handle(item)
}
```

## 自动合批

运行时按路由维护待发队列。队列首个调用通过 `queueMicrotask` 调度冲刷，同一轮事件循环内的调用不会增加额外等待。队列达到 `MAX_BATCH_LEN` 条或参数总字节达到 `MAX_BATCH_BYTES` 时立即发送。

单条参数达到 `MAX_BATCH_BYTES` 时绕过队列单独发送。尚未发送的调用被中断时直接从队列移除。已发送的调用被中断时，该调用从批次移除，只拒绝它自己；同批仍有存活调用时共享请求继续，已无存活调用时运行时提前关闭该共享请求。

`setBatchCfg` 可调整两个阈值，当前值通过 `MAX_BATCH_LEN` 与 `MAX_BATCH_BYTES` 导出。

## 验证码

收到验证码状态帧时，该调用脱离批次，以挑战载荷调用已注册的验证码函数。多个调用同时触发时各自弹窗，互不合并。

验证码函数返回后，运行时单独重发该调用，并把凭证放入请求头 `c`。原始字节编码为无填充 base64url，字符串去除末尾填充后使用。请求默认携带 `credentials: 'include'`。未注册验证码函数时，验证码状态交给状态钩子，调用以 `StatusError` 拒绝。

## 流式推送

`stream` 绕过合批队列单独发送，并返回异步可迭代对象。`StreamItem` 帧到达后立即解码并产出，`StreamEnd` 正常结束，业务错误帧抛出解码后的值。

传入 `opts.signal` 可以中断请求，提前离开循环会取消阅读器。两种方式都会关闭连接，服务端生成器在下一次发送时即可发现并停止。

## 状态与错误

业务错误帧由生成的错误解码器还原并原样抛出，因此可以直接判断 `err === SigninErr.BadPassword`。

其余框架状态以 `StatusError` 拒绝，其中带有 `state` 与原始 `payload` 字节，并触发对应状态注册的钩子。HTTP 失败、帧格式非法或响应流在全部调用结束前中断时，未决调用统一拒绝。

## 接口

- `State`：线协议状态值。
- `StatusError`：携带 `state` 与 `payload` 的框架状态错误。
- `setBase`：设置基地址或路径前缀。
- `setCaptcha`：注册或清除验证码处理函数。
- `onStatus`：注册或清除某个状态的钩子，返回取消函数。
- `setBatchCfg`：调整合批数量与字节阈值。
- `MAX_BATCH_LEN`、`MAX_BATCH_BYTES`：当前合批阈值。
- `req`：调用单个函数并返回解码结果。
- `stream`：发起流式调用并返回异步可迭代对象。
