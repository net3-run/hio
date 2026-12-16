# hio 代码审查与迭代

## 角色与边界

- 审查立项。用户要求审查、拆分待办时执行第 0、6 步及「立项复核」，到此结束。已有待办只读查重。只在本仓新建 `issue/todo/` 条目，除用户指定的流程文档外不改其他文件，不暂存、提交或推送。
- 开发闭环。用户要求修复时从第 0 步进入，依次甄别、编排、开发、交叉审查、串行合入和再审查。提交、推送范围以用户授权为准。
- 主代理维护流程、批次、基线与号段，调度子代理，抽检证据和验收条件。分批审查、开发、测试、文档和合入由子代理执行。按可用并发槽分波，等待回报后推进，不轮询。
- 本仓覆盖运行时、协议、通用中间件、门面、评测与工具。`../hix` 是独立下游，包含 `core`、`cookie`、`captcha`、`gen`、`test/fixture` 与 `demo`，端到端用例在 `test/e2e`。只读核对依赖和契约。仅下游内部的问题单列汇报，不在本仓派单，不在两个仓库重复立项。

## 全局铁律

所有子代理开工前须阅读并执行本节全文，派发时给出文件路径、章节和本轮边界。

- 无向下兼容：直接删掉兼容垫片、旧别名、弃用路径、过渡性二次导出与老代码。
- 最优性能：优化时间与空间复杂度；热路径零堆分配、零原子指令；单次遍历、零拷贝、少系统调用；控制结构体、枚举与异步状态机体积。
- 禁内部防御，守外部边界：
  - 内部不变量已由类型、构造器或前置契约保证时不再重复校验；删掉不可达分支、静默兜底（`unwrap_or_default`、`try_borrow` 静默吞错、`.max(1)` 掩盖、伪造 errno/地址/节点号/块大小等）与多余回退。
  - 外部不可信边界必须单次遍历严格校验并显式报错：网络线格式（HTTP/1.1、H2、H3、QUIC、DNS、TLS）、代理头/Origin/CORS、跨进程 SHM 损坏数据、OS syscall 返回值与整数/时间溢出。
