# 271 非重定向响应多做一次完整的 Location 查找
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/client/mod.rs:243-254`、`http/req/src/client/redirect.rs:19-27`、`http/req/src/client/response.rs:305-309`。H1 进入 `http/req/src/h1/head.rs:108-109` 和 `http/http1/src/header.rs:78-82`，H2 进入 `http/req/src/h2/head.rs:83-94`。
- 证据：#113 已消除重定向时的重复检索与请求克隆，但原先 `b5410ed` 的 `REDIRECT_LI.contains(&status) && ...` 短路判断被改成先取 `resp.header("location")?` 再判状态。每次 send_timed 成功后都调用此函数，即使关闭跟随也会进入。两种协议的查找都用迭代器 find。
- 影响：带 N 个头、无 Location 的普通 200 响应，重定向判定从固定次数的状态码比较变成额外遍历 N 个字段；201 带 Location 时也会做无用查找。该变化只涉及判定成本，响应内容不变。

## 目标
- 非候选状态不查 Location，候选状态至多查一次，保持 #113 的原地更新和现有跳数语义。

## 改法
- 在 redirect_status 取得状态码后先用 REDIRECT_LI 排除不支持的状态，再从唯一一次 header 调用映射出状态码与借用的 Location。保留 execute 的跳数处理、正文排空和总截止时间逻辑。

## 验收
- 用 H1 和 H2 mock 分别返回多字段的 200、带 Location 的 201、缺 Location 的 302 和正常 307。前两种直接返回原响应且调试计数显示无 Location 查询，后两种各查询一次，只有最后一种跟随。已有跳数上限和文件正文测试保持通过。
- 执行 `./test.sh -p hio_req -p hio_srv` 和 `bun tool/sliceCheck.js`。

标签: hio_req, redirect, performance

## 甄别结论（2026-12-14）

- 成立：#113 之后 `redirect_status` 先取 `location` 再判状态，非候选状态的每个响应都多一次字段遍历。
- 已修复：commit `33b3895`。先判 `REDIRECT_LI`，命中后才查 `Location`，候选状态至多查一次。
- 测试：`cargo +nightly test -p hio_req --all-features` 通过。
