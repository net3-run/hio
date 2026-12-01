#!/usr/bin/env -S bun
// One-command multi-host benchmark driver for hio_bench.
//
// Usage:
//   ./bench/bench.js                 # every BENCH host of ~/.config/action/bench.js
//   ./bench/bench.js --local         # only the local host
//   ./bench/bench.js --host n1       # one named host
//   ./bench/bench.js --host n1,sea   # comma separated host list
//   ./bench/bench.js --render        # re-render docs from cached data
//   ./bench/bench.js --offline       # keep existing SVG links, skip upload
//   ./bench/bench.js --timeout 1800  # per-host wall clock limit in seconds
//
// Every route reaches `benchRun` in one call, so the CPU barrier between a
// shared builder and its run hosts and the serial queue of each run host both
// take effect; a failure is reported after the successful hosts are rendered.
// A host that exceeds its share of the wall clock budget ends up absent from
// the report instead of passing stale data for a fresh one.

import { mkdir, readdir, rm } from 'node:fs/promises'
import { join } from 'node:path'

import { SCENE_BENCH, errThrow } from '@i18n.site/rs.action/const.js'
import { confLoad } from '@i18n.site/rs.action/conf/load.js'
import { confMerge, projectConfLoad } from '@i18n.site/rs.action/conf/merge.js'
import { routeLiResolve } from '@i18n.site/rs.action/conf/route.js'
import { benchRun } from '@i18n.site/rs.action/run/bench.js'
import { parityAssert } from '@i18n.site/rs.action/util/benchMd.js'

import { crateGen, crateXmlLi } from './crateGen.js'
import { mdGen, xmlDetail, xmlOverview } from './mdGen.js'

const ROOT = import.meta.dirname + '/..',
  DATA_DIR = join(ROOT, 'bench', 'data'),
  MD_DIR = join(ROOT, 'i18n', 'zh', 'bench'),
  ERR_ARG = 1,
  ERR_PARITY = 2,
  ERR_HOST = 3,
  // One old phone runs a whole matrix in tens of minutes; the default only
  // catches a wedged host, not a slow one.
  DEFAULT_TIMEOUT_SEC = 1800,
  ERR_TIMEOUT = 4,
  MODE_ALL = 1,
  MODE_HOST = 2,
  MODE_RENDER = 3

