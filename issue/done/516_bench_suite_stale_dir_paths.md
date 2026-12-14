# 516 bench/suite 脚本与文档残留 bench/ 目录迁移前的旧路径
优先级: P3
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/bench/bench.js:5-12`
  - `bench/suite/bench/mdGen.js:340, 519`
  - `bench/suite/bench/crateGen.js:228`
  - `bench/suite/i18n/zh/bench/overview.md:236`
  - `bench/suite/i18n/zh/README.md:58`
  - `bench/suite/README.md:280, 331`
- 证据：
  - `bench/` 迁移到 `bench/suite/` 后（参考已闭环的 `issue/done/362_root_readme_broken_bench_links.md`），`bench/suite` 内部多处脚本注释、生成模板与中英文文档仍引用迁移前路径：
    - `bench/suite/bench/bench.js:5-12` 使用 `./bench/bench/bench.js`；
    - `bench/suite/bench/mdGen.js:340, 519` 与 `bench/suite/bench/crateGen.js:228` 输出 ``./bench/bench.js`` 与 ``bench/bench/data/*.json``；
    - `bench/suite/i18n/zh/bench/overview.md:236` 含 ``./bench/bench.js``；
    - `bench/suite/README.md:280, 331` 与 `bench/suite/i18n/zh/README.md:58` 含 ``./bench/bench.js`` 与 ``bench/src/case/net/scene.rs``。
  - 实际仓库对应路径为 `bench/suite/bench/bench.js`、`bench/suite/bench/data/*.json` 与 `bench/suite/src/case/net/scene.rs`。
- 影响：
  - 开发者按帮助注释或生成的评测说明复制执行 `./bench/bench/bench.js` / `./bench/bench.js` 或定位 `bench/src/case/net/scene.rs` 时路径失效；`mdGen.js` 与 `crateGen.js` 每次重生成文档都会继续把旧路径写回源码树。

## 目标
- `bench/suite` 下的命令行注释、生成器模板与中英文文档统一使用实际路径 `bench/suite/bench/bench.js`、`bench/suite/bench/data/*.json` 与 `bench/suite/src/case/net/scene.rs`。

## 改法
- 更新 `bench/suite/bench/bench.js:5-12`、`bench/suite/bench/mdGen.js:340, 519`、`bench/suite/bench/crateGen.js:228` 中的路径字符串为 `bench/suite/bench/bench.js` 与 `bench/suite/bench/data/*.json`。
- 同步更新 `bench/suite/i18n/zh/README.md:58`、`bench/suite/i18n/zh/bench/overview.md:236` 与 `bench/suite/README.md:280, 331`（其中生成文档段落按 `bench/suite/bench/bench.js --render` 口径保持一致）。

## 验收
- `rg -n "bench/bench/|bench/src/|\./bench/bench\.js" bench/suite/` 返回空（0 匹配）。
- `bun test bench/suite/bench/*.test.js` 全部通过。

标签: bench_suite, 文档漂移, 路径同步

## 甄别结论

核对成立：`bench/` 迁移到 `bench/suite/` 后脚本注释、生成模板与文档仍写旧路径。

## 完成情况

- `bench/suite/bench/bench.js` 用法注释统一为 `./bench/suite/bench/bench.js`。
- `bench/suite/bench/mdGen.js`（概览与明细模板）与 `bench/suite/bench/crateGen.js` 输出路径改为 `bench/suite/bench/bench.js` / `bench/suite/bench/data/*.json`。
- `bench/suite/i18n/zh/bench/overview.md`、`bench/suite/i18n/zh/README.md`、`bench/suite/README.md` 中的旧路径同步替换，`bench/src/case/net/scene.rs` 改为 `bench/suite/src/case/net/scene.rs`。
- 验证：`rg -n "bench/bench/|bench/src/|\./bench/bench\.js" bench/suite/` 无匹配；`bun test bench/suite/bench/*.test.js` 42 通过 0 失败；`bun fmt --check` 通过。
- 说明：仅修改 `.rgignore` 默认可见的 zh 源与英文 README；其他语言目录由翻译工具按 zh 源重新生成，未手工改动。

> 补充：生成的 `bench/suite/README.md` 与 `i18n/en/bench/overview.md` 才是英文正文的来源，已一并修正 `./bench/suite/bench/bench.js` 并重新执行 `bun x mdt .`，避免下次生成把旧路径写回。
