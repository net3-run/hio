# 763 修正 `kernel/win/i18n/zh/README.md` 中的接口与特性描述漂移
优先级: P3
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/i18n/zh/README.md:18,21-36,47,208,269`
- 证据：
  1. 第 208 行称「`WinDriver::init_blocking_thread` 供阻塞池 worker 在启动时调用，等价于 `set_eco_qos`」，而 `kernel/win/src/iocp/mod.rs:603-606` 实际调用 `set_normal_priority()` 与 `apply_worker_qos()`（仅在进程显式启用 `request_worker_eco_qos(true)` 或处于 `low_power()` 时才切入 EcoQoS，而非无条件 `set_eco_qos()`）。
  2. 第 269 行称「worker 启动时调用 `set_eco_qos`，把性能核让给事件循环」，而 `kernel/win/src/offload.rs:397` 实际调用 `apply_worker_qos()`。
  3. 第 21–36 行 `## 特性门控` 遗漏了 `Cargo.toml:38` 与 `src/lib.rs:93` 定义的 `idle` 特性（`WinIdleSet` 与 `IdlePollDriver` 实现）。
  4. 第 47 行称 `src/tcp/` 中「`vec.rs`（向量收发与托管收包）」，实际 `recv_managed` 在 `src/tcp/probe.rs:102`、`accept.rs` 同时承载 `AcceptEx`/`ConnectEx`。
  5. 第 18 行「挂载监听」段落末尾残留「能力探测失败不再当作“不支持”，只有真正的 `ERROR_NOT_SUPPORTED` 才被记忆」，与 `mount/`（无 `ERROR_NOT_SUPPORTED` 探测）无关且与 `net/ext.rs:458` 实际记忆 `WSAEINVAL | WSAENOPROTOOPT | WSAEOPNOTSUPP` 不符。
- 影响：文档描述与当前磁盘实现不一致，误导调用者对 EcoQoS 默认策略与特性门控的理解。

## 目标
- 使 `kernel/win/i18n/zh/README.md` 与 `kernel/win/Cargo.toml` 及 `kernel/win/src/` 当前实现完全一致，且遵守 `./skill/doc.md` 规范。

## 改法
- 阅读 `./skill/doc.md` 后更新 `kernel/win/i18n/zh/README.md`：
  - 修正第 19、208、216 与 269 行：`init_blocking_thread` 与 offload worker 实际执行 `set_normal_priority`/`apply_worker_qos`，按进程 Opt-in 与系统低功耗状态决定是否启用 EcoQoS，而非无条件 `set_eco_qos`；并在 `### 拓扑探测与时钟` 补充 `request_worker_eco_qos`、`worker_eco_qos` 与 `apply_worker_qos` 说明。
  - 在 `## 特性门控` 与 `## 使用与接口` 补充 `idle`（连带开启 `tcp`、`hio_trait/idle`）及其导出 `WinIdleSet` 与 `IdlePollDriver`，并补全 `net`（`NetStdDriver`/`NetExtDriver`）、`tcp`（`ZeroRecvProbe`）、`uds`（`UdsHandlePassDriver`）与 `fs`（`FsExtDriver`/`FsBulkDirDriver`）公开导出。
  - 在 `## 文件布局` 补齐 `src/idle.rs`、`src/handle.rs`、`src/slice_table.rs`。
  - 修正第 47 行 `src/tcp/` 职责描述（`accept.rs` 含 `AcceptEx`/`ConnectEx`，`probe.rs` 含 `ZeroRecvProbe` 与托管收包，`vec.rs` 仅含向量收发），移除第 18 行末尾错位语句，并将示例代码中的 `std::io::Result<()>` 与 `examples/wake_cancel.rs` 对齐为 `hio_trait::IoResult<()>`。

## 验收
- 对照 `kernel/win/Cargo.toml`、`kernel/win/src/lib.rs`、`kernel/win/src/iocp/mod.rs`、`kernel/win/src/offload.rs` 与 `kernel/win/src/tcp/` 逐项核对 `kernel/win/i18n/zh/README.md`；不改 `README.md` 与 `i18n/en/README.md` 生成文件。

标签: windows, docs, drift

## 结论
- 修订 `kernel/win/i18n/zh/README.md`：修正 `init_blocking_thread`/`apply_worker_qos`/`request_worker_eco_qos`/`worker_eco_qos` 描述，补充 `idle` 特性及 `WinIdleSet`/`IdlePollDriver`、补全 `net`/`tcp`/`uds`/`fs` 公开导出与 `src/{handle,idle,slice_table}.rs` 布局，修正 `src/tcp/` 描述与挂载段错位句，并将示例代码错误类型与 `examples/wake_cancel.rs` 对齐为 `hio_trait::IoResult<()>`。
- 验证：对照源码与 `./skill/doc.md` 核对通过，未手改生成的 `README.md` 与 `i18n/en/README.md`。
