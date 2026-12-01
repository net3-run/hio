import { expect, test } from 'bun:test'

import {
  MODE_ALL,
  MODE_HOST,
  MODE_LOCAL,
  MODE_RENDER,
  cliParse,
  hostName,
  linuxNoMusl,
  parityGuard,
  routeText
} from './bench.js'

const hostRow = (name, parity, os = 'linux', arch = 'x86_64') => [
  name,
  { parity, meta: { os, arch, cpu: 8 }, row_li: [] }
]

test('cliParse supports all, local, host, render, and offline across modes', () => {
  expect(cliParse([])).toEqual({
    mode: MODE_ALL,
    route_arg_li: [],
    local_name: '',
    offline: false,
    timeout_sec: 1800
  })
  expect(cliParse(['--all', '--offline'])).toEqual({
    mode: MODE_ALL,
    route_arg_li: [],
    local_name: '',
    offline: true,
    timeout_sec: 1800
  })
  expect(cliParse(['--local'])).toEqual({
    mode: MODE_LOCAL,
    route_arg_li: [],
    local_name: 'local',
    offline: false,
    timeout_sec: 1800
  })
  expect(cliParse(['--local', 'c1', '--offline'])).toEqual({
    mode: MODE_LOCAL,
    route_arg_li: [],
    local_name: 'c1',
    offline: true,
    timeout_sec: 1800
  })
  expect(
    cliParse(['--local', '--name', 'c1', '--offline', '--timeout', '600'])
  ).toEqual({
    mode: MODE_LOCAL,
    route_arg_li: [],
    local_name: 'c1',
    offline: true,
    timeout_sec: 600
  })
  expect(cliParse(['--host', 'n1, sea', '--offline'])).toEqual({
    mode: MODE_HOST,
    route_arg_li: ['n1', 'sea'],
    local_name: '',
    offline: true,
    timeout_sec: 1800
  })
  expect(cliParse(['--render', '--offline'])).toEqual({
    mode: MODE_RENDER,
    route_arg_li: [],
    local_name: '',
    offline: true,
    timeout_sec: 1800
  })
})

test('cliParse rejects invalid combinations and unsafe names', () => {
  expect(() => cliParse(['--timeout', '0'])).toThrow()
  expect(() => cliParse(['--name', 'c1'])).toThrow()
  expect(() => cliParse(['--local', '../bad'])).toThrow()
  expect(() => cliParse(['--local', '.hidden'])).toThrow()
  expect(() => cliParse(['--host', ','])).toThrow()
  expect(() => cliParse(['--bogus'])).toThrow()
})

test('linuxNoMusl and routeText disable musl on Linux routes', () => {
  expect(linuxNoMusl('x86_64-unknown-linux-musl', true)).toBe('')
  expect(linuxNoMusl('aarch64-unknown-linux-musl', false)).toBe(
    'aarch64-unknown-linux-gnu'
  )
  expect(linuxNoMusl('aarch64-apple-darwin', true)).toBe('aarch64-apple-darwin')
  expect(
    routeText({
      run_host: { name: 'c1' },
      build_host: { name: 'c1' },
      target: 'x86_64-unknown-linux-musl',
      same_host: true
    })
  ).toBe('c1')
  expect(
    routeText({
      run_host: { name: 'n1' },
      build_host: { name: 'c1' },
      target: 'aarch64-unknown-linux-musl',
      same_host: false
    })
  ).toBe('n1@c1:aarch64-unknown-linux-gnu')
  expect(hostName('n1@c1:aarch64-unknown-linux-gnu')).toBe('n1')
})

test('parityGuard warns on stale unrelated caches in partial runs and rejects mismatched active runs', () => {
  const mixed_li = [hostRow('c1', 'new_hash'), hostRow('c2', 'old_hash')]
  expect(() => parityGuard(mixed_li, true, ['c1'])).not.toThrow()
  expect(() => parityGuard(mixed_li, false, ['c1', 'c2'])).toThrow()
  expect(() => parityGuard(mixed_li, true, ['c1', 'c2'])).toThrow()
})
