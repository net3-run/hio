// Browser runtime of the hio batched RPC protocol.
//
// Calls to one route are merged inside a microtask and sent as a single PUT.
// The response is an explicit frame stream: [uvarint id][u8 state][uvarint len][payload].
// Streaming calls and captcha retries bypass the batch queue.

import { bytes, struct, u32, vec } from '@i18n.site/icode/encode.js'

/** Wire status values, identical to `hio_api_core::State`. */
export const State = Object.freeze({
  Ok: 0,
  StreamItem: 1,
  StreamEnd: 2,
  Err: 3,
  Captcha: 10,
  NeedSignin: 11,
  NoPermission: 12,
  RateLimit: 13,
  MissFunc: 100,
  ArgsInvalid: 101,
  BatchLimit: 102,
  Internal: 103,
  MiddlewareErr: 104
})

const STATE_NAME = Object.freeze({
  0: 'ok',
  1: 'stream item',
  2: 'stream end',
  3: 'business error',
  10: 'captcha',
  11: 'need signin',
  12: 'no permission',
  13: 'rate limit',
  100: 'miss func',
  101: 'args invalid',
  102: 'batch limit',
  103: 'internal',
  104: 'middleware error'
})

/** Default maximum number of calls in one batch. */
export let MAX_BATCH_LEN = 64
/** Default maximum argument bytes in one batch. */
export let MAX_BATCH_BYTES = 256 * 1024

const MAX_FRAME_LEN = 64 * 1024 * 1024
const CALL_LI = struct([vec(u32), vec(u32), vec(bytes)])

/** Framework status rejection carrying the decoded state and raw payload. */
export class StatusError extends Error {
  constructor(state, payload) {
    const name = STATE_NAME[state]
    super(name ? `API status ${state}: ${name}` : `API status ${state}`)
    this.name = 'StatusError'
    this.state = state
    this.payload = payload
  }
}

let baseUrl = ''
let captchaFn = null
const statusHook = new Map()
const bucketMap = new Map()

/** Sets a base URL or path prefix joined in front of every route. */
export function setBase(base) {
  baseUrl = base == null ? '' : String(base).replace(/\/+$/, '')
}

/**
 * Registers the asynchronous human-verification handler.
 * Each captcha frame calls it separately; pass `null` to clear it.
 */
export function setCaptcha(fn) {
  captchaFn = typeof fn === 'function' ? fn : null
}

/**
 * Registers the hook of one framework status; a later call replaces the
 * previous hook. Pass `null` to clear it. Returns an unsubscribe function.
 */
export function onStatus(code, fn) {
  if (typeof fn !== 'function') {
    statusHook.delete(code)
    return () => {}
  }
  statusHook.set(code, fn)
  return () => {
    if (statusHook.get(code) === fn) {
      statusHook.delete(code)
    }
  }
}

/** Replaces the batch thresholds, for tests and unusual deployments. */
export function setBatchCfg(cfg) {
  if (!cfg) return
  if (Number.isSafeInteger(cfg.maxLen) && cfg.maxLen > 0) {
    MAX_BATCH_LEN = cfg.maxLen
  }
  if (Number.isSafeInteger(cfg.maxBytes) && cfg.maxBytes > 0) {
    MAX_BATCH_BYTES = cfg.maxBytes
  }
}

/**
 * Calls one function and resolves with the decoded result.
 * Concurrent calls to the same route with the same transport headers share
 * one PUT inside a microtask.
 */
export function req(route, funcId, argBytes, okDec, errDec, opts) {
  return new Promise((resolve, reject) => {
    // Argument validation belongs to the asynchronous path: an invalid value
    // must reject the returned promise instead of throwing synchronously.
    const arg = toBytes(argBytes)
    const url = joinUrl(route)
    const entry = {
      url,
      funcId,
      argBytes: arg,
      okDec,
      errDec,
      opts,
      resolve,
      reject,
      done: false,
      id: 0,
      pendingMap: null,
      bucket: null,
      onAbort: null
    }
    attachSignal(entry)
    if (entry.done) return
    if (arg.length >= MAX_BATCH_BYTES) {
      sendSingle(entry)
      return
    }
    const key = bucketKey(url, opts)
    let bucket = bucketMap.get(key)
    if (
      bucket &&
      bucket.item_li.length &&
      bucket.bytes + arg.length > MAX_BATCH_BYTES
    ) {
      flushBucket(bucket)
      bucket = undefined
    }
    if (!bucket) {
      bucket = { url, key, item_li: [], bytes: 0, open: true }
      bucketMap.set(key, bucket)
    }
    entry.bucket = bucket
    bucket.item_li.push(entry)
    bucket.bytes += arg.length
    if (bucket.item_li.length === 1) {
      queueMicrotask(() => flushBucket(bucket))
    }
    if (
      bucket.item_li.length >= MAX_BATCH_LEN ||
      bucket.bytes >= MAX_BATCH_BYTES
    ) {
      flushBucket(bucket)
    }
  })
}

