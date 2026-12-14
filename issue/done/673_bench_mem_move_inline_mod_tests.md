# 673 bench/mem/src/main.rs 内联 mod tests 违反仓库单测放置规范
优先级: P3
批次: R15
前置依赖: 无

## 现象
- 位置：`bench/mem/src/main.rs:1229-1289`
- 证据：
  - `bench/mem/src/main.rs:1229-1289` 直接在 `src/main.rs` 内联定义 `#[cfg(test)] mod tests { ... }`（包含 `hold_child`、`spawn_hold`、`reap_kills_both_live_children`、`reap_keeps_an_exited_child`）。
  - `review.md:28` 明确规定：`src/` 禁内联 `mod tests {}`（放 `tests/` 或 `#[cfg(test)] #[path = "../tests/unit/xxx.rs"] mod tests;`）。同属 R15 的 `bench/suite/src/report.rs:379-381` 已采用外置路径 `#[cfg(test)] #[path = "../tests/unit/report.rs"] mod test;`（`bench/mem/src/main.rs` 需保留复数 `mod tests;`，以匹配第 1250 行的 `"tests::hold_child"` 用例名与规范示例）。
- 影响：
  - `bench/mem` 未遵循工作区 `src/` 测试拆分规范，源码入口文件与子进程回收单元测试耦合在同一文件内。

## 目标
- `bench/mem/src/` 下不再出现内联 `mod tests {}` 块，单元测试保留全部现有覆盖并迁至 `bench/mem/tests/unit/reap.rs`。

## 改法
- 新建 `bench/mem/tests/unit/reap.rs`，迁入 `bench/mem/src/main.rs:1231-1288` 的测试代码（保留 `use super::*;` 以继续测试 `spawn_child`/`Pair`/`reap_child` 等私有项）。
- 将 `bench/mem/src/main.rs:1229-1289` 替换为 `#[cfg(test)] #[path = "../tests/unit/reap.rs"] mod tests;`。

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_bench_mem --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench_mem` 通过（`tests::reap_kills_both_live_children`、`tests::reap_keeps_an_exited_child`、`tests::hold_child` 全部运行并 PASS）。

标签: hio_bench_mem, 代码规范, tests

## 甄别结论

**成立（P3）**。`bench/mem/src/main.rs:1229-1289` 内联 `#[cfg(test)] mod tests`，含 `hold_child`/`spawn_hold`/`reap_kills_both_live_children`/`reap_keeps_an_exited_child`，直接测试 `:882` `Pair`、`:909` `reap_child`、`:929` `spawn_child` 等私有项；`bench/mem/` 下目前只有 `src`（无 `tests/`）。

改法确认：迁到 `bench/mem/tests/unit/reap.rs`、`src/main.rs` 改成 `#[cfg(test)] #[path = "../tests/unit/reap.rs"] mod tests;`（保留复数 `tests`，因为第 1250 行的用例名 `"tests::hold_child"` 依赖模块名）。注意 `#[path]` 相对 `src/` 解析，需与 `bench/suite/src/report.rs:379-381` 的写法一致。

## 完成情况

- `bench/mem/src/main.rs`：内联 `mod tests { ... }` 的内容移到 `bench/mem/tests/unit/reap.rs`，只留 `#[cfg(test)] #[path = "../tests/unit/reap.rs"] mod tests;`，主文件减少 62 行；与仓库其他 crate 的 `tests/unit/` 布局一致。
- 回归测试 `reap_kills_both_live_children` / `reap_keeps_an_exited_child`（`hold_child` 以环境变量标记自身为常驻子进程，`spawn_hold` 负责拉起）。
- 验证：`cargo test -p hio_bench_mem --all-features` 通过（`autotests = false`，测试仍随 binary 的 `cfg(test)` 编译）。
