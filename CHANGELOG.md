# 变更记录

## 未发布

- `hio_http_base` / `hio_http1`：字段值控制字符扫描改为 fearless_simd
  运行时分发（16/32/64 字节宽，Miri 走标量回退），并把 UTF-8 校验融合进
  同一次遍历；纯 ASCII 值不再调用 `from_utf8`，HTTP/1.1 头值与 H2/H3 字段
  解码共用该入口。
- `hio_srv`：HTTP/1.1 请求目标不再为 origin-form 预扫一遍可见 ASCII，改由
  `valid_path` 单次覆盖；absolute-form 保留一次整目标扫描以覆盖
  `absolute_target` 丢弃的查询串，`Span::text_unchecked` 的 UTF-8 契约不变。
- `hio_api_gen`：模块文件循环的诊断路径在 Windows 上统一为 `/`，错误文本与
  跨平台测试不再因反斜杠失配。
- `hio_api_gen`：线级 `core::result::Result<T, E>` 与框架返回
  `hio_api_core::Result<T, E = ()>` 分开建模；线级 Result 入参与流元素渲染为
  `::core::result::Result` 并纳入真实 `cargo build` 验证，框架 Result 作入参或
  线级 Result 作返回值在生成期报错。
- `hio_api_gen`：子模块语法错误只定位一次，不再叠加父模块位置；文件读写、清单
  与目录诊断统一经 `path_text` 输出 `/` 分隔路径。
- `hio_http_base` / `hio_http1`：HTTP/1.1 头字段文本访问、`Connection` /
  `Content-Length` / `Transfer-Encoding` 折叠、请求伪头语义与 scheme 前缀识别
  各收敛为一份实现，新增 `HeaderView`、`Framing` / `FramingErr` /
  `ContentLenPolicy`、`PseudoReqErr` / `validate_request_pseudo`、
  `scheme_prefix_len`。客户端与服务端删除各自的 span `unsafe`、分帧折叠与伪头
  校验；服务端已知字段槽位改存字段下标，响应字段的大小写与合法性过滤在 HTTP/2、
  HTTP/3 间共用。

