#!/usr/bin/env -S bun
// One-command multi-host and local benchmark driver for hio_bench.
//
// Usage:
//   ./bench/bench/bench.js                    # every BENCH host of ~/.config/action/bench.js
//   ./bench/bench/bench.js --local [name]     # run natively on this host (default: local)
//   ./bench/bench/bench.js --local --name c1  # run natively and write data/c1.json
//   ./bench/bench/bench.js --host n1          # update one named host only
//   ./bench/bench/bench.js --host n1,sea      # update comma-separated hosts only
//   ./bench/bench/bench.js --render           # re-render docs from cached data
//   ./bench/bench/bench.js --offline          # reuse existing SVG links, skip upload (all modes)
//   ./bench/bench/bench.js --timeout 1800     # per-host wall clock limit in seconds

import { mkdir, mkdtemp, readdir, rename, rm } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import { SCENE_BENCH, errThrow } from '@i18n.site/rs.action/const.js'
import { confLoad } from '@i18n.site/rs.action/conf/load.js'
import { confMerge, projectConfLoad } from '@i18n.site/rs.action/conf/merge.js'
import { routeLiResolve } from '@i18n.site/rs.action/conf/route.js'
import { benchRun } from '@i18n.site/rs.action/run/bench.js'
import { parityAssert } from '@i18n.site/rs.action/util/benchMd.js'

import { crateGen, crateXmlLi } from './crateGen.js'
import { mdGen, xmlDetail, xmlOverview } from './mdGen.js'

const ROOT = resolve(import.meta.dirname, '..'),
  WS_ROOT = resolve(ROOT, '..'),
  DATA_DIR = join(ROOT, 'bench', 'data'),
  MD_DIR = join(ROOT, 'i18n', 'zh', 'bench'),
  PKG_NAME = 'hio_bench',
  EXAMPLE_NAME = 'bench',
  PROFILE_NAME = 'bench',
  BENCH_FEAT = 'bench',
  LOCAL_DEFAULT = 'local',
  ERR_ARG = 1,
  ERR_PARITY = 2,
  ERR_HOST = 3,
  // One old phone runs a whole matrix in tens of minutes; the default only
  // catches a wedged host, not a slow one.
  DEFAULT_TIMEOUT_SEC = 1800,
  ERR_TIMEOUT = 4,
  MODE_ALL = 1,
  MODE_HOST = 2,
  MODE_LOCAL = 3,
  MODE_RENDER = 4,
  MUSL_SUFFIX = '-unknown-linux-musl',
  GNU_SUFFIX = '-unknown-linux-gnu'

