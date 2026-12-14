# 113 重定向重复检索 Location 并克隆即将丢弃的请求

优先级: P2
批次: R11
前置依赖: 无
同 crate: 与 112 共用 `http/req/src/client`，由同一代理顺序完成

## 甄别结论
- 成立：`Client::execute` 用 `redirect_status` 检查一次 `resp.header("location").is_some()`，`Client::follow` 再调用一次 `resp.header("location")`，`redirect_next` 里才真正解析。两次都走线性头检索。
- 成立：保留正文时 `Request::try_clone` 复制目标、认证、全部头字段与正文，随后立即覆盖 `auth` 与 `target`；丢弃正文时 `rebound` 也复制全部头字段。`execute` 随后直接赋值替换旧请求，旧值随即丢弃。
- 影响成立：多跳且目标为 `Cow::Owned` 的 307 链每跳额外分配旧目标字符串，拥有型头字段也会重复复制。
- 约束：`try_clone` 仍被中间件独立重试使用（`request.rs` 的 `RetryReq` 实现），不能删除。

## 目标
- 每跳只检索一次 `Location`。
- 复用当前请求及其头存储，不克隆即将丢弃的请求。
- 跳数检查顺序、正文可重放判定与预算共享语义不变。

## 改法
- `execute` 取得状态码与借用的 `Location`，保持“先判跳数、再取 Location”的现有顺序。
- 用一个同步函数在 `&mut Request` 上原地更新：解析新目标、确认正文可重放，再改方法、认证、目标与头字段。
- 正文不可重放（如 307 的文件正文）时仍返回原响应（`None`）。
- 结束响应借用后再按原截止时间 `drain`，随后继续下一跳。
- 删除仅为该流程存在的 `rebound`；保留中间件需要的 `try_clone`。

## 验收
- `./test.sh -p hio_req -p hio_srv` 通过。
- 覆盖带拥有型请求头的连续 307、跨源重定向、303 转 GET、文件正文 307 保留原响应、跳数耗尽。
- 核查重定向路径每跳只调用一次 `header`，不再克隆整个请求。

标签: hio_req, redirect, allocation