/**
 * Starts one server-streaming call and returns an async iterable of decoded
 * items. Breaking the iteration or aborting `opts.signal` cancels the request.
 */
export function stream(route, funcId, argBytes, itemDec, errDec, opts) {
  const iter = async function* () {
    // Argument validation runs inside the generator, so a bad argument
    // surfaces as an iterator rejection rather than a synchronous throw.
    const arg = toBytes(argBytes)
    const url = joinUrl(route)
    const ac = new AbortController()
    let reader = null
    const onAbort = () => {
      ac.abort()
      if (reader) {
        reader.cancel().catch(() => {})
      }
    }
    if (opts?.signal) {
      if (opts.signal.aborted) throw abortError()
      opts.signal.addEventListener('abort', onAbort, { once: true })
    }
    let captchaDone = false
    try {
      let resp = await fetch(url, {
        method: 'PUT',
        credentials: 'include',
        headers: headersFor(opts),
        body: callBody([1], [funcId], [arg]),
        signal: ac.signal
      })
      for (;;) {
        let captcha = null
        let ended = false
        let gotItem = false
        if (!resp.ok) {
          if (resp.body) await resp.body.cancel().catch(() => {})
          throw new StatusError(State.Internal, new Uint8Array(0))
        }
        if (!resp.body) {
          throw new Error('stream response has no body')
        }
        const parser = new FrameParser()
        try {
          reader = resp.body.getReader()
          readLoop: while (true) {
            let frame
            while ((frame = parser.next()) !== null) {
              // The caller may abort between two frames of one sticky chunk;
              // never process or yield the remaining frames.
              if (ac.signal.aborted) throw abortError()
              if (frame.callId === 0) {
                const err = new StatusError(frame.state, frame.payload)
                fireStatus(frame.state, err)
                throw err
              }
              if (frame.callId !== 1) continue
              if (frame.state === State.StreamItem) {
                gotItem = true
                yield applyDecoder(itemDec, frame.payload)
                continue
              }
              if (frame.state === State.StreamEnd) {
                ended = true
                break readLoop
              }
              if (frame.state === State.Err) {
                throw applyDecoder(errDec, frame.payload)
              }
              if (
                frame.state === State.Captcha &&
                !gotItem &&
                !captchaDone &&
                captchaFn
              ) {
                captcha = frame.payload
                break readLoop
              }
              const err = new StatusError(frame.state, frame.payload)
              fireStatus(frame.state, err)
              throw err
            }
            const { value, done } = await reader.read()
            if (done) {
              if (!parser.empty()) {
                throw new Error('truncated frame in stream response')
              }
              break
            }
            parser.push(value)
          }
        } catch (err) {
          if (ac.signal.aborted) throw abortError()
          throw err
        } finally {
          const cur = reader
          reader = null
          if (cur) {
            await cur.cancel().catch(() => {})
            try {
              cur.releaseLock()
            } catch {
              // The lock may still be held by an unobserved read.
            }
          }
        }
        if (ac.signal.aborted) throw abortError()
        if (captcha) {
          captchaDone = true
          const token = await captchaFn(captcha)
          resp = await fetch(url, {
            method: 'PUT',
            credentials: 'include',
            headers: headersFor(opts, tokenText(token)),
            body: callBody([1], [funcId], [arg]),
            signal: ac.signal
          })
          continue
        }
        if (!ended) {
          throw new Error('stream ended without StreamEnd')
        }
        return
      }
    } catch (err) {
      // Normalize aborts from fetch, the captcha handler and retry paths.
      if (ac.signal.aborted) throw abortError()
      throw err
    } finally {
      if (opts?.signal) {
        opts.signal.removeEventListener('abort', onAbort)
      }
      const cur = reader
      reader = null
      if (cur) {
        await cur.cancel().catch(() => {})
        try {
          cur.releaseLock()
        } catch {
          // The lock may still be held by an unobserved read.
        }
      }
      ac.abort()
    }
  }
  return iter()
}

