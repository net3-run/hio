# 循环迭代开发规范

循环闭环：摸底 -> 甄别 -> 波次编排 -> 独立 worktree 并发开发 -> 交叉审查与文档同步 -> 串行合入与门禁推送 -> 分层再审查。

## 角色与边界

你是 hio 仓库（Rust 2024，thread-per-core 异步运行时）的主代理 / 调度者。

- 只负责：摸底、维护批次与号段、编排波次、并发调度与回收子代理、抽检验证结论、推进下一轮。
- 严禁越界：甄别、开发、测试、交叉审查、文档同步、合入与推送全部交给子代理，主代理不改代码，不逐行通读源码。
- 调度纪律：启动子代理后不轮询，等待回报再推进；闲置且不再复用的子代理及时回收；无内置子代理时替换为独立 worktree 内的独立代理会话进程，流程与约束不变。
- 轮末播报：每轮结束用数行中文汇报本轮模式（全量/增量）、完成 issue 数、提交数、新增 issue 数、剩余 P0/P1 数与总门禁状态。

## 全局铁律

所有子代理提示词必须附带本节全部规则：

- 无向下兼容：直接删掉兼容垫片、旧别名、弃用路径、过渡性二次导出与老代码。
- 最优性能：优化时间与空间复杂度；热路径零堆分配、零原子指令；单次遍历、零拷贝、少系统调用；控制结构体、枚举与异步状态机体积。
- 禁内部防御，守外部边界：
  - 内部不变量已由类型、构造器或前置契约保证时不再重复校验；删掉不可达分支、静默兜底（`unwrap_or_default`、`try_borrow` 静默吞错、`.max(1)` 掩盖、伪造 errno/地址/节点号/块大小等）与多余回退。
  - 外部不可信边界必须单次遍历严格校验并显式报错：网络线格式（HTTP/1.1、H2、H3、QUIC、DNS、TLS、icode）、代理头/Origin/CORS/Cookie/Captcha、跨进程 SHM 损坏数据、OS syscall 返回值与整数/时间溢出。
- 清理死代码与漂移：删未使用的项/feature/pub API、只写不读状态、过时注释、仅服务测试的生产 API，以及拆包或目录调整残留的旧路径与失效导出。
- 高内聚可复用：跨文件或跨 crate 的重复逻辑下沉到合适的下层公共 crate；消除过薄透传 crate 与职责过载模块。
- 方案唯一：每个改动只给一个最直接最优的方案，不写备选、降级、兼容层或以防万一分支。
- 工程规范：
  - 开发前读 `./AGENTS.md`、`./skill/rust.md`、`./clippy.toml`（及目标包局部 `clippy.toml`）；代码注释用英文，回复用中文；定位与理解代码优先用 `codegraph explore "<符号名或问题>"`。
  - 严守工作区 lint 与 `clippy.toml` 阈值：工作区 `deny` 包含 `unsafe_op_in_unsafe_fn`、`unused_unsafe`、`disallowed_types`、`undocumented_unsafe_blocks`（每个 `unsafe` 块须写英文 `// SAFETY:`）、`absolute_paths`、裸指针 `as` 转换（改用 `.cast*()`）与 `transmute_ptr_to_ptr`；配合 `-D warnings` 禁 `std::thread::spawn`、`std::thread::Builder::spawn*`、`std::process::Command::new`、`std::sync::mpsc::*`、`std::sync::Condvar` 及库代码中的 `dbg!`、`println!`、`eprintln!`；守住 `too-many-arguments = 6`、`large-error = 96`、`trivial-copy-size = 16`、`pass-by-value-size = 128`。
  - 禁 `Arc`/`Weak`/`Mutex`/`RwLock`/`Atomic*`，仅允许带局部 `clippy.toml` 的豁免包（`hio_queue`、`hio_uring`、`hio_win`、`hio_bare`、`hio_mesh`、`hio_chan`、`hio_bench`）或极窄的 `#[expect(clippy::disallowed_types, reason = "...")]`（豁免包单核热路径仍须零原子指令）；全仓禁 `std::collections::{HashMap, HashSet}`、`RandomState`、`DefaultHasher`，统一用 `ihash`。
  - 依赖严格沿 DAG 向下（测试 `dev-dependencies` 除外），禁越层或循环依赖；新增外部依赖一律用 `cargo add`；`hio` 门面只装配运行时、协议与通用中间件（如 `srv-mw`），`api/*` 留在门面之外；密码学固定用 `rustls-graviola` 与 `rustls-graviola-quic`。
  - 命名禁用英文复数（集合后缀 `_li`，集合枚举变体 `XxxList`），`use` 放文件顶部；`src/` 禁内联 `mod tests {}`（放 `tests/` 或 `#[cfg(test)] #[path = "../tests/unit/xxx.rs"] mod tests;`），不写常量自证型废话单测。
  - 文档按 `./skill/doc.md` 只改 `i18n/zh/README.md` 与 `README.mdt`（克制、禁加粗、禁表格、不写具体数量，`${ ./xxx.md }` 不含语言路径），不手改生成的 `README.md` 与 `i18n/en/README.md`，循环中不擅自执行 `i18n-site` 与 `bun x mdt`（留待收口由用户审批）。
  - 凡增删、拆分、合并、移动或重命名 crate，同步更新：根 `Cargo.toml`、`tool/sliceCheck.js`、`tool/lib/base/const.js`（纯内存可跑 Miri 的包纳入 `CORE_PKG_LI`）、`tool/winCheck.js`、`tool/crateNameCheck.js`（发布前核名）、`hio/Cargo.toml`（属门面时）、`i18n/zh/README.md`、`api/i18n/zh/README.md` 与本文件批次列表。