- `hio_win`：信号状态机增加显式停机标志；驱动析构期间迟到的 `WinSignal` 释放不再递减已清零的本地与进程级订阅计数，避免 debug 下溢与 release 下 `GLOBAL.ref_cnt` 回绕。
- `hio_win`：管道 `raw_fd_wait` 在完成包创建或关联失败时先取消并结算已提交的零字节重叠读；内核仍报告 `ERROR_IO_INCOMPLETE` 时连同事件句柄一并泄漏，不再释放内核仍在写的 `OVERLAPPED`。
- `hio_win`：字节范围锁在重叠句柄上处理 `ERROR_IO_PENDING`，在 offload 工作线程用事件与 `GetOverlappedResult` 等到内核脱离栈上 `OVERLAPPED` 后再返回，不再把挂起当错误并写穿工作线程栈。
- `hio_win`：宽字符文件名解码改为按 2 字节步长安全读取，奇地址 UTF-16LE 切片不再错位或丢失首尾字节。
- `hio_linux_sys`：卷信息魔数改用独立位模式转换，32 位 glibc 上 `statfs.f_type` 为负的 btrfs/f2fs/cifs 等不再触发 panic，F2FS/EXT4 大小写折叠判定不再因符号扩展失配；新增魔数零扩展单测。
- `hio_posix` / `hio_linux_sys`：32 位 Linux 上 `stat.st_ino` 与 `st_mtime_nsec` 的宽度差异统一按 `u64`/`i64` 展开，`--all-features` 不再因元数据类型不匹配而编译失败。
- `hio` 门面公开运行时之外的可复用面：新增 `hio::slab`（`Slab`、`GenSlab`、`ReadyKey`、分页槽位表）、`hio::mock`（确定性测试后端）与 `http1` / `http2` / `http` 特性下的 `hio::http`（共享文法、HTTP/1.1 头扫描与连接状态、HTTP/2 帧与 HPACK）；根导出补 `ErrorKind`、`MaybeYield`、`maybe_yield`、`need_preempt`，`r#trait` 补传输驱动契约，`buf` 补 `AsyncReadManaged`。`hio_req` 不再公开 `HpackEncoder`、`HpackDecoder`、`find_lf`、`find_colon`，改由 `hio::http::h2::hpack` 与 `hio::http::h1` 提供；`HpackField` 仍随 `H2Head` 签名公开。这是破坏性变更。
- `hio_trait` 不再导出 `IoClass` / `IoClassCfg` / `IoOpKind` / `MAX_IO_CLASS`，这些用户态 I/O 调度类型改由定义它们的 `hio_fs` 导出；`DEFAULT_IO_SHARE` 仍留在 `hio_trait` 作为 `HardwareProfile` 的默认值。`hio::fs::*` 的路径与签名不变。这是破坏性变更。
- `hio_trait` 删除公开枚举变体 `SetupTier::TaskrunNoMmap`：任何接受 `NO_SQARRAY`（6.6 引入）的内核必然也接受 `NO_MMAP`（6.5 引入），自动链在它之前先试 `Taskrun`，该档永远轮不到；显式固定该档的调用方改用 `TaskrunNoSqarray` 或 `Auto`。`hio_uring` 的 `sq_idle_ms` 同步去掉已由 `DriverCfg::validate` 排除的零预算兜底。这是破坏性变更。
- `hio_buf` 删除 `bytes` 可选特性与 `ByteBuf`/`ByteBufMut`：工作区内只有一条探针测试用到它们，正常依赖图不再引入 `bytes` crate；`hio` 门面同步去掉 `bytes` 特性与其二次导出。这是破坏性变更。
- 测试夹具收口到仅作 dev-dependency 的 `hio_test_support`：逐字相同的 `block_on`（7 处）、`block_on_once`（2 处）、计数 waker `CountWake`（2 处）与唯一临时路径 `tmp_path`（9 处）改由它提供，14 个 crate 的 `tests/`、`examples/` 因此少掉各自一份实现。带驱动参数的 `block_on(&driver, fut)` 不属于重复代码（每处驱动的是不同后端循环），保持各套件自己持有。
- `hio_mac` 与 `hio_linux` 不再泄漏 `hio_reactor` / `hio_slab` 这两个由可选依赖隐式生成、且从未被引用的特性名，改为在 `net` / `idle` 里显式 `dep:` 引入。这是破坏性变更：若有人直接启用过这两个幻影特性，需要改开对应的能力特性。
- 目录按领域重组，`git mv` 保留全部历史：内核（L1–L4）进 `kernel/`，网络栈进 `network/`（`net`、`tcp`、`udp`、`uds`、`dns`），HTTP 栈进 `http/`（`http_base`、`http1`、`h2`、`h3`、`req`、`srv`、`srv_mw`），TLS 与证书进 `crypto/`，QUIC 与热重启进 `transport/`，评测套件进 `bench/`（`suite`、`mem`），测试夹具进 `test/`（`fixture`、`test_http`、`test_support`）；根目录只留门面 `hio`、过程宏 `macro`、`fs` 与 `signal` 两个单 crate 领域以及 `api/`。包名、特性与公开接口不变，仅 `path` 依赖、文档链接与批次表随之更新。这是结构性变更：本地 checkout 需要重新 `cargo build`，外部按路径引用工作区 crate 的脚本需同步。新增仅 dev-dependency 的 `hio_test_support`，供各测试套件共用轮询、唤醒器与临时路径夹具。
- `hio_exec`：WFQ 单次计费以协作切片为上界，核线程被操作系统抢占的墙钟时间不再记进被轮询组；poll 内真阻塞同样只记一个切片，保持既有的协作式取舍。
- `hio_exec`：等权分组的无饥饿测试改为固定 poll 步数加固定记账量子，断言严格轮转（组间计数差不超过 1），不再依赖墙钟窗口与重试；新增 crate 内确定性 WFQ 轮转单测。
- `hio_api_gen`：框架原语收敛为 `&Ctx`、`SetCookie`、`SetHeader`、`StreamTx<T>` 与 `Ext<T>`，删除内置的 `Ip`、`DeviceId`、`CaptchaToken` 变体及对 `hio_api_core` 的硬编码路径；业务参数统一写完整路径的 `Ext<T>`（如 `Ext<hio_api_cookie::DeviceId>`），生成器只调用 `Ctx::extract` 并包装 `Ext(Rc<T>)`。端到端生成代码、浏览器测试与文档同步。这是破坏性变更。
- `hio_api_core` 剥离业务与风控约定：`Ctx` 删除 `device_id()` 与 `real_ip()`，改为 `attr()` 读取中间件挂载的请求属性；设备 Cookie 移到 `hio_api_cookie`，验证码移到 `hio_api_captcha`，base64url 编解码下沉到 `hio_http_base::b64`；`hio_api_core` 不再依赖 `fastrand` 与 `itoa`，也不再导出 `CookieI`、`CookieDomain`、`DeviceId`、`CaptchaToken`。这是破坏性变更。
- `hio_api_cookie` / `hio_api_core`：Cookie 的 400 天寿命、名称与值合法性检查及错误文案统一由 `hio_http_base::cookie` 提供，`hio_api_cookie` 只保留设备 ID 编码、续期与写 Cookie 逻辑；`with_renew_sec` 文档按整天的编码粒度向上取整。
- 通用 HTTP 服务端与传输层移出 `api/`，平铺到仓库顶层并去掉 `api_` 前缀：`api/srv` → `srv`（`hio_srv`）、`api/quic` → `quic`（`hio_quic`）、`api/quic_dcid` → `quic_dcid`（`hio_quic_dcid`）、`api/h3` → `h3`（`hio_h3`）、`api/cert_trait` → `cert_trait`（`hio_cert_trait`）、`api/cert` → `cert`（`hio_cert`）、`api/restart` → `restart`（`hio_restart`）。`api/` 只保留 `core`、`gen`、`js`。不保留旧包名别名。这是破坏性变更。

