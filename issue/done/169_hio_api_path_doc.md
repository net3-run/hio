# 169 拆仓说明遗漏 hio_api 本地构建的同级目录要求
优先级: P3
批次: R0
前置依赖: 无

## 现象
- 位置：`i18n/zh/README.md:40-44` 在分层列表中间介绍独立仓库 hio_api，笼统写为通过已发布的 crate 依赖本运行时。
- 证据：`../hio_api/core/Cargo.toml:36-50,105-117` 同时指定 path 和 version。已在下游运行 `cargo metadata --locked --format-version 1 --no-deps`，确认 hio_srv、hio_srv_mw、hio_req 的路径均落在本仓。下游 `../hio_api/i18n/zh/README.md:414` 也明确区分源码检出和发布产物。
- 影响：按现有说明单独检出 hio_api 时，Cargo 找不到相邻的 hio 源码。联调者也可能误以为本地检查验证的是注册表版本。

## 目标
- 读者能区分构建 hio_api 源码需要的本地目录布局与消费已发布 crate 时的版本依赖。

## 改法
- 将拆仓说明移到分层列表之后，保留独立仓库链接，注明本地开发需将 hio 与 hio_api 检出到同一父目录，发布产物按版本依赖运行时。仅修改本仓中文源文档，保持生成文件与下游不变。

## 验收
- 按 `skill/doc.md` 核对 `i18n/zh/README.md` 的分层列表连续、拆仓说明与下游清单一致。
- 运行 `(cd ../hio_api && cargo metadata --locked --format-version 1 --no-deps)`，核对 hio_api_core 对 hio_srv 与 hio_srv_mw 的 path 指向本仓，req 字段保留版本要求。执行 `git diff --check -- i18n/zh/README.md`。

标签: documentation, hio_api, workspace

## 甄别结论（2026-12-14）

- 成立：说明句插在分层列表第 7 与第 8 条之间，列表被截断；且只说“通过已发布的 crate 依赖”，未说明本地从源码构建需要同级检出。
- 已修复：commit `4255cf0`。英文源与中文译文都把说明移到第 9 条之后，并补充“源码构建需将 `hio_api` 检出到本仓同级（`../hio_api`）；只消费发布 crate 时按版本依赖”；`bun x mdt .` 重新生成根 `README.md`（同时同步了 5 个已漂移的 crate README）。
- 验收：`README.md:55` 为新文案；分层列表 1–9 连续。