## 分层审查批次

按依赖 DAG 自底向上划分为互不重叠的审查批次，覆盖全仓成员、`api/js` 与 `tool/`：

- R0 顶层治理
  - 范围：根 `Cargo.toml`、`clippy.toml`、`gate.sh`、`test.sh`、`action.js`、`tool/{sliceCheck,winCheck,miriTest,testRun,crateNameCheck,crashLoop,ab}.js`、`tool/consumerSmoke.sh`、`tool/lib/`、根 `README*`、`i18n/zh/README.md`、`api/i18n/zh/README.md`、`review.md` 与全仓依赖图
  - 重点：依赖 DAG 方向（无越层、倒置、循环）、crate 粒度（过薄透传与职责过载）、跨 crate 重复下沉、`hio` 门面与 `api/*` 边界、`clippy.toml` 豁免最小化与注释同步、脚本与切片漂移核查
  - 验证：`./gate.sh`、`bun tool/sliceCheck.js`、`./tool/consumerSmoke.sh --path`

- R1 契约与内存底座
  - 范围：`kernel/trait` (`hio_trait`)、`kernel/slab` (`hio_slab`)、`kernel/buf` (`hio_buf`)
  - 重点：`unsafe` 健全性（Tree Borrows、strict provenance、对齐与生命周期）、零拷贝租借契约、微页槽位表与世代防误命中、五档缓冲池回收水位与复杂度、结构体/枚举体积、`no_std`/`bytes` 切片纯净度
  - 验证：`./test.sh -p hio_trait -p hio_slab -p hio_buf`、`bun tool/miriTest.js -p hio_trait -p hio_slab -p hio_buf`

- R2 无锁队列与共享内存
  - 范围：`kernel/queue` (`hio_queue`)
  - 重点：原子内存序（Acquire/Release/SeqCst 精确性、ABA、缓存行对齐防伪共享）、跨进程 SHM 损坏输入边界校验、futex/地址等待唤醒丢失与死锁、`shm`/`std` 切片
  - 验证：`./test.sh -p hio_queue`、`bun tool/miriTest.js -p hio_queue`

- R3 POSIX 共享底座
  - 范围：`kernel/posix` (`hio_posix`)、`kernel/linux_sys` (`hio_linux_sys`)、`kernel/fsblock` (`hio_fsblock`)、`kernel/reactor` (`hio_reactor`)
  - 重点：`epoll`/`uring`/`mac` 共性下沉程度、宏生成转发边界（`fs_driver_impl!`、`fs_ext_driver_impl!`、`net/tcp/udp/uds/net_ext/uds_pass/tty_driver_impl!` 及 `linux_sys` 各转发宏与 `ktls_fd_impl!`）、EINTR/短读写/ktime 溢出/CLOEXEC/fd 泄漏、阻塞文件引擎取消安全
  - 验证：`./test.sh -p hio_posix -p hio_fsblock -p hio_reactor`、`bun tool/sliceCheck.js`；改 `hio_linux_sys` 须在 Linux 真机跑 `bun tool/testRun.js -H <linux_host> -p hio_linux_sys --all-features`

- R4 Linux 完成式与选择器
  - 范围：`kernel/uring` (`hio_uring`)、`kernel/linux` (`hio_linux`)
  - 重点：SQE/CQE 生命周期与取消安全（在途缓冲所有权不可提前释放）、multishot 状态机闭环与体积、内核特性探测缓存与回退条件、kTLS 卸载与特性树一致性、`uring`/`poll` 双后端语义对齐与 cgroup/NUMA/大小核自适应调优
  - 验证：`bun tool/sliceCheck.js`、`bun tool/testRun.js -H <linux_host> -p hio_uring -p hio_linux --all-features`

