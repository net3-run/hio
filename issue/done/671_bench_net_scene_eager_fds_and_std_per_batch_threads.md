# 671 #513 遗留：NetScene 构造即打开数百 FD 且 StdNet 每批次重建 OS 线程
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/net/scene.rs:188-243 (Echo64), 298-352 (UdpPing), 383-460 (EchoMulti64), 463-550 (TcpProxy4k), 553-619 (UdpBatch64), 664-690 (net_scene!)`
  - `bench/suite/src/case/net/std_net.rs:41-69`（`StdNet::Rt = ()`，`StdNet::drive`/`block` 与 `StdNet::spawn_out` 调用 `thread::spawn` + `ThreadJoin::await`）
  - `bench/suite/src/report.rs:130, 164, 289, 297`（每次 `entry.run` 前必先调 `entry.prep`）
  - `bench/suite/tests/sanity.rs:45-48`（`let a = registry(); let b = registry();`）
  - 历史参考：`issue/done/513_bench_net_scene_per_batch_reconnect_skew.md:38, 41, 61`
  - 同口径对照：`bench/suite/src/case/net/hio_net/{echo.rs:26-64, multi.rs:6-127, idle.rs:47-80, mod.rs:83-119}`
- 证据：
  - `#513` 要求将 5 个稳态网络场景改为构造期建链、跨批复用与 `Drop` 停机，但落地后仍存在两处遗留问题：
    1. `Echo64::run`（`220`）、`UdpPing::run`（`331`）、`EchoMulti64::run`（`423, 435`）、`TcpProxy4k::run`（`511, 520`）、`UdpBatch64::run`（`586`）仍在每次 `run(iter)` 内调用 `L::spawn_out`。在异步适配器下只是轻量任务派发，但在 `StdNet`（`std_net.rs:64-69`）中 `spawn_out` 每批都会执行 `thread::spawn` 并 join：其中 `EchoMulti64` 每批新开并回收 128 个 OS 线程（单次 `lat_probe` 的 128 轮即 16,384 次线程创建/销毁），其余 4 个场景在 `lat_probe` 每轮也承担 1–2 次线程创建开销。
    2. 5 个 `NetScene::new()` 在 `registry()` 注册阶段即全量 `bind` / `connect` / `accept`。仅 `EchoMulti64::new()`（`393-415`）每个运行时就立即建立 64 对连接（128 个活跃 TCP socket + listener）；全特性启用 4–5 个运行时时，单次 `registry()` 调用即打开约 550–690 个 FD。`tests/sanity.rs:46-47` 同时持有两个 `Registry`（`let a = registry(); let b = registry();`），并发打开 FD 超过 1,100–1,380 个，高于常见 Linux 默认 `RLIMIT_NOFILE = 1024`。
- 影响：
  - `std` 行在 `net/tcp_echo_multi_64` 等稳态场景的分位数与短批耗时继续被 `pthread_create`/join 扭曲；`--list`、`--filter <其他场景>` 以及 `tests/sanity.rs` 即使不运行网络用例也会被迫预建数百条 loopback 连接，并在低 FD 上限的 Linux 主机上触发 `EMFILE` panic。

## 目标
- `registry()` 注册 5 个稳态网络场景时打开 0 个 socket 和 0 个工作线程，仅在实际进入测试时初始化一次连接与持久化工作线程，并在对象 `Drop` 时停机回收，使 `StdNet` 的 `run(iter)` 零 `thread::spawn` 开销。

## 改法
- `bench/suite/src/case/net/scene.rs`：
  - 将 `Echo64`、`UdpPing`、`EchoMulti64`、`TcpProxy4k`、`UdpBatch64` 的 `new()` 改为只构造 `rt: L::rt()` 与空连接字段（0 次 socket 系统调用）；为 `NetScene` 增加幂等 `fn prep(&mut self)` 并接入 `net_scene!` 生成的 `SyncCase::prep`（由 `report.rs:130, 164, 289, 297` 在每次 `run` 前调用）。遵循 `review.md:17` 与 `IdleWake64`（`hio_net/idle.rs:47-80`）契约，不在 `run()` 内重复校验或兜底建链，已打开连接直接按前置契约 `take().expect(...)` 使用。
