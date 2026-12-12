[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/js/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/js/i18n/zh/README.md)

# hio_api

Browser runtime for the hio batch RPC protocol.

The generator produces call modules per route; the exported functions are used the same way as regular async functions. The runtime coalesces calls to the same route within a single microtask, sends them in one PUT request, and parses explicitly framed response streams. Streaming calls return an async iterable; verification-code frames trigger a separate verification prompt per call.

## Usage

```js
import { onStatus, setBase, setCaptcha, State } from './_.js'

// Set the API base address or route prefix
setBase('/api')

// Register an async verification-code popup; each trigger invokes it separately
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Listen for framework states such as login-session expiration
onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

The generated modules are pre-bound to function IDs and codecs; business code never touches the wire protocol.

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Calls to the same route within the same event-loop tick are merged into a single PUT
const [user, userProfile] = await Promise.all([info(1), profile()])
const [id, name] = user
console.log(id, name, user[User.name])

// Strongly-typed business errors are decoded and rethrown as-is
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Wrong password')
  }
}

// Streaming calls return an async iterable and support abort signals
const ac = new AbortController()
for await (const item of complete('Hello', { signal: ac.signal })) {
  handle(item)
}
```

## Automatic batching

The runtime maintains a pending queue per route. The first call in the queue is flushed via `queueMicrotask`; calls made within the same event-loop iteration add no extra wait. The queue is sent immediately when it reaches `MAX_BATCH_LEN` calls or when total parameter bytes reach `MAX_BATCH_BYTES`.

When a single parameter reaches `MAX_BATCH_BYTES`, it bypasses the queue and is sent individually. An unsent call that is interrupted is removed directly from the queue. When a sent call is interrupted, it is removed from the batch and only itself is rejected; if other calls in the same batch are still alive, the shared request continues; if no calls remain alive, the runtime closes the shared request early.

`setBatchCfg` adjusts the two thresholds; current values are exported as `MAX_BATCH_LEN` and `MAX_BATCH_BYTES`.

## Verification code

When a verification-code status frame arrives, the call is detached from its batch and the registered verification-code function is invoked with the challenge payload. If multiple calls trigger simultaneously, each shows its own prompt; they are never merged.

After the verification-code function returns, the runtime resends that call individually, placing the credential in the `c` request header. Raw bytes are encoded as unpadded base64url; string values are used after stripping trailing padding. Requests include `credentials: 'include'` by default. If no verification-code function is registered, the status is forwarded to the status hook and the call is rejected with a `StatusError`.

## Streaming

`stream` bypasses the batch queue and is sent individually, returning an async iterable. `StreamItem` frames are decoded and yielded as soon as they arrive; `StreamEnd` signals normal completion, and business-error frames throw the decoded value.

Passing `opts.signal` aborts the request; leaving the loop early cancels the reader. Both approaches close the connection, and the server-side generator detects this on its next send and stops.

## Status and errors

Business-error frames are restored by the generated error decoder and rethrown as-is, so you can check `err === SigninErr.BadPassword` directly.

All other framework states reject with a `StatusError` carrying `state` and the raw `payload` bytes, and trigger the hook registered for that state. Pending calls are rejected uniformly on HTTP failure, malformed frames, or if the response stream is interrupted before all calls complete.

## API

- `State`: Wire-protocol status values.
- `StatusError`: Framework status error carrying `state` and `payload`.
- `setBase`: Set the base address or path prefix.
- `setCaptcha`: Register or clear the verification-code handler.
- `onStatus`: Register or clear a hook for a given state; returns a cancellation function.
- `setBatchCfg`: Adjust the batch-size and byte thresholds.
- `MAX_BATCH_LEN`, `MAX_BATCH_BYTES`: Current batch thresholds.
- `req`: Invoke a single function and return the decoded result.
- `stream`: Initiate a streaming call and return an async iterable.
