# 341 macOS 同一描述符或进程的并发等待会替换或误删彼此的内核登记
优先级: P0
批次: R5
前置依赖: 无

## 现象
- 位置：`hio/src/watch.rs:53-72`、`kernel/trait/src/watch.rs:193-204` 允许并发等待同一非套接字 fd 或同一子进程。MacDriver 在 `kernel/mac/src/watch.rs:621-644,676-691,696-761,763-795` 为每个等待分配不同 token，但向 kevent64 注册 EVFILT_PROC、EVFILT_READ 和 EVFILT_WRITE 时没有指定 EV_UDATA_SPECIFIC。第 717-720 行只检查当前循环接管的套接字，不排除两个普通管道读取等待。
- 证据：注册和删除通过 `kernel/mac/src/kqueue/driver.rs:201-203`、`kernel/mac/src/kqueue/event.rs:75-98,128-135` 同步提交。取消在 `kernel/mac/src/watch.rs:407-418,467-495` 发送 EV_DELETE，同样只按 ident 和 filter 匹配。事件回传时 `kernel/mac/src/kqueue/event.rs:437-444` 和 `kernel/mac/src/watch.rs:157-215` 仅根据返回的 udata 唤醒对应槽。
- 本机在独立 kqueue 上使用与驱动相同的 kevent64 提交标志和过滤器参数，先后用 udata 11、22 登记同一空管道的读端，再写一字节，只得到 22。改为写入前以 11 删除，则没有事件。对等待标准输入结束的同一子进程登记两次退出通知，再关闭输入，结果相同。在添加与删除时均加 EV_UDATA_SPECIFIC 后，两组分别得到 22 和 11、仅 22。
- 影响：第二次登记抢走第一次的通知。若第一个等待被取消，其析构还会删除第二个等待的通知，剩余任务可能永远挂起。#192 只处理目录等待者，与此处按内核登记键冲突无关。

## 目标
- 同一 fd 或 pid 的每个并发等待独立接收内核通知，取消任意一个不会撤销其他等待者。

## 改法
- 在 hio_mac 的 watch 模块从 libc 引入 EV_UDATA_SPECIFIC，在进程、原始读取和原始写入的三处 EV_ADD 与相应 guard 的三处 EV_DELETE 全部附加此标志，让已分配的槽位 token 参与内核匹配。保留现有就绪分发、套接字归属检查及公开接口。

## 验收
- 在 `kernel/mac/tests/watch.rs:72-123,358-422` 的已有夹具基础上，先将两个相同目标的等待分别轮询到 Pending，再触发就绪。覆盖空管道 Read、写满管道 Write、同一尚未退出的子进程。分别验证两者都存活、先取消前者和先取消后者，在有界时间内每个存活等待都有通知并返回正确结果。补测 ReadWrite 完成后清理另一方向不影响独立等待者。
- 执行 `./test.sh -p hio_mac`、`bun tool/sliceCheck.js`。本轮为原生 kevent64 对照实验与源码核验，未执行新增驱动回归。

标签: macos, kqueue, cancellation, wake

## 甄别结论（2026-12-14）

- 成立：`kevent64` 默认按 `(ident, filter)` 匹配登记；mac 已为每个等待分配 udata token，但进程、raw 读、raw 写的 `EV_ADD` 与 `EV_DELETE` 都没有 `EV_UDATA_SPECIFIC`，同一 fd/pid 的并发等待会互相覆盖或误删。
- 目标与改法采纳：三处 add 与三处 delete 全部附加 `EV_UDATA_SPECIFIC`，让 udata 参与匹配；就绪分发、套接字归属与公开接口不变。
- 待实现（lane mac，本机可测）。

## 完成情况（2026-12-14）

- 实现：进程、raw 读、raw 写三处 `EV_ADD` 与对应 `EV_DELETE` 全部附加 `EV_UDATA_SPECIFIC`，同一 fd/pid 的并发等待按 udata 独立匹配。
- 验证：`kernel/mac/tests/watch.rs` 新增空管道 Read、写满管道 Write、同子进程 exit 的双等待（都存活/先后取消）与 ReadWrite 清理回归；hio_mac 163 项测试通过。