- `hio_srv_mw`：新增通用 HTTP 中间件 crate，`RealIp`、`Cors`、`BodyLimit`、`TraceLog` 与 `Ip` 从 `hio_api_core` 移出，不再依赖 `icode` 与 `hio_api_core`；`Cors::new()` 默认请求头只允许 `content-type`，需要验证码头的调用方自行 `allow_header("c")`。`hio` 新增 `srv-mw` 特性并加入 `full`，`hio::srv` 转出这些中间件。这是破坏性变更。
- `hio_srv_mw`：`Cors::new()` 默认不携带凭据，`CorsOrigin::Any` 因此直接发送 `*` 且不带 `access-control-allow-credentials`；需要跨域 Cookie 的调用方显式 `with_credential(true)`，并自行用 `Fixed`/`Echo` 限定来源。这是破坏性变更。
- `hio_srv_mw`：`RealIp` 的 `X-Forwarded-For` 改为取最后一个字段行的末项，追加式代理不再信任客户端可伪造的前缀；`Cors` 只把带 `Access-Control-Request-Method` 的 `OPTIONS` 当作预检，普通 `OPTIONS` 正常进入路由。

- `hio_win`：接收缓冲区装不下 UDP 数据报时按截断短读成功返回（同步路径报 `WSAEMSGSIZE`，完成端口报 `ERROR_MORE_DATA`），不再返回错误，并置位 `truncated`；截断标志从真实槽位读取，去掉伪造的空 `OVERLAPPED` 与重复查表；signal 的关闭句柄错误统一 `IoError::closed()`，`is_closed()` 可正确分类，删除伪造的 `BrokenPipe` 与无效文本常量。
- `hio_win`：异步 GSO 路径把提供方的 USO 拒绝缓存到套接字，后续发送不再为每个包重试一次必败的 `WSASendMsg`；单数据报接收的 `WSARecvFrom` 与 `WSARecv` 收敛到由 `RecvForm` 选择的同一骨架，异步与非阻塞入口共用一次 `set_len` 发布，地址路径的内联完成不再丢失 `MSG_TRUNC`。
- `hio`：`tls` 特性恢复为纯用户态 TLS，新增独立 `ktls` 特性转发 `hio_tls/ktls` 与 `hio_linux/ktls`；`full` 与 `srv-tls`/`srv-h3` 不再强制内核卸载，需要 kTLS 时显式并开 `ktls`。这是破坏性变更。