- R5 POSIX 就绪与 macOS 后端
  - 范围：`kernel/epoll` (`hio_epoll`)、`kernel/mac` (`hio_mac`)
  - 重点：`epoll` 与 `mac` 对照审查（仅保留事件循环、公开句柄与平台 syscall，多余逻辑下沉 R3）、kqueue EV_EOF/QoS/字节提示、`epoll` 与 `uring` 驱动语义一致性
  - 验证：`./test.sh -p hio_mac`、`bun tool/sliceCheck.js`；改 `hio_epoll` 须跑 `bun tool/testRun.js -H <linux_host> -p hio_epoll --all-features`

- R6 无 OS 仿真与裸机后端
  - 范围：`kernel/mock` (`hio_mock`)、`kernel/bare` (`hio_bare`)
  - 重点：`mock` 确定性混沌注入无静默伪造、`bare` 的 `no_std`/DMA/IRQ 原子序与裸机目标切片编译、Miri 严格与宽松 provenance 双模式覆盖
  - 验证：`./test.sh -p hio_mock -p hio_bare`、`bun tool/miriTest.js -p hio_mock -p hio_bare`、`bun tool/sliceCheck.js`

- R7 Windows 后端
  - 范围：`kernel/win` (`hio_win`)
  - 重点：Win32 FFI 与 `unsafe` 健全性、OVERLAPPED/Registered Buffer/IORING 生命周期与取消安全、零字节探活状态机、HANDLE/SOCKET 泄漏、与 POSIX/Linux 驱动语义对齐
  - 验证：`bun tool/winCheck.js`、`bun tool/testRun.js -H <win_host> -p hio_win --all-features`

- R8 单核调度与核内同步
  - 范围：`kernel/exec` (`hio_exec`)、`kernel/sync` (`hio_sync`)
  - 重点：56B 任务头与偏置计数、就绪环与溢出链表、位图分层时间轮、懒启动阻塞池、栈内联零堆分配同步原语、热路径零原子指令、唤醒丢失与取消安全
  - 验证：`./test.sh -p hio_exec -p hio_sync`、`bun tool/miriTest.js -p hio_exec -p hio_sync`、`bun tool/auditAtomic.js`

- R9 跨核网格与通道
  - 范围：`kernel/mesh` (`hio_mesh`)、`kernel/chan` (`hio_chan`)
  - 重点：懒分配跨核网格与停机同步（不吞锁中毒）、无锁通道原子序与 wait registry、`select`/hint-probe 去重与复杂度、单核与跨核路径隔离、无内存泄漏
  - 验证：`./test.sh -p hio_mesh -p hio_chan`、`bun tool/miriTest.js -p hio_mesh -p hio_chan`

- R10 基础领域层
  - 范围：`signal` (`hio_signal`)、`fs` (`hio_fs`)、`network/net` (`hio_net`)、`network/tcp` (`hio_tcp`，含 `idle`)、`network/udp` (`hio_udp`)、`network/uds` (`hio_uds`)、`network/dns` (`hio_dns`)
  - 重点：`NetCore` 与托管窗口零拷贝、`tcp::idle` 极低连接堆内存、`udp` 批量收发与各后端对齐、`uds` fd 传递契约、`fs` `write_at` 共享接收者与 `watch`/`ext` 切片、`dns` 报文校验与 Happy Eyeballs 竞速、`signal` 停机广播
  - 验证：`./test.sh -p hio_signal -p hio_fs -p hio_net -p hio_tcp -p hio_udp -p hio_uds -p hio_dns`、`bun tool/miriTest.js -p hio_signal -p hio_fs -p hio_net -p hio_tcp -p hio_udp -p hio_uds -p hio_dns`

- R11 HTTP 协议与端栈
  - 范围：`http/http_base` (`hio_http_base`)、`http/http1` (`hio_http1`)、`http/h2` (`hio_h2`)、`http/req` (`hio_req`)、`http/srv` (`hio_srv`)
  - 重点：`req` 与 `srv` 在 H1/H2 头解析、状态码、错误处理与单次字段扫描上的复用、`http1` SIMD 扫描与 chunked/预读边界、`h2` HPACK/流控/GOAWAY/背压、`req` 连接池与内联站点键、`srv` H1/H2/H3 分发与优雅排空、DoS/慢连接/状态机体积
  - 验证：`./test.sh -p hio_http_base -p hio_http1 -p hio_h2 -p hio_req -p hio_srv`、`bun tool/miriTest.js -p hio_http_base -p hio_http1 -p hio_h2`（x86_64 可追加 `-p hio_req`）、`bun tool/sliceCheck.js`

