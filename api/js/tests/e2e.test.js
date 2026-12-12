import { afterAll, afterEach, beforeAll, expect, test } from 'bun:test'
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { State, StatusError, onStatus, setBase, setCaptcha } from '../_.js'

const HERE = import.meta.dir
const REPO = join(HERE, '..', '..', '..')
const SRV_DIR = join(HERE, 'e2e_srv')
const RUNTIME = join(HERE, '..', '_.js')
const NODE_MODULES = join(HERE, '..', 'node_modules')
const REAL_FETCH = globalThis.fetch
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

let tempDir = null
let GEN_JS = null
let srvProc = null
let api = null
let ty = null
let spy = null
let hookLi = []

function cleanEnv() {
  const env = { ...process.env }
  delete env.CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER
  delete env.CARGO_TARGET_DIR
  return env
}

async function run(program, argLi, cwd) {
  const proc = Bun.spawn([program, ...argLi], {
    cwd,
    env: cleanEnv(),
    stdout: 'pipe',
    stderr: 'pipe'
  })
  const [out, err, code] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited
  ])
  if (code !== 0) {
    throw new Error(
      `${program} ${argLi.join(' ')} failed (${code})\n${out}\n${err}`
    )
  }
  return { out, err }
}

function writeManifest(dir) {
  const dep = (path, extra = '') => `{ path = "${join(REPO, path)}"${extra} }`
  writeFileSync(
    join(dir, 'Cargo.toml'),
    `[package]
name = "hio_api_e2e_srv"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
hio = ${dep('hio', ', default-features = false, features = ["epoll", "tcp", "signal"]')}
hio_api_core = ${dep('api/core')}
hio_api_cookie = ${dep('api/cookie')}
hio_api_captcha = ${dep('api/captcha')}
hio_srv = ${dep('http/srv')}
hio_srv_mw = ${dep('http/srv_mw')}
hio_exec = ${dep('kernel/exec')}
icode = "0.1.1"

[lints.clippy]
absolute_paths = "deny"
disallowed_types = "deny"
`
  )
}

function spyFetch() {
  const rec = { callLi: [] }
  globalThis.fetch = async (url, init) => {
    const item = {
      url: String(url),
      init,
      header: new Headers(init?.headers),
      setCookie: []
    }
    rec.callLi.push(item)
    const resp = await REAL_FETCH(url, init)
    item.status = resp.status
    item.setCookie = resp.headers.getSetCookie?.() ?? []
    return resp
  }
  rec.restore = () => {
    globalThis.fetch = REAL_FETCH
  }
  spy = rec
  return rec
}

async function caught(promise) {
  try {
    await promise
  } catch (err) {
    return err
  }
  throw new Error('expected the promise to reject')
}

function b64url(buf) {
  return Buffer.from(buf).toString('base64url')
}

beforeAll(async () => {
  tempDir = mkdtempSync(join(tmpdir(), 'hio_api_e2e_'))
  // Generated modules resolve their package imports from this temporary tree,
  // so node_modules is linked instead of copied.
  symlinkSync(NODE_MODULES, join(tempDir, 'node_modules'), 'dir')
  GEN_JS = join(tempDir, 'gen')
  const crate = join(tempDir, 'srv')
  cpSync(SRV_DIR, crate, { recursive: true })
  writeManifest(crate)
  const apiDir = join(crate, 'src', 'api')
  const rsDir = join(crate, 'src', 'gen')

  await run(
    'cargo',
    [
      'run',
      '--offline',
      '-q',
      '--manifest-path',
      join(REPO, 'Cargo.toml'),
      '-p',
      'hio_api_gen',
      '--bin',
      'hio-api-gen',
      '--',
      apiDir,
      '--rs',
      rsDir,
      '--js',
      GEN_JS,
      '--runtime',
      RUNTIME
    ],
    REPO
  )
  await run(
    'cargo',
    [
      'build',
      '--offline',
      '--manifest-path',
      join(crate, 'Cargo.toml'),
      '--target-dir',
      join(REPO, 'target')
    ],
    REPO
  )

  const bin = join(REPO, 'target', 'debug', 'hio_api_e2e_srv')
  const ready = join(tempDir, 'ready')
  srvProc = Bun.spawn([bin, ready], {
    cwd: tempDir,
    env: cleanEnv(),
    stdout: 'pipe',
    stderr: 'pipe'
  })
  let port = ''
  for (let i = 0; i < 600; i++) {
    if (existsSync(ready)) {
      port = readFileSync(ready, 'utf8').trim()
      break
    }
    if (srvProc.exitCode !== null) break
    await delay(50)
  }
  if (!port) {
    srvProc.kill('SIGKILL')
    const err = await new Response(srvProc.stderr).text()
    throw new Error(`e2e server did not become ready\n${err}`)
  }
  setBase(`http://127.0.0.1:${port}`)
  api = await import(pathToFileURL(join(GEN_JS, 'demo.js')).href)
  ty = await import(pathToFileURL(join(GEN_JS, 'ty.js')).href)
}, 300_000)