- 清理死代码与漂移：删已证实无用的内部项与 feature、只写不读状态、过时注释、仅服务测试的生产 API，以及拆包或目录调整残留的旧路径与失效导出。
- 公开接口。保留 `../hix`、`/Users/z/rs/any/anydb` 可复用的 `pub`。优先从定义模块直接导入，尽量避免多级 `pub use`。检查下游清单、实际调用、宏展开与条件编译，区分已发布版本和本地路径依赖。仓内零引用不能证明接口无用。调整导出须列明保留路径、迁移点和外部消费测试。
- 高内聚可复用：跨文件或跨 crate 的重复逻辑下沉到合适的下层公共 crate；消除过薄透传 crate 与职责过载模块。
- 方案唯一：每个改动只给一个最直接最优的方案，不写备选、降级、兼容层或以防万一分支。
- 工程规范：
  - 开发前读 `./AGENTS.md`、`./skill/rust.md`、`./clippy.toml`（及目标包局部 `clippy.toml`）；代码注释用英文，回复用中文；定位与理解代码优先用 `codegraph explore "<符号名或问题>"`。索引缺失或滞后时，用清单、源码和调用点交叉核对，以当前文件为准。
  - 严守工作区 lint 与 `clippy.toml` 阈值：工作区 `deny` 包含 `unsafe_op_in_unsafe_fn`、`unused_unsafe`、`disallowed_types`、`undocumented_unsafe_blocks`（每个 `unsafe` 块须写英文 `// SAFETY:`）、`absolute_paths`、裸指针 `as` 转换（改用 `.cast*()`）与 `transmute_ptr_to_ptr`；配合 `-D warnings` 禁 `std::thread::spawn`、`std::thread::Builder::spawn*`、`std::process::Command::new`、`std::sync::mpsc::*`、`std::sync::Condvar` 及库代码中的 `dbg!`、`println!`、`eprintln!`；守住 `too-many-arguments = 6`、`large-error = 96`、`trivial-copy-size = 16`、`pass-by-value-size = 128`。
  - 禁 `Arc`/`Weak`/`Mutex`/`RwLock`/`Atomic*`，仅允许带局部 `clippy.toml` 的豁免包（`hio_queue`、`hio_uring`、`hio_win`、`hio_bare`、`hio_mesh`、`hio_chan`、`hio_bench`）或极窄的 `#[expect(clippy::disallowed_types, reason = "...")]`（豁免包单核热路径仍须零原子指令）；全仓禁 `std::collections::{HashMap, HashSet}`、`RandomState`、`DefaultHasher`，统一用 `ihash`。
  - 依赖严格沿 DAG 向下（测试 `dev-dependencies` 除外），禁越层或循环依赖；新增外部依赖一律用 `cargo add`；`hio` 门面只装配运行时、协议与通用中间件（如 `srv-mw`），`hix` 留在门面之外；密码学固定用 `rustls-graviola` 与 `rustls-graviola-quic`。
  - 命名禁用英文复数（集合后缀 `_li`，集合枚举变体 `XxxList`），`use` 放文件顶部；`src/` 禁内联 `mod tests {}`（放 `tests/` 或 `#[cfg(test)] #[path = "../tests/unit/xxx.rs"] mod tests;`），不写常量自证型废话单测。
  - 文档按 `./skill/doc.md` 只改 `i18n/zh/README.md` 与 `README.mdt`（克制、禁加粗、禁表格、不写具体数量，`${ ./xxx.md }` 不含语言路径），不手改生成的 `README.md` 与 `i18n/en/README.md`，循环中不擅自执行 `i18n-site` 与 `bun x mdt`（留待收口由用户审批）。
  - 凡增删、拆分、合并、移动或重命名 crate，同步更新：根 `Cargo.toml`、`tool/sliceCheck.js`、`tool/lib/base/const.js`（纯内存可跑 Miri 的包纳入 `CORE_PKG_LI`）、`tool/winCheck.js`、`tool/crateNameCheck.js`（发布前核名）、`hio/Cargo.toml`（属门面时）、`i18n/zh/README.md` 与本文件批次列表。

## 分层审查批次

按依赖 DAG 自底向上划分为互不重叠的审查批次，覆盖全仓成员与 `tool/`：

- R0 顶层治理
  - 范围：根 `Cargo.toml`、`clippy.toml`、`gate.sh`、`test.sh`、`action.js`、`tool/{sliceCheck,winCheck,miriTest,testRun,crateNameCheck,crashLoop,ab}.js`、`tool/consumerSmoke.sh`、`tool/lib/`、根 `README*`、`i18n/zh/README.md`、`review.md` 与全仓依赖图
  - 重点：依赖 DAG 方向（无越层、倒置、循环）、crate 粒度（过薄透传与职责过载）、跨 crate 重复下沉、`hio` 门面与 `hix` 边界、`clippy.toml` 豁免最小化与注释同步、脚本与切片漂移核查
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
  - 范围：`http/http_base` (`hio_http_base`)、`http/compress` (`hio_compress`)、`http/http1` (`hio_http1`)、`http/h2` (`hio_h2`)、`http/req` (`hio_req`)、`http/srv` (`hio_srv`)
  - 重点：`compress` 的 `Accept-Encoding` 协商、零 `dyn` 编解码 Trait、RFC 9659 zstd 窗口上限与解压预算；`req` 与 `srv` 在 H1/H2 头解析、状态码、错误处理与单次字段扫描上的复用、`http1` SIMD 扫描与 chunked/预读边界、`h2` HPACK/流控/GOAWAY/背压、`req` 连接池与内联站点键、`srv` H1/H2/H3 分发与优雅排空、DoS/慢连接/状态机体积
  - 验证：`./test.sh -p hio_http_base -p hio_compress -p hio_http1 -p hio_h2 -p hio_req -p hio_srv`、`bun tool/miriTest.js -p hio_http_base -p hio_compress -p hio_http1 -p hio_h2`（x86_64 可追加 `-p hio_req`）、`bun tool/sliceCheck.js`