function joinUrl(route) {
  const path = route == null ? '' : String(route)
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(path) || path.startsWith('//')) {
    return path
  }
  const tail = path.replace(/^\/+/, '')
  if (!baseUrl) return `/${tail}`
  return tail ? `${baseUrl}/${tail}` : `${baseUrl}/`
}

function callBody(idLi, funcLi, argLi) {
  return CALL_LI([idLi, funcLi, argLi])
}

function toBytes(value) {
  if (value instanceof Uint8Array) return value
  if (value instanceof ArrayBuffer) return new Uint8Array(value)
  if (ArrayBuffer.isView(value)) {
    return new Uint8Array(value.buffer, value.byteOffset, value.byteLength)
  }
  return new Uint8Array(value)
}

function headersFor(opts, token) {
  const headers = new Headers()
  if (opts?.headers) {
    new Headers(opts.headers).forEach((val, key) => headers.set(key, val))
  }
  if (token != null) headers.set('c', token)
  return headers
}

/**
 * Bucket key of one call: the bare URL when the call carries no transport
 * header, otherwise the URL plus the normalized header set. A NUL separator
 * cannot appear in a URL, so a signed key never collides with a bare one.
 */
function bucketKey(url, opts) {
  if (!opts?.headers) return url
  const pairLi = [...new Headers(opts.headers)]
  if (!pairLi.length) return url
  pairLi.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
  return `${url}\u0000${JSON.stringify(pairLi)}`
}

const B64URL =
  'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'

function tokenText(token) {
  if (token == null) {
    throw new Error('captcha handler returned no token')
  }
  if (typeof token === 'string') {
    const text = token.trim()
    if (!text) throw new Error('captcha handler returned an empty token')
    return text.replace(/=+$/, '')
  }
  const raw = toBytes(token)
  if (!raw.length) {
    throw new Error('captcha handler returned an empty token')
  }
  let out = ''
  for (let i = 0; i < raw.length; i += 3) {
    const b0 = raw[i]
    const b1 = i + 1 < raw.length ? raw[i + 1] : undefined
    const b2 = i + 2 < raw.length ? raw[i + 2] : undefined
    out += B64URL[b0 >> 2]
    out += B64URL[((b0 & 3) << 4) | ((b1 ?? 0) >> 4)]
    if (b1 === undefined) break
    out += B64URL[((b1 & 15) << 2) | ((b2 ?? 0) >> 6)]
    if (b2 === undefined) break
    out += B64URL[b2 & 63]
  }
  return out
}

function abortError() {
  const err = new Error('The operation was aborted.')
  err.name = 'AbortError'
  return err
}

function fireStatus(code, err) {
  const fn = statusHook.get(code)
  if (!fn) return
  try {
    fn(err)
  } catch {
    // A hook must not replace the rejection it observes.
  }
}

function applyDecoder(dec, payload) {
  return typeof dec === 'function' ? dec(payload) : payload
}

function attachSignal(entry) {
  const signal = entry.opts?.signal
  if (!signal) return
  if (signal.aborted) {
    entry.done = true
    entry.reject(abortError())
    return
  }
  const onAbort = () => {
    if (entry.done) return
    entry.done = true
    detachSignal(entry)
    const pending = entry.pendingMap
    if (pending) {
      pending.delete(entry.id)
      // When the last live call leaves, close the shared connection early.
      // A single cancellation keeps the batch alive for its siblings.
      if (!pending.size && pending.batchAc) pending.batchAc.abort()
    }
    if (entry.bucket) {
      removeFromBucket(entry)
    }
    entry.reject(abortError())
  }
  entry.onAbort = onAbort
  signal.addEventListener('abort', onAbort, { once: true })
}

function detachSignal(entry) {
  if (!entry.onAbort) return
  entry.opts?.signal?.removeEventListener('abort', entry.onAbort)
  entry.onAbort = null
}

function removeFromBucket(entry) {
  const bucket = entry.bucket
  entry.bucket = null
  if (!bucket) return
  const idx = bucket.item_li.indexOf(entry)
  if (idx < 0) return
  bucket.item_li.splice(idx, 1)
  bucket.bytes -= entry.argBytes.length
}

