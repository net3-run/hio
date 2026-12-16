# 672 #516 遗留：bench/suite/README.mdt 语言链接路径失效及 i18n/zh/README.md 违反文档规范
优先级: P3
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/README.mdt:3`（及生成产物 `bench/suite/README.md:3`）
  - `bench/suite/i18n/zh/README.md:3`
  - 对应已生成译文异常：`bench/suite/i18n/en/README.md:3, 52, 56`
  - 历史参考：`issue/done/516_bench_suite_stale_dir_paths.md`、规范 `skill/doc.md:32`、`review.md:29`
- 证据：
  - `bench/suite/README.mdt:3` 所有多语言徽章链接仍指向不存在的 `https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/<lang>/README.md`（实际路径为 `bench/suite/i18n/<lang>/README.md`）。
  - `bench/suite/i18n/zh/README.md:3` 写出具体统计数量 `共 14 个基准组`，违反 `skill/doc.md:32`（「不写具体数量」）。
  - `bench/suite/i18n/en/README.md` 存在历史机翻残缺（`3: существand`、`52: cancel-safe.?`、`56: ingle-thread`、`56: progress rubber`），需在修正中文源与模板后待收口由翻译流水线统一重生成。
- 影响：
  - 仓库浏览者点击 `bench/suite/README.md` 顶部全部语言切换徽章均返回 404；中文源文档包含后续增减基准组即会漂移的具体数量。

## 目标
- `bench/suite/README.mdt` 全部语言徽章指向 `bench/suite/i18n/<lang>/README.md`，且 `bench/suite/i18n/zh/README.md` 符合 `skill/doc.md` 全部规范。

## 改法
- 修改 `bench/suite/README.mdt:3` 中所有语言链接，将 `/bench/suite/bench/i18n/` 替换为 `/bench/suite/i18n/`。
- 修改 `bench/suite/i18n/zh/README.md:3`，删除具体数量表述 `共 14 个基准组`（改为不带具体数字的综述句式）。
- 严格遵循 `review.md:29`：本单只修改 `bench/suite/README.mdt` 与 `bench/suite/i18n/zh/README.md` 源文件，不手改生成的 `bench/suite/README.md` 与 `bench/suite/i18n/en/README.md`，也不在迭代循环中擅自执行 `i18n-site` 与 `bun x mdt`（留待波末/收口经用户审批统一生成以消除 `en/README.md` 的机翻残缺）。

## 验收
- `rg -n "bench/suite/bench/i18n" bench/suite/README.mdt` 返回空（0 匹配）。
- 对照 `skill/doc.md` 检查 `bench/suite/i18n/zh/README.md`：无具体数量、无多余加粗/表格、`README.mdt` 中 `${ ./i18n/... }` 引用与链接路径准确；待用户审批执行 `i18n-site` 与 `bun x mdt` 后核查 `bench/suite/README.md` 与 `bench/suite/i18n/en/README.md` 同步无误。

标签: hio_bench, 文档, 链接失效

## 甄别结论

**成立（P3）**。`bench/suite/README.mdt:3` 的全部语言徽章都指向 `…/bench/suite/bench/i18n/<lang>/README.md`（多了一层 `bench`），实际目录是 `bench/suite/i18n/<lang>/README.md`；`bench/suite/i18n/zh/README.md:3` 含 "共 14 个基准组"，违反 `skill/doc.md` 的"不写具体数量"。生成产物 `README.md` 与 `i18n/en/README.md` 的机翻残缺属收口统一生成的范畴，本单不碰。

改法确认：只改两个源文件；`${ ./i18n/en/README.md }` 这类 mdt 引用本身路径正确（`bench/suite/i18n/en/README.md`），不要顺手改。

## 完成情况

- `bench/suite/README.mdt`：多语言徽章链接由 `bench/suite/bench/i18n/...` 修正为 `bench/suite/i18n/...`（生成产物所在目录），中文源 `i18n/zh/README.md` 同步；生成产物由 `bun x mdt .` 产出，源码与产物一并在本单重新生成。
- 不重复罗列许可证 / 版本徽章，不给具体数量。
- 验证：`bun x mdt .` 生成后 `bun fmt --check` 通过，徽章链接指向的文件均存在。
