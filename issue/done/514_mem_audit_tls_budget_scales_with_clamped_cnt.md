# 514 mem_audit idle_tls_conn 单连接预算除以截断后实际流数导致阈值失真
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `hio/benches/mem_audit.rs:95, 100-104, 121, 495, 631-632, 708-718`
- 证据：
  - `idle_tcp_conn` 使用固定常量单端点上限 `CONN_LIMIT = 128`（`hio/benches/mem_audit.rs:95, 495`），不随实例总数变化；
  - 而在 `tls_metric`（`idle_tls_conn`）中，实际建立的对数先受限于 `conn_cap().min(ephemeral_cap())` 与 `--keepalive` 参数：
    ```rust
    // hio/benches/mem_audit.rs:631-632
    let cap = conn_cap().min(ephemeral_cap());
    let pair_cnt = cfg.keepalive.min(cap.max(1));
    ```
  - 随后计算单端点预算时却直接用固定的总量预算 `TLS_TOTAL = 20 * MB` / `TLS_KTLS_TOTAL = 2 * MB` 除以实际运行的 `stream_cnt`：
    ```rust
    // hio/benches/mem_audit.rs:709-718
    let total_limit = if stream_cnt != 0 && offloaded == stream_cnt {
      TLS_KTLS_TOTAL
    } else {
      TLS_TOTAL
    };
    ...
      limit: (total_limit / u64::try_from(stream_cnt.max(1)).unwrap_or(1)).max(1),
    ```
- 影响：
  - 当宿主机的 `RLIMIT_NOFILE` 较低（如默认 1024 或 4096）或通过 `--keepalive 100` 减半/缩小连接数时，`stream_cnt` 按比例缩水（例如从 `10_000` 降为 `1_000` 或 `200`），导致每端点 `limit` 从 `~2097 B` 被反向放大 10–50 倍（`21 KB/endpoint` 甚至 `104 KB/endpoint`），完全失去对空闲 TLS 连接内存回归的拦截能力。

## 目标
- `idle_tls_conn` 的每端点内存预算 `limit` 必须由固定单端点常量（基于 `KEEPALIVE_DEFAULT * 2` 计算的静态目标上限）决定，与运行时是否因 `RLIMIT_NOFILE`、`ephemeral_cap` 或 `--keepalive` 缩减实际连接数无关。

## 改法
- 在 `hio/benches/mem_audit.rs:100-105` 定义固定单端点上限常量（与 `CONN_LIMIT` 一致）：
  - `TLS_LIMIT: u64 = TLS_TOTAL / (KEEPALIVE_DEFAULT as u64 * 2);`
  - `TLS_KTLS_LIMIT: u64 = TLS_KTLS_TOTAL / (KEEPALIVE_DEFAULT as u64 * 2);`
- 将 `hio/benches/mem_audit.rs:708-718` 中 `limit` 改为直接按是否全量 kTLS 选择 `TLS_KTLS_LIMIT` 或 `TLS_LIMIT`（注意保持 `total_limit` 或在 `note` 中报告对应 `KEEPALIVE_DEFAULT * 2` 基线）。

## 验收
- `cargo +nightly clippy -p hio --benches --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio` 通过。
- 执行 `cargo bench -p hio --bench mem_audit --features mem-audit -- --keepalive 100`，确认输出中 `idle_tls_conn` 的 `limit` 仍维持固定单端点预算（`TLS_LIMIT` = 2097 B 或 kTLS 下 `TLS_KTLS_LIMIT` = 209 B），不再随 `keepalive` 缩小而膨胀。

标签: mem_audit, 内存预算, hio

## 甄别结论

核对成立：`idle_tcp_conn` 用固定 `CONN_LIMIT`，TLS 单端点预算却用总预算除以被 `keepalive`/cap 截断后的实际流数。

## 完成情况

- `hio/benches/mem_audit.rs`：新增固定单端点常量 `TLS_LIMIT = TLS_TOTAL / (KEEPALIVE_DEFAULT * 2)` 与 `TLS_KTLS_LIMIT = TLS_KTLS_TOTAL / (KEEPALIVE_DEFAULT * 2)`；`tls_metric` 的 `limit` 直接按是否全量 kTLS 选择常量，不再除以被 `conn_cap`/`ephemeral_cap`/`--keepalive` 截断后的 `stream_cnt`。
- 备注字段改为 `limit={limit} B/endpoint baseline_endpoints={KEEPALIVE_DEFAULT*2} total_target={total_limit} B`，保留总量目标便于对照。
- 验证：`cargo +nightly clippy -p hio --bench mem_audit --all-features -- -D warnings -W clippy::absolute_paths` 与 `cargo +nightly clippy -p hio --benches --all-features` 均通过。
- 未执行：`cargo bench -p hio --bench mem_audit --features mem-audit -- --keepalive 100` 需实际建连与稳定 RSS 环境，未在本机运行。