- R12 加密、证书、QUIC/H3 与热重启
  - 范围：`crypto/tls` (`hio_tls`)、`crypto/cert_trait` (`hio_cert_trait`)、`crypto/cert` (`hio_cert`)、`transport/quic_dcid` (`hio_quic_dcid`)、`transport/quic` (`hio_quic`)、`http/h3` (`hio_h3`)、`transport/restart` (`hio_restart`)
  - 重点：原地加解密与 kTLS、`rustls-graviola(-quic)` 约束、`cert` 单核并发回源合并/S3-FIFO/LRU/负缓存/指纹安全删除、`quic` 丢包恢复/流控/有界数据报池/永久错误终止、`h3` QPACK/单次字段扫描/GOAWAY、`quic_dcid` 与 `restart` 的 eBPF 分流/SCM_RIGHTS/sd_notify 协同
  - 验证：`./test.sh -p hio_tls -p hio_cert_trait -p hio_cert -p hio_quic_dcid -p hio_quic -p hio_h3 -p hio_restart`、`bun tool/miriTest.js -p hio_tls -p hio_cert_trait -p hio_quic_dcid`、`bun tool/sliceCheck.js`

- R13 通用服务端中间件
  - 范围：`http/srv_mw` (`hio_srv_mw`)。与 R11 核对请求生命周期，与 R14 核对 `srv-mw` 特性。
  - 重点：代理 IP 信任链、CORS 预检、请求体限流、中间件执行次序。核查下游 `hix_core` 对 `hio_srv` 与 `hio_srv_mw` 的调用，禁止生产依赖反向引入 RPC 层。
  - 验证：`./test.sh -p hio_srv_mw -p hio_srv`、`bun tool/sliceCheck.js`。涉及下游契约时追加跨仓验证。

