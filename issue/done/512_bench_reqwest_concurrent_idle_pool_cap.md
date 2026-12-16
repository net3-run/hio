# 512 req/http_concurrent_16 中 RivalCase(reqwest) 固定 pool_max_idle_per_host(1) 导致非同口径对比
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/req/mod.rs:301-309, 419-427, 596-615, 671-686`
  - 参考基线：`http/req/src/pool/mod.rs:36`
- 证据：
  - `req/http_concurrent_16` 以 `CONCURRENT = 16` 测试 16 并发 HTTP 长连接复用吞吐：
    - `HioCase::build`（`bench/suite/src/case/req/mod.rs:301-309`）使用 `hio_req` 默认连接池上限 `DEFAULT_MAX_IDLE_PER_SITE = 32`（`http/req/src/pool/mod.rs:36`），可保活全部 16 条并发连接；
    - `HyperCase`（`bench/suite/src/case/req/mod.rs:596-615`）显式建立并持有 16 个持久连接；
    - 而 `RivalCase::build`（`bench/suite/src/case/req/mod.rs:419-427`）却硬编码了 `.pool_max_idle_per_host(1)`：
      ```rust
      // bench/suite/src/case/req/mod.rs:419-427
      fn build(&self) -> RivalClient {
        let mut builder = RivalClient::builder()
          .timeout(IO_TIMEOUT)
          .pool_max_idle_per_host(1);
        ...
        builder.build().expect("reqwest client")
      }
      ```
- 影响：
  - 在 `req/http_concurrent_16`（`bench/suite/src/case/req/mod.rs:684-686`）中，16 个并发任务每轮结束后 `reqwest` 连接池最多仅保留 1 条空闲连接，其余 15 条连接被迫在后续批次反复重建 TCP 连接，测到的是频繁建链代价而非与 `hio`、`hyper` 同口径的 16 并发连接池复用延迟与吞吐。

## 目标
- `RivalCase` 的每主机空闲连接池上限与当前用例并发度匹配，在 `req/http_concurrent_16` 中可复用全部 `CONCURRENT` 条长连接，与 `HioCase`、`HyperCase` 处于同一测量口径。

## 改法
- 在 `bench/suite/src/case/req/mod.rs:419-427` 中将 `.pool_max_idle_per_host(1)` 改为 `.pool_max_idle_per_host(self.concurrent as usize)`（单连接用例保持 1，16 并发用例保持 16；复用 `self.concurrent` 字段而非硬编码常量）。

## 验收
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench` 通过。
- 运行 `cargo run -p hio_bench --example bench -- --filter req/http_concurrent_16 --exact`，核查 `reqwest` 行的吞吐与尾延迟不再出现因反复重连导致的异常劣变（待开发后实测对比记录）。

标签: hio_bench, 公平性, req

## 甄别结论

核对成立：`RivalCase::build` 硬编码 `pool_max_idle_per_host(1)`，与 16 并发同口径不符。

## 完成情况

- `bench/suite/src/case/req/mod.rs`：`RivalCase::build` 的 `pool_max_idle_per_host(1)` 改为 `pool_max_idle_per_host(self.concurrent as usize)`，单连接行仍为 1，`req/http_concurrent_16` 可保活全部 16 条连接。
- 验证：`cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- 未执行：未重跑 `req/http_concurrent_16` 采集，实测吞吐/尾延迟对比待有基准数据的主机补录。