afterEach(() => {
  if (spy) {
    spy.restore()
    spy = null
  }
  setCaptcha(null)
  for (const off of hookLi) off()
  hookLi = []
})

afterAll(async () => {
  if (spy) spy.restore()
  if (srvProc) {
    srvProc.kill('SIGTERM')
    const stop = Promise.race([srvProc.exited, delay(2000)])
    await stop
    if (srvProc.exitCode === null) {
      srvProc.kill('SIGKILL')
      await srvProc.exited
    }
  }
  if (tempDir) rmSync(tempDir, { recursive: true, force: true })
})

test('concurrent calls share one PUT and settle out of order', async () => {
  const rec = spyFetch()
  const order = []
  const slow = api.slow('s', 80).then((val) => {
    order.push('slow')
    return val
  })
  const fast = api.fast('f').then((val) => {
    order.push('fast')
    return val
  })
  const [slowVal, fastVal] = await Promise.all([slow, fast])
  expect(slowVal).toBe('slow:s')
  expect(fastVal).toBe('fast:f')
  expect(order).toEqual(['fast', 'slow'])
  expect(rec.callLi.length).toBe(1)
  expect(rec.callLi[0].url.endsWith('/demo')).toBe(true)
}, 30_000)

test('the write-head barrier returns Set-Cookie with the batch', async () => {
  const rec = spyFetch()
  const [name, fast] = await Promise.all([
    api.login('alice'),
    api.fast('quick')
  ])
  expect(name).toBe('alice')
  expect(fast).toBe('fast:quick')
  expect(rec.callLi.length).toBe(1)
  const sid = rec.callLi[0].setCookie.find((val) => val.startsWith('sid='))
  expect(sid).toBeDefined()
  expect(sid.startsWith('sid=alice')).toBe(true)
  expect(sid).toContain('HttpOnly')
  expect(sid).toContain('Secure')
  expect(sid).toContain('SameSite=Lax')
  expect(sid).toContain('Partitioned')
}, 30_000)

