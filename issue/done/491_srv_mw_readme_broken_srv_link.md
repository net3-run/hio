# 491 hio_srv_mw 文档中 hio_srv 仓库链接缺少 http/ 前缀
优先级: P3
批次: R13
前置依赖: 无

## 现象
- 位置：
  - `http/srv_mw/README.mdt:7`
  - `http/srv_mw/i18n/zh/README.md:7`
- 证据：
  - 两处文档首段均写为 `[hio_srv](https://atomgit.com/net3/hio/tree/main/srv)`，而工作区成员 `hio_srv` 实际位于 `http/srv`（见根 `Cargo.toml:41`；下游 `../hio_api/core/README.mdt:7` 与 `../hio_api/core/i18n/zh/README.md:3` 已使用 `https://atomgit.com/net3/hio/tree/main/http/srv`）。
- 影响：文档中指向 `hio_srv` 的外部链接失效。

## 目标
- `http/srv_mw/README.mdt` 与 `http/srv_mw/i18n/zh/README.md` 中的 `hio_srv` 链接准确指向 `https://atomgit.com/net3/hio/tree/main/http/srv`。

## 改法
- 按 `./skill/doc.md` 与 `./review.md` 文档约定，仅修改 `http/srv_mw/README.mdt:7` 与 `http/srv_mw/i18n/zh/README.md:7` 中的链接为 `https://atomgit.com/net3/hio/tree/main/http/srv`，不手改生成的 `README.md` 与 `i18n/en/README.md`（留待波末统一由用户审批后执行 `i18n-site` 与 `bun x mdt`）。

## 验收
- 核对 `http/srv_mw/README.mdt:7` 与 `http/srv_mw/i18n/zh/README.md:7` 均包含 `https://atomgit.com/net3/hio/tree/main/http/srv`，且不存在 `tree/main/srv` 旧链接。
- 执行：`git diff --check -- http/srv_mw/README.mdt http/srv_mw/i18n/zh/README.md`

标签: documentation, hio_srv_mw

## 甄别结论

核对成立：`http/srv_mw/README.mdt:7` 链接为 `tree/main/srv`，实际成员在 `http/srv`。

## 完成情况

- `http/srv_mw/README.mdt:7` 与 `http/srv_mw/i18n/zh/README.md:7` 的 `hio_srv` 链接改为 `https://atomgit.com/net3/hio/tree/main/http/srv`，其余内容未动。
- 未手改生成的 `http/srv_mw/README.md` 与 `http/srv_mw/i18n/en/README.md`，留待波末统一由 `i18n-site` 与 `bun x mdt` 生成。
- 验证：`git diff --check -- http/srv_mw/README.mdt http/srv_mw/i18n/zh/README.md` 无输出；两文件已无 `tree/main/srv` 旧链接。