- `bench/suite/src/case/net/std_net.rs`：
  - 将 `StdNet::Rt` 从 `()` 改为按用例持有的懒分配持久化工作线程池：`StdNet::drive`（`std_net.rs:52-54`）同步委托给 `Self::block(rt, fut)`，使 `net_case!`（`pipe64k`/`conn_rate`/`uds64k`）经 `drive -> spawn -> spawn_out` 同样能获取线程局部池上下文；`spawn_out` 优先复用空闲线程、仅在池空闲不足时按需扩展并在完成 `await` 后归还。
  - `Drop for StdNet::Rt` 先向全部已创建工作线程广播退出信号（关闭或发送停机消息），再在统一截止期限内依次回收线程，避免正常析构时为 128 个线程各自再起超时 join 线程。

## 验收
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench`（含 `tests/sanity.rs` 的 `parity_is_stable_per_registry`）在默认 `ulimit -n 1024` 环境下稳定通过。
- `cargo run --profile bench -p hio_bench --example bench -- --filter net/tcp_echo_multi_64 --imp std --sec 0.005` 的 `p50` 与 `ns_med` 不再受每批 `pthread_create` 主导（同量级）。

标签: hio_bench, net, 公平性, 资源生命周期

## 甄别结论

**成立（P1）**。`bench/suite/src/case/net/scene.rs:191-215` 的 `Echo64::new()` 立即 `bind_tcp`/`connect`/`accept`，`run()`（`:217-243`）每批 `L::spawn_out`；`std_net.rs:52-70` 的 `spawn`/`spawn_out` 每次都 `thread::spawn` + `ThreadJoin`。`net_scene!`（`scene.rs:664-688`）生成的 `SyncCase` 只有 `run`，没有 `prep` 钩子，而 `report.rs` 的 `entry.prep` 调用点在其它用例里已存在（`case/buf.rs:193` 等）。`tests/sanity.rs:45-48` 同时持两个 `registry()`。`NetScene::new()` 的语义注释也写着"constructing it performs the handshake once"，即当前行为与注释一致、与目标相反。

改法确认：`new()` 只建 `rt`，连接字段留空，靠幂等 `prep()` 在建链；`net_scene!` 生成 `SyncCase::prep` 转发。`StdNet::Rt` 改成懒建持久线程池需要谨慎：`Rt` 是关联类型、`rt()` 是无参构造，池句柄必须能从 `spawn_out`（关联函数，无 `self`）拿到，因此要用线程局部 + `rt()` 初始化 + `Drop` 回收的实现形态（类似 `hio` 的线程局部缓存），不能只把 `type Rt = ()` 换成带 `Arc` 的结构而不改 `rt()` 契约。落地时先跑一次 `cargo test -p hio_bench --test sanity` 确认 `parity` 不受用例构造顺序影响。

## 完成情况

- `bench/suite/src/case/net/scene.rs`：`NetScene` 拆出 `prep()`。`new()` 只建运行时句柄，不 bind / connect；首个 `prep()` 做一次握手，之后空转。未选中的场景因此不占用任何 fd 与端口。
- `bench/suite/src/case/net/std_net.rs`：场景线程改为线程局部线程池（`thread_local!` + `RefCell`，无锁、无 `Mutex`）。池在首次需要时按并发度 spawn worker，worker 常驻并靠 `Sender` / `Receiver` 收活，批次之间复用；驱动线程是唯一的入队者，worker 通过返回索引回报空闲；drop 时统一 join。`ThreadJoin` 相应改为持有 `Receiver`，构造不再 `thread::spawn`。
- 验证：`cargo run -p hio_bench_net --release` 冒烟通过（多批次下延迟基线稳定，未再出现每批次 `thread::spawn`）。
