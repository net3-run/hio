#!/usr/bin/env -S bun
// Compile every capability slice in isolation and promote dead code and unused
// imports to hard errors.
//
// The gate is passed through `cargo clippy -- <lint>`: Cargo forwards those
// arguments to rustc for the selected package only, so they really reach the
// crate under test while the per-target `rustflags` in `.cargo/config.toml`
// (`+aes,+sse2` / `+aes,+neon`) stay in force. Setting RUSTFLAGS instead would
// override those per-target flags and silently drop the CPU feature contract.

import { exit, stderr } from 'node:process'
import { $ } from 'zx'
import { CORE_PKG_LI, ERR_EXEC, ROOT, ST_OK } from './lib/base/const.js'
import { cliEmpty } from './lib/cli/arg.js'
import { cleanAdd, cleanAll } from './lib/proc/clean.js'
import { crossEnv } from './lib/proc/cross.js'
import { binCheck } from './lib/proc/run.js'
import { sigTrap } from './lib/proc/signal.js'

$.verbose = 1

cliEmpty(
  'tool/sliceCheck.js',
  'Compile every capability slice in isolation and promote dead code and unused\nimports to hard errors.'
)

// The cross-build wrapper directory is removed by an exit listener inside
// `crossEnv`, which a signal termination skips. Registering the same cleanup
// with the shared registry lets the signal handler drain it, and the set keeps
// the repeated lookups of one triple from queueing it again.
const sigStopping = sigTrap(cleanAll),
  clean_seen = new Set(),
  envOf = async (triple) => {
    const { env, cleanup } = await crossEnv(triple)
    if (!clean_seen.has(cleanup)) {
      clean_seen.add(cleanup)
      cleanAdd(cleanup)
    }
    return env
  }