- R14 门面与过程宏
  - 范围：`macro` (`hio_macro`)、`hio`（`src/`、`tests/`、`Cargo.toml`，不含 `hio/benches/`）
  - 重点：过程宏零依赖与报错质量、`hio` 特性切片正交性、`no_std` 条件依赖、严禁越界导出（不漏出 `hix` 或多余内部细节）、`#[doc(hidden)]` 收口与外部消费者体验
  - 验证：`./test.sh -p hio_macro -p hio`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js`、`./tool/consumerSmoke.sh --path`

- R15 评测、性能审计与测试夹具
  - 范围：`bench/suite` (`hio_bench`)、`bench/mem` (`hio_bench_mem`)、`test/fixture` (`hio_fixture`)、`test/test_http` (`hio_test_http`)、`test/test_support` (`hio_test_support`)、`hio/benches/`、`tool/{auditAtomic,memAudit,perfAudit,insGuard,insBench,benchGuard}.js`、`tool/insGuard.json`、`tool/insGuard.test.js`
  - 重点：基准测试公平性（防死代码消除、分位数准确、同口径对比）、空闲连接物理内存度量真实性、`hio/benches/audit_atomic.rs` 热点符号防内联失真、证书夹具复用与过期检查、共享测试驱动夹具（`hio_test_support`）与 HTTP/1 线级客户端复用
  - 验证：定向 clippy 覆盖上述包、`./test.sh -p hio_bench -p hio_bench_mem -p hio_fixture -p hio_test_http -p hio_test_support`、修改指令守卫时跑 `bun test tool/insGuard.test.js`，按需跑对应审计脚本

## 验证门禁

以下门禁用于开发验收。纯审查优先最小复现，区分已执行命令与待执行验收，注明平台、特性及跳过项。

- Worktree 内任意 Rust 改动基线：
  - `cargo +nightly fmt --all -- --check`（开发可先跑 `cargo +nightly fmt`，审查只跑 `--check`）
  - 每个包分别使用一个 `-p`，覆盖改动包及直接下游。
  - `cargo +nightly clippy -p <pkg> --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p <pkg>`
- `unsafe`、内存布局、调度、同步、通道或 `tool/lib/base/const.js` 中 `CORE_PKG_LI` 包：
  - 追加 `bun tool/miriTest.js -p <pkg>`；在 arm64 主机上勿显式传 `-p hio_req`（`ihash` aarch64 AES 内联汇编会被 Miri 拒绝，无参遍历会按 `SKIP_ARCH_MAP` 自动跳过）。
- 特性门控、`Cargo.toml`、增删拆包或门面导出：
  - 先单独编译受影响包的最小特性和对应集成测试，再追加 `bun tool/sliceCheck.js`，避免其他包启用的特性掩盖缺失依赖。改动 `hio` 门面再跑 `./tool/consumerSmoke.sh --path`。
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
- 跨仓验证。涉及 `hix` 使用的公开接口、特性或线格式时，先运行 `(cd ../hix && cargo metadata --locked --format-version 1 --no-deps)`，确认路径依赖指向待验的 hio 工作树。独立 worktree 合入前不能用主仓结果代替。
  - 运行 `(cd ../hix && cargo check --locked --workspace --all-targets --all-features)`。涉及服务端行为再跑 `(cd ../hix && ./test.sh)` 与 `(cd ../hix && bun test test/e2e/e2e.test.js)`。下游独立总门禁为 `(cd ../hix && ./gate.sh)`。
  - 下游缺失、路径不符或锁文件不同步时记录未验证项。保留本仓独立门禁，禁止为了通过检查改写下游依赖。

- 涉及 `anydb` 时，在其工作区核查导入及实际启用的特性。若依赖指向已发布版本，用本地路径依赖的独立消费者复现相关调用。仅编译旧版本无法验证本次改动。
- 仅改文档：按 `skill/doc.md` 核对路径、接口与示例编译一致性。
- 波末主仓总门禁：在主仓复用热 `target/` 跑 `./gate.sh`（fmt + 全仓 clippy + `sliceCheck.js` + 全仓 doc-test + rustdoc 警告检查 + nextest 与偶发 flake 隔离重跑）。

## 循环流程

### 0. 摸底与基线

- 运行 `git status --short -uall`、`git log --oneline -20`、`git rev-parse HEAD`，分开查看 `git diff --cached --stat` 和 `git diff --stat`。记录上轮审查基线、本轮 HEAD、未提交变动和下游版本。以磁盘当前内容为准，不重置索引或覆盖用户修改。
- 用 `cargo metadata --locked --no-deps --format-version 1` 核对工作区成员，每个成员归属一个批次。拆仓后检查工具、门禁、依赖、文档和批次清单中的旧路径。
- 列出 `issue/{todo,ing,done,reject}`，缺失视为空。用以下命令合并工作树、索引与 HEAD 的编号，含未跟踪和正在迁移的文件。同号迁移只计一次，内容不同先查明。仅在写入时按需建目录。

```sh
{
  git ls-tree -r --name-only HEAD -- issue
  git ls-files --cached --others -- issue/todo issue/ing issue/done issue/reject
} | sed -nE 's@^issue/(todo|ing|done|reject)/([0-9]+)_.*[.]md$@\2@p' | sort -nu
```

- 在最大编号之后按批次分配不重叠号段。编号至少三位，十进制递增，超出号段重新协调，不回填历史空号。
- 审查期间若 HEAD、索引或工作树有外部变化，核对差异，重新检查受影响的批次及其直接下游。其他会话已接手的条目不移动、不覆盖，汇报时区分新增数、仍可复现数与已改待验数。
- 纯审查或待办为空直接进入第 6 步。开发模式下先确认进行中的任务归属，避免重复分派。

### 1. 并发甄别 todo

`issue/todo/` 中的条目可能存在误报、夸大、过时、重复、违背铁律，或误将外部安全校验当作内部防御。主代理按 R0–R15 将待办划分为互不重叠的组（每组最多 10 条，每条归属唯一主组），每组并发派一名甄别子代理：

- 用 `codegraph explore` 与源码逐条核对 `## 现象` 中的 `文件:行号`、依赖边与结论：
  - 误报 / 已修复 / 误伤外部安全边界：从 `issue/todo/` 删除并在汇报写明依据。
  - 有意不做 / 超出范围 / 暂缓（如大契约重构或产品决策）：按 `issue/reject/README.md` 写明依据，由主代理汇合后统一移到 `issue/reject/` 并更新登记表。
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
- 排序与并发度：按 `P0 -> 被依赖的架构链 -> P1 -> P2 -> P3` 排序；每任务对应 1 条 issue（或强关联同文件小 issue）；并发数不超过可用槽位和独立任务数。