const nameValid = (raw) => {
    const trimmed = typeof raw === 'string' ? raw.trim() : ''
    if (
      !trimmed ||
      trimmed.includes('/') ||
      trimmed.includes('\\') ||
      trimmed.includes('..') ||
      trimmed.startsWith('.') ||
      trimmed.startsWith('-')
    ) {
      errThrow(ERR_ARG, 'invalid host result name: ' + raw)
    }
    return trimmed
  },
  flagTake = (arg_li, flag, parseFn) => {
    const idx = arg_li.indexOf(flag)
    if (idx === -1) return [undefined, arg_li]
    const raw = arg_li[idx + 1]
    if (raw === undefined) {
      errThrow(ERR_ARG, flag + ' requires a value')
    }
    return [parseFn(raw), [...arg_li.slice(0, idx), ...arg_li.slice(idx + 2)]]
  },
  cliParse = (arg_li) => {
    const offline = arg_li.includes('--offline')
    let rest_li = arg_li.filter((arg) => arg !== '--offline')
    const [timeout_raw, after_timeout] = flagTake(
      rest_li,
      '--timeout',
      (raw) => {
        const sec = Number(raw)
        if (!Number.isInteger(sec) || sec <= 0) {
          errThrow(ERR_ARG, '--timeout expects positive seconds, got ' + raw)
        }
        return sec
      }
    )
    rest_li = after_timeout
    const [name_arg, after_name] = flagTake(rest_li, '--name', nameValid)
    rest_li = after_name
    const timeout_sec = timeout_raw ?? DEFAULT_TIMEOUT_SEC
    if (
      name_arg === undefined &&
      (!rest_li.length || (rest_li.length === 1 && rest_li[0] === '--all'))
    ) {
      return {
        mode: MODE_ALL,
        route_arg_li: [],
        local_name: '',
        offline,
        timeout_sec
      }
    }
    if (rest_li[0] === '--local') {
      if (rest_li.length === 1) {
        return {
          mode: MODE_LOCAL,
          route_arg_li: [],
          local_name: name_arg ?? LOCAL_DEFAULT,
          offline,
          timeout_sec
        }
      }
      if (rest_li.length === 2 && name_arg === undefined) {
        return {
          mode: MODE_LOCAL,
          route_arg_li: [],
          local_name: nameValid(rest_li[1]),
          offline,
          timeout_sec
        }
      }
    }
    if (name_arg !== undefined) {
      errThrow(ERR_ARG, '--name only applies to --local')
    }
    if (rest_li.length === 1 && rest_li[0] === '--render') {
      return {
        mode: MODE_RENDER,
        route_arg_li: [],
        local_name: '',
        offline,
        timeout_sec
      }
    }
    if (rest_li.length === 2 && rest_li[0] === '--host') {
      const host_arg_li = rest_li[1]
        .split(',')
        .map((item) => item.trim())
        .filter(Boolean)
      if (!host_arg_li.length) {
        errThrow(
          ERR_ARG,
          '--host expects non-empty host list, got ' + rest_li[1]
        )
      }
      return {
        mode: MODE_HOST,
        route_arg_li: host_arg_li,
        local_name: '',
        offline,
        timeout_sec
      }
    }
    errThrow(ERR_ARG, 'unknown bench arguments: ' + arg_li.join(' '))
  },
  // Disables musl on Linux targets so benchmarks always measure native glibc.
  linuxNoMusl = (target, same_host) => {
    if (!target || !target.endsWith(MUSL_SUFFIX)) return target ?? ''
    if (same_host) return ''
    return target.slice(0, -MUSL_SUFFIX.length) + GNU_SUFFIX
  },
  // A `run@build[:target]` route names its result file after the run host.
  hostName = (route) => route.split(/[@:]/)[0],
  // Rebuilds route text after stripping musl Linux targets, keeping the exact
  // resolved route set so `benchRun` shares build barriers and host queues.
  routeText = ({ run_host, build_host, target, same_host }) => {
    const clean_target = linuxNoMusl(target, same_host)
    return (
      run_host.name +
      (same_host
        ? clean_target
          ? ':' + clean_target
          : ''
        : '@' + build_host.name + (clean_target ? ':' + clean_target : ''))
    )
  },
  // A wedged run must not hold the render hostage. Runs optional abort callback
  // (e.g. `proc.kill()`) so timed-out local children terminate promptly.
  withTimeout = (promise, timeout_sec, label, onTimeout) => {
    let timer
    const guard = new Promise((_, reject) => {
      // setTimeout fires immediately for delays above 2^31-1 ms.
      timer = setTimeout(
        () => {
          onTimeout?.()
          reject([
            ERR_TIMEOUT,
            label + ' exceeded ' + timeout_sec + 's, dropped'
          ])
        },
        Math.min(timeout_sec * 1000, 2 ** 31 - 1)
      )
    })
    return Promise.race([promise, guard]).finally(() => clearTimeout(timer))
  },
  spawnRead = async (cmd_li, timeout_sec, label) => {
    const proc = Bun.spawn(cmd_li, {
      cwd: WS_ROOT,
      stdout: 'pipe',
      stderr: 'inherit'
    })
    return withTimeout(
      Promise.all([new Response(proc.stdout).text(), proc.exited]),
      timeout_sec,
      label,
      () => proc.kill()
    )
  },
  localBuild = async (timeout_sec, label) => {
    const [stdout_text, exit_code] = await spawnRead(
      [
        'cargo',
        'build',
        '--profile',
        PROFILE_NAME,
        '--message-format=json',
        '-p',
        PKG_NAME,
        '--example',
        EXAMPLE_NAME,
        '--features',
        BENCH_FEAT
      ],
      timeout_sec,
      label
    )
    if (exit_code !== 0) {
      errThrow(ERR_HOST, 'local cargo build exited with code ' + exit_code)
    }
    let exe_path = ''
    for (const line of stdout_text.split('\n')) {
      if (!line.startsWith('{')) continue
      let msg
      try {
        msg = JSON.parse(line)
      } catch {
        continue
      }
      if (
        msg.reason === 'compiler-artifact' &&
        msg.target?.name === EXAMPLE_NAME &&
        Array.isArray(msg.target?.kind) &&
        msg.target.kind.includes('example') &&
        msg.executable
      ) {
        exe_path = msg.executable
      }
    }
    if (!exe_path) {
      errThrow(
        ERR_HOST,
        'cargo build produced no ' + EXAMPLE_NAME + ' executable'
      )
    }
    return exe_path
  },
  runLocal = async (local_name, timeout_sec) => {
    try {
      const exe_path = await localBuild(
          timeout_sec,
          'local build (' + local_name + ')'
        ),
        [stdout_text, exit_code] = await spawnRead(
          [exe_path, '--json'],
          timeout_sec,
          'local bench (' + local_name + ')'
        )
      if (exit_code !== 0) {
        errThrow(ERR_HOST, exe_path + ' --json exited with code ' + exit_code)
      }
      // Validate payload parses before overwriting cached host data.
      JSON.parse(stdout_text)
      const out_path = join(DATA_DIR, local_name + '.json'),
        tmp_path = out_path + '.tmp'
      await Bun.write(tmp_path, stdout_text)
      await rename(tmp_path, out_path)
      console.log('collected ' + local_name + ' -> ' + out_path)
      return []
    } catch (reason) {
      return [[local_name, reason]]
    }
  },
  // Stages collected host outputs in a temporary directory and atomically swaps
  // only the hosts that succeeded, leaving untouched and prior caches intact.
  runAll = async (route_spec_li, timeout_sec) => {
    const stage_dir = await mkdtemp(join(DATA_DIR, '.run-')),
      budget_sec = timeout_sec * Math.max(1, route_spec_li.length)
    try {
      const { result_li } = await withTimeout(
        benchRun({
          cwd: ROOT,
          host_li: route_spec_li,
          pkg_name: PKG_NAME,
          example_name: EXAMPLE_NAME,
          out_dir: stage_dir,
          out_file_fn: (host) => host.name + '.json',
          capture_stdout: true,
          cmd_arg_li: ['--json']
        }),
        budget_sec,
        'bench run'
      )
      for (const [host, staged_path] of result_li) {
        const dst_path = join(DATA_DIR, host.name + '.json')
        await rename(staged_path, dst_path)
        console.log('collected ' + host.name + ' -> ' + dst_path)
      }
      return []
    } catch (reason) {
      return [[route_spec_li.join(','), reason]]
    } finally {
      await rm(stage_dir, { recursive: true, force: true })
    }
  },
  // `benchRun` rejects with `[code, message]`; only the message is useful here.
  failText = ([route, reason]) =>
    route + ': ' + (Array.isArray(reason) ? reason.at(-1) : reason),
  // Loads every cached host result. A result file with no host in the route is
  // kept and warned about: the route list can lag the data directory (a host
  // missing from one platform branch, a manual run), and dropping it would hide
  // a real measurement from the report.
  cacheLoad = async (host_li) => {
    const name_li = (await readdir(DATA_DIR)).filter(
        (name) => name.endsWith('.json') && !name.startsWith('.')
      ),
      route_set = host_li === null ? null : new Set(host_li),
      warn_li =
        route_set === null
          ? []
          : name_li.filter((name) => !route_set.has(name.slice(0, -5)))
    if (warn_li.length) {
      console.warn(
        'warning: cached result has no host in the bench route, keeping it: ' +
          warn_li.join(', ')
      )
    }
    const pair_li = await Promise.all(
      name_li.map(async (name) => [
        name.slice(0, -5),
        await Bun.file(join(DATA_DIR, name)).json()
      ])
    )
    if (!pair_li.length) {
      errThrow(ERR_PARITY, 'no cached result under ' + DATA_DIR)
    }
    return pair_li
  },
  // The registry itself differs per os and architecture (Linux adds the
  // io_uring runtimes, Windows the ARM64 toolchain), so fingerprints only have
  // to agree among hosts of one os + arch bucket.
  parityCheck = (pair_li) => {
    const group_map = new Map()
    for (const pair of pair_li) {
      const key = pair[1].meta.os + '/' + pair[1].meta.arch,
        group_li = group_map.get(key) ?? []
      group_li.push(pair)
      group_map.set(key, group_li)
    }
    for (const [key, group_li] of group_map) {
      parityAssert(
        group_li,
        (parity) => parity,
        (host) => host + ' (' + key + ')',
        ERR_PARITY
      )
    }
  },
  // Partial runs (`--local`, `--host`) and `--render` must tolerate older cached
  // hosts whose parity hash differs while still strictly checking hosts that ran
  // together in this invocation; `--all` checks every configured host strictly.
  parityGuard = (pair_li, partial, run_name_li = null) => {
    if (!partial) {
      const check_li =
        run_name_li === null
          ? pair_li
          : pair_li.filter(([host]) => run_name_li.includes(host))
      parityCheck(check_li)
      return
    }
    if (Array.isArray(run_name_li) && run_name_li.length > 1) {
      const ran_li = pair_li.filter(([host]) => run_name_li.includes(host))
      if (ran_li.length > 1) parityCheck(ran_li)
    }
    try {
      parityCheck(pair_li)
    } catch (err) {
      if (!Array.isArray(err) || err[0] !== ERR_PARITY) throw err
      console.warn(
        'warning: cached results disagree: ' +
          err[1] +
          '\n  rendering anyway; re-run every host on the same build to refresh the data'
      )
    }
  },
  svgUpload = async (xml_li) => {
    const { default: svg } = await import('@i18n.site/s3up/svg.js')
    return Promise.all(xml_li.map((xml) => svg(xml)))
  },
  main = async () => {
    const { mode, route_arg_li, local_name, offline, timeout_sec } = cliParse(
      process.argv.slice(2)
    )
    if (mode !== MODE_RENDER) {
      await mkdir(DATA_DIR, { recursive: true })
    }
    let fail_li = [],
      route_host_li = null,
      run_name_li = null
    if (mode === MODE_LOCAL) {
      fail_li = await runLocal(local_name, timeout_sec)
      run_name_li = [local_name]
    } else {
      const [global_conf, project_conf] = await Promise.all([
          confLoad(),
          projectConfLoad(ROOT)
        ]),
        conf = confMerge(global_conf, project_conf),
        conf_route_li = routeLiResolve(conf, SCENE_BENCH, [], project_conf),
        run_arg_li = mode === MODE_HOST ? route_arg_li : [],
        run_route_li = run_arg_li.length
          ? routeLiResolve(conf, SCENE_BENCH, run_arg_li, project_conf)
          : conf_route_li,
        route_name_li = [
          ...new Set(
            [...conf_route_li, ...run_route_li].map(
              ({ run_host }) => run_host.name
            )
          )
        ]
      route_host_li = route_name_li.length ? route_name_li : null
      run_name_li =
        mode === MODE_HOST
          ? run_route_li.map(({ run_host }) => run_host.name)
          : route_host_li
      if (mode !== MODE_RENDER) {
        if (!run_route_li.length) {
          errThrow(ERR_HOST, 'no bench route in ~/.config/action/bench.js')
        }
        fail_li = await runAll(
          run_route_li.map((route) => routeText(route)),
          timeout_sec
        )
      }
    }
    let pair_li
    try {
      pair_li = await cacheLoad(route_host_li)
    } catch (err) {
      if (fail_li.length) {
        errThrow(ERR_HOST, fail_li.map(failText).join('\n\n'))
      }
      throw err
    }
    const partial = mode !== MODE_ALL
    parityGuard(pair_li, partial, run_name_li)
    // Every SVG goes out in one batch: the two overview charts first, then one
    // per crate. The crate fragments are rendered after the upload so the
    // links can be written into them; offline renders reuse the previous links.
    const crate_svg_li = offline ? [] : crateXmlLi(pair_li),
      url_li = offline
        ? null
        : await svgUpload([
            xmlOverview(pair_li),
            xmlDetail(pair_li),
            ...crate_svg_li.map(({ xml }) => xml)
          ]),
      crate_url_map = new Map(
        crate_svg_li.map(({ crate }, idx) => [
          crate.file,
          url_li?.[idx + 2] ?? ''
        ])
      )
    await mdGen(MD_DIR, pair_li, url_li ? url_li.slice(0, 2) : null)
    await crateGen(
      WS_ROOT,
      pair_li,
      offline ? null : (crate) => crate_url_map.get(crate.file) ?? ''
    )
    console.log(
      'rendered ' +
        MD_DIR +
        '/{overview,detail}.md and <crate>/i18n/zh/bench.md'
    )
    if (fail_li.length) {
      errThrow(ERR_HOST, fail_li.map(failText).join('\n\n'))
    }
  }

export {
  MODE_ALL,
  MODE_HOST,
  MODE_LOCAL,
  MODE_RENDER,
  cliParse,
  hostName,
  linuxNoMusl,
  parityGuard,
  routeText
}

if (import.meta.main) {
  await main()
}
