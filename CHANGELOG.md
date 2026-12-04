# 变更记录

## 未发布

- `hio_trait`：`AsyncWriteAtRent::write_at` 改为接受 `&self`，定位写不再独占句柄。驱动层本来就用显式偏移提交（`pwrite`、overlapped 写、ring 条目），因此同一文件的多个不重叠区间可以同时在途；`&T` 与 `&mut T` 都转发到具体类型。这是破坏性变更。
- `hio_buf`：`ReadRentExt` 新增 `append`，直接读入 `Vec<u8>` 的空闲容量并推进可见长度，短读只发布驱动实际写入的字节，不经过中间分配。
- `hio`：`dns` 门面新增 `current_resolver` / `try_current_resolver`，DNS 解析器随运行时首次使用构建、缓存答案随本次 `block_on` 结束释放；`tcp` 门面新增 `listen`、`listen_reused`、`connect` 与 `connect_host`，`connect_host` 按 Happy Eyeballs 解析并竞速连接。
- `hio`：`buf` 门面补转出 `IoVecBuf` / `IoVecBufMut`，实现 `read_vec` / `write_vec` 的调用方无需再依赖 `hio_trait`。
- `hio_ctrl_c`：新增小包，把一次性的 Ctrl+C / `SIGTERM` 监听折叠为可跨核轮询的 `ShutdownFlag`，接口与本仓库旧的 `compio_ctrl_c` 对齐。

- `hio_buf`：`PageArena` 新增 `hint_hugepage`，在 Linux 上用 `MADV_HUGEPAGE` 请求透明大页，其他平台返回 `false`。
- `hio`：`fs` 门面新增 `fixed_buf`、`register_buf_li`、`unregister_buf_li`，把 `io_uring` 的注册缓冲区暴露为跨平台接口。普通 `read_at` / `write_at` 在缓冲区整体落在一个注册槽内时自动改用 `READ_FIXED` / `WRITE_FIXED`，缓冲区所有权仍随 future 走，取消后由驱动保留到完成，调用方无需传裸指针。`unregister_buf_li` 标为 `unsafe`，要求所有固定传输都已回收。

## 0.1.2 技术预览

- `hio`：`watch` 门面补齐 `wait_proc_exit` 与 `wait_raw_fd`，与 `dir_watch_open` 等辅助函数一样从当前运行时取驱动；`net` 门面转出 `AsDriverSock`，业务代码不再直接依赖 `hio_trait`。
- `hio_req`：`ClientBuilder` 新增 `with_root_cert`，按 DER 追加信任锚点；`StatusCode` 新增 `is_success`。

## 0.1.1 技术预览

首个公开版本，发布 31 个包，英文文档作为源语言。门面包的包名是 `hio`，库名仍是 `hio`。

- 六层拓扑：纯契约、低内存底座、POSIX 公共底座、平台后端、调度与通信内核、领域包与门面。
- 单核常驻内存目标小于 64 KB，十万空闲 TCP 连接用户态内存目标小于 128 B。
- 跨平台后端：Linux `io_uring` / `epoll`、macOS `kqueue`、Windows IOCP 与 IoRing、裸机钩子、确定性混沌模拟。
- 通道与队列：无锁 SPSC / MPSC / MPMC、分段无界队列、栈内联等待节点、位图选择器。
- 领域包：TCP、UDP、Unix 域套接字、文件、DNS、TLS、HTTP 客户端、信号。
- 整理重复与冗余代码：
  - `hio_net`：新增 `OwnedSock`，`TcpStream`、`UnixStream`、`UdpSock` 与监听器共用，删除不可达的 `Closed` 错误变体；`UnboundUds` 并入 `Unbound`，`Unbound::from_raw` 去掉两个未用参数；`hio_udp` 的 `sock.rs` 拆为目录模块。
  - `hio_req`：`h2`、`h1`、`hpack`、`pool` 拆为目录模块，删除 `H2Conn::with_pool`、`H2Conn::pool` 与根部的 `mid` 二次导出，`HpackEncoder::encode_header` 不再返回 `Result`，破坏性变更。
  - `hio_fs`、`hio_dns`、`hio_tls`、`hio_macro`：拆分大文件，合并重复分支，删除死代码；`hio_fs::FsError::Closed` 移除。
  - `hio`：合并十个透传小文件，`OpenOpt` 改为类型别名并由 `open_opt()` 构造，`read_link`、`symlink`、`hard_link`、`dir_watch_next` 不再显式传驱动，`dns` 特性不再强制开启 `hio_dns/tcp`，破坏性变更。
  - `epoll` 与 `mac` 的文件、套接字转发样板收敛到 `hio_fsblock`、`hio_reactor` 的宏。