### 3. 独立 worktree 并发开发

每个开发子代理在独立 git worktree / 分支执行。未跟踪的待办不会随 worktree 创建而复制，须传入原件路径供只读查阅。

- 读 `AGENTS.md`、`skill/rust.md`、`clippy.toml` 与对应 issue，用 `codegraph explore` 定位上下文。
- 按 `## 改法` 落地实现。发现判断有误或存在更优解时，回报修订内容和依据，由合入者在主仓更新原件。
- 按 `## 验收` 补真实路径测试，并跑通「验证门禁」对应项。
- 不改无关代码；不在业务 worktree 新建 `issue/todo/` 文件，范围外新问题在汇报末尾附「新发现草案」，由主代理波末在主仓统一编号落盘。
- 汇报修改文件清单、执行的验证命令与结果（含退出码）、新发现草案或遗留风险。

Worktree 约定：
- 按需软链主仓的 `sh` 和 `node_modules`，不加入版本库。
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
- 先核对接手时的变动与实际修订，在 issue 末尾追加 `## 结论`（改了什么、关键取舍、验证命令与结果），按「Issue 规范」将当前条目移入 `issue/done/`。
- Rebase 到本地 `main` 最新 `HEAD` 并解冲突，重跑受影响包的定向 clippy 与 `./test.sh -p ...`。
- 单独提交到本地 `main`，格式为 `fix(#NNN): <英文简述>`（重构用 `refactor(#NNN)`、性能用 `perf(#NNN)`、新能力或拆包用 `feat(#NNN)`、文档用 `docs(#NNN)`、测试用 `test(#NNN)`）。
- 清理该任务的临时 worktree 与临时 `CARGO_TARGET_DIR`。

5b. 波末主仓收口与统一推送（每波全部 issue 合入本地 `main` 后执行一次）：
- 在主仓先执行 `./sh/clippy.sh`，再跑通 `./gate.sh`（含 `./test.sh`）；触及下游契约追加跨仓验证，改动 `hio` 门面追加 `bun tool/winCheck.js` 与 `./tool/consumerSmoke.sh --path`。
- 有结构或 crate 变动时在主仓刷新一次 `codegraph` 索引；将本波回报中的「新发现草案」统一编号落盘到 `issue/todo/`。
- 若本波含面向用户的变更、性能提升或新 crate 拆分，由子代理统一追加本波条目到 `CHANGELOG.md`，单独提交 `docs(changelog): ...`。
- 取得推送授权且总门禁全绿后统一 `git push`；远端领先则先 `git pull --rebase` 并复跑必要检查后再推，禁止 `--force`。

### 6. 分层再审查

