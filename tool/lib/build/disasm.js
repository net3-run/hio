// Disassembly scanning for the zero-atomic hot-path audit: locate an objdump,
// split a disassembly into symbol blocks and flag atomic instructions.

import { join } from 'node:path'
import { $, which } from 'zx'
import { ERR_EXEC, ROOT } from '../base/const.js'
import { pathExist } from '../base/fs.js'
import { procRun } from '../proc/run.js'

// x86_64: a `lock` prefix is an atomic read-modify-write, whether it prefixes an
// instruction on the same line or llvm-objdump lists it as a standalone `lock`
// line; an `xchg` with a memory operand is implicitly locked. The register form
// is not atomic.
const X86_ATOMIC = /\block(?:\s|$)/,
  X86_XCHG = /\bxchg\w*\s/,
  // aarch64: LSE single-instruction atomics and LL/SC pairs, including their
  // acquire/release and width suffixes.
  ARM_ATOMIC =
    /\b(?:ldadd|ldclr|ldeor|ldset|ldsmax|ldsmin|ldumax|ldumin|swp|cas|ldxr|ldaxr|stxr|stlxr|ldxp|ldaxp|stxp|stlxp|ldlar|stllr|ldar|ldapr|stlr)(?:[abhlp]{1,3})?\b/,
  // A direct branch to a locally defined symbol: call/return forms plus the
  // sibling-call branches (`b` on AArch64, `jmp` on x86_64) that LLVM emits for
  // a tail call. Indirect branches cannot be resolved statically.
  CALL_TARGET = /\b(?:bl|b|call|jmp)\w*\s+(?:0x)?[0-9a-f]+\s+<([^>+]+)/,
  LABEL = /^([0-9a-fA-F]+) <([^>]+)>:$/,
  INSN = /^\s*[0-9a-fA-F]+:\s+(.*)$/

export const objdumpFind = async () => {
    const [ver, sysroot] = await Promise.all([
        $({ cwd: ROOT, quiet: true })`rustc -vV`.nothrow(),
        $({ cwd: ROOT, quiet: true })`rustc --print sysroot`.nothrow()
      ]),
      host = /^host: (.+)$/m.exec(ver.stdout)?.[1],
      // The rustup llvm-tools component ships an objdump that understands every
      // Rust target, which is more reliable than a host package for a cross
      // binary.
      sysroot_objdump = host
        ? join(
            sysroot.stdout.trim(),
            'lib',
            'rustlib',
            host.trim(),
            'bin',
            'llvm-objdump'
          )
        : '',
      candidate_li = [
        sysroot_objdump,
        await which('llvm-objdump', { nothrow: true }),
        await which('objdump', { nothrow: true })
      ]
    for (const path of candidate_li) {
      if (path && (await pathExist(path))) return path
    }
    return ''
  },
  disasmRun = async (objdump, bin) => {
    const out = await procRun(
      $({
        cwd: ROOT,
        quiet: true
      })`${objdump} -d --no-show-raw-insn ${bin}`.nothrow()
    )
    return { code: out.exitCode, text: out.stdout }
  },
  // Map every labelled function to its instruction lines.
  blockParse = (text) => {
    const block_map = new Map()
    let cur = null
    for (const line of text.split('\n')) {
      const label = LABEL.exec(line)
      if (label !== null) {
        cur = []
        block_map.set(label[2], cur)
        continue
      }
      const insn = INSN.exec(line)
      if (insn !== null && cur !== null) cur.push(insn[1].trim())
    }
    return block_map
  },
  atomicHit = (insn, arch) =>
    arch === 'x86_64'
      ? X86_ATOMIC.test(insn) || (X86_XCHG.test(insn) && insn.includes('('))
      : ARM_ATOMIC.test(insn),
  // Compiler-generated drop glue of a foreign-crate type may inline an atomic
  // refcount step that only runs on an error branch the measured path never
  // takes, and the host crate cannot remove it without changing that crate's
  // public API. The statically linked C allocator carries the same class of
  // artifact: musl's `free` takes a spin lock whose LL/SC pair lives in the
  // binary. Documented exceptions live here, mirroring the residual `free`
  // notes in hio/benches/audit_atomic.rs.
  // `drop_glue` is the by-value drop shim; `drop_slow` is the out-of-line
  // `Arc<dyn Trait>` teardown that decrements the foreign refcount.
  FOREIGN_DROP_GLUE_RE = /(?:drop_glue.*6rustls|6rustls.*drop_slow)/,
  // std registers a thread-local destructor for the per-core executor state on
  // first entry; the registration is a one-time std-internal path, not a hot
  // loop instruction.
  STD_TLS_RE = /3std3sys12thread_local11destructors/,
  // compiler-rt outlines large atomic RMWs into __aarch64_<op>N_<order>
  // helpers; the body is foreign runtime code reached only from the already
  // exempted foreign drop glue.
  RUNTIME_ATOMIC_RE =
    /^__aarch64_(?:ldadd|ldclr|ldeor|ldset|ldsmax|ldsmin|ldumax|ldumin|swp|cas)\d+_(?:acq|rel|relax)$/,
  C_ALLOCATOR_SET = new Set([
    'free',
    'malloc',
    'realloc',
    'calloc',
    'aligned_alloc'
  ])