test('CookieI issues and renews the device id and RealIp trusts proxies', async () => {
  const rec = spyFetch()
  const first = await api.who()
  const [device, ip] = first.split('|')
  expect(ip).toBe('127.0.0.1')
  const idCookie = rec.callLi[0].setCookie.find((val) => val.startsWith('i='))
  expect(idCookie).toBeDefined()
  expect(idCookie).toContain('HttpOnly')
  const idPair = idCookie.split(';')[0]
  const deviceId = idPair.slice(2, 24)
  const day = idPair.slice(24)
  expect(deviceId).toBe(device)
  expect(day).toHaveLength(4)

  // A stale day reissues the same id without a second cookie.
  const renewed = await api.who({ headers: { Cookie: `i=${deviceId}AAAA` } })
  expect(renewed.split('|')[0]).toBe(device)
  const renewLi = rec.callLi[1].setCookie
  const renewedCookie = renewLi.find((val) => val.startsWith('i='))
  expect(renewedCookie).toBeDefined()
  const renewedValue = renewedCookie.split(';')[0].slice(2)
  expect(renewedValue.slice(0, 22)).toBe(deviceId)
  expect(renewedValue.slice(22)).not.toBe('AAAA')
  expect(renewLi.some((val) => val.startsWith('r='))).toBe(false)

  // A live value must not renew again.
  const live = await api.who({ headers: { Cookie: idPair } })
  expect(live.split('|')[0]).toBe(device)
  expect(rec.callLi[2].setCookie).toEqual([])

  const cf = await api.who({
    headers: { 'CF-Connecting-IP': '203.0.113.9' }
  })
  expect(cf.endsWith('|203.0.113.9')).toBe(true)
  const real = await api.who({
    headers: { 'X-Real-IP': '198.51.100.4' }
  })
  expect(real.endsWith('|198.51.100.4')).toBe(true)
  const forwarded = await api.who({
    headers: { 'X-Forwarded-For': '192.0.2.8, 10.0.0.1' }
  })
  // The trusted proxy appends the address it saw; the trailing entry wins.
  expect(forwarded.endsWith('|10.0.0.1')).toBe(true)
}, 30_000)

test('concurrent captcha frames open separate retries with the token header', async () => {
  let modalCnt = 0
  setCaptcha(async (challenge) => {
    expect(challenge.length).toBeGreaterThan(0)
    const idx = ++modalCnt
    await delay(idx * 15)
    return new Uint8Array([idx, 7])
  })
  const rec = spyFetch()
  const [a, b] = await Promise.all([api.captcha('a'), api.captcha('b')])
  expect(a.startsWith('ok:a:')).toBe(true)
  expect(b.startsWith('ok:b:')).toBe(true)
  // The server decodes the token and echoes its exact bytes as hex.
  const echoed = [a, b].map((val) => val.split(':')[2]).sort()
  expect(echoed).toEqual(['0107', '0207'])
  expect(modalCnt).toBe(2)
  const retryLi = rec.callLi.filter((item) => item.header.get('c'))
  expect(retryLi.length).toBe(2)
  for (const item of retryLi) {
    expect(item.init.credentials).toBe('include')
  }
  const tokenLi = retryLi.map((item) => item.header.get('c')).sort()
  expect(tokenLi).toEqual([b64url([1, 7]), b64url([2, 7])])
}, 30_000)

test('streaming yields in real time and abort stops the producer', async () => {
  const got = []
  const ac = new AbortController()
  const err = await caught(
    (async () => {
      for await (const val of api.stream_num(1000, 5, {
        signal: ac.signal
      })) {
        got.push(val)
        if (got.length === 3) ac.abort()
      }
    })()
  )
  expect(got).toEqual([0, 1, 2])
  expect(err.name).toBe('AbortError')
  await delay(150)
  const first = await api.stream_sent()
  await delay(120)
  const second = await api.stream_sent()
  expect(second).toBe(first)
  expect(second).toBeLessThan(100)
}, 30_000)

test('business errors keep their typed value and status hooks fire', async () => {
  const bad = await caught(api.biz(0))
  expect(bad).toBe(ty.BizErr.BadPassword)
  const locked = await caught(api.biz(1))
  expect(locked).toBe(ty.BizErr.Locked)

  const seen = []
  hookLi.push(onStatus(State.NeedSignin, (err) => seen.push(err.state)))
  hookLi.push(onStatus(State.RateLimit, (err) => seen.push(err.state)))

  const signin = await caught(api.signin())
  expect(signin).toBeInstanceOf(StatusError)
  expect(signin.state).toBe(State.NeedSignin)
  const limit = await caught(api.limit())
  expect(limit).toBeInstanceOf(StatusError)
  expect(limit.state).toBe(State.RateLimit)
  expect(seen).toEqual([State.NeedSignin, State.RateLimit])
}, 30_000)