// Platform-neutral layer packages plus the proc-macro crate. `hio` itself is
// covered by the feature-slice matrix below.
const PKG_LI = [
    ...CORE_PKG_LI,
    'hio_macro',
    'hio_posix',
    'hio_linux_sys',
    'hio_fsblock',
    'hio_reactor',
    'hio_epoll',
    'hio_uring'
  ],
  // Host slices of the low-memory base packages: `hio_slab` adds its default
  // `std` layer, `hio_buf` its optional `bytes` interop and `hio_queue` its
  // shared-memory queues. The `base` slice of each already runs through
  // `PKG_LI`, so these tables list only the slices built on top of it.
  SLAB_SLICE_LI = ['std'],
  BUF_SLICE_LI = ['bytes', 'std', 'std,bytes'],
  QUEUE_SLICE_LI = ['shm', 'std', 'std,shm'],
  // Every single feature slice of the `hio` assembly facade.
  SLICE_LI = [
    'macro',
    'mock',
    'sync',
    'mesh',
    'chan',
    'bytes',
    'net',
    'tcp',
    'udp',
    'uds',
    'shm',
    'watch',
    'ext',
    'pass',
    'bare',
    'proc',
    'tty',
    'signal',
    'dns',
    'fs',
    'tls',
    'req',
    'req-json',
    'full'
  ],
  // Slices shared by each platform backend and by the facade on that target.
  CORE_SLICE_LI = ['net', 'tcp', 'udp', 'uds', 'fs'],
  // Capability slices of the shared readiness engine, which has no file layer.
  REACTOR_SLICE_LI = ['net', 'tcp', 'udp', 'uds'],
  // Capability slices of the shared POSIX base.
  POSIX_SLICE_LI = ['net', 'tcp', 'udp', 'uds', 'fs', 'tty', 'signal'],
  // Capability slices of the Linux-only OS primitives, all Linux gated.
  LINUX_SYS_SLICE_LI = ['fs', 'ktls', 'proc', 'signal', 'shm', 'watch'],
  // Capability slices of the Linux completion backend, including the kernel
  // TLS promise and the two-sided combine that `SendFileDriver` adds on top of
  // the file and TCP slices.
  URING_SLICE_LI = [
    'net',
    'tcp',
    'udp',
    'uds',
    'fs',
    'watch',
    'shm',
    'proc',
    'tty',
    'signal',
    'ktls',
    'fs,tcp',
    'tcp,ktls'
  ],
  // Capability slices of the Linux readiness backend, including the two-sided
  // combine that `SendFileDriver` adds on top of the file and TCP slices.
  EPOLL_SLICE_LI = [
    'net',
    'tcp',
    'udp',
    'uds',
    'fs',
    'watch',
    'shm',
    'proc',
    'tty',
    'signal',
    'fs,tcp'
  ],
  // macOS exposes native directory/process/raw-fd watching, POSIX SHM,
  // posix_spawn, TTY and signals, plus the two-sided file + TCP combine that
  // `SendFileDriver` adds.
  MAC_SLICE_LI = [
    ...CORE_SLICE_LI,
    'watch',
    'shm',
    'proc',
    'tty',
    'signal',
    'fs,tcp'
  ],
  // The selector crate refuses a build with neither event loop, so every
  // direct slice names at least one backend. The dual slice proves the
  // cross-backend forwarding arms compile.
  LINUX_BACKEND_LI = ['uring', 'poll', 'uring,poll'],
  // Capability features the Linux backend can enable one at a time. Each one is
  // also compiled on top of the dual-backend selector so the forwarding arms of
  // both loops are exercised together. `ktls` takes part only in the full
  // completion slice because kernel TLS is orthogonal to the readiness loop.
  LINUX_FEAT_LI = [
    'net',
    'tcp',
    'udp',
    'uds',
    'fs',
    'watch',
    'shm',
    'proc',
    'tty',
    'signal'
  ],
  LINUX_SLICE_LI = [
    ...LINUX_BACKEND_LI,
    ...LINUX_FEAT_LI.map((feat) => 'uring,poll,' + feat),
    // The two-sided file + TCP combine that `SendFileDriver` adds on top of
    // both loops.
    'uring,poll,fs,tcp',
    'poll,net,tcp,udp,uds,fs,watch,shm,proc,tty,signal',
    'uring,net,tcp,udp,uds,fs,watch,shm,proc,tty,ktls,signal'
  ],
  // One representative slice per backend on the ARM cross-check.
  ARM_LINUX_SLICE_LI = [
    'uring,poll',
    'uring,poll,net',
    'uring,poll,fs',
    'poll,net,fs'
  ],
  LINUX_HIO_SLICE_LI = [
    ...CORE_SLICE_LI,
    'watch',
    'shm',
    'proc',
    'tty',
    'tls',
    'signal'
  ],
  // Windows adds console signal handling on top of the shared slices.
  WIN_SLICE_LI = [...CORE_SLICE_LI, 'watch', 'shm', 'proc', 'tty', 'signal'],
  // rustc lints promoted to errors for the crate under test.
  LINT_LI = ['-D', 'dead_code', '-D', 'unused_imports'],
  TRIPLE_LINUX = 'x86_64-unknown-linux-musl',
  // The ARM Linux triple is part of the development host's installed target
  // set, so the cross-check below needs no extra toolchain.
  TRIPLE_LINUX_ARM = 'aarch64-unknown-linux-musl',
  TRIPLE_MACOS = 'aarch64-apple-darwin',
  TRIPLE_WIN = 'aarch64-pc-windows-msvc',
  // Bare-metal triples carry no operating system and no standard library, so
  // they compile the driver against `core` and `alloc` only.
  TRIPLE_BARE_ARM = 'aarch64-unknown-none',
  TRIPLE_BARE_X64 = 'x86_64-unknown-none',
  // The no-feature slice of every package.
  SLICE_BASE = 'base',
  // Every capability slice of the bare-metal driver: each optional layer alone,
  // the watch combinations that pair it with signal or proc, and the combined
  // image that enables every hook layer at once.
  BARE_SLICE_LI = [
    SLICE_BASE,
    'fs',
    'net',
    'watch',
    'shm',
    'proc',
    'tty',
    'signal',
    'watch,signal',
    'watch,proc',
    'fs,net,watch',
    'fs,net,watch,shm,proc,tty,signal'
  ],
  // The ARM cross-check compiles one representative slice per layer: the bare
  // base plus the filesystem and network capabilities shared by every Linux
  // backend. The full matrix stays on the x86_64 triple.
  ARM_SLICE_LI = [SLICE_BASE, 'net', 'fs'],
  // Compile one package slice with every default feature disabled.
  sliceCheck = async (pkg, triple, slice) => {
    const env = await envOf(triple),
      cmd_li = [
        'cargo',
        'clippy',
        '--quiet',
        '-p',
        pkg,
        '--no-default-features',
        '--lib'
      ]
    if (slice !== SLICE_BASE) cmd_li.push('--features', slice)
    if (triple !== '') cmd_li.push('--target', triple)
    cmd_li.push('--', ...LINT_LI)
    console.log(
      '==> ' + pkg + (triple === '' ? '' : ' @ ' + triple) + ' [' + slice + ']'
    )
    const { exitCode } = await $({ cwd: ROOT, env })`${cmd_li}`.nothrow()
    if (exitCode !== ST_OK) {
      stderr.write(
        'error: ' +
          pkg +
          ' slice "' +
          slice +
          '" failed (exit ' +
          (exitCode ?? ERR_EXEC) +
          ')\n'
      )
      exit(exitCode ?? ERR_EXEC)
    }
  },
  sliceEach = async (pkg, triple, slice_li) => {
    for (const slice of slice_li) {
      await sliceCheck(pkg, triple, slice)
    }
  }

