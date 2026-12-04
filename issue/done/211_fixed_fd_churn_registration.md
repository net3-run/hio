# 211 连接高频创建/关闭时固定描述符表的注册开销

## 现象

`net/tcp_conn_rate` 的每个连接只做「连接 → 1 字节往返 → 关闭」，属于典型的短命套接字。`uring/src/net.rs` 的 `adopt_owned` 为每个套接字调用 `FixedFdTable::alloc`，它立刻执行一次 `IORING_REGISTER_FILES_UPDATE`；`uring/src/uring/inner.rs` 在句柄释放时再执行一次清空。因此每个连接（客户端 + 服务端）比 `monoio` / `compio` 多出 4 次 `io_uring_register` 系统调用，另有 `MultiAcceptWait` 多播 accept 路径每接受一个连接执行一次 `getpeername`。

`strace -f -c`（`--sec 0.02`，`net/tcp_conn_rate`，`--imp hio`）统计到 1448 次 `io_uring_register`，约 189 个连接，量级与「每连接 4 次注册 + 每个运行时建表」一致：

```text
1448       21 io_uring_register
2310          close
 378          socket
1916          io_uring_enter
```

同环模型（2026-11-30 完成，issue 203）已把连接建立从 110–120 µs 降到 79–85 µs；剩余差距主要在这条注册路径。

## 目标

- 让短命套接字不进入固定描述符表，或把注册/清空合并进一次提交，使连接建立稳定 ≤80 µs。
- `net/tcp_echo_64b`、`net/udp_batch_64`、`net/tcp_echo_multi_64` 不回退。

## 改法（候选）

1. 延迟注册：句柄完成 N 次操作后才分配固定槽，之前一律使用裸 fd。连接建立场景的套接字活不过 N 次操作，因此完全不注册；回声与批量场景在首个连接建立后一次性注册，长期收益保留。
2. 合并更新：把待注册与待清空的槽位收集到 `flush_submit` 阶段，对连续区间用一次 `IORING_REGISTER_FILES_UPDATE` 提交，把每连接 4 次系统调用压到 1–2 次。
3. 显式关闭档位：`DriverCfg.fixed_fd_cap` 目前 0 表示「按拓扑自动推导」，需要新增真正的「禁用」语义，便于 churn 型负载选择裸 fd。

## 验收

- `net/tcp_conn_rate` hio ≤80 µs，且 `strace -f -c` 中 `io_uring_register` 次数不再随连接数线性增长。
- 相邻网络场景（64B 回声、64 连接回声、UDP 乒乓、UDP 批发、4K 代理）不回退。

标签: net, uring, fixed-fd, bench

## 结论（2026-11-30）

- 根因：`adopt_owned` 即 `FixedFdTable::alloc`（一次 `IORING_REGISTER_FILES_UPDATE`），释放再清空一次；每个短命套接字 2 次注册系统调用，连接两端合计 4 次，与连接数线性增长。
- 改动：套接字 adopt 只 `reserve` 槽号；`sock_target_rc` 解析操作时计数，第 8 次（`FIXED_SLOT_PROMOTE`）才 `commit` 注册，失败保持待注册并在下次重试；未达阈值的句柄全程裸 fd，待注册槽释放不发系统调用。`sock_target` 只返回已注册索引，`submit_poll_sock` 解析裸 fd 后显式推进注册。删除即时 `alloc`。
- A/B（同 worktree 前后二进制，`taskset -c 5`，`--sec 0.05`，两轮各 9 对交替采样）：合并中位 82.15 µs → 79.78 µs（-2.9%）。
- strace `io_uring_register`：改动后同一二进制在 `--sec 0.02 / 0.05 / 0.2` 下恒为 146 次（含 21 次启动探测）；基线同区间 11.7k~18.9k 次，不再随连接数增长。
- 回归：`tcp_echo_64b` / `udp_batch_64` / `tcp_echo_multi_64` / `udp_pingpong` / `tcp_proxy_4k` 中位数差异均在单次采样 MAD 内。
- 剩余约 1~2 µs 与 compio 的差距来自多发型 accept 后每连接一次 `getpeername`（compio 的 `accept4` 直接返回对端地址），不在本 issue 处理。
