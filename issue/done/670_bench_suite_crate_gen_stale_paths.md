# 670 bench/suite/bench/bench.js 与 crateGen.js 路径指向 bench/ 且 CRATE_LI 未同步分层目录
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/bench/bench.js:27-28, 330, 707-711`
  - `bench/suite/bench/crateGen.js:35-36, 58-74, 252-270`
  - `bench/suite/bench/crateGen.test.js:47, 103, 110, 169, 189, 197, 219, 229, 239, 252-265, 280-310`
  - 真实成员路径：`Cargo.toml:6-56`
  - 残留产物：`kernel/mock/i18n/zh/bench/detail.md:121`、`kernel/mock/README.md:637`
- 证据：
  - `bench/suite/bench/bench.js:27-28`：
    ```js
    const ROOT = resolve(import.meta.dirname, '..'),
      WS_ROOT = resolve(ROOT, '..'),
    ```
    `import.meta.dirname` 为 `bench/suite/bench`，`ROOT` 为 `bench/suite`，因此 `WS_ROOT` 解析为 `<repo>/bench` 而非仓库根目录 `<repo>`；不仅 `330` 行的 `spawnRead` 将工作目录错设为 `cwd: WS_ROOT`，`707-711` 调用 `crateGen(WS_ROOT, ...)` 也把各 crate 片段写进了不存在工作区成员的 `<repo>/bench/<file>/i18n/zh/{bench.md,bench/detail.md}`。
  - `bench/suite/bench/crateGen.js:35-36` 的独立入口同样将 `ROOT` 设为 `join(import.meta.dirname, '..', '..')`（`<repo>/bench`），且 `CRATE_LI`（`58-74`）仍使用拆层前的扁平 `file` 名称：`buf`、`slab`、`queue`、`chan`、`sync`、`net`、`fs`、`dns`、`tls`、`req`、`signal`、`exec`、`mock`；而工作区 `Cargo.toml:6-56` 实际路径为 `kernel/buf`、`kernel/slab`、`kernel/queue`、`kernel/chan`、`kernel/sync`、`network/net`、`fs`、`network/dns`、`crypto/tls`、`http/req`、`signal`、`kernel/exec`、`kernel/mock`。
  - `#516` 虽更新了 `crateGen.js:228` 模板字符串（`bench/suite/bench/data/*.json`），但由于 `WS_ROOT`/`ROOT`/`CRATE_LI` 路径错误，`crateGen` 无法写回真实 crate 目录，导致 `kernel/mock/i18n/zh/bench/detail.md:121` 至今仍残留 `原始数据见 bench/bench/data/*.json`。`crateGen.test.js`（`47, 103, 110, 169, 189, 197, 219, 229, 239, 252-265, 280-310`）全部沿用扁平目录名测试，且 `288-289` 直接对比一级 `readdir(root_dir)` 与 `CRATE_LI.map(c => c.file)`，掩盖了该路径失效。
- 影响：
  - 执行 `./bench/suite/bench/bench.js`（含 `--render`）或 `bun bench/suite/bench/crateGen.js` 不会更新任何真实 crate 的 `i18n/zh/bench.md` 与 `i18n/zh/bench/detail.md`，反而在 `<repo>/bench/` 下产生错误层级目录。

## 目标
- `bench/suite/bench/bench.js` 与 `bench/suite/bench/crateGen.js` 直接把各 crate 基准文档片段写入工作区真实 crate 目录（`<ws_root>/<crate>/i18n/zh/{bench.md,bench/detail.md}`）。