function settleOk(entry, val) {
  if (entry.done) return
  entry.done = true
  detachSignal(entry)
  if (entry.pendingMap) {
    entry.pendingMap.delete(entry.id)
  }
  entry.resolve(val)
}

function settleErr(entry, err) {
  if (entry.done) return
  entry.done = true
  detachSignal(entry)
  if (entry.pendingMap) {
    entry.pendingMap.delete(entry.id)
  }
  entry.reject(err)
}

function rejectPending(pending, err) {
  const entryLi = [...pending.values()]
  pending.clear()
  for (const entry of entryLi) {
    settleErr(entry, err)
  }
}

function flushBucket(bucket) {
  if (!bucket.open) return
  bucket.open = false
  if (bucketMap.get(bucket.key) === bucket) {
    bucketMap.delete(bucket.key)
  }
  const entryLi = bucket.item_li
  bucket.item_li = []
  bucket.bytes = 0
  const live = []
  for (const entry of entryLi) {
    entry.bucket = null
    if (entry.done) continue
    if (entry.opts?.signal?.aborted) {
      entry.done = true
      detachSignal(entry)
      entry.reject(abortError())
      continue
    }
    live.push(entry)
  }
  if (!live.length) return
  const idLi = []
  const funcLi = []
  const argLi = []
  const pending = new Map()
  live.forEach((entry, idx) => {
    entry.id = idx + 1
    entry.pendingMap = pending
    pending.set(entry.id, entry)
    idLi.push(entry.id)
    funcLi.push(entry.funcId)
    argLi.push(entry.argBytes)
  })
  sendBatch(bucket.url, idLi, funcLi, argLi, live, pending)
}

async function sendBatch(url, idLi, funcLi, argLi, entryLi, pending) {
  const batchAc = new AbortController()
  pending.batchAc = batchAc
  // Every entry in the bucket shares one transport header set by construction.
  let resp
  try {
    resp = await fetch(url, {
      method: 'PUT',
      credentials: 'include',
      headers: headersFor(entryLi[0].opts),
      body: callBody(idLi, funcLi, argLi),
      signal: batchAc.signal
    })
  } catch (err) {
    rejectPending(pending, err)
    return
  }
  await consumeFrames(resp, pending, true)
}

async function sendSingle(entry) {
  const pending = new Map()
  entry.id = 1
  entry.pendingMap = pending
  pending.set(1, entry)
  let resp
  try {
    resp = await fetch(entry.url, {
      method: 'PUT',
      credentials: 'include',
      headers: headersFor(entry.opts),
      body: callBody([1], [entry.funcId], [entry.argBytes]),
      signal: entry.opts?.signal
    })
  } catch (err) {
    rejectPending(pending, err)
    return
  }
  await consumeFrames(resp, pending, true)
}

async function consumeFrames(resp, pending, allowCaptcha) {
  if (!resp.ok) {
    if (resp.body) await resp.body.cancel().catch(() => {})
    rejectPending(pending, new StatusError(State.Internal, new Uint8Array(0)))
    return
  }
  if (!resp.body) {
    rejectPending(pending, new Error('response has no body'))
    return
  }
  let reader = null
  const parser = new FrameParser()
  try {
    reader = resp.body.getReader()
    while (pending.size) {
      const { value, done } = await reader.read()
      if (done) {
        if (!parser.empty()) {
          throw new Error('truncated frame in response stream')
        }
        break
      }
      parser.push(value)
      let frame
      while ((frame = parser.next()) !== null) {
        if (!dispatchFrame(frame, pending, allowCaptcha)) {
          pending.clear()
          return
        }
        if (!pending.size) break
      }
    }
    if (pending.size) {
      throw new Error('response stream ended before every call settled')
    }
  } catch (err) {
    rejectPending(pending, err)
  } finally {
    const cur = reader
    reader = null
    if (cur) {
      await cur.cancel().catch(() => {})
      try {
        cur.releaseLock()
      } catch {
        // The lock may still be held by an unobserved read.
      }
    }
  }
}