// Walk from every block whose label contains a requested symbol name and follow
// direct calls up to `depth` levels, so a helper reached from a hot path is
// audited with it.
export const atomicScan = (block_map, symbol_li, arch, depth) => {
  // Lowest level each block was reached at. A block first reached at the depth
  // limit must stay expandable when a later root reaches it shallower, so the
  // first visit cannot be recorded as a permanent `visited` mark.
  const visited_map = new Map(),
    hit_li = [],
    missing_li = [],
    queue_li = []
  for (const symbol of symbol_li) {
    const matched_li = [...block_map.keys()].filter((label) =>
      label.includes(symbol)
    )
    if (matched_li.length === 0) {
      missing_li.push(symbol)
      continue
    }
    for (const label of matched_li) queue_li.push([label, 0])
  }
  while (queue_li.length !== 0) {
    const [label, level] = queue_li.pop()
    const seen = visited_map.get(label)
    if (seen !== undefined && seen <= level) continue
    visited_map.set(label, level)
    const insn_li = block_map.get(label)
    // The first visit records every hit once; a later shallower visit only
    // expands callees that the depth-limited first visit had to skip.
    if (seen === undefined) {
      for (const insn of insn_li) {
        if (
          atomicHit(insn, arch) &&
          !FOREIGN_DROP_GLUE_RE.test(label) &&
          !STD_TLS_RE.test(label) &&
          !RUNTIME_ATOMIC_RE.test(label) &&
          !C_ALLOCATOR_SET.has(label)
        ) {
          hit_li.push({ symbol: label, insn })
        }
      }
    }
    if (level >= depth) continue
    for (const insn of insn_li) {
      const target = CALL_TARGET.exec(insn)?.[1]
      if (
        target !== undefined &&
        block_map.has(target) &&
        (visited_map.get(target) ?? Infinity) > level + 1
      ) {
        queue_li.push([target, level + 1])
      }
    }
  }
  return { visited_li: [...visited_map.keys()].sort(), hit_li, missing_li }
}

// Disassembles one binary into `{ label: body }` where every body keeps only
// clean instruction lines, so the text of a single symbol feeds llvm-mca
// directly and an `includes` match finds a symbol inside its mangled label.
export const symbolTextMap = async (bin) => {
  const objdump = await objdumpFind()
  if (objdump === '')
    return { code: ERR_EXEC, text_map: new Map(), err: 'no objdump found' }
  const { code, text } = await disasmRun(objdump, bin)
  const text_map = new Map()
  if (code !== 0) return { code, text_map, err: text }
  for (const [label, insn_li] of blockParse(text)) {
    text_map.set(label, insn_li.join('\n'))
  }
  return { code, text_map, err: '' }
}