await binCheck(['cargo'])

console.log('==> platform-neutral packages')
for (const pkg of PKG_LI) {
  await sliceCheck(pkg, '', SLICE_BASE)
}
await sliceEach('hio_slab', '', SLAB_SLICE_LI)
await sliceEach('hio_buf', '', BUF_SLICE_LI)
await sliceEach('hio_queue', '', QUEUE_SLICE_LI)
await sliceCheck('hio_chan', '', 'rt')

console.log('==> hio feature slices')
await sliceCheck('hio_runtime', '', SLICE_BASE)
await sliceEach('hio_runtime', '', SLICE_LI)

console.log('==> ' + TRIPLE_LINUX + ' POSIX base slices')
await sliceEach('hio_posix', TRIPLE_LINUX, [SLICE_BASE, ...POSIX_SLICE_LI])
await sliceCheck('hio_fsblock', TRIPLE_LINUX, SLICE_BASE)
await sliceEach('hio_reactor', TRIPLE_LINUX, [SLICE_BASE, ...REACTOR_SLICE_LI])

console.log('==> ' + TRIPLE_LINUX + ' Linux OS primitive slices')
await sliceEach('hio_linux_sys', TRIPLE_LINUX, [
  SLICE_BASE,
  ...LINUX_SYS_SLICE_LI
])

console.log('==> ' + TRIPLE_LINUX + ' backend slices')
await sliceEach('hio_uring', TRIPLE_LINUX, [SLICE_BASE, ...URING_SLICE_LI])
await sliceEach('hio_epoll', TRIPLE_LINUX, [SLICE_BASE, ...EPOLL_SLICE_LI])
await sliceEach('hio_linux', TRIPLE_LINUX, LINUX_SLICE_LI)
await sliceEach('hio_runtime', TRIPLE_LINUX, [
  SLICE_BASE,
  ...LINUX_HIO_SLICE_LI
])

