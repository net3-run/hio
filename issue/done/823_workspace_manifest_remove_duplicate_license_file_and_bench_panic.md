# 823 清理根与 47 个成员 Cargo.toml 重复 `license-file` 警告并保留 `[profile.bench].panic`
优先级: P2
批次: R0
前置依赖: 无

## 现象
- 位置：
  - 根 `Cargo.toml:89`（`[workspace.package].license-file = "LICENSE"`）与 `[profile.bench].panic = "unwind"`
  - 全仓 47 个成员 `Cargo.toml`（`license-file.workspace = true` 或 `[package.license-file]`）
- 证据：
  - 工作区已统一设置标准 SPDX `license = "MulanPSL-2.0"`，根与 47 个成员重复配置 `license-file` 导致每次 Cargo 检查发出 48 条 `only one of license or license-file is necessary` 警告。
  - `[profile.bench].panic = "unwind"` 虽会触发 Cargo 的 `panic setting is ignored for bench profile` 提示，但实测移除后 `[profile.bench]` 会从 `[profile.release]` 继承 `panic = "abort"`，导致 `[[bin]]` 目标 `hio_bench_mem`（`bench/mem/src/main.rs:23`）触发 `compile_error!` 编译失败，因此需保留该设置。
- 影响：
  - 重复 `license-file` 警告淹没真实编译诊断。

## 目标
- 全仓构建与检查实现 0 条 `license-file` 重复警告，同时 `hio_bench_mem` 在 `--profile bench` 下继续以 `panic = "unwind"` 正常编译。

## 改法
- 从根 `Cargo.toml` 移除 `[workspace.package].license-file = "LICENSE"`，并移除全仓 47 个成员 `Cargo.toml` 中的 `[package.license-file]` / `license-file.workspace = true`（保留 `license` 字段与 `[profile.bench].panic = "unwind"`）。

## 验收
- `cargo check --workspace --all-targets --all-features` 输出 0 条 `license` 清单警告。
- `cargo check --profile bench -p hio_bench_mem` 编译通过。
- `./gate.sh --strict` 与 `./tool/consumerSmoke.sh --path` 通过。

标签: workspace, cargo, cleanup, release

## 结论
- 从根 `Cargo.toml` 移除 `[workspace.package].license-file = "LICENSE"` 并移除 47 个成员 `Cargo.toml` 中的 `license-file` 重复配置（保留 `[profile.bench].panic = "unwind"` 以保证 `hio_bench_mem` `[[bin]]` 目标正常编译）。
- 验证：`cargo check --workspace --all-targets --all-features`（0 条 `license` 清单警告）、`cargo check --profile bench -p hio_bench_mem`、`./gate.sh --strict` 与 `./tool/consumerSmoke.sh --path` 全部通过。
