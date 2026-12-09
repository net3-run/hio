# 002 hio_api_srv Linux 零中断热重启与 systemctl 协同

## 背景

在生产环境部署于 Linux + `systemd` 时，服务端需要支持不中断现存连接、零丢包、零用户态转发的 `systemctl reload` 热重启能力，并为后续全自研 QUIC 协议栈的 Cloudflare 风格 DCID 内核路由预留统一基础设施。

## 对标参考

- `/Users/z/rs/io/_ref/pingora`（UDS FD 传递与平滑升级状态机）
- Cloudflare `SK_REUSEPORT` eBPF QUIC 连接路由方案与 Linux 5.14+ `tcp_migrate_req`

## 设计规格

1. 多核 `SO_REUSEPORT` 监听模型：
   - 面向 `hio` thread-per-core 架构，每个工作核独立绑定带 `SO_REUSEPORT` 的 TCP（以及预留的 UDP）监听套接字。
   - 如 `hio_tcp` / `hio_net` 暂缺直接暴露 `SO_REUSEPORT` 或 `raw_fd` 挂载接口，在不破坏现有公共契约的前提下以最小扩展或 crate 内 Linux syscall 封装完成。
2. Linux 内核极速分流引擎（主路径）：
   - 实现 `BPF_PROG_TYPE_SK_REUSEPORT` 经典/扩展 eBPF 字节码加载器（无需重型编译链，直接构造精简 BPF 指令数组通过 `bpf()` 系统调用加载与挂载 `SO_REUSEPORT_ATTACH_BPF`）与 `BPF_MAP_TYPE_SOCKARRAY` / `BPF_MAP_TYPE_ARRAY`（存放 `active_gen` 与双代次 `gen0` / `gen1` 槽位套接字映射）。
   - TCP 分流逻辑：eBPF 程序读取 `active_gen`（0 或 1），将所有新建 SYN 100% 路由到当前活跃代次对应的工作核套接字；配合启用/提示 `net.ipv4.tcp_migrate_req = 1`，旧监听关闭时内核自动将未 accept 队列迁移至新代次套接字。
   - 预留 QUIC UDP 分流逻辑：定义统一的 DCID 路由布局 `(magic/ver, gen_id, core_id)`；eBPF 程序解析 UDP 负载首个字节区分长包头（Initial/Handshake，直接投递 `active_gen`）与短包头（1-RTT，按 DCID 中的 `gen_id` 与 `core_id` 精确投递到对应代次与工作核，兼容 08/09 后续直接接入）。
3. `systemd` 协同与 UDS 控制通道：
   - 原生实现精简 `sd_notify`（通过 `NOTIFY_SOCKET` 汇报 `READY=1`、`RELOADING=1`、`STOPPING=1`、`STATUS=...`）。
   - 通过 `hio_uds` 传递控制消息与 `SCM_RIGHTS` FD：新进程（`ExecReload` 或平滑拉起）从旧进程控制 UDS 接管共享 BPF map FD，向空闲代次槽位填充自己的各核套接字，原子切换 `active_gen`，向 `systemd` 上报 `READY=1` 后通知旧进程进入连接排空；旧进程排空完成或超时后清理自身槽位并退出。
4. 开发机与受限容器降级路径：
   - 在 macOS 或未授予 `CAP_BPF` / `CAP_NET_ADMIN` 的 Linux 容器中自动探测能力并无感降级：通过 UDS `SCM_RIGHTS` 交接监听 FD（TCP）并由旧进程停止 accept、排空在途请求后退出，保证全平台可编译可测试。
5. 运维交付物：
   - 提供示例与标准 `systemd` unit 模板（`Type=notify`、`ExecReload`、`TimeoutStopSec`、`AmbientCapabilities=CAP_BPF CAP_NET_BIND_SERVICE` 等）。

## 验收标准

- `cargo +nightly fmt --all -- --check` 与 workspace 全特征 `clippy` 通过。
- macOS 与无特权 Linux 环境下的降级热重启双进程集成测试稳定通过（验证在持续并发请求流下完成重启交接，0 个请求失败或丢失）。
- Linux 特权环境下提供可运行的 eBPF `SK_REUSEPORT` 测试与代次切换验证（含长短包头 DCID 路由单测/模拟指令验证），无 `CAP_BPF` 时测试显式记录跳过原因而非静默失效。
- `./test.sh -p hio_api_srv` 通过。

## 标签

api, srv, linux, systemd, ebpf, sk_reuseport, graceful-restart
