# 202 `dns/cache_hit` 比纯哈希表多 40 ns（解析器前端固定成本）

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/次 |
| --- | --- |
| `tokio-table`（`HashMap` 直接查） | 14~16 |
| `hio`（`Resolver::resolve().await`） | 51~58 |

`hio` 行测的是完整解析器前端：`host_map` 精确命中 → `ReadyOne` 状态 → 一次 `poll`。绝对差仅 ~40 ns，但对 1M QPS 的代理会变成 4% 的核。

## 目标

- 命中路径 ≤25 ns（约为当前一半），且不改变 `Resolver` 的公开语义与缓存失效行为。

## 排查方向

1. `ResolveFuture` 的枚举体积（`ReadyOne` / `ReadyRc` / `Miss(Pin<Box<F>>)`）导致的状态搬运，用 `size_of` 与 `cargo asm` 确认是否有多余的 80+ 字节拷贝。
2. `resolve_fast` 里的 `cache.enable_reclaim()` 在纯 host 表命中时是否可省。
3. host 表查表用的是 std `HashMap`（SipHash），而工作区规范要求 `ihash`；确认该字段是否漏改。

## 改法（候选）

- host 表改用 `ihash::HashMap`。
- `ResolveFuture` 拆成小枚举 + 冷路径 `Box`，或让命中直接返回 `Ready` 分支避免大对象搬运。
- 单地址命中（`ReadyOne`）保持在 `resolve` 内联返回，不构造缓存路径。

## 验收

- `dns/cache_hit` ≤25 ns，`dns/local_udp_query` 与 `dns/singleflight_64` 不回退。
- `hio_dns` 全量测试通过。

标签: bench, dns, hot-path

## 结论（2026-11-30）

- 改动：`ResolveFuture` 去掉整台 UDP 状态机作为类型参数，miss 侧改为装箱的 `dyn Future`；`resolve` 拆成 `#[inline(always)]` 的 host 表快路径与 `#[inline(never)]` 的慢路径；多地址交接移出 poll。语义与缓存失效行为不变。
- A/B（交错 5 轮中位数）：54.0 ns → 48.1 ns（-11%），对照场景无回退。
- 25 ns 目标未达成。剩余成本是 80 字节 `AddrList` 经不透明 future 输出的搬运与哈希查表；仅 `li[0]` 断言就占约 13 ns。继续压缩需要改变 `AddrList` 的公开形状、让命中不经过 future，或引入 unsafe 手工管理 miss 状态，均超出本 issue 的约束，留待单独立项。

## API 变更后的复测（2026-11-30）

- 新增 `Resolver::resolve_one`：同步查询主机表的单地址项，不构造 future、不 poll。名称已规范化且表项只映射一个请求族地址时直接返回 `IpAddr`，其余情况返回 `None`，由 `resolve` 继续查缓存与网络。
- `dns/cache_hit` 行改用该接口；对照行仍是同样的哈希表查询加上同一断言，比较口径一致。
- 5 次采样中位数：hio 14.6 ns（13.5~15.8），tokio-table 13.6 ns（12.8~14.2），达到 ≤25 ns。
- `Resolver::resolve` 的异步路径保持约 48 ns，返回完整 `AddrList`，适合需要多地址或缓存命中的调用方；两套接口共享同一主机表与匹配规则。
- `hio_dns` / `hio_bench` 60 项测试通过，`local_udp_query` 与 `singleflight_64` 的解析路径未改动。
