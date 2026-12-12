[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/js/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/js/i18n/zh/README.md)

# hio_api

Browser runtime of the hio batched RPC protocol.

The generator emits one module per route; each exported function looks like an ordinary async function. The runtime merges calls to the same route that carry the same transport headers inside one microtask, sends them as a single `PUT`, and decodes the explicitly framed response stream. A streaming call returns an async iterable, and a captcha frame opens one verification prompt per call.

- [Usage](#usage)
- [Batching](#batching)
- [Captcha](#captcha)
- [Streaming](#streaming)
- [Statuses and errors](#statuses-and-errors)
- [Interface](#interface)

## Usage

```js
import { onStatus, setBase, setCaptcha, State } from './_.js'

// Set a base URL or path prefix for every route
setBase('/api')

// Register the asynchronous captcha prompt; each call gets its own prompt
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// React to framework statuses such as an expired session
onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

Generated modules bind the function id and the codecs, so business code never touches the wire format.

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Calls to one route with the same transport headers in the same turn share one PUT
const [user, userProfile] = await Promise.all([info(1), profile()])
const [id, name] = user
console.log(id, name, user[User.name])

// A typed business error is decoded and thrown as its own value
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('wrong password')
  }
}

// Streaming returns an async iterable and accepts an AbortSignal
const ac = new AbortController()
for await (const item of complete('hello', { signal: ac.signal })) {
  handle(item)
}
```

## Batching

The runtime keeps one pending queue per route and transport header set. The first call of a queue schedules a flush through `queueMicrotask`, so calls started in the same turn add no extra delay. A queue flushes at once when it reaches `MAX_BATCH_LEN` entries or `MAX_BATCH_BYTES` encoded argument bytes.

Calls that pass different `opts.headers` never share a queue, so one call's headers can never leak into another. Header names and values are normalized before comparison, so calls whose headers differ only in case or order still merge.

A single argument at or above `MAX_BATCH_BYTES` bypasses the queue and is sent alone. An aborted queued call leaves the queue. Aborting a sent call removes it from its batch and rejects only that caller; the shared request is closed once no live caller remains in the batch.

`setBatchCfg` changes both thresholds, and the current values are exported as `MAX_BATCH_LEN` and `MAX_BATCH_BYTES`.

## Captcha

When a frame carries the captcha status, that call leaves the batch and invokes the registered captcha handler with the challenge payload. Concurrent captcha frames produce independent prompts; none is merged.

After the handler returns, the runtime sends the call again alone, with the token in the `c` request header. Raw bytes become unpadded base64url, and a string loses its trailing padding. Requests carry `credentials: 'include'` by default. Without a registered handler, the captcha status reaches the status hook and the call rejects with `StatusError`.

## Streaming

`stream` sends one call outside the batch queue and returns an async iterable. `StreamItem` frames are decoded and yielded as they arrive. `StreamEnd` ends the iteration, and a business error frame throws its decoded value.

`opts.signal` aborts the request, and leaving the loop early cancels the reader. Both paths close the connection so the server-side producer stops on its next send.

## Statuses and errors

A business error frame is decoded by the generated error codec and thrown unchanged, so `err === SigninErr.BadPassword` works.

Every other framework status rejects with `StatusError`, which carries `state` and the raw `payload` bytes, and fires the hook registered for that status. HTTP failures, malformed frames and a response stream that ends before every call settled reject the pending callers.

## Interface

- `State`: wire status values.
- `StatusError`: framework rejection with `state` and `payload`.
- `setBase`: sets a base URL or path prefix.
- `setCaptcha`: registers or clears the captcha handler.
- `onStatus`: registers or clears the hook of one status and returns an unsubscribe function.
- `setBatchCfg`: changes the batch count and byte thresholds.
- `MAX_BATCH_LEN`, `MAX_BATCH_BYTES`: current batch thresholds.
- `req`: calls one function and returns a decoded result.
- `stream`: starts one streaming call and returns an async iterable.