- `hio_mac`：`proc_wait_exit` 在 `EVFILT_PROC` 注册与子进程退出竞争时轮询 `waitpid`，不再偶发返回 `ESRCH`。
- `hio_http1`：新增共享 HTTP/1.1 分帧 crate，收拢客户端与服务端重复的线格式内核（SIMD 控制字节扫描、RFC 9110 token 表、字段行切分、预读窗口与 chunked 解码器），`hio_req` 与 `hio_srv` 的扫描模块改为薄封装；分块大小行与 trailer 共用 `max_head_len`，超长按 `TooLarge` 拒绝；`Span::text` 改为 `unsafe` 的 `text_unchecked`，扫描器已保证 UTF-8，字段读取不再逐次复检。
- `hio_http1` / `hio_req` / `hio_srv`：读 future 被丢弃时窗口与光标一起失效并置毒，后续 `fill` 返回 `ConnectionAborted`；只有 future 正常返回才恢复窗口，客户端与服务端读入口的取消契约同步写入文档。
- `hio_req` / `hio_http_base`：`Builder`、`Request` 与 `HeaderPair` 携带输入生命周期并用 `Cow` 借用 URL 与字段，字段不超过 8 个时内联存储；HTTP/2 头部复用 HPACK 解码字段向量；重定向不再构造中间 `String`；HTTP/2 链路 EOF 对幂等方法重放一次，与 HTTP/1.1 一致；连接池租约访问器不再返回 `Result`，删除 `PoolClosed`；站点表改为单张密集表加侵入式 LRU；响应头访问器不再分配字段向量；HTTP/2 发送路径把字段过滤与语法验证融合为单遍，`&str` 字段不再重复校验 UTF-8 与不可达的 hop/te 检查，验证仍在编码前完成；HTTP/2 响应头在 HPACK 解码字段向量上原地校验并压缩，去掉前导 `:status` 后不再二次分配。这是破坏性变更。
- `hio_http_base` / `hio_req` / `hio_srv`：`Method` 与 `StatusCode` 收敛到共享 `vocab`，客户端未知方法单独保存原始 token；无体状态判定收敛为共享 `bodyless_status`，205 不再被当作有体响应。这是破坏性变更。
- `hio_http_base`：前缀整数解码对运行中的累加和做 `checked_add`，每个数字组单独落在移位窗口内但总和溢出时返回 `Overflow`，不再在 debug 下 panic 或 release 下回绕。
- `hio_tls`：加密路径合并为单个 `Batch` 状态机，连续记录与向量记录共用同一条封包流程；`TlsError::Io` 直接承载 `hio_trait::IoError`，转换不分配并保留错误种类与原始码；删除不可达的尺寸类降级，批次分配不足返回 `RecordOverflow`；构造器统一接收 `Rc<BufPool>`，不再各自新建私有回收池，删除 `with_pool`。这是破坏性变更。
- `hio_win`：`ZeroRecvProbe` 改为 RAII，拥有槽位并在析构时取消；挂载快照在共享 offload 工作线程执行，首次轮询直接给出完整表；能力探测不再吞掉真实错误，仅缓存真正的不支持；`tcp`、`fs`、`mount` 拆为目录模块，散列读写合并为单一 `seg_loop`，套接字完成路径共用 `sock_outcome`；挂载 watch 的关闭与等待取消改用 `borrow_mut`，借用冲突不再静默留下槽、waker 与注册。
- `hio_exec`：任务收件箱世代压入 64 位状态字；子刻度定时器改为最小堆，装载、取消与触发均为 O(log K)；所有完成路径收敛到一个 `finish()`，删除 `RunGuard` 与 `complete_empty`；就绪队列统一为 `ReadyQueue<const CAP>`，移除溢出标志；`block_on` 只采样一次脏标志。
- `hio_sync` / `hio_chan` / `hio_mesh`：等待组改为槽位表注册并复用唤醒缓冲；oneshot 接收状态收进单个枚举；`Select::sc_all` 读取缓存的单消费者计数；分片工作线程采用与运行时一致的 8 MiB 栈下限；删除不可达的 mpsc 扩容与防御分支；`WaiterNode::link` 标为 `unsafe fn`，把 pinned 与未链接契约写入 `# Safety`；分片作业在停止后快速失败，已入队作业结算为 `ChannelClosed`，不再永久挂起；oneshot 发送与 `Drop` 共用发送端退出唤醒，`select` 的提示探测收敛为 `HintPlan` 单一判定；mesh 分片启动锁中毒向上返回，不再当作成功继续。这是破坏性变更。
- `hio_mock` / `hio_bare`：模拟管道按字节环保存数据，文件传输去掉多余缓冲，句柄槽位复用且 unlink 保留打开中的 inode；取消改用操作位置映射；裸机外发缓冲改为 `Box` 持有，仅在描述符离开队列时装箱取消负载；mock 的原始切片视图改由只读与可写两个 helper 构建，SAFETY 契约集中一处；mock 挂载与目录监听的外来句柄文案改用 `hio_trait` 共享常量；connected UDP 端点按固定对端过滤输入，外来数据报不再进入接收队列，`recv_meta_from`、`recv_batch` 等入口与 `try_recv_connected` 看到同一视图；模拟网络可按上限拒绝超长数据报并报告 `MessageTooLong`。
- `hio`：删除根部的隐藏重导出，`tuning` 与 `r#trait` 成为文档化公开面；拓扑探测失败向上返回错误而不再退化为空拓扑；`resolve` 为仅启用 `mesh` 的进程安装退避档位；线程本地 net 与 resolver 缓存合并为单一驱动缓存，resolver 命中不再读取系统 DNS 配置；`hio::srv` 删除 `hio_api_restart` 与 `H1Conn` 的越界重导出，`srv` 特性不再附带重启依赖；托管与裸机的 `rt::tuning` 共用一份重导出列表；`net` 门面无条件转出 `NetExtDriver` 与 `SockKeepAlive`。这是破坏性变更。
- `hio_srv`：`StreamBody::channel` 原样转发容量，`cap == 0` 由底层 `hio_sync::mpsc::channel` 的断言暴露，不再静默改成 1；零容量属调用方违约。这是破坏性变更。
- `hio_srv`：HTTP/1.1 分帧改用 `hio_http1`；HTTP/2 与 HTTP/3 直接复用已解析头部，不再经 HTTP/1.1 文本重解析；读看门狗按活跃流索引；路由只解析一次路径，字段查找跳过 UTF-8 重校验；HTTP/2 连接按角色拆分模块；HTTP/2 响应在编码前按对端 `SETTINGS_MAX_HEADER_LIST_SIZE` 校验头大小，超限以 `RST_STREAM` 终止且不污染 HPACK 动态表；HTTP/2 响应头先单遍收集并校验，再统一编码，不再重复小写化与合法性扫描；通道满时 `ChunkSendErr::Full` 归还未发送缓冲，入队快路径不再克隆；HTTP/2 与 HTTP/3 的常规字段在构建时只校验并写入一次，合成 `host` 在字段循环后追加；HTTP/3 请求头直接复用已通过 `BodyReader` 校验的长度，删除不可达的 `content-length` 复检。
- `hio_api_core` / `hio_api_gen`：请求属性名改为内联存储，批次去重不再分配 `HashSet`；删除核心路径的重复防御与生成器的 O(n²) 死检查；生成器的路由归组改为一次遍历建索引，输出顺序不变；clap 已保证的必填参数直接 `expect`，缺失视为编程错误，不再伪造成功分支。
- `hio_cert`：证书 LRU 改为有序索引，命中 touch 为 O(log n)，容量恒等于存活条目数，去掉全量压缩尖峰。
- `hio_h2` / `hio_h3`：HTTP/3 读取经单一帧缓冲，正文状态机在请求与响应方向共用；流装配器增量记录分段，不再重建 `BTreeMap`；QPACK 强制阻塞流预算，静态表项不再线性查找或整体复制；HPACK 编码器设顶不再经 `Result`，动态表淘汰复用插入时记录的 bucket；前缀整数编解码收敛到 `hio_http_base::prefix_int`，由 HPACK 与 QPACK 共用；H3 请求头伪头值直接接管拥有缓冲，字段表按已知数量预留；发送侧 `:authority` 取值校验归并到共享检查，收发两侧同一规则；H3 帧读取复用 chunk scratch，逐块读取零分配；QPACK 编码器流中长度前缀与字符串体分两次到达时按 `QuicError::Short` 留在 `inbuf` 等待后续数据，不再当作帧错误终止连接，并删除不再使用的 `Error::Frame`。
- `hio_epoll` / `hio_linux` / `hio_tcp`：就绪槽位在挂起与恢复之间复用，不再重建 `Rc<SockReady>`；Linux 选择器每个后端共享一个 `Rc`，轮询分支与 `io_uring` 保持同一 API；`epoll` 与 `mac` 共用一个 TLS 延迟队列；Linux 信号关闭与等待取消不再吞掉借用冲突，kind 计数按真实订阅严格递减；CPU 分类直接复用探测快照，不再二次读取 sysfs；`RxWindow::set_buf` 无条件安装收到的块，空块不再被提前丢弃，后续读取不会走进不存在的空块分支。
- `hio_queue`：park 等待失败不再折叠成 `Woken`，futex 被 seccomp 拦截等环境错误在调用点 panic 并写入 `# Panics`；park 互斥量与 Windows 信号量缓存中毒直接暴露；分段队列删除不可达的空闲块边界修补、逐槽守卫与重复的 successor CAS，`install_next` 直接 store。
- `hio_linux_sys`：目录 watch 的等待守卫改用 `borrow_mut`，借用冲突当场暴露，不再静默遗留 waker；拓扑探测不再读取未导出的 `topology/core_type`，只按 atom 列表与 `cpu_capacity` 分布分类，省掉每个 CPU 的一次 ENOENT；批量目录扫描的 32 KiB 缓冲改为线程局部复用，首次分配后不再清零。
- `hio_epoll` / `hio_mac` / `hio_bare`：turn 结束回收 waker 缓冲直接赋值，删除恒真的空判断与不会失败的 `try_borrow_mut` 回退；借用冲突改为当场暴露，不再静默丢弃缓冲容量。
- `hio_bench` / `hio_bench_mem`：基准实现通过单一注册表登记；`bench_mem` 在背压下让出，参数只校验一次；`memAudit` 在 Linux 切片补 `epoll`，size 与 RSS 审计不再被缺失的事件循环挡住。