按触发条件选择本轮范围。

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
  - 外部不可信边界：HTTP/1.1、H2、H3、QUIC、TLS、DNS、CORS、跨进程 SHM 的单次遍历校验遗漏、长度与时间整数溢出、畸形帧或慢连接引发的无界分配 DoS。
  - 工程与门禁漂移：拆包、迁目录或改特性后 `tool/*.js` 与脚本里的硬编码路径失效、静默 `catch` 掩盖错误导致门禁跳过或断言反转。
- 零误报核验规则：
  - 热点与全貌结合：先跑 `git diff --stat <上轮基线> -- <本批路径>` 并比对未跟踪文件，缺基线按全量审查，再配合 `codegraph explore` 通读相关源码与完整调用链，禁止仅凭函数名、注释或局部片段猜测立项。
  - 历史防抖：立项前核查本批 `issue/todo/`、`issue/ing/`、近期 `issue/done/` 与 `issue/reject/`，验证已合入修复无副作用，尊重已落地取舍与拒绝/暂缓决定，不得反向立项折腾（除非前提变化或发现新的正确性、安全或可量化性能缺陷）。
  - 外部校验免误伤：明确区分外部不可信边界校验与内部防御，外部安全边界校验一律保留，禁止将其误判为冗余防御。
  - 号段隔离与宁缺毋滥：主代理为每批分配互不重叠的编号区间；审查者只新建 `issue/todo/NNN_*.md` 不改源码，无真实问题可产出 0 条，每批原则上不超过 8 条，按根因与可独立验收的行为拆单。
### 立项复核

- 每批回报已查路径、排除依据、新问题与未验证项。主代理抽检关键调用链，交由不同审查者复核新条目的可达性、优先级和验收。证据不足退回原作者，跨批重复只保留根因所在批次。
- 再次检查编号、模板、依赖是否成环、路径和行号是否与当前工作树一致。对比审查前后状态，确保没有夹带源码、历史归档或下游改动。
- 纯审查在此结束。汇报基线、全量或增量范围、各优先级数量、关键发现、下游影响和实际验证结果。开发模式下有新待办回到第 1 步。

## 开发模式的终止与熔断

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
- 待办放 `issue/todo/NNN_short_snake_name.md`。开发者接手后将条目移至 `issue/ing/`，沿用原编号和文件，勿复制。完成后追加 `## 结论` 并移至 `issue/done/`。拒绝或暂缓时追加 `## 归档原因` 并移至 `issue/reject/`，更新登记表。已跟踪条目用 `git mv`，未跟踪条目用 `mv`。
- 创建新 issue 前必须先列举 `issue/todo/`（并对照第 0 步的全仓最大编号与当前批次分配号段），严禁编号冲突或重复立项。
- 纯审查阶段严禁修改源码或 `issue/done/`，只创建经源码逐行实证的 `issue/todo/NNN_short_snake_name.md`。
- 同根因且一次修复可一并验收的现象合并。可独立复现、修复和验收的问题分开，只有必须先完成另一单才能实施时才写前置依赖。修改同一文件的独立项在编排时串行处理。复发须引用旧单并写明新证据；每条 issue 只能给出唯一最直接最优改法，禁止并列备选方案、兼容垫片或静默兜底。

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

派发时填写基线、批次、路径、号段及已知的工作树变化。

> 仅审查 hio 的 R<批次>，范围为 <路径>，基线 <提交>，当前变动 <说明>，分配编号 <起止>。
> 先读 AGENTS.md、skill/rust.md、clippy.toml 和 review.md 的全局铁律、本批次、验证门禁、第 6 步与 Issue 规范。查重后逐项核实调用链和下游契约。
> 仅在 issue/todo 新建有实证的条目，按模板写出唯一改法及可执行验收命令。允许零条。禁止修改源码、历史条目、下游及 Git 索引。
> 用中文汇报覆盖范围、问题编号和优先级、排除依据、已执行验证与未验证项。交叉复核时只报告意见，交原作者修订。