console.log('==> ' + TRIPLE_LINUX_ARM + ' backend slices')
await sliceEach('hio_posix', TRIPLE_LINUX_ARM, ARM_SLICE_LI)
await sliceCheck('hio_fsblock', TRIPLE_LINUX_ARM, SLICE_BASE)
await sliceEach('hio_reactor', TRIPLE_LINUX_ARM, [SLICE_BASE, 'net'])
await sliceEach('hio_linux_sys', TRIPLE_LINUX_ARM, [
  SLICE_BASE,
  ...LINUX_SYS_SLICE_LI
])
await sliceEach('hio_uring', TRIPLE_LINUX_ARM, ARM_SLICE_LI)
await sliceEach('hio_epoll', TRIPLE_LINUX_ARM, ARM_SLICE_LI)
await sliceEach('hio_linux', TRIPLE_LINUX_ARM, ARM_LINUX_SLICE_LI)

console.log('==> ' + TRIPLE_MACOS + ' backend slices')
await sliceEach('hio_posix', TRIPLE_MACOS, [SLICE_BASE, ...POSIX_SLICE_LI])
await sliceCheck('hio_fsblock', TRIPLE_MACOS, SLICE_BASE)
await sliceEach('hio_reactor', TRIPLE_MACOS, [SLICE_BASE, ...REACTOR_SLICE_LI])
await sliceEach('hio_linux_sys', TRIPLE_MACOS, [
  SLICE_BASE,
  ...LINUX_SYS_SLICE_LI
])
await sliceEach('hio_mac', TRIPLE_MACOS, [SLICE_BASE, ...MAC_SLICE_LI])
await sliceEach('hio_runtime', TRIPLE_MACOS, [SLICE_BASE, ...MAC_SLICE_LI])

console.log('==> hio_bare host slices')
// The `base` slice already ran through `PKG_LI`; the bare-metal triples below
// still take the full matrix including it.
await sliceEach(
  'hio_bare',
  '',
  BARE_SLICE_LI.filter((slice) => slice !== SLICE_BASE)
)

console.log('==> bare-metal low-memory slices')
await sliceCheck('hio_slab', TRIPLE_BARE_ARM, SLICE_BASE)
await sliceEach('hio_buf', TRIPLE_BARE_ARM, [SLICE_BASE, 'bytes'])
await sliceEach('hio_queue', TRIPLE_BARE_ARM, [SLICE_BASE, 'shm'])
await sliceCheck('hio_slab', TRIPLE_BARE_X64, SLICE_BASE)
await sliceEach('hio_buf', TRIPLE_BARE_X64, [SLICE_BASE, 'bytes'])
await sliceEach('hio_queue', TRIPLE_BARE_X64, [SLICE_BASE, 'shm'])

console.log('==> bare-metal driver slices')
await sliceEach('hio_bare', TRIPLE_BARE_ARM, BARE_SLICE_LI)
await sliceEach('hio_bare', TRIPLE_BARE_X64, BARE_SLICE_LI)

console.log('==> ' + TRIPLE_WIN + ' backend slices')
// The shared POSIX base keeps only its platform-neutral error type here, which
// proves every capability slice stays free of Unix-only dependencies on a
// non-Unix target.
await sliceEach('hio_posix', TRIPLE_WIN, [SLICE_BASE, ...POSIX_SLICE_LI])
await sliceCheck('hio_fsblock', TRIPLE_WIN, SLICE_BASE)
await sliceCheck('hio_reactor', TRIPLE_WIN, SLICE_BASE)
await sliceEach('hio_linux_sys', TRIPLE_WIN, [
  SLICE_BASE,
  ...LINUX_SYS_SLICE_LI
])
await sliceEach('hio_win', TRIPLE_WIN, [SLICE_BASE, ...WIN_SLICE_LI])
await sliceEach('hio_runtime', TRIPLE_WIN, [SLICE_BASE, ...WIN_SLICE_LI])

// The signal handler owns both the cleanup and the signal exit code; exiting
// here would truncate its cleanup and replace the code with a plain success.
if (sigStopping()) await new Promise(() => {})

console.log('==> slice check passed')