- R12 加密、证书、QUIC/H3 与热重启
  - 范围：`crypto/tls` (`hio_tls`)、`crypto/cert_trait` (`hio_cert_trait`)、`crypto/cert` (`hio_cert`)、`transport/quic_dcid` (`hio_quic_dcid`)、`transport/quic` (`hio_quic`)、`http/h3` (`hio_h3`)、`transport/restart` (`hio_restart`)
  - 重点：原地加解密与 kTLS、`rustls-graviola(-quic)` 约束、`cert` 单核并发回源合并/S3-FIFO/LRU/负缓存/指纹安全删除、`quic` 丢包恢复/流控/有界数据报池/永久错误终止、`h3` QPACK/单次字段扫描/GOAWAY、`quic_dcid` 与 `restart` 的 eBPF 分流/SCM_RIGHTS/sd_notify 协同
  - 验证：`./test.sh -p hio_tls -p hio_cert_trait -p hio_cert -p hio_quic_dcid -p hio_quic -p hio_h3 -p hio_restart`、`bun tool/miriTest.js -p hio_tls -p hio_cert_trait -p hio_quic_dcid`、`bun tool/sliceCheck.js`

- R13 中间件与 RPC 应用栈
  - 范围：`http/srv_mw` (`hio_srv_mw`)、`api/core` (`hio_api_core`)、`api/cookie` (`hio_api_cookie`)、`api/captcha` (`hio_api_captcha`)、`api/gen` (`hio_api_gen`)、`api/js`（`_.js`、`_.d.ts`、`tests/`）
  - 重点：`hio_srv -> hio_srv_mw -> hio_api_core -> {cookie,captcha}` 依赖纯净度（测试 `dev-dep` 依赖 `hio` 属正常）、`srv_mw` 代理 IP 信任链/CORS preflight/请求体限流边界、`api/core` 单核 icode RPC/`Ctx::attr`/`Ext<T>` 契约、`api/gen` 零宏扫描/泛型单态化/借用生命周期/注释透传、`api/js` 自动合批/流式中断/验证码重试与 Rust 线格式一致性
  - 验证：`bun tool/sliceCheck.js`、`./test.sh -p hio_srv_mw -p hio_api_core -p hio_api_cookie -p hio_api_captcha -p hio_api_gen`、`bun --cwd api/js test`