- `hio_bench`：修正 `reqwest` 与网络场景的线程元数据，写缓冲与 UDP 批发改为计时外预分配；评测报告按平台分档，明细由 1 万行精简到约 1300 行。
- `hio_trait`：`ProfilePreset::Latency` 不再派生任何 `poll_mode`，只缩短时间轮刻度并收紧在途预算。回环请求/响应实测 `SqPoll` 每往返多一次跨线程唤醒、慢 3.2 到 3.6 倍，`BusyPoll` 因反复 `io_uring_enter` 仍慢 15% 到 20%；`SqPoll` / `BusyPoll` 改为只由 `HardwareProfile::with_poll_mode` 显式选择。`ProfileEnv` 随之移除 `low_power`、`cgroup_cpu_quota`、`allow_auto_poll` 及其 `with_*` 方法，这是破坏性变更；低功耗、cgroup 配额与自动轮询门禁仍由运行时构建器在推导后处理。
- `hio_exec`：`Sleep` 的 `TimerNode` 改为首次轮询时就地初始化，内层 future 已就绪的 `Timeout` 不再构建节点；`Sleep::node` 因此返回 `Option<&TimerNode>`（首次轮询前为 `None`），这是破坏性变更。
- `hio_uring`：buffered 传输先 `RWF_NOWAIT` 探测，命中时在提交线程完成；文件系统连续拒绝后改为提交线程内联阻塞写，连续两次超过按长度缩放的门限（100 MB/s，下限 2 ms，1 MiB 封顶约 10 ms）再退回 ring；`open` 同样内联并提供慢查找阀门。文件固定槽延迟到首次真正传输时注册，套接字固定槽延迟到第 8 次操作，短命连接不再产生 `io_uring_register` 调用。`DriverCfg` 新增 `inline_open` / `inline_probe`（默认开启），需要完全异步或测试取消语义时可关闭。
- `hio_dns`：`ResolveFuture` 去掉整台网络状态机作为类型参数，新增同步单地址查询 `Resolver::resolve_one`，`dns/cache_hit` 54.0 → 14.6 ns；异步 `resolve` 保持约 48 ns 服务多地址与缓存/网络路径。
- `hio_bench`：`net/tcp_conn_rate` 与 `net/udp_batch_64` 改为客户端与服务端同环驱动；UDP 批量行去掉每包分配并改用非阻塞批量收包加让渡；记录各网络场景的线程模型。
- `hio_exec`：等待 `JoinHandle` 的汇合任务由完成通知排到就绪队列 FIFO 端，批量派生后逐个汇合不再反复唤醒汇合方；批量派生、汇合与已就绪超时路径减少间接调用与状态写入。

已知限制：

- 停驻密集的异步通道场景仍落后 kanal 1.4 到 1.8 倍，差距在等待链路，不在每消息指令数。
- 协议栈只覆盖到当前测试矩阵，TLS / HTTP / DNS 的首发定位是可用而不是全面。
- macOS 的发布前实测需要人工完成 Tailscale 授权，首发说明不承诺该主机的数字。
- `hio_bench` 的 `rust-version` 是 1.100，如果首发当天 stable 低于该版本，它最后发布或暂不发布。
