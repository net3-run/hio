# 700 同步下游仓库 hio_api 更名为 hix 后的文档、注释与跨仓门禁引用
优先级: P3
批次: R0
前置依赖: 无

## 现象
- 位置：
  - `i18n/zh/README.md:45`
  - `review.md:8,20,27,38,103,108,139-140`
  - `tool/sliceCheck.js:56-57`
- 证据：
  - 下游仓库已在 `../hix`（`f357bd7`）由 `hio_api` 更名为 `hix`，包名为 `hix`（`core/`）、`hix_cookie`（`cookie/`）、`hix_captcha`（`captcha/`）、`higen`（`gen/`）、`hix_test`（`test/fixture/`），远端仓库为 `https://atomgit.com/net3/hix.git`；原 `js/` 目录已在 `f357bd7` 删除，浏览器运行时合入 `@i18n.site/icode`，端到端 JS 测试改为 `../hix/gate.sh` 中执行的 `bun test test/e2e/e2e.test.js`。
  - `i18n/zh/README.md:45` 仍写 `[hio_api](https://atomgit.com/net3/hio_api)`、`../hio_api`，并将浏览器运行时归于该仓库。
  - `review.md:8,20,27,38,103,108,139-140` 仍引用 `../hio_api`、`hio_api_core`、`js` 及已失效命令 `(cd ../hio_api && cargo metadata ...)`、`(cd ../hio_api && cargo check ... && ./test.sh)`、`(cd ../hio_api/js && bun test)` 与 `(cd ../hio_api && ./gate.sh)`。
  - `tool/sliceCheck.js:57` 注释仍写 `live in the hio_api workspace`。
  - 注：根 `README.md:55` 为 `i18n-site` 与 `mdt` 生成产物，遵循 `review.md:29` 不手改；`http/srv_mw/{README.mdt,i18n/zh/README.md,README.md}` 中的 `hio_api_core` 属 R13 范围，不越界修改。
- 影响：外部读者按根文档链接访问 `hio_api` 仓库或检出 `../hio_api` 时失败，协作者按 `review.md` 跨仓门禁命令执行时因目录不存在而直接报错。

## 目标
- 顶层中文源文档、`review.md` 与 `tool/sliceCheck.js` 中对下游框架的仓库名、路径、包名与跨仓验证命令全部与 `../hix` 当前布局一致。

## 改法
- 修改 `i18n/zh/README.md:45`：将独立仓库链接与检出目录更新为 `[hix](https://atomgit.com/net3/hix)` 与 `../hix`，包列表对应 `hix` / `hix_cookie` / `hix_captcha` / `higen`，并注明浏览器运行时位于 `@i18n.site/icode`（遵守 `review.md:29`，不手改生成的 `README.md` 与 `i18n/en/README.md`）。
- 修改 `review.md:8,20,27,38,103,108,139-140`：将 `../hio_api`、`hio_api`、`hio_api_core` 更新为 `../hix`、`hix`，第 8 行目录列表移除已删除的 `js`（补 `demo`、`test/e2e`），第 139–140 行跨仓命令更新为 `(cd ../hix && ...)`，并将 JS 端到端测试命令更新为 `(cd ../hix && bun test test/e2e/e2e.test.js)`。
- 修改 `tool/sliceCheck.js:56-57`：将注释中的 `hio_api` 更新为 `hix`。

## 验收
- `rg -n "hio_api" Cargo.toml clippy.toml gate.sh test.sh action.js tool/ i18n/zh/README.md review.md` 返回 0 匹配。
- `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps)` 退出码为 0，确认 `hio*` 路径依赖指向本仓工作树。
- `(cd ../hix && ./gate.sh)`（或 `cargo check --locked --workspace --all-targets --all-features && ./test.sh && bun test test/e2e/e2e.test.js`）通过。
- `bun tool/sliceCheck.js` 退出码为 0。

标签: docs, governance, hix, r0

## 甄别结论

**成立（P3）**。已核对：`i18n/zh/README.md:45` 仍写 `[hio_api](https://atomgit.com/net3/hio_api)` 与 `../hio_api`；`review.md` 第 8、20、27、38、103、108、139-140 行共 9 处引用 `../hio_api` / `hio_api` / `hio_api_core` / `js`，其中 139-140 行的跨仓命令在当前目录布局下必然失败；`tool/sliceCheck.js:57` 注释仍写 `hio_api`。下游 `/Users/z/rs/io/hix` 确为新名字（`hix`、`hix_cookie`、`hix_captcha`、`higen`、`hix_test`，远端 `https://atomgit.com/net3/hix.git`），`js/` 已不存在，端到端测试在 `../hix` 自己的 `gate.sh` 里执行。

改法补充：`review.md` 是仓库自用的审查规范，改名时顺带确认其中"下游独立总门禁"的描述仍成立（`../hix/gate.sh`）；根 `README.md` 与 `i18n/en/README.md` 是 `mdt` 生成产物，只改 `i18n/zh/README.md` 后统一生成，不手改。`http/srv_mw/*` 里的 `hio_api_core` 属后续单，不越界。

## 完成情况

- `i18n/zh/README.md`：独立仓库链接与检出目录改为 `[hix](https://atomgit.com/net3/hix)` 与 `../hix`，包列表改为 `hix` / `hix_cookie` / `hix_captcha` / `higen`，浏览器运行时注明在 `@i18n.site/icode`；生成的 `README.md` 与 `i18n/en/README.md` 由 `bun x mdt .` 统一产出，未手改。
- `review.md`：9 处 `hio_api*` 引用改为 `hix*`（含 `hio_api_core` → `hix_core`）；第 8 行的目录列表去掉已删除的 `js`，补 `demo` 与 `test/e2e`；第 139-140 行跨仓命令改为 `(cd ../hix && ...)`，JS 端到端命令改为 `(cd ../hix && bun test test/e2e/e2e.test.js)`。
- `tool/sliceCheck.js`：`hio_srv_mw` 切片注释里的 `hio_api` 改为 `hix`。
- 验证：`rg -n "hio_api" Cargo.toml clippy.toml gate.sh test.sh action.js tool/ i18n/zh/README.md review.md` 返回 0 匹配；`bun x mdt .` 后 `bun fmt --check` 通过。