- `hio_uring`：多shot 条目在描述符槽中记录完成标识，关闭与首次轮询不再扫描全部条目表；链接超时改为每槽状态机并复用溢出 timespec 分配；提供缓冲区环的按块元数据合并为单次借用，非增量模式不分配增量表，组标识在注销后回收；固定描述符表按需分配，连续槽位合并为一次注册更新，取消与超时移除队列原地复用容量；多shot 条目先解析消费已有项，再按表单退休回退，被取消的 `recv` 条目不再滞留；NAPI 与固定描述符能力位在状态切换时写入驱动单元，`cap()` 直接读取，不再因借用误报不支持；内核超时统一钳制在 `MAX_KTIME_SEC`（为纳秒余量留出空间）以下，超长秒数不再回绕成负值提前到期。
- `hio_uring`：多shot 条目终态完成改为保留停靠者注册并逐个唤醒，结果留在条目状态里；最后一个调用方离开（轮询取走或 future 被丢弃）在同一借用内移除 token 并摘除 finished 条目，释放描述符引用与提供缓冲区环，被取消的调用方不再永久钉住资源；`fs,net`、`fs,udp` 与 `fs,uds` 切片把 tcp 专用 helper 的 cfg 收窄，未用导入不再出现，切片矩阵补上这些组合。
- `hio_trait`：`AsyncWriteAtRent::write_at` 改为接受 `&self`，定位写不再独占句柄。驱动层本来就用显式偏移提交（`pwrite`、overlapped 写、ring 条目），因此同一文件的多个不重叠区间可以同时在途；`&T` 与 `&mut T` 都转发到具体类型；`KtlsKey` 去掉 `key_len`/`iv_len`，长度由 `KtlsCipher` 派生，删除多层 clamp 与后端校验；新增 `sort_mount_li`，mac 与 win 的挂载快照共用按挂载点排序并保留末层去重；UDS 的内部 NUL 与传描述符容量文案收进 `text`，posix 与 win 共用。这是破坏性变更。
- `hio_buf`：`ReadRentExt` 新增 `append`，直接读入 `Vec<u8>` 的空闲容量并推进可见长度，短读只发布驱动实际写入的字节，不经过中间分配；`page_byte` 直接信任 `sysconf(_SC_PAGESIZE)`，删除 4 KiB 兜底。
- `hio`：`dns` 门面新增 `current_resolver` / `try_current_resolver`，DNS 解析器随运行时首次使用构建、缓存答案随本次 `block_on` 结束释放；`tcp` 门面新增 `listen`、`listen_reused`、`connect` 与 `connect_host`，`connect_host` 按 Happy Eyeballs 解析并竞速连接。
- `hio`：`srv-mw` 门面补转出 `real_ip_of` 与 `set_real_ip`，仅依赖 `hio` 的应用挂载 `hio::srv::RealIp` 后即可读回解析结果，无需下沉到 `hio_srv_mw`。
- `hio`：`buf` 门面补转出 `IoVecBuf` / `IoVecBufMut`，实现 `read_vec` / `write_vec` 的调用方无需再依赖 `hio_trait`。

