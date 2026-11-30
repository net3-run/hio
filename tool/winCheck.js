#!/usr/bin/env -S bun
// Clippy the Windows backend and the assembly facade for every Windows triple
// of the inventory, so Windows-only code cannot rot while the day-to-day
// development host is macOS.

import { exit } from 'node:process'
import { $ } from 'zx'
import { ERR_EXEC, OS_WIN, ROOT, ST_OK } from './lib/base/const.js'
import { cliEmpty } from './lib/cli/arg.js'
import { hostLoad } from './lib/host/host.js'
import { binCheck } from './lib/proc/run.js'

$.verbose = 1

cliEmpty(
  'tool/winCheck.js',
  'Clippy the Windows backend and the assembly facade for every Windows\ntriple of the inventory.'
)

// The reference triple of the Windows backend; the inventory contributes any
// further triple such as x86_64-pc-windows-msvc.
const TRIPLE_MSVC = 'aarch64-pc-windows-msvc',
  // Windows-capable facade slice. `--all-features` would enable `hio/tls`, and
  // the facade test targets always link the `rcgen` and `rustls`
  // dev-dependencies; both paths build `ring`, whose MSVC C sources cannot be
  // assembled from this macOS host.
  HIO_FEATURE =
    'net,tcp,udp,uds,fs,watch,shm,proc,tty,signal,sync,mesh,chan,bytes,dns'

await binCheck(['cargo'])

const host_li = await hostLoad(null),
  triple_li = [
    ...new Set([
      TRIPLE_MSVC,
      ...host_li.filter((host) => host.os === OS_WIN).map((host) => host.target)
    ])
  ]

for (const triple of triple_li) {
  console.log('==> hio_win (' + triple + ')')
  // `--all-targets` covers the unit tests, the integration tests and the
  // example, so a Windows-only regression fails here instead of on a real
  // host. A failure keeps its exact exit status: the rustc diagnostics stay on
  // stderr untouched and nothing is retried or swallowed.
  const win = await $({
    cwd: ROOT
  })`cargo +nightly clippy --locked -p hio_win --all-features --all-targets --target ${triple} -- -D warnings -W clippy::absolute_paths`.nothrow()
  if (win.exitCode !== ST_OK) exit(win.exitCode ?? ERR_EXEC)

  console.log('==> hio (' + triple + ')')
  // The facade stays library-only for the reason above: only a library build
  // avoids the test dev-dependencies. The slice still wires every capability
  // the Windows backend serves.
  const facade = await $({
    cwd: ROOT
  })`cargo +nightly clippy --locked -p hio_runtime --no-default-features --features ${HIO_FEATURE} --lib --target ${triple} -- -D warnings -W clippy::absolute_paths`.nothrow()
  if (facade.exitCode !== ST_OK) exit(facade.exitCode ?? ERR_EXEC)
}

console.log('==> windows check passed')
