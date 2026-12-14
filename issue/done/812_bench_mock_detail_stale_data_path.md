# 812 #670 遗漏：kernel/mock/i18n/zh/bench/detail.md 仍残留旧路径 bench/bench/data/*.json
优先级: P3
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/i18n/zh/bench/detail.md:121`
  - 关联生成产物：`kernel/mock/README.md:638`
  - 历史条目：`issue/done/670_bench_suite_crate_gen_stale_paths.md:37-38`
- 证据：
  - `#670`（提交 `cbb73fa`）修复了 `bench/suite/bench/bench.js:28` 与 `bench/suite/bench/crateGen.js:36, 58-79` 的根目录及 `CRATE_LI` 分层路径，但未执行 `--render --offline` / `crateGen.js` 刷新各 crate 的中文片段。
  - 当前磁盘上 13 个 crate 片段中唯独 `kernel/mock/i18n/zh/bench/detail.md:121` 仍为 `原始数据见 \`bench/bench/data/*.json\`。`（对应生成产物 `kernel/mock/README.md:638` 仍为 `Raw data is available in \`bench/bench/data/*.json\`.`），未满足 `#670` 验收条件「`rg -n "bench/bench/data" kernel/mock/i18n/ bench/suite/` 返回空」。
- 影响：
  - `kernel/mock` 性能明细片段及其后续重生成的 README 继续指向不存在的旧路径 `bench/bench/data/*.json`。

## 目标
- `kernel/mock/i18n/zh/bench/detail.md` 通过 `crateGen.js` 刷新为 `bench/suite/bench/data/*.json`，使仓库内 `i18n/zh/` 源片段不再残留 `bench/bench/data`。

## 改法
- 执行 `bun bench/suite/bench/crateGen.js`（或 `bun bench/suite/bench/bench.js --render --offline`）刷新 crate 基准片段，仅保留 `kernel/mock/i18n/zh/bench/detail.md` 的源文档更新；遵循 `review.md:29` 不手改生成的 `kernel/mock/README.md:638`，留待波末/收口统一执行 `i18n-site` 与 `bun x mdt` 同步。

## 验收
- `rg -n "bench/bench/data" kernel/mock/i18n/ bench/suite/` 返回空（0 匹配）。
- `bun test bench/suite/bench/*.test.js` 全部通过。

标签: hio_bench, crateGen, 文档漂移

## 结论
- 通过 `bun bench/suite/bench/crateGen.js` 刷新生成片段，仅更新 `kernel/mock/i18n/zh/bench/detail.md`（`bench/bench/data/*.json` -> `bench/suite/bench/data/*.json`），未手改生成的 `kernel/mock/README.md`。
- 验证：`rg -n "bench/bench/data" kernel/mock/i18n/ bench/suite/` 返回 0 匹配，`bun test bench/suite/bench/*.test.js`（42 pass）通过。
