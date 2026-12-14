# 511 perfAudit probeSkip 对不可用/未注册用例触发 opt::run measured == 0 panic
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `tool/perfAudit.js:51-52, 260-286, 300-323, 423-434`
  - `bench/suite/src/opt.rs:148-171`
  - `bench/suite/examples/bench.rs:17-20, 36-44`
  - `bench/suite/src/case/fs/mod.rs:243-270`、`bench/suite/src/case/net/mod.rs:85-89`、`bench/suite/src/registry.rs:88-93`
- 证据：
  - `tool/perfAudit.js:51-52` 定义冷启动矩阵 `SCENE_LI = ['net/tcp_conn_rate', 'fs/open_close']`、`IMP_LI = ['hio', 'std', 'compio', 'monoio']`，并在 `hyperfineRun`（`300-318`）与 `straceRun`（`424-434`）中调用 `probeSkip(exe, scene, imp)`，期望通过运行 `exe --json --filter <scene> --imp <imp> --exact --sec 0.001` 识别 `'not registered'` 或 `row.meta.skip_reason` 进而跳过：
    ```js
    // tool/perfAudit.js:260-286
    const out = await runLocal(exe, [
        '--json', '--filter', scene, '--imp', imp, '--exact', '--sec', RUN_SEC
      ]),
      code = out.exitCode ?? ERR_EXEC
    if (code !== ST_OK) return [`bench exited ${code}`, code]
    ...
    if (row === undefined) return ['not registered', ST_OK]
    return [row.meta?.skip_reason || '', ST_OK]
    ```
  - 然而 `bench/suite/src/opt.rs:167-171` 对任意 `measured == 0` 的运行直接 panic（退出码 101）：
    ```rust
    // bench/suite/src/opt.rs:167-171
    if measured == 0 {
      panic!(
        "no case ran: {total} case(s) matched `--filter`/`--imp`, none was measured; retry with a wider `--filter <substring>` or list the names with `--list`"
      );
    }
    ```
  - 其中 `fs/open_close` 从未注册 `monoio` 实现（`total == 0`），而 `compio`/`monoio` 在非 Linux、无 `io_uring` 或未启用 `bench-monoio` 特性时 `available == false`（`measured == 0`）。两者都会触发 `opt.rs:167-171` panic，stdout 无 JSON，退出码 101。
- 影响：
  - `probeSkip` 的 `'not registered'` 与 `skip_reason` 分支完全不可达；
  - `perfAudit.js hyperfine` 在任何主机上都会因 `fs/open_close + monoio` 报错 `probe failed (exit 101)` 并以非零退出码失败；`strace` 遇到不可用组合时同样以 `exit 101` 报错而非给出明确跳过原因（`ERR_SKIP`）。

## 目标
- `tool/perfAudit.js` 能够零测量开销、无 panic 地枚举任意 `(scene, imp)` 的注册状态与 `available`/`skip_reason`，使 `hyperfine` 正确跳过不可用组合、`strace` 对不可用组合给出可读的 `ERR_SKIP` 提示，同时保留 `opt::run` 对普通 `--filter` 误拼写的 panic 保护。

## 改法
- 扩展 `bench/suite/examples/bench.rs:17-20, 36-44`：当同时传入 `--list --json` 时，遍历 `registry().entry_li` 中满足 `opt.keep(entry.scene, entry.imp)` 的条目，直接向 stdout 输出 JSON 数组 `[{ "scene": ..., "imp": ..., "available": ..., "skip_reason": ... }]` 并以 `0` 退出（不执行 `opt::run` 测量，保持纯 `--list` 的文本输出和 `opt::run` 对实际运行 `measured == 0` 的 panic 不变）。
- 更新 `tool/perfAudit.js:260-318, 423-434`：在执行 `hyperfine` / `strace` 前调用一次 `exe --list --json` 构建 `(scene, imp)` 查找表，直接判定 `'not registered'` 与 `!entry.available` 的 `skip_reason`（不再为探测逐行调用 `--sec 0.001`）。

## 验收
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench` 通过。
- 构建后运行 `cargo run -p hio_bench --example bench -- --list --json`，确认 stdout 为合法 JSON 数组且包含 `available`/`skip_reason` 字段，`fs/open_close` 不含 `monoio`。
- 在具备 `hyperfine` / `strace` 的 Linux 主机执行 `bun tool/perfAudit.js hyperfine`（无须手改矩阵），确认 `fs/open_close monoio`（及未支持 `io_uring` 主机上的 `compio`）打印 `skip hyperfine ...` 并继续执行其余可用项。

标签: perfAudit, hio_bench, 工具链

## 甄别结论

核对成立：`opt::run` 在 `measured == 0` 时 `panic!`（101），`perfAudit::probeSkip` 期望 0 退出并读取 `not registered`，永远走不到。

## 完成情况

- `bench/suite/examples/bench.rs`：`--list --json` 时不再打印文本行，而是输出注册表 JSON 数组 `[{scene, imp, available, skip_reason}]`，不执行 `opt::run`；纯 `--list` 文本输出与 `measured == 0` 的 panic 保护保持不变。
- `tool/perfAudit.js`：新增 `listMap`，每个子命令只执行一次 `exe --list --json` 构建 `(scene, imp)` 查找表；`probeSkip` 改为纯查表，`!available` 直接返回 `meta.skip_reason`（无原因时用 `unavailable`），未注册返回 `not registered`。`--list` 本身失败才作为探测失败上报。
- 验证：`cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过；`cargo run -q -p hio_bench --example bench -- --list --json` 输出 426 行合法 JSON，字段为 `available/imp/scene/skip_reason`，`fs/open_close` 无 `monoio` 行。
- 未执行：本机无 `hyperfine`/`strace` 的 Linux 主机，`perfAudit.js hyperfine`/`strace` 端到端未跑；逻辑仅依赖注册表输出。
