# 131 流式 RPC 等待验证码时取消无法结束迭代

优先级: P1
批次: R13
前置依赖: 无

## 甄别结论
- 成立：`api/js/_.js` 的流式读取循环在首帧 `State.Captcha` 时退出，`finally` 清空并取消 reader；随后直接 `await captchaFn(captcha)`。
- 成立：`onAbort` 只 `ac.abort()` 并在 `reader` 非空时取消 reader，无法结束已经开始的验证码 Promise 等待。
- 成立：取消后如果验证码处理器一直不返回，`next()` 一直挂起；处理器晚返回 token 后还会触发第二次 `fetch`，此时才因 `ac.signal` 抛 `AbortError`。
- 修订：测试应使用可控 Promise，明确“取消后立即结束、晚到 token 不再重试”，不把模拟的 fetch 调用次数当成真实发包次数。

## 目标
- 取消信号立即结束等待中的 `next()` 并抛 `AbortError`。
- 晚到的 token 不触发重试。
- 未取消时带 token 的正常重试保持原语义。

## 改法
- 让 `captchaFn(captcha)` 与 `opts.signal` 的中止通知竞争：新增一个在 abort 时 reject `abortError()` 的辅助 Promise，并在 settled 后移除监听。
- 在 `finally` 解绑本次监听，避免重复取消泄漏监听。
- 开始重试前检查 `ac.signal.aborted`，已取消则直接抛 `AbortError`。
- 保留现有统一 `AbortError` 与“只重试一次”的语义。

## 验收
- 在 `api/js/tests/runtime.test.js` 现有流式验证码用例相邻处，用可控 Promise 挂起验证码；取消后在释放 Promise 前断言 `next()` 抛 `AbortError`，随后返回 token 确认 fetch 仍只调用一次。
- 保留未取消时带 token 的正常重试用例。
- 运行 `bun --cwd api/js test`。

标签: api_js, stream, captcha, cancellation