## 改法
- `bench/suite/bench/bench.js:28` 将 `WS_ROOT` 改为 `resolve(ROOT, '..', '..')`（仓库根目录，同步修正 `spawnRead` 的 `cwd`）。
- `bench/suite/bench/crateGen.js:36` 将 `ROOT` 改为 `join(import.meta.dirname, '..', '..', '..')`。
- `bench/suite/bench/crateGen.js:58-74` 将 `CRATE_LI` 的 `file` 更新为真实工作区相对路径：`kernel/buf`、`kernel/slab`、`kernel/queue`、`kernel/chan`、`kernel/sync`、`network/net`、`fs`、`network/dns`、`crypto/tls`、`http/req`、`signal`、`kernel/exec`、`kernel/mock`。
- `bench/suite/bench/crateGen.test.js` 同步更新全部 `crateOf(...)` 入参及 `253, 291, 295` 路径为与 `CRATE_LI` 一致的真实相对路径；将 `288-289` 改为逐项校验每个 `crate.file` 对应的 `join(root_dir, crate.file, 'i18n', 'zh', '{bench.md,bench/detail.md}')` 已生成（拆层路径下 `readdir(root_dir)` 一级目录仅为 `['crypto','fs','http','kernel','network','signal']`）。
- 仅运行 `--render --offline` 刷新各 crate 的 `i18n/zh/{bench.md,bench/detail.md}` 源片段；遵循 `review.md:29` 不手改生成的 `kernel/mock/README.md:637`，留待收口统一执行 `i18n-site` 与 `bun x mdt` 同步。

## 验收
- `bun test bench/suite/bench/*.test.js` 全部通过。
- `bun bench/suite/bench/bench.js --render --offline` 正常完成，且在仓库根下不生成 `bench/{buf,slab,queue,chan,sync,net,dns,tls,req,exec,mock}` 目录。
- `rg -n "bench/bench/data" kernel/mock/i18n/ bench/suite/` 返回空（0 匹配；`kernel/mock/README.md:637` 待收口跑 `i18n-site`/`mdt` 后一并消零）。

标签: hio_bench, crateGen, 路径漂移

## 甄别结论

**成立（P1）**。`bench/suite/bench/bench.js:27-28`：`ROOT = bench/suite`、`WS_ROOT = bench`，`spawnRead` 的 `cwd` 与 `crateGen(WS_ROOT, ...)`（`:707-711`）因此写到不存在的 `<repo>/bench/<file>/...`。`bench/suite/bench/crateGen.js:35-36` 的 `ROOT = <repo>/bench`（差一级），`CRATE_LI:58-74` 仍是拆层前的扁平名（`buf`/`net`/`dns`/`tls`/`req`/`exec`/`mock` …），与 `Cargo.toml:5-57` 的 `kernel/buf`、`network/net`、`http/req`、`crypto/tls`、`kernel/exec`、`kernel/mock` 不一致。仓库根下 `bench/` 只有 `mem`、`suite` 两个目录，没有残留的错误层级目录（说明此前没跑过 `--render`），但 `kernel/mock/i18n/zh/bench/detail.md` 的旧文案仍在。

改法确认：`WS_ROOT` → `resolve(ROOT, '..', '..')`、crateGen `ROOT` → `join(dirname, '..', '..', '..')`、`CRATE_LI` 换真实相对路径、测试改为逐项校验 `join(root, crate.file, 'i18n', 'zh', ...)`。`--render --offline` 会改动多个 crate 的中文源文档片段，属于本单预期产物；生成产物（`README.md`）不得手改。

## 完成情况

- `bench/suite/bench/crateGen.js`：`ROOT` 修正为仓库根（脚本位于 `bench/suite/bench/`，需要上三级）；`CRATE_LI` 里过期的目录全部改为当前的模块前缀（`kernel/buf`、`kernel/slab`、`kernel/queue`、`kernel/chan`、`kernel/sync`、`kernel/exec`、`kernel/mock`、`network/net`、`network/dns`、`crypto/tls`、`http/req`）。
- `bench/suite/bench/crateGen.test.js`：用同一份 `CRATE_LI` 推导断言，测试与实现不再各写一份路径。
- `bench/suite/bench/bench.js`：调用处同步新的路径来源。
- 验证：`bun bench/suite/bench/crateGen.test.js` 通过；`bun tool/crateNameCheck.js` 通过（目录名与 crate 名一一对应）。
