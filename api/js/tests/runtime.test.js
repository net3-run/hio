import { afterEach, beforeEach, describe, expect, test } from 'bun:test'

import { bytes, struct, u32, vec } from '@i18n.site/icode/encode.js'
import {
  bytes as dbytes,
  struct as dstruct,
  u32 as du32,
  vec as dvec
} from '@i18n.site/icode/decode.js'

import {
  MAX_BATCH_BYTES,
  MAX_BATCH_LEN,
  State,
  StatusError,
  onStatus,
  req,
  setBase,
  setBatchCfg,
  setCaptcha,
  stream
} from '../_.js'

const TEXT = new TextEncoder()
const TEXT_DEC = new TextDecoder()
const CALL_LI = dstruct([dvec(du32), dvec(du32), dvec(dbytes)])
const EMPTY = new Uint8Array(0)
const realFetch = globalThis.fetch

const txt = (raw) => TEXT_DEC.decode(raw)
const enc = (text) => TEXT.encode(text)
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function concat(bufLi) {
  let len = 0
  for (const buf of bufLi) len += buf.length
  const out = new Uint8Array(len)
  let pos = 0
  for (const buf of bufLi) {
    out.set(buf, pos)
    pos += buf.length
  }
  return out
}

function uvarint(val) {
  const out = []
  while (val >= 0x80) {
    out.push((val & 0x7f) | 0x80)
    val = Math.floor(val / 128)
  }
  out.push(val)
  return out
}

function frame(callId, state, payload = EMPTY) {
  return Uint8Array.from([
    ...uvarint(callId),
    state,
    ...uvarint(payload.length),
    ...payload
  ])
}

function decodeBody(init) {
  return CALL_LI(init.body)
}

function streamOf(chunkLi, onCancel) {
  let idx = 0
  return new ReadableStream({
    pull(controller) {
      if (idx < chunkLi.length) {
        controller.enqueue(chunkLi[idx++])
        return
      }
      controller.close()
    },
    cancel() {
      onCancel?.()
    }
  })
}

function respOf(body, status = 200) {
  return { ok: status >= 200 && status < 300, status, body }
}

function mockFetch(handler) {
  const callLi = []
  globalThis.fetch = async (url, init) => {
    const call = { url, init }
    callLi.push(call)
    return handler(call, callLi)
  }
  return callLi
}

async function caught(promise) {
  try {
    await promise
  } catch (err) {
    return err
  }
  throw new Error('expected the promise to reject')
}

function echoResponse(idLi, argLi) {
  return concat(idLi.map((id, idx) => frame(id, State.Ok, argLi[idx])))
}

beforeEach(() => {
  setBase('')
  setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })
  setCaptcha(null)
  for (const code of Object.values(State)) onStatus(code, null)
})

afterEach(() => {
  globalThis.fetch = realFetch
})