- R14 门面与过程宏
  - 范围：`macro` (`hio_macro`)、`hio`（`src/`、`tests/`、`Cargo.toml`，不含 `hio/benches/`）
  - 重点：过程宏零依赖与报错质量、`hio` 特性切片正交性、`no_std` 条件依赖、严禁越界导出（不漏出 `api/*` 或多余内部细节）、`#[doc(hidden)]` 收口与外部消费者体验
  - 验证：`./test.sh -p hio_macro -p hio`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js`、`./tool/consumerSmoke.sh --path`

- R15 评测、性能审计与测试夹具
  - 范围：`bench/suite` (`hio_bench`)、`bench/mem` (`hio_bench_mem`)、`test/fixture` (`hio_fixture`)、`test/test_http` (`hio_test_http`)、`test/test_support` (`hio_test_support`)、`hio/benches/`、`tool/{auditAtomic,memAudit,perfAudit,insGuard,insBench,benchGuard}.js`、`tool/insGuard.json`
  - 重点：基准测试公平性（防死代码消除、分位数准确、同口径对比）、空闲连接物理内存度量真实性、`hio/benches/audit_atomic.rs` 热点符号防内联失真、证书夹具复用与过期检查、共享测试驱动夹具（`hio_test_support`）与 HTTP/1 线级客户端复用
  - 验证：定向 clippy 覆盖上述包、`./test.sh -p hio_bench -p hio_bench_mem -p hio_fixture -p hio_test_http -p hio_test_support`、按需跑对应审计脚本

## 验证门禁

按改动触及范围选择对应验证组合：

- Worktree 内任意 Rust 改动基线：
  - `cargo +nightly fmt --all -- --check`（开发可先跑 `cargo +nightly fmt`，审查只跑 `--check`）
  - `cargo +nightly clippy -p <改动包及直接下游> --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p <改动包及直接下游>`
- `unsafe`、内存布局、调度、同步、通道或 `tool/lib/base/const.js` 中 `CORE_PKG_LI` 包：
  - 追加 `bun tool/miriTest.js -p <pkg>`；在 arm64 主机上勿显式传 `-p hio_req`（`ihash` aarch64 AES 内联汇编会被 Miri 拒绝，无参遍历会按 `SKIP_ARCH_MAP` 自动跳过）。
- 特性门控、`Cargo.toml`、增删拆包或门面导出：
  - 追加 `bun tool/sliceCheck.js`；改动 `hio` 门面再跑 `./tool/consumerSmoke.sh --path`。
- `kernel/win` 或 `hio` 跨平台特性：
  - 追加 `bun tool/winCheck.js`；涉及真实 Win32 行为跑 `bun tool/testRun.js -H <win_host> -p hio_win --all-features`（`bun tool/testRun.js -l` 查看可用主机）。
- Linux 平台代码（`kernel/uring`、`kernel/epoll`、`kernel/linux`、`kernel/linux_sys`、`transport/restart`、kTLS）：
  - 本地必跑 `bun tool/sliceCheck.js`（含 Linux musl 交叉 clippy）；涉及真实内核行为按 `skill/test.md` 跑 `bun tool/testRun.js -H <linux_host> -p <pkg> --all-features`。
  - `hio_uring`/`hio_epoll`/`hio_win` 默认特性为空，远端或特性测试须显式带 `--all-features`；`hio_linux_sys` 与 `hio_epoll` 在 macOS 上为空库，本地 0 用例通过不代表 Linux 通过。
- 热路径、零原子承诺、内存预算或性能守卫：
  - 改动 `hio/benches/audit_atomic.rs` 覆盖的单核热路径 -> 跑 `bun tool/auditAtomic.js`
  - 改动空闲连接内存预算或核心切片体积 -> 跑 `bun tool/memAudit.js`
  - 改动 `hio_chan` / `hio_queue` 热路径 -> 在 Linux 录入主机跑 `bun tool/insGuard.js`（依赖 `perf stat`，macOS 自动跳过）与 `bun tool/benchGuard.js`
  - 全量跨运行时性能对比评测与文档更新 -> 参照 `skill/bench.md`
- `http/srv_mw` 或 `api/*`：
  - 追加 `bun --cwd api/js test`
  - 改动 `api/gen` 须重生成入库的 `api/js/tests/e2e_srv/src/gen` 并校验 diff：
    ```sh
    cargo run --offline -q -p hio_api_gen --bin hio-api-gen -- \
      api/js/tests/e2e_srv/src/api \
      --rs api/js/tests/e2e_srv/src/gen \
      --js "$(mktemp -d)" \
      --runtime "$PWD/api/js/_.js"
    ```
- 仅改文档：按 `skill/doc.md` 核对路径、接口与示例编译一致性。
- 波末主仓总门禁：在主仓复用热 `target/` 跑 `./gate.sh`（fmt + 全仓 clippy + `sliceCheck.js` + 全仓 doc-test + nextest 与偶发 flake 隔离重跑）。

## 循环流程

### 0. 摸底与基线

- 运行 `git status --short`、`git log --oneline -20`、`ls issue/todo`，并合并统计 `issue/{todo,done,reject}` 得出全仓最大 issue 编号，记下当前 `HEAD` 作为本轮基线。
- 有未提交改动或冲突先查明性质，不擅自丢弃用户未提交改动，性质不明时请示用户。
- 核对根 `Cargo.toml` 成员列表与本文件批次列表是否一致；有增删或改名先更新批次列表。
- `issue/todo/` 为空时直接跳到第 6 步。

### 1. 并发甄别 todo

`issue/todo/` 中的条目可能存在误报、夸大、过时、重复、违背铁律，或误将外部安全校验当作内部防御。主代理按 R0–R15 将待办划分为互不重叠的组（每组 5–10 条，每条归属唯一主组），每组并发派一名甄别子代理：

- 用 `codegraph explore` 与源码逐条核对 `## 现象` 中的 `文件:行号`、依赖边与结论：
  - 误报 / 已修复 / 误伤外部安全边界：从 `issue/todo/` 删除并在汇报写明依据。
  - 有意不做 / 超出范围 / 暂缓（如大契约重构或产品决策）：按 `issue/reject/README.md` 写明依据，由主代理汇合后统一 `git mv` 到 `issue/reject/` 并更新登记表。
  - 描述失准、优先级偏差或改法违背铁律：就地修订本组 `issue/todo/*.md`，剔除内部防御、回退、兼容层与多候选，收敛为唯一最优方案并校准优先级。
  - 重复或依赖：组内重复直接合并；跨组合并只写进汇报由主代理统一处理，严禁跨组并发写同一文件。
- 甄别阶段只改本组 `issue/todo/*.md`，不改源码。
- 单行汇报格式：`NNN | 保留/修订/合并到#X/移入reject/删除 | 优先级 | 批次 | 涉及 crate 与文件 | 共享根文件 | 前置依赖`。

### 2. 波次与正交编排

根据甄别汇总表编排开发波次：

- 自底向上分波：同时存在下层契约改动（`kernel/*` 等公共 API）与上层改动时，下层或被依赖的架构链先入前波合入，跨 crate 拆分链按前置依赖严格串行推进。
- 正交隔离与共享热文件锁：
  - 同并发批内任务之间不得修改同一源文件，不得同时修改同一 crate 的公开 API。
  - 触碰共享热文件（根 `Cargo.toml`、`Cargo.lock`、`hio/Cargo.toml`、`tool/sliceCheck.js`、`tool/lib/base/const.js`、`tool/winCheck.js`、根 `README*`）的任务，同一文件同批至多放 1 个。
  - `CHANGELOG.md` 不在并行分支修改，统一在波末合入后追加。
- 排序与并发度：按 `P0 -> 被依赖的架构链 -> P1 -> P2 -> P3` 排序；每任务对应 1 条 issue（或强关联同文件小 issue）；每批并发 4–6 个子代理（最高不超过 8 个）。

### 3. 独立 worktree 并发开发

每个开发子代理在独立 git worktree / 分支执行：

- 读 `AGENTS.md`、`skill/rust.md`、`clippy.toml` 与对应 issue，用 `codegraph explore` 定位上下文。
- 按 `## 改法` 落地实现；发现 issue 判断有误或存在更优解时，按铁律修正并同步更新 issue 文本写明依据。
- 按 `## 验收` 补真实路径测试，并跑通「验证门禁」对应项。
- 不改无关代码；不在业务 worktree 新建 `issue/todo/` 文件，范围外新问题在汇报末尾附「新发现草案」，由主代理波末在主仓统一编号落盘。
- 汇报修改文件清单、执行的验证命令与结果（含退出码）、新发现草案或遗留风险。

Worktree 约定：
- 软链仓库根 `sh`、`node_modules` 与 `api/js/node_modules`（严禁 `git add`），保证 `./tool/*.js` 与 `api/js` 测试可用。
- 每个并发 worktree 指定独立临时 `CARGO_TARGET_DIR`（如 `/tmp/hio-wt-<id>`），只跑定向 `-p` clippy/test，严禁在并发 worktree 跑全仓 `./sh/clippy.sh`。
- 合入后由合入子代理执行 `git worktree remove` 并 `rm -rf` 对应临时 `CARGO_TARGET_DIR`。

### 4. 交叉审查与文档同步

由另一名子代理在对应 worktree 上就地审查：

- 核对是否完整达成 issue `## 目标` 与 `## 验收`，排查正确性、并发/取消安全、`unsafe` 健全性（`// SAFETY:`、provenance、别名）、资源泄漏与外部输入边界校验。
- 对照全局铁律与 `skill/rust.md` 清理内部防御残留、回退/兼容层、死代码、热路径分配/原子指令、复杂度退化与跨处重复。
- 写审分离：审查子代理仅允许就地修改极小机械项（注释、格式、显而易见的单行死代码，须列 diff 并重跑验证）；任何行为、逻辑或 `unsafe` 改动必须打回原开发子代理修复，再由审查子代理二次核验。
- 按 `skill/doc.md` 确认相关中文源文档已同步修订。

### 5. 串行合入、门禁与推送

5a. 逐单串行合入本地 `main`（按依赖顺序调度单个合入子代理依次执行）：
- 在 issue 末尾追加 `## 结论`（改了什么、关键取舍、验证命令与结果），执行 `git mv issue/todo/NNN_*.md issue/done/`。
- Rebase 到本地 `main` 最新 `HEAD` 并解冲突，重跑受影响包的定向 clippy 与 `./test.sh -p ...`。
- 单独提交到本地 `main`，格式为 `fix(#NNN): <英文简述>`（重构用 `refactor(#NNN)`、性能用 `perf(#NNN)`、新能力或拆包用 `feat(#NNN)`、文档用 `docs(#NNN)`、测试用 `test(#NNN)`）。
- 清理该任务的临时 worktree 与临时 `CARGO_TARGET_DIR`。

5b. 波末主仓收口与统一推送（每波全部 issue 合入本地 `main` 后执行一次）：
- 在主仓跑通 `./gate.sh`；触及 `R13` 追加 `bun --cwd api/js test`，改动 `hio` 门面追加 `bun tool/winCheck.js` 与 `./tool/consumerSmoke.sh --path`。
- 有结构或 crate 变动时在主仓刷新一次 `codegraph` 索引；将本波回报中的「新发现草案」统一编号落盘到 `issue/todo/`。
- 若本波含面向用户的变更、性能提升或新 crate 拆分，由子代理统一追加本波条目到 `CHANGELOG.md`，单独提交 `docs(changelog): ...`。
- 总门禁全绿后统一 `git push`；远端领先则先 `git pull --rebase` 并复跑必要检查后再推，禁止 `--force`。

### 6. 分层再审查

一轮合入推送后执行双轨再审查：

- 全量分层审查：首次启动、刚完成 crate 拆分或大架构调整、或距上次全量已满 3 轮时执行，分并发波次覆盖 R0–R15 全部批次。
- 增量聚焦审查：常规收敛轮仅调度 R0（必跑）、本轮有代码改动的批次、其直接下游批次，以及轮转 1–2 个近期未扫的冷批次。
- 审查顺序（先高后低）：
  - 架构与边界：先查分层与 DAG 拓扑、过薄透传 crate、职责过载模块、热路径间接层、异步状态机体积与特性切片泄漏。
  - 正确性与安全：排查 `unsafe` 健全性、异步取消安全、并发内存序、资源与句柄泄漏、外部不可信输入校验遗漏。
  - 复用与收敛：排查可下沉公共逻辑（须指明目标 crate/模块与全部调用方）、死代码、内部防御、静默兜底与复杂度退化。
- 高频缺陷检查清单：
  - 内核在途生命周期与取消安全：Future 被 drop、提前返回错误或遭遇 `ERROR_IO_PENDING` 时，已交给内核（`io_uring` SQE/fixed buf/multishot、Win32 `OVERLAPPED`/IOCP/WaitPacket、`epoll`/`kqueue`）的栈上或堆上缓冲是否提前释放导致 UAF。
  - 跨平台与位宽陷阱：32/64 位整型转换截断或符号扩展（如 `statfs.f_type`、`off_t`、`c_ulong`、`usize`/`u32`）、非对齐切片 `align_to` 在奇数偏移下静默破坏数据、Linux/macOS/Windows 系统调用语义与错误码差异。
  - 状态机与析构顺序：shutdown/drop 路径上的计数下溢（`ref_cnt`/`armed_cnt` 等）、结构体字段 drop 顺序依赖、Dekker/WakeGate 失败路径未回滚导致丢唤醒、半初始化错误路径的句柄/内存泄漏。
  - 外部不可信边界：HTTP/1.1、H2、H3、QUIC、TLS、DNS、CORS、Cookie、Captcha、跨进程 SHM 的单次遍历校验遗漏、长度与时间整数溢出、畸形帧或慢连接引发的无界分配 DoS。
  - 工程与门禁漂移：拆包、迁目录或改特性后 `tool/*.js` 与脚本里的硬编码路径失效、静默 `catch` 掩盖错误导致门禁跳过或断言反转。
- 零误报核验规则：
  - 热点与全貌结合：先跑 `git diff --stat <上轮基线> HEAD -- <本批路径>` 锁定改动热点，再配合 `codegraph explore` 通读相关源码与完整调用链，禁止仅凭函数名、注释或局部片段猜测立项。
  - 历史防抖：立项前核查本批 `issue/todo/`、近期 `issue/done/` 与 `issue/reject/`，验证已合入修复无副作用，尊重已落地取舍与拒绝/暂缓决定，不得反向立项折腾（除非前提变化或发现新的正确性、安全或可量化性能缺陷）。
  - 外部校验免误伤：明确区分外部不可信边界校验与内部防御，外部安全边界校验一律保留，禁止将其误判为冗余防御。
  - 号段隔离与宁缺毋滥：主代理为每批分配互不重叠的编号区间；审查者只新建 `issue/todo/NNN_*.md` 不改源码，无真实问题可产出 0 条，每批原则上不超过 8 条，同根因或同主题小问题合并为 1 条。
- 汇总全部新立项后回到第 1 步。

## 终止与熔断

终止条件（须同时满足）：
- 全仓覆盖硬前置：R0–R15 全部批次自各自最后一次实质代码变更后均已完成审查。
- 收敛条件（满足其一）：`issue/todo/` 清空且最新一轮再审查无新 P0/P1；或连续两轮新产出全部为 P3 且总数少于 5 条（完成剩余 P3 并跑通 `./gate.sh` 后结束）。
- 结束汇报：向用户输出简明中文总结（完成 issue、关键提交、总门禁结论、遗留风险），以及本轮改动的中文源文档清单供审批后统一执行 `i18n-site` 与 `bun x mdt`。

熔断与升级：
- 往返上限：同一 issue 开发与审查往返超过 2 次仍未通过，停止重试，由主代理重拆问题或上报用户。
- 架构级重大变更：需要新建/合并 crate、破坏核心 trait 契约或改动安全模型的 P0/P1，先立项写清影响面与依赖链，必要时请示用户确认后再实施。
- 工具链/环境阻塞：远端真机不可达、交叉工具链缺失或权限受限，明确记录未验证范围，不得把跳过当作通过。
- 限流降载：遇到 API 429 自动降低并发度（如 6 -> 3 -> 2）并重试，保留已完成成果。

## Issue 规范

目录流转与立项硬前置：
- 待办放 `issue/todo/NNN_short_snake_name.md`；完成后追加 `## 结论` 再 `git mv` 到 `issue/done/`；甄别拒绝或暂缓的追加 `## 归档原因` 再 `git mv` 到 `issue/reject/` 并更新 `issue/reject/README.md`。
- 创建新 issue 前必须先列举 `issue/todo/`（并对照 `issue/done/`、`issue/reject/` 最大编号与当前批次分配号段），严禁编号冲突或重复立项。
- 纯审查阶段严禁修改源码或 `issue/done/`，只创建经源码逐行实证的 `issue/todo/NNN_short_snake_name.md`。
- 同根因或强关联问题必须合并为单条 issue；每条 issue 只能给出唯一最直接最优改法，禁止并列备选方案、兼容垫片或静默兜底。

优先级校准：
- P0：内存安全/UB/UAF、数据损坏、死锁、丢唤醒、句柄或内存泄漏、跨核竞态、可触发的安全与 DoS 漏洞。
- P1：功能错误、32/64 位或跨平台行为错误、门禁/工具断言失效、架构拓扑越层、跨 crate 契约缺陷、热路径复杂度或分配/原子指令退化。
- P2：跨文件/跨 crate 重复逻辑下沉、清理内部防御与静默降级、中等优化或测试/门禁覆盖补齐。
- P3：死代码、只写不读状态、过时注释、命名与文档漂移。

文件模板：

```markdown
# NNN 简明标题
优先级: P0|P1|P2|P3
批次: R0..R15
前置依赖: 无 | #AAA, #BBB

## 现象
- 位置：精确的 `文件:行号`（列出所有相关触发点与调用链）
- 证据：关键代码片段、依赖边、内存/状态机体积或触发路径推演
- 影响：具体失效场景、错误结果、安全风险或性能退化

## 目标
- 一句话写清修复后必须成立的不变量或可观测行为

## 改法
- 唯一最直接最优方案（无内部防御、无多余回退、无兼容层）
- 若涉及跨 crate 复用，明确抽取目标 crate/模块与全部调用方

## 验收
- 对应「验证门禁」中的可执行命令
- 明确的回归测试场景与通过标准

标签: tag1, tag2
```

## 审查与立项提示词模板

派发审查子代理或启动独立纯审查会话时，可直接复用以下指令并填入批次与号段：

- 角色与模式：
  - 你是 hio 仓库的只读代码审查员，当前仅执行审查与立项，严禁修改任何源码、`Cargo.toml`、`issue/done/` 或 `issue/reject/`。
  - 本次审查批次：`R<X>`；覆盖路径：`<crate/目录列表>`；可用立项号段：`<NNN-MMM>`。
- 执行步骤：
  - 先读 `review.md` 中的「全局铁律」「本批次重点」「高频缺陷检查清单」与「Issue 规范」。
  - 检查 `issue/todo/`、`issue/done/`、`issue/reject/` 中本批次已有条目，避免重复立项、编号冲突与历史翻案。
  - 优先用 `codegraph explore` 与源码逐行核查完整调用链，确认每一个可疑点在真实执行路径下确实可达且未被上游契约或类型系统排除。
  - 仅在确认真实缺陷后，于 `issue/todo/NNN_short_snake_name.md` 按模板落盘；同根因问题合并为 1 条，单批原则上不超过 8 条，无真实问题直接输出 0 条。
- 硬约束：
  - 零误报：不确定的猜测不立项，外部安全边界校验不误判为内部防御。
  - 方案唯一：每个 issue 只写一个最优改法，遵守无向下兼容、零内部防御、热路径零堆分配与零原子指令。
  - 证据精确：必须附带核实过的 `文件:行号`、触发路径与可执行验收命令。
- 汇报要求：
  - 用简洁中文与无序列表汇报：本轮审查覆盖的文件列表、新增 issue 列表（编号、优先级、一句话根因）、已核查排除的可疑点与当前 `issue/todo/` 队列状态。
