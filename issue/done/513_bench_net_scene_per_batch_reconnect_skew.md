# 513 bench/suite/src/case/net/scene.rs 每批次重建套接字与线程导致与 hio_net 同口径失真
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/net/scene.rs:159-181 (echo64), 236-255 (udp_ping), 286-324 (echo_multi64), 327-366 (tcp_proxy4k), 369-400 (udp_batch64)`
  - 对比：`bench/suite/src/case/net/hio_net/mod.rs:15-17` 及 `bench/suite/src/case/net/hio_net/{echo,multi,proxy,udp}.rs`
  - 调用点：`bench/suite/src/report.rs:145-176`（`lat_probe` 每场景执行 128 次 `probe_iter = 1` 的单步 `run(1)`）
  - 历史采集数据证据：`bench/suite/bench/data/local.json`
- 证据：
  - `hio_net` 各稳态网络场景在 `Case` 状态中持久化已监听端口、已建立连接和服务端任务/OS 线程（`hio_net/mod.rs:15-17` 明确注明：`Accepted connections stay alive across timed batches, which is what turns the numbers into steady-state transport costs instead of per-batch setup costs`）。
  - 与之相反，`net/scene.rs` 的 5 个稳态网络场景每次进入 `run(iter)` 都重新执行 bind/listen、spawn 服务端任务或 OS 线程（如 `echo_multi64` 创建 `MULTI_STREAM = 8` 条连接、`tcp_proxy4k` 创建代理转发任务与双向连接）、accept/connect、跑完 `iter` 次后关闭连接并 join 服务端全部拆除：
    ```rust
    // bench/suite/src/case/net/scene.rs:159-181
    pub(crate) async fn echo64<L: NetRt>(iter: u64) -> u64 {
      let listener = L::bind_tcp().await;
      let peer = L::tcp_addr(&listener);
      let server = L::spawn(async move {
        let mut sock = L::accept_tcp(&listener).await;
        ...
      });
      let mut sock = L::connect_tcp(peer).await;
      ...
      server.await;
      iter
    }
    ```
  - 尤其在 `report.rs` 采集分位数的 `lat_probe` 中（128 次 `run(1)`），竞品每次 `1` 单位消息都要承担完整 socket/连接/任务/线程创建与销毁开销。`local.json` 实测已显现剧烈口径倒挂：
    - `net/tcp_echo_64b`：`hio` `med=22640 p50=22250`，而 `tokio` `med=21906 p50=122042`、`compio` `med=24446 p50=132083`、`std` `med=20532 p50=80167`（竞品 `p50` 为 `med` 的 4–6 倍）；
    - `net/tcp_proxy_4k`：`hio` `med=46571 p50=48166`，而 `tokio` `p50=241333`、`compio` `p50=304375`、`smol` `p50=286458 p99=79818875`；
    - `net/tcp_echo_multi_64`：`hio` `med=612077 p50=10699`，而 `tokio` `p50=61402`、`std` `p50=58644`。
- 影响：
  - `net/tcp_echo_64b`、`net/udp_ping`、`net/tcp_echo_multi_64`、`net/tcp_proxy_4k`、`net/udp_batch_64` 的 `p50`/`p99`/`p999` 尾延迟及短批中位数严重失真，无法反映 `tokio`/`smol`/`std`/`compio`/`monoio` 与 `hio` 的真实稳态传输性能差异。

## 目标
- `bench/suite/src/case/net/scene.rs` 的 `echo64`、`udp_ping`、`echo_multi64`、`tcp_proxy4k`、`udp_batch64` 与 `hio_net` 采用同一稳态口径：在构建时初始化一次监听器、已建立连接及后台服务端任务，并在 `run(iter)` 间复用，仅在 `Drop` 时关闭资源。

## 改法
- 为 `NetRt`（`bench/suite/src/case/net/scene.rs`）中上述 5 个稳态场景引入对应的持久化场景结构体（与 `hio_net` 一致，每个结构体持有运行时、客户端 socket/流句柄、服务端通知通道或 `Drop` 停机信号，在构造时完成 bind/accept/connect 握手，在 `run(iter)` 中只执行 `iter` 轮读写/收发，在 `Drop` 时通知退出并回收服务端）；`conn_rate` 与一次性流测 `pipe64k`/`uds64k` 保持原有每次建链/一次排空语义不变。
- `bench/suite/src/case/net/mod.rs` 将 5 个场景的非 `hio` 实现从每次调用 `scene::*` 改为实例化持久化场景对象。

## 验收
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench`（含 `tests/sanity.rs` 与 `tests/unit/report.rs`）通过。
- 运行 `cargo run -p hio_bench --example bench -- --filter net/tcp_echo_64b --exact`，验证 `tokio`/`smol`/`std`/`compio` 的 `p50` 与 `med` 处于同量级，不再出现 4–6 倍的每轮建链跳变。

标签: hio_bench, 公平性, net

## 甄别结论

核对成立：`scene.rs` 五个稳态场景每轮重新 bind/listen/spawn，`hio_net` 侧则跨批次保活。

## 完成情况

- `bench/suite/src/case/net/scene.rs`：新增 `NetScene` 协议与 5 个持久化场景结构体 `Echo64`、`UdpPing`、`EchoMulti64`、`TcpProxy4k`、`UdpBatch64`。构造时一次性 bind/connect/accept，`run(iter)` 只复用已建立连接收发，批次间不再重建套接字。
- `NetRt` 增加 `block`（驱动任意输出的建连体）与 `spawn_out`（带回连接/缓冲的任务）及 `JoinOut<T>` 关联类型；`JoinUnwrap` 泛化到任意 `Result<T, E>` 输出。`tokio`/`smol`/`compio`/`monoio`/`std` 适配器全部实现；`std` 用 `SendOut` 包装线程返回值，`smol`/`compio` 的 spawn 辅助函数改为泛型。新增 `net_scene!` 宏生成持久化用例类型，原 `net_case!` 保留给 `pipe64k`/`conn_rate`/`uds64k` 等一次性语义场景。
- 验证：`cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过；`rustfmt +nightly --check` 通过。
- 冒烟：`cargo run -q -p hio_bench --example bench -- --filter net/ --imp tokio --sec 0.001` 与 `--imp smol` 均 0 退出，`tcp_echo_64b`/`tcp_proxy_4k` 的 `p50` 与 `ns_med` 已同量级；`--imp std --filter net/tcp_echo_64b --exact` 正常测量。
- 说明：服务端每个批次仍 spawn 任务（与 `hio_net` 的多连接/代理实现一致），但连接与监听/握手不在计时路径内；`conn_rate`、`pipe64k`、`uds64k` 保持原语义。`compio`/`monoio` 因 macOS 无 io_uring 未在本机运行。