const cliParse = (arg_li) => {
    const with_offline = arg_li.includes('--offline')
    let rest_li = arg_li.filter((arg) => arg !== '--offline'),
      timeout_sec = DEFAULT_TIMEOUT_SEC
    const timeout_idx = rest_li.indexOf('--timeout')
    if (timeout_idx !== -1) {
      const raw = rest_li[timeout_idx + 1]
      timeout_sec = Number(raw)
      if (!Number.isInteger(timeout_sec) || timeout_sec <= 0) {
        errThrow(ERR_ARG, `--timeout expects positive seconds, got ${raw}`)
      }
      rest_li = [
        ...rest_li.slice(0, timeout_idx),
        ...rest_li.slice(timeout_idx + 2)
      ]
    }
    if (with_offline && !rest_li.includes('--render')) {
      errThrow(ERR_ARG, '--offline only applies to --render')
    }
    if (!rest_li.length || (rest_li.length === 1 && rest_li[0] === '--all')) {
      return [MODE_ALL, [], with_offline, timeout_sec]
    }
    if (rest_li.length === 1 && rest_li[0] === '--local') {
      return [MODE_HOST, ['local'], with_offline, timeout_sec]
    }
    if (rest_li.length === 1 && rest_li[0] === '--render') {
      return [MODE_RENDER, [], with_offline, timeout_sec]
    }
    if (rest_li.length === 2 && rest_li[0] === '--host') {
      return [MODE_HOST, rest_li[1].split(','), with_offline, timeout_sec]
    }
    errThrow(ERR_ARG, `unknown bench arguments: ${rest_li.join(' ')}`)
  },
  // A `run@build[:target]` route names its result file after the run host.
  hostName = (route) => route.split(/[@:]/)[0],
  // Rebuilds the route text from a resolved route, so `benchRun` receives the
  // exact set this driver resolved instead of resolving the registry again.
  routeText = ({ run_host, build_host, target, same_host }) =>
    run_host.name +
    (same_host
      ? target
        ? ':' + target
        : ''
      : '@' + build_host.name + (target ? ':' + target : '')),
  // One call for every route. `benchRun` already groups builds behind a CPU
  // barrier and serializes runs on one host; a per-route call would bypass both.
  runAll = async (route_spec_li, timeout_sec) => {
    await Promise.all(
      route_spec_li.map((spec) =>
        rm(join(DATA_DIR, `${hostName(spec)}.json`), { force: true })
      )
    )
    // With one call, the per-host wall clock becomes a total budget: the run
    // phase is serial per host, so the cap scales with the route count.
    const budget_sec = timeout_sec * Math.max(1, route_spec_li.length)
    try {
      const { result_li } = await withTimeout(
        benchRun({
          cwd: ROOT,
          host_li: route_spec_li,
          pkg_name: 'hio_bench',
          example_name: 'bench',
          out_dir: DATA_DIR,
          out_file_fn: (host) => `${host.name}.json`,
          capture_stdout: true,
          cmd_arg_li: ['--json']
        }),
        budget_sec,
        'bench run'
      )
      for (const [host, out_path] of result_li) {
        console.log(`collected ${host.name} -> ${out_path}`)
      }
      return []
    } catch (reason) {
      return [[route_spec_li.join(','), reason]]
    }
  },
  // A wedged run must not hold the render hostage. `benchRun` keeps its ssh
  // child alive after the race, so the remote run ends when this driver exits;
  // the hosts are already reported as failed either way.
  withTimeout = (promise, timeout_sec, label) => {
    let timer
    const guard = new Promise((_, reject) => {
      // setTimeout fires immediately for delays above 2^31-1 ms.
      timer = setTimeout(
        () =>
          reject([ERR_TIMEOUT, `${label} exceeded ${timeout_sec}s, dropped`]),
        Math.min(timeout_sec * 1000, 2 ** 31 - 1)
      )
    })
    return Promise.race([promise, guard]).finally(() => clearTimeout(timer))
  },
  // `benchRun` rejects with `[code, message]`; only the message is useful here.
  failText = ([route, reason]) =>
    `${route}: ${Array.isArray(reason) ? reason.at(-1) : reason}`,
  // Loads every cached host result. A result file with no host in the route is
  // kept and warned about: the route list can lag the data directory (a host
  // missing from one platform branch, a manual run), and dropping it would hide
  // a real measurement from the report.
  cacheLoad = async (host_li) => {
    const name_li = (await readdir(DATA_DIR)).filter((name) =>
        name.endsWith('.json')
      ),
      route_set = host_li === null ? null : new Set(host_li),
      warn_li =
        route_set === null
          ? []
          : name_li.filter((name) => !route_set.has(name.slice(0, -5)))
    if (warn_li.length) {
      console.warn(
        `warning: cached result has no host in the bench route, keeping it: ${warn_li.join(', ')}`
      )
    }
    const pair_li = await Promise.all(
      name_li.map(async (name) => [
        name.slice(0, -5),
        await Bun.file(join(DATA_DIR, name)).json()
      ])
    )
    if (!pair_li.length) {
      errThrow(ERR_PARITY, `no cached result under ${DATA_DIR}`)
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
        (host) => `${host} (${key})`,
        ERR_PARITY
      )
    }
  },
  // A render over inconsistent caches still produces the document, with a
  // message naming the real problem. A collection run only trusts the hosts it
  // just ran: an orphan cache file left by a removed host must not abort it.
  parityGuard = (pair_li, render, route_host_li) => {
    const check_li =
      render || route_host_li === null
        ? pair_li
        : pair_li.filter(([host]) => route_host_li.includes(host))
    try {
      parityCheck(check_li)
    } catch (err) {
      if (!render || !Array.isArray(err) || err[0] !== ERR_PARITY) throw err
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
    const [mode, route_arg_li, offline, timeout_sec] = cliParse(
      process.argv.slice(2)
    )
    if (mode !== MODE_RENDER) {
      await mkdir(DATA_DIR, { recursive: true })
    }
    const [global_conf, project_conf] = await Promise.all([
        confLoad(),
        projectConfLoad(ROOT)
      ]),
      conf = confMerge(global_conf, project_conf),
      // The configured routes define the report; routes named ad hoc join this
      // run's scope. Without any route the render keeps every cached host.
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
      ],
      // No configured route at all keeps every cached host silently; a partial
      // route warns about the files it does not name.
      route_host_li = route_name_li.length ? route_name_li : null
    let fail_li = []
    if (mode !== MODE_RENDER) {
      if (!run_route_li.length) {
        errThrow(ERR_HOST, 'no bench route in ~/.config/action/bench.js')
      }
      fail_li = await runAll(
        run_route_li.map((route) => routeText(route)),
        timeout_sec
      )
    }
    const pair_li = await cacheLoad(route_host_li)
    parityGuard(pair_li, mode === MODE_RENDER, route_host_li)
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
      MD_DIR,
      pair_li,
      offline ? null : (crate) => crate_url_map.get(crate.file) ?? ''
    )
    console.log(
      `rendered ${MD_DIR}/{overview,detail}.md and <crate>/i18n/zh/bench.md`
    )
    if (fail_li.length) {
      errThrow(ERR_HOST, fail_li.map(failText).join('\n\n'))
    }
  }

await main()
