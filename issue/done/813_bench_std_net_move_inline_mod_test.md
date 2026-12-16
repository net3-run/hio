# 813 #671 遗漏：bench/suite/src/case/net/std_net.rs 内联 mod test 违反单测外置规范
优先级: P3
批次: R15
前置依赖: 无

## 现象
- 位置：`bench/suite/src/case/net/std_net.rs:457-488`
- 证据：
  - 提交 `d7c48fc`（#671）在 `bench/suite/src/case/net/std_net.rs:457-488` 末尾直接内联了 `#[cfg(all(test, unix))] mod test { ... }`（`fd_cnt`、`scene_construction_defers_the_handshake`）。
  - `review.md:28` 明确规定：`src/` 禁内联 `mod tests {}`（放 `tests/` 或 `#[cfg(test)] #[path = "../tests/unit/xxx.rs"] mod tests;`）。同属 R15 的 `bench/suite/src/report.rs:379-381` 与 `#673`（`bench/mem/src/main.rs:1229-1231`）均已按此规范外置。
- 影响：
  - `bench/suite/src/` 内残留内联单元测试模块，违反工作区单测放置规范。

## 目标
- `bench/suite/src/case/net/std_net.rs` 不再内联 `mod test {}`，测试代码保留原有覆盖并迁至 `bench/suite/tests/unit/std_net.rs`。

## 改法
- 新建 `bench/suite/tests/unit/std_net.rs`，迁入 `bench/suite/src/case/net/std_net.rs:459-488` 的测试代码（保留 `use std::fs::read_dir;` 与 `use super::*;` 以访问模块私有类型 `Echo64`、`UdpPing`、`EchoMulti64`、`TcpProxy4k`、`UdpBatch64`）。
- 将 `bench/suite/src/case/net/std_net.rs:457-488` 替换为：
  ```rust
  #[cfg(all(test, unix))]
  #[path = "../../../tests/unit/std_net.rs"]
  mod test;
  ```

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench` 通过（`case::net::std_net::test::scene_construction_defers_the_handshake` 运行并 PASS）。

标签: hio_bench, 代码规范, tests

## 结论
- 将 `bench/suite/src/case/net/std_net.rs:457-489` 的内联 `mod test` 迁至 `bench/suite/tests/unit/std_net.rs`，原文件改为 `#[cfg(all(test, unix))] #[path = "../../../tests/unit/std_net.rs"] mod test;`。
- 验证：`cargo +nightly fmt --all -- --check`、全仓 clippy 与 `./test.sh`（含 `scene_construction_defers_the_handshake`）通过。
