# 811 #671 同根因遗留：hio_net 与 dns 在 registry 构造期即绑定套接字、起线程且 UdpBatch64 存在 Box::leak
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/net/hio_net/echo.rs:26-35, 108-113, 139-143`
  - `bench/suite/src/case/net/hio_net/multi.rs:75-81`
  - `bench/suite/src/case/net/hio_net/proxy.rs:29-51, 69-161`
  - `bench/suite/src/case/net/hio_net/udp.rs:61-77, 181-187, 301-322`
  - `bench/suite/src/case/net/hio_net/pipe.rs:27-37, 143-151`
  - `bench/suite/src/case/net/hio_net/uds.rs:29-45`
  - `bench/suite/src/case/dns.rs:263-276, 314-321, 364-377, 440-447`
- 证据：
  - `#671` 将 `bench/suite/src/case/net/scene.rs` 的 5 个稳态网络场景改为 `new()` 仅构建 `rt`、首次 `prep()` 才绑定套接字并建链，使 `--list`、`--filter <其他>` 与 `tests/sanity.rs`（`let a = registry(); let b = registry();`）不预占套接字 FD 与线程；`tls.rs:340, 588` 也已采用 `srv: None` 懒启动。
  - 但同仓的 `hio_net` 与 `dns` 仍在 `new()` 中直接创建内核套接字与后台服务线程：
    1. `hio_net/echo.rs:27`（5 个 Echo 实例）、`proxy.rs:29-51`（2 个 listener，且首次建链后仍未关闭 `proxy_listener`/`backend_listener`）、`udp.rs:61-77`（2 个 `UdpSock`）、`udp.rs:301-322`（2 个 `UdpSock`）、`pipe.rs:27, 143`（2 个 listener）、`uds.rs:29`（在 `/tmp` 创建 `.sock` 文件）在 `registry()` 即执行 `bind`；
    2. `hio_net/multi.rs:75`（`start_multi()`）、`hio_net/udp.rs:181`（`UdpManaged`/`UdpClassic` 的 `start_udp()`）与 `dns.rs:264, 315, 365, 441`（`MockDns::start()`）在 `registry()` 即启动 7 个常驻后台 OS 线程并打开对应监听套接字；
    3. `hio_net/udp.rs:316` 在 `UdpBatch64::new()` 中执行 `Box::leak(vec![0_u8; BATCH_BYTE].into_boxed_slice())` 且未实现 `Drop`，每次构造并释放 `UdpBatch64`（包括 `--list` 或 `tests/sanity.rs`）都会永久泄漏 4 KiB 堆内存。
- 影响：
  - `--list`、`--filter <其他场景>` 及 `tests/sanity.rs` 会平白打开大量网络/UDS 描述符并启动 7 个后台服务端线程（双 `registry()` 翻倍）；`UdpBatch64` 每次创建都会泄漏 4 KiB 堆内存。

## 目标
- `hio_net` 与 `dns` 在 `registry()` 构造阶段打开 0 个业务套接字/UDS 文件、启动 0 个服务端线程、零内存泄漏，首次进入 `prep()` 时再完成监听、建链与服务端启动，且一次性 listener 在建链后及时关闭。

## 改法
- `bench/suite/src/case/net/hio_net/`：
  - 为 `Echo64`（同步在 `echo_case!` 宏与 `Echo64Napi` 中转发 `fn prep(&mut self) { self.0.prep(); }`）、`EchoMulti64`、`TcpProxy4k`、`UdpPing`、`UdpManaged`/`UdpClassic`、`UdpBatch64`、`Pipe64k`、`ConnRate`、`Uds64k` 统一实现幂等 `SyncCase::prep`：将套接字、UDS 路径（`path: Option<PathBuf>`）绑定、`Srv` 句柄保留为 `Option`（`new()` 仅构建 `rt: HioRt` 以保留 `profile_meta()`），在首次 `prep()` 时再绑定/建链或启动 `Srv`；同时守卫 `Pipe64k::drop` 与 `Uds64k::drop` 在未 `prep` 时跳过 `self.rt.drive(...)`。
  - `Echo64`、`Pipe64k`、`Uds64k`、`TcpProxy4k` 在首次 `prep()` 完成 `accept` 后立即关闭并释放一次性 listener，避免持续占用监听 FD（`ConnRate` 的 listener 须跨批保留，不在 `accept` 后关闭）。
  - `UdpBatch64` 改由独立 RAII 包装 `struct StageBuf(NonNull<[u8]>)`（仅在其 `Drop` 中通过 `Box::from_raw(self.0.as_ptr())` 回收内存并附带 `// SAFETY:`）在首次 `prep()` 分配，将 `stage: Option<StageBuf>` 声明为 `UdpBatch64` 的**最后一个字段**（严格排在 `send_echo`/`send_probe`/套接字及 `rt: HioRt` 之后），不在 `UdpBatch64` 上实现提前释放 `stage` 的 `Drop`（防止 `io_uring` `SendBatchFirstOp` 在取消/unwind 期间因 `rt` 尚未关闭而 UAF）。
- `bench/suite/src/case/dns.rs`：
  - 将 `HioQuery`、`TokioQuery`、`HioSingleflight`、`TokioSingleflight` 的 `MockDns`、依赖它的 `Resolver` 以及 `TokioQuery`/`TokioSingleflight` 的 `TokioSolo` 构造延迟到幂等 `prep()`（`new()` 仅保存 `HioRt` 及空 `Option` 槽位，保留 `HioRt::profile_meta()` 可在 `registry()` 读取）。

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench`（含 `tests/sanity.rs`）通过，且构建 `registry()` 后不遗留 `/tmp/hio_bench_uds_*.sock` 文件。
- 运行 `cargo run --profile bench -p hio_bench --example bench -- --filter net/ --imp hio --sec 0.005` 与 `--filter dns/ --sec 0.005` 全部正常完成。

标签: hio_bench, hio_net, dns, 资源生命周期, 内存泄漏

## 结论
- 将 `hio_net`（`Echo64` 及包装类型、`EchoMulti64`、`TcpProxy4k`、`UdpPing`、`UdpManaged`/`UdpClassic`、`UdpBatch64`、`Pipe64k`、`ConnRate`、`Uds64k`）与 `dns.rs`（`HioQuery`、`TokioQuery`、`HioSingleflight`、`TokioSingleflight`、`TokioSolo`）全部改造为幂等 `prep()` 懒启动，并在首次建链后关闭一次性 listener（保留 `ConnRate` listener），调整字段声明顺序确保 socket 先于 `rt`、`rt` 先于 `srv` 释放。
- `UdpBatch64` 消除 `Box::leak`，改用置于结构体末尾字段的 `StageBuf(NonNull<[u8]>)`（于 `rt` 析构后安全回收内存）。
- 验证：全仓 clippy、`./test.sh`（无 `/tmp/hio_bench_uds_*.sock` 残留）及 `net/ --imp hio`、`dns/` 冒烟基准通过。