- `hio_buf`：`PageArena` 新增 `hint_hugepage`，在 Linux 上用 `MADV_HUGEPAGE` 请求透明大页，其他平台返回 `false`。
- `hio`：`fs` 门面新增 `fixed_buf`、`register_buf_li`、`unregister_buf_li`，把 `io_uring` 的注册缓冲区暴露为跨平台接口。普通 `read_at` / `write_at` 在缓冲区整体落在一个注册槽内时自动改用 `READ_FIXED` / `WRITE_FIXED`，缓冲区所有权仍随 future 走，取消后由驱动保留到完成，调用方无需传裸指针。`unregister_buf_li` 标为 `unsafe`，要求所有固定传输都已回收。

- `hio_restart`：新增 socket 层重启设施 crate，承载 `SK_REUSEPORT` eBPF 分流、QUIC DCID 世代布局、`SCM_RIGHTS` 监听交接与 `systemd` 就绪上报；`hio_srv` 移除内嵌重启子系统及其对 `hio_quic_dcid`、`hio_uds`、`libc` 的依赖，eBPF 解释器只在 `test-support` 构建暴露。这是破坏性变更。
- `hio_posix`：`SockOptValue` 改为 `unsafe trait`，把“任意位模式合法”写入 `# Safety`；`fill_pass_cmsg` 改为 `unsafe fn`，要求句柄数不超过上限，避免越界写。这是破坏性变更。
- `hio_dns`：`with_attempt_cnt` 改收 `NonZeroU8`；应答解析绑定问题名，问题段必须恰好一条且名称逐标签比对，迟到或串号应答不再被当作当前查询结果缓存；TCP 长度前缀在 `read_exact` 成功后直接解码，删除不可达的 `try_from` 伪错误分支。
- `hio_udp`：GSO 段表超限由统一检查拒绝，不再静默截断；接收批量缓冲尾部在交给内核前始终清零，不再用静默跳过掩盖契约违反；connected 接收新增无地址原语，各后端显式实现，不再经 `recv_from` 白拷来源地址；`recvmmsg`/`sendmmsg` 的 mmsghdr 填充、批量调用与元数据解码收拢到 `hio_posix::net_ext`，reactor 与 io_uring 共用同一实现；批量发送的包数与目的地配对联收敛到 `hio_trait::batch_send_cnt`，非空包表配空目的地表在提交前按 `InvalidInput` 拒绝，Windows、mock、reactor 与 io_uring 共用同一规则。
- `hio_quic`：接收重组缓冲按比例压缩，流读取的搬移量摊还为线性；端点 drain 不再为被截断连接每轮分配临时向量；删除 anti-amplification 中只写不读的诊断状态及每包写入；accepted 连接在 `ConnEntry` 记录已交付，重传的 Initial 或 0-RTT 不会把它重新压回 accept 队列；发送刷新返回首个套接字错误，`EMSGSIZE` 时端点减半数据报尺寸并重放该批，无法收敛到 `MIN_MAX_UDP` 的连接关闭；`ErrorKind` 新增 `MessageTooLong` 并从平台 `EMSGSIZE`/`WSAEMSGSIZE` 还原。
- `hio_fs`：`DirectWriter` 的暂存块恒为一个扇区，`stage_mut`、`free` 与读写视图直接按整块使用，删除不可达的长度比较与伪造 `InvalidData` 分支，仅保留取消后块丢失的报错。
- `hio_fsblock`：完成路径只标记槽位落地，删除伪造 EIO 的错误码编码与只写不读的槽位状态码，错误统一由 `FsOutcome` 承载。
- `hio_slab`：`InFlightSlot::state` 直接转译已保证合法的状态字，删除未知值静默折叠成 `Free` 的分支。
- `hio_slab`：`PagedSlab` 缓存最近一次分配命中的页目录项（页地址与空闲位图），claim/release 热路径不再先查 `avail` 与目录；缓存页不是最低可用页时回落位图，保持最低页优先的密集分配顺序；每次更新仍回写目录，`reclaim_idle`、`live_max_idx` 等扫描继续读取权威位图，回收缓存页时同步失效缓存。
- 文档：根目录、TCP、macOS、http_base 与 trait 的 README 删除已移除的 `write_zc`、私有 API 与过时特性依赖，补齐 `idle` 模块说明；`consumerSmoke` 指向 `hio` 门面并从其 `Cargo.toml` 读取发布版本。
- 文档：http_base、req、api_core、mac、mock 与 quic_dcid 的 README 对齐当前 API，mac 与 mock 补列已连接接收原语，`serve_h3` 文档说明依赖 h2，i18n 缓存同步。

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
