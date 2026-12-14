import { expect, test } from 'bun:test'

import { atomicScan } from './disasm.js'

test('follows direct tail-call branches on both architectures', () => {
  for (const [arch, branch, atomic] of [
    ['aarch64', 'b 0x20 <tail>', 'ldadd w0, w1, [x2]'],
    ['x86_64', 'jmp 0x20 <tail>', 'lock incl (%%rax)']
  ]) {
    const block_map = new Map([
      ['root', ['nop', branch]],
      ['tail', [atomic]]
    ])
    const { hit_li, visited_li } = atomicScan(block_map, ['root'], arch, 2)
    expect(hit_li).toHaveLength(1)
    expect(visited_li).toContain('tail')
  }
})

test('re-expands a block first reached at the depth limit', () => {
  const block_map = new Map([
    ['rootA', ['call 0x10 <mid>']],
    ['mid', ['call 0x20 <leaf>']],
    ['leaf', ['lock incl (%%rax)']]
  ])
  for (const symbol_li of [
    ['rootA', 'mid'],
    ['mid', 'rootA']
  ]) {
    expect(atomicScan(block_map, symbol_li, 'x86_64', 1).hit_li).toHaveLength(1)
  }
})

test('reports an unknown requested symbol', () => {
  const { missing_li, hit_li } = atomicScan(new Map(), ['absent'], 'x86_64', 2)
  expect(missing_li).toEqual(['absent'])
  expect(hit_li).toHaveLength(0)
})