function dispatchFrame(frame, pending, allowCaptcha) {
  const { callId, state, payload } = frame
  if (callId === 0) {
    const err = new StatusError(state, payload)
    fireStatus(state, err)
    rejectPending(pending, err)
    return false
  }
  const entry = pending.get(callId)
  if (!entry) return true
  if (state === State.Ok) {
    pending.delete(callId)
    try {
      settleOk(entry, applyDecoder(entry.okDec, payload))
    } catch (err) {
      settleErr(entry, err)
    }
    return true
  }
  if (state === State.Err) {
    pending.delete(callId)
    let err
    try {
      err = applyDecoder(entry.errDec, payload)
    } catch (dexErr) {
      settleErr(entry, dexErr)
      return true
    }
    settleErr(entry, err)
    return true
  }
  if (state === State.Captcha && allowCaptcha && captchaFn) {
    pending.delete(callId)
    retryCaptcha(entry, payload)
    return true
  }
  pending.delete(callId)
  const err = new StatusError(state, payload)
  fireStatus(state, err)
  settleErr(entry, err)
  return true
}

function retryCaptcha(entry, payload) {
  if (entry.done) return
  // The entry has already been removed from its old batch.
  entry.pendingMap = null
  Promise.resolve()
    .then(() => captchaFn(payload))
    .then((token) => {
      if (entry.done) return null
      if (entry.opts?.signal?.aborted) {
        settleErr(entry, abortError())
        return null
      }
      const pending = new Map()
      entry.id = 1
      entry.pendingMap = pending
      pending.set(1, entry)
      return fetch(entry.url, {
        method: 'PUT',
        credentials: 'include',
        headers: headersFor(entry.opts, tokenText(token)),
        body: callBody([1], [entry.funcId], [entry.argBytes]),
        signal: entry.opts?.signal
      }).then((resp) => consumeFrames(resp, pending, false))
    })
    .catch((err) => {
      settleErr(entry, err)
    })
}

class FrameParser {
  constructor() {
    this.buf = new Uint8Array(0)
    this.off = 0
    this.len = 0
  }

  empty() {
    return this.off >= this.len
  }

  push(chunk) {
    const next = toBytes(chunk)
    const add = next.length
    if (!add) return
    if (this.len + add <= this.buf.length) {
      this.buf.set(next, this.len)
      this.len += add
      return
    }
    // Reclaim the already-parsed prefix before growing the backing store.
    const buf = this.buf
    if (this.off > 0) {
      buf.copyWithin(0, this.off, this.len)
      this.len -= this.off
      this.off = 0
    }
    if (this.len + add <= buf.length) {
      buf.set(next, this.len)
      this.len += add
      return
    }
    let cap = buf.length || 1024
    while (cap < this.len + add) cap *= 2
    const grown = new Uint8Array(cap)
    grown.set(buf.subarray(0, this.len))
    grown.set(next, this.len)
    this.buf = grown
    this.len += add
  }

  next() {
    const buf = this.buf
    const end = this.len
    let pos = this.off
    const id = readVarint(buf, pos, end)
    if (!id) return null
    const callId = id[0]
    pos = id[1]
    if (pos >= end) return null
    const state = buf[pos++]
    if (!Object.hasOwn(STATE_NAME, state)) {
      throw new Error(`unknown frame state ${state}`)
    }
    const len = readVarint(buf, pos, end)
    if (!len) return null
    const payloadLen = len[0]
    pos = len[1]
    if (callId > 0xffffffff) {
      throw new Error('frame call id overflows u32')
    }
    if (payloadLen > MAX_FRAME_LEN) {
      throw new Error('frame payload exceeds the size limit')
    }
    const payloadEnd = pos + payloadLen
    if (payloadEnd > end) return null
    this.off = payloadEnd
    // Copy out so a payload never pins the whole backing buffer.
    return { callId, state, payload: buf.slice(pos, payloadEnd) }
  }
}

function readVarint(buf, pos, end) {
  let val = 0
  let shift = 0
  for (;;) {
    if (pos >= end) return null
    const byte = buf[pos++]
    if (shift > 0 && byte === 0) {
      throw new Error('non-minimal varint in frame header')
    }
    const low = byte & 0x7f
    if (shift === 63 && low > 1) {
      throw new Error('varint overflow in frame header')
    }
    val += low * 2 ** shift
    if ((byte & 0x80) === 0) {
      if (val > Number.MAX_SAFE_INTEGER) {
        throw new Error('varint overflow in frame header')
      }
      return [val, pos]
    }
    shift += 7
    if (shift >= 64) {
      throw new Error('varint overflow in frame header')
    }
  }
}