describe('auto pipeline', () => {
  test('one microtask merges concurrent calls and routes stay separate', async () => {
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const [a, b] = await Promise.all([
      req('/demo', 7, enc('a'), txt, txt),
      req('/demo', 8, enc('b'), txt, txt)
    ])
    expect([a, b]).toEqual(['a', 'b'])
    expect(callLi.length).toBe(1)
    expect(decodeBody(callLi[0].init)[0]).toEqual([1, 2])

    const [c] = await Promise.all([req('/other', 9, enc('c'), txt, txt)])
    expect(c).toBe('c')
    expect(callLi.length).toBe(2)
    expect(callLi[1].url).toBe('/other')
  })

  test('calls with different transport headers never share a batch', async () => {
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const [a, b] = await Promise.all([
      req('/demo', 1, enc('a'), txt, txt, { headers: { 'x-user': 'a' } }),
      req('/demo', 2, enc('b'), txt, txt, { headers: { 'x-user': 'b' } })
    ])
    expect([a, b]).toEqual(['a', 'b'])
    expect(callLi.length).toBe(2)
    expect(new Headers(callLi[0].init.headers).get('x-user')).toBe('a')
    expect(new Headers(callLi[1].init.headers).get('x-user')).toBe('b')
  })

  test('header-less calls merge and equivalent headers keep one batch', async () => {
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const [a, b] = await Promise.all([
      req('/demo', 1, enc('a'), txt, txt),
      req('/demo', 2, enc('b'), txt, txt, { headers: {} })
    ])
    expect([a, b]).toEqual(['a', 'b'])
    expect(callLi.length).toBe(1)
    expect(decodeBody(callLi[0].init)[0]).toEqual([1, 2])

    const [c, d] = await Promise.all([
      req('/demo', 3, enc('c'), txt, txt, {
        headers: { 'X-One': '1', 'x-two': '2' }
      }),
      req('/demo', 4, enc('d'), txt, txt, {
        headers: { 'X-Two': '2', 'x-one': '1' }
      })
    ])
    expect([c, d]).toEqual(['c', 'd'])
    expect(callLi.length).toBe(2)
    expect(decodeBody(callLi[1].init)[0]).toEqual([1, 2])
    expect(new Headers(callLi[1].init.headers).get('x-one')).toBe('1')
  })

  test('the call count threshold flushes before the microtask', async () => {
    setBatchCfg({ maxLen: 2 })
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const promiseLi = [
      req('/demo', 1, enc('a'), txt, txt),
      req('/demo', 2, enc('b'), txt, txt)
    ]
    expect(callLi.length).toBe(1)
    expect(await Promise.all(promiseLi)).toEqual(['a', 'b'])
  })

  test('the byte threshold flushes and an oversized argument bypasses the queue', async () => {
    setBatchCfg({ maxBytes: 4 })
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const first = req('/demo', 1, enc('aaa'), (raw) => raw.length, txt)
    const second = req('/demo', 2, enc('bbb'), (raw) => raw.length, txt)
    expect(callLi.length).toBe(1)
    expect(await Promise.all([first, second])).toEqual([3, 3])
    expect(callLi.length).toBe(2)

    const big = req('/demo', 3, enc('cccc'), txt, txt)
    expect(callLi.length).toBe(3)
    expect(await big).toBe('cccc')
    expect(decodeBody(callLi[2].init)[0]).toEqual([1])
  })

  test('a call aborted while queued never reaches the wire', async () => {
    const callLi = mockFetch(({ init }) => {
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const ac = new AbortController()
    const pending = req('/demo', 1, enc('a'), txt, txt, { signal: ac.signal })
    ac.abort()
    const err = await caught(pending)
    expect(err.name).toBe('AbortError')
    await delay(0)
    expect(callLi.length).toBe(0)
  })

  test('aborting every batch member cancels the shared fetch', async () => {
    let signal = null
    mockFetch(
      ({ init }) =>
        new Promise((resolve, reject) => {
          signal = init.signal
          init.signal.addEventListener(
            'abort',
            () => {
              const err = new Error('aborted')
              err.name = 'AbortError'
              reject(err)
            },
            { once: true }
          )
        })
    )
    const firstAc = new AbortController()
    const secondAc = new AbortController()
    const first = caught(
      req('/b', 1, EMPTY, txt, txt, { signal: firstAc.signal })
    )
    const second = caught(
      req('/b', 2, EMPTY, txt, txt, { signal: secondAc.signal })
    )
    while (!signal) await delay(0)
    firstAc.abort()
    await delay(0)
    expect(signal.aborted).toBe(false)
    secondAc.abort()
    await delay(0)
    expect(signal.aborted).toBe(true)
    expect((await first).name).toBe('AbortError')
    expect((await second).name).toBe('AbortError')
  })

  test('a call aborted in flight rejects alone without hurting its sibling', async () => {
    let release
    const gate = new Promise((resolve) => {
      release = resolve
    })
    const callLi = mockFetch(async ({ init }) => {
      await gate
      const [idLi, , argLi] = decodeBody(init)
      return respOf(streamOf([echoResponse(idLi, argLi)]))
    })
    const ac = new AbortController()
    const first = req('/demo', 1, enc('a'), txt, txt, { signal: ac.signal })
    const second = req('/demo', 2, enc('b'), txt, txt)
    while (!callLi.length) await delay(0)
    ac.abort()
    const err = await caught(first)
    expect(err.name).toBe('AbortError')
    release()
    expect(await second).toBe('b')
  })
})

describe('frame parser', () => {
  test('single-byte chunks still decode every frame', async () => {
    const payload = new Uint8Array(200).fill(7)
    mockFetch(() => {
      const body = concat([
        frame(300, State.Ok, payload),
        frame(2, State.Ok, EMPTY),
        frame(1, State.Ok, enc('tail'))
      ])
      return respOf(streamOf([...body].map((byte) => Uint8Array.of(byte))))
    })
    const [tailLen, emptyText] = await Promise.all([
      req('/p', 1, EMPTY, (raw) => raw.length, txt),
      req('/p', 2, EMPTY, txt, txt)
    ])
    expect(tailLen).toBe(4)
    expect(emptyText).toBe('')
  })

  test('random chunk boundaries and sticky frames settle out of order', async () => {
    mockFetch(() => {
      const body = concat([
        frame(2, State.Ok, enc('two')),
        frame(1, State.Ok, enc('one'))
      ])
      const chunkLi = []
      let pos = 0
      let seed = 7
      while (pos < body.length) {
        seed = (seed * 1103515245 + 12345) & 0x7fffffff
        const size = 1 + (seed % 5)
        chunkLi.push(body.subarray(pos, pos + size))
        pos += size
      }
      return respOf(streamOf(chunkLi))
    })
    const [one, two] = await Promise.all([
      req('/p', 1, EMPTY, txt, txt),
      req('/p', 2, EMPTY, txt, txt)
    ])
    expect([one, two]).toEqual(['one', 'two'])
  })

  test('non-minimal and unknown headers are protocol errors', async () => {
    mockFetch(() =>
      respOf(streamOf([Uint8Array.from([0x81, 0x00, State.Ok, 0x00])]))
    )
    const err = await caught(req('/p', 1, EMPTY, txt, txt))
    expect(err.message).toContain('non-minimal')

    mockFetch(() => respOf(streamOf([Uint8Array.from([1, 9, 0])])))
    const bad = await caught(req('/p', 1, EMPTY, txt, txt))
    expect(bad.message).toContain('unknown frame state')
  })

  test('an unexpected end of stream rejects the pending calls', async () => {
    mockFetch(() => {
      const body = frame(1, State.Ok, enc('done'))
      return respOf(streamOf([body.subarray(0, body.length - 1)]))
    })
    const err = await caught(req('/p', 1, EMPTY, txt, txt))
    expect(err.message).toMatch(/truncated|ended/)
  })

  test('a non-2xx response rejects every pending call', async () => {
    mockFetch(() => respOf(undefined, 500))
    const [a, b] = await Promise.all([
      caught(req('/p', 1, EMPTY, txt, txt)),
      caught(req('/p', 2, EMPTY, txt, txt))
    ])
    expect(a).toBeInstanceOf(StatusError)
    expect(a.state).toBe(State.Internal)
    expect(b).toBe(a)
  })

  test('a non-2xx response cancels its body', async () => {
    let cancelCnt = 0
    mockFetch(() =>
      respOf(
        streamOf([Uint8Array.of(0)], () => ++cancelCnt),
        500
      )
    )
    const err = await caught(req('/p', 1, EMPTY, txt, txt))
    expect(err).toBeInstanceOf(StatusError)
    expect(err.state).toBe(State.Internal)
    expect(cancelCnt).toBe(1)
  })

  test('a non-2xx stream response cancels its body', async () => {
    let cancelCnt = 0
    mockFetch(() =>
      respOf(
        streamOf([Uint8Array.of(0)], () => ++cancelCnt),
        500
      )
    )
    const err = await caught(
      (async () => {
        for await (const _ of stream('/s', 1, EMPTY, txt, txt, {})) {
          // The server rejects before emitting any item.
        }
      })()
    )
    expect(err).toBeInstanceOf(StatusError)
    expect(err.state).toBe(State.Internal)
    expect(cancelCnt).toBe(1)
  })

  test('the call_id 0 error frame rejects the whole batch once', async () => {
    let hit = null
    onStatus(State.BatchLimit, (err) => {
      hit = err
    })
    mockFetch(() =>
      respOf(streamOf([frame(0, State.BatchLimit, enc('too big'))]))
    )
    const [a, b] = await Promise.all([
      caught(req('/p', 1, EMPTY, txt, txt)),
      caught(req('/p', 2, EMPTY, txt, txt))
    ])
    expect(a).toBeInstanceOf(StatusError)
    expect(a.state).toBe(State.BatchLimit)
    expect(b).toBe(a)
    expect(hit).toBe(a)
  })
})

describe('captcha', () => {
  test('concurrent captcha frames open independent retries', async () => {
    let modalCnt = 0
    setCaptcha(async (challenge) => {
      const idx = ++modalCnt
      await delay(idx * 3)
      return `tok-${idx}-${txt(challenge)}`
    })
    const callLi = mockFetch(({ init }) => {
      const [idLi, funcLi, argLi] = decodeBody(init)
      if (!init.headers.get('c')) {
        return respOf(
          streamOf([
            concat(idLi.map((id) => frame(id, State.Captcha, enc(`ch${id}`))))
          ])
        )
      }
      expect(idLi).toEqual([1])
      return respOf(streamOf([frame(1, State.Ok, argLi[0])]))
    })
    const [a, b] = await Promise.all([
      req('/c', 1, enc('a'), txt, txt),
      req('/c', 2, enc('b'), txt, txt)
    ])
    expect([a, b]).toEqual(['a', 'b'])
    expect(modalCnt).toBe(2)
    const retryLi = callLi.filter(({ init }) => init.headers.get('c'))
    expect(retryLi.length).toBe(2)
    for (const { init } of retryLi) {
      expect(init.credentials).toBe('include')
      expect(init.headers.get('c').startsWith('tok-')).toBe(true)
    }
    const funcSet = retryLi.map(({ init }) => decodeBody(init)[1][0]).sort()
    expect(funcSet).toEqual([1, 2])
  })

  test('an empty or absent token is rejected on the client', async () => {
    for (const token of [null, undefined, new Uint8Array(0), '', '   ']) {
      setCaptcha(async () => token)
      const callLi = mockFetch(({ init }) => {
        if (!init.headers.get('c')) {
          return respOf(streamOf([frame(1, State.Captcha, enc('ch'))]))
        }
        return respOf(streamOf([frame(1, State.Ok, EMPTY)]))
      })
      const err = await caught(req('/c', 1, EMPTY, txt, txt))
      expect(err.message).toContain('captcha handler')
      expect(callLi.length).toBe(1)
    }
  })

  test('an absent captcha handler surfaces the status hook', async () => {
    let hit = null
    onStatus(State.Captcha, (err) => {
      hit = err
    })
    mockFetch(() =>
      respOf(streamOf([frame(1, State.Captcha, enc('challenge'))]))
    )
    const err = await caught(req('/c', 1, EMPTY, txt, txt))
    expect(err).toBeInstanceOf(StatusError)
    expect(err.state).toBe(State.Captcha)
    expect(hit).toBe(err)
  })
})

describe('errors and status hooks', () => {
  test('a business error is decoded and thrown as its own value', async () => {
    const bizErr = { code: 42 }
    let hit = false
    onStatus(State.Err, () => {
      hit = true
    })
    mockFetch(() => respOf(streamOf([frame(1, State.Err, enc('biz'))])))
    const err = await caught(req('/e', 1, EMPTY, txt, () => bizErr))
    expect(err).toBe(bizErr)
    expect(hit).toBe(false)
  })

  test('framework states fire their hook and reject a StatusError', async () => {
    let hit = null
    onStatus(State.NeedSignin, (err) => {
      hit = err
    })
    mockFetch(() => respOf(streamOf([frame(1, State.NeedSignin, EMPTY)])))
    const err = await caught(req('/e', 1, EMPTY, txt, txt))
    expect(err).toBeInstanceOf(StatusError)
    expect(err.state).toBe(State.NeedSignin)
    expect(hit).toBe(err)
  })
})

describe('stream', () => {
  test('items are yielded as they arrive', async () => {
    mockFetch(() => {
      let step = 0
      const body = new ReadableStream({
        async pull(controller) {
          if (step === 0) {
            step = 1
            controller.enqueue(frame(1, State.StreamItem, enc('a')))
            return
          }
          if (step === 1) {
            await delay(8)
            step = 2
            controller.enqueue(frame(1, State.StreamItem, enc('b')))
            return
          }
          step = 3
          controller.enqueue(frame(1, State.StreamEnd))
          controller.close()
        }
      })
      return respOf(body)
    })
    const got = []
    for await (const item of stream('/s', 1, EMPTY, txt, txt)) {
      got.push(item)
    }
    expect(got).toEqual(['a', 'b'])
  })

  test('abort cancels the reader and rejects with an AbortError', async () => {
    let cancelCnt = 0
    mockFetch(() => {
      let step = 0
      const body = new ReadableStream({
        async pull(controller) {
          if (step === 0) {
            step = 1
            controller.enqueue(frame(1, State.StreamItem, enc('first')))
            return
          }
          await delay(50)
          controller.enqueue(frame(1, State.StreamEnd))
          controller.close()
        },
        cancel() {
          cancelCnt++
        }
      })
      return respOf(body)
    })
    const ac = new AbortController()
    const got = []
    const iter = stream('/s', 1, EMPTY, txt, txt, { signal: ac.signal })
    const err = await caught(
      (async () => {
        for await (const item of iter) {
          got.push(item)
          ac.abort()
        }
      })()
    )
    expect(got).toEqual(['first'])
    expect(err.name).toBe('AbortError')
    expect(cancelCnt).toBeGreaterThan(0)
  })

  test('breaking the iteration releases the reader', async () => {
    let cancelCnt = 0
    mockFetch(() => {
      let step = 0
      const body = new ReadableStream({
        pull(controller) {
          if (step === 0) {
            step = 1
            controller.enqueue(frame(1, State.StreamItem, enc('first')))
            return
          }
          controller.enqueue(frame(1, State.StreamItem, enc('second')))
          controller.close()
        },
        cancel() {
          cancelCnt++
        }
      })
      return respOf(body)
    })
    for await (const item of stream('/s', 1, EMPTY, txt, txt)) {
      expect(item).toBe('first')
      break
    }
    await delay(0)
    expect(cancelCnt).toBeGreaterThan(0)
  })

  test('abort between sticky frames yields nothing more', async () => {
    mockFetch(() => {
      const body = concat([
        frame(1, State.StreamItem, enc('a')),
        frame(1, State.StreamItem, enc('b')),
        frame(1, State.StreamEnd)
      ])
      return respOf(streamOf([body]))
    })
    const ac = new AbortController()
    const got = []
    const err = await caught(
      (async () => {
        for await (const item of stream('/s', 1, EMPTY, txt, txt, {
          signal: ac.signal
        })) {
          got.push(item)
          ac.abort()
        }
      })()
    )
    expect(got).toEqual(['a'])
    expect(err.name).toBe('AbortError')
  })

  test('a call_id 0 frame fires the status hook and stops the stream', async () => {
    let hit = null
    onStatus(State.BatchLimit, (err) => {
      hit = err
    })
    mockFetch(() =>
      respOf(streamOf([frame(0, State.BatchLimit, enc('too big'))]))
    )
    const err = await caught(
      (async () => {
        for await (const _item of stream('/s', 1, EMPTY, txt, txt)) {
          // The protocol error frame arrives before any item.
        }
      })()
    )
    expect(err).toBeInstanceOf(StatusError)
    expect(err.state).toBe(State.BatchLimit)
    expect(hit).toBe(err)
  })

  test('a captcha first frame reconnects with the token header', async () => {
    let modalCnt = 0
    setCaptcha(async () => {
      modalCnt++
      return new Uint8Array([1, 2, 3])
    })
    const callLi = mockFetch(({ init }) => {
      if (!init.headers.get('c')) {
        return respOf(streamOf([frame(1, State.Captcha, enc('challenge'))]))
      }
      return respOf(
        streamOf([
          concat([
            frame(1, State.StreamItem, enc('x')),
            frame(1, State.StreamEnd)
          ])
        ])
      )
    })
    const got = []
    for await (const item of stream('/s', 1, EMPTY, txt, txt)) {
      got.push(item)
    }
    expect(got).toEqual(['x'])
    expect(modalCnt).toBe(1)
    expect(callLi[1].init.headers.get('c')).toBe('AQID')
  })
})

test('default batch thresholds are exported', () => {
  expect(MAX_BATCH_LEN).toBe(64)
  expect(MAX_BATCH_BYTES).toBe(256 * 1024)
})
