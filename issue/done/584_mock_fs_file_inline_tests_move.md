# 584 将 kernel/mock/src/fs/file.rs 内联单元测试迁入 tests/unit/

优先级: P3
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/fs/file.rs:420-517`（`#[cfg(test)] mod tests`）
  - 历史记录：`issue/done/223_mock_growth_regression_test.md:15`
- 证据：
  - `review.md`「全局铁律」明确规定：`src/` 禁内联 `mod tests {}`（放 `tests/` 或 `#[cfg(test)] #[path = "../tests/unit/xxx.rs"] mod tests;`）。
  - #223 在强化追加扩容断言时已写明将内联测试迁入 `kernel/mock/tests/unit/file_growth.rs`，并在 `file.rs` 用 `#[cfg(test)] #[path = ...]` 引入，但当前磁盘 `kernel/mock/src/fs/file.rs:420-517` 仍保留内联 `mod tests`。
- 影响：违反仓内源码目录组织规范，成为 `kernel/mock/src/` 中唯一残留的内联测试模块。

## 目标
- `kernel/mock/src/fs/file.rs` 不再内联测试体，私有单元测试独立存放于 `kernel/mock/tests/unit/file_growth.rs` 并保持原有 3 项回归用例全部通过。

## 改法
- 新建 `kernel/mock/tests/unit/file_growth.rs`，将 `kernel/mock/src/fs/file.rs:421-517` 的 `tests` 模块内容迁入，并按 `file.rs` 模块子路径调整 `use super::MockFs;`（或 `use crate::fs::MockFs;`）。
- 在 `kernel/mock/src/fs/file.rs:420` 替换为：
  ```rust
  #[cfg(test)]
  #[path = "../../tests/unit/file_growth.rs"]
  mod tests;
  ```

## 验收
- `rg -n "mod test" kernel/mock/src` 仅见外部 `#[path = ...]` 声明，无内联 `{ ... }` 测试体。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, test, structure

## 甄别结论

核对成立：`kernel/mock/src/fs/file.rs:421` 仍有内联 `mod tests`，与 `review.md` 的目录规范冲突。

## 完成情况（2026-12-14）

- 结构：新建 `kernel/mock/tests/unit/file_growth.rs`，把 `kernel/mock/src/fs/file.rs` 原内联 `mod tests` 的三个用例（`append_growth_is_amortized`、`vector_append_growth_is_amortized`、`set_len_growth_is_amortized`）原样迁入；导入改为 `use crate::fs::MockFs;`，并补模块级文档注释。
- `file.rs` 末尾改为 `#[cfg(test)] #[path = "../../tests/unit/file_growth.rs"] mod tests;`。测试仍是 `fs::file` 的子模块，因此可继续访问 `pub(crate)`/`pub(super)` 的 `inode_map`、`handle`、`file_write_at`、`file_write_vec`、`file_set_len`。
- 验收：`rg -n "mod test" kernel/mock/src` 仅剩 `file.rs:422` 的 `#[path]` 外部声明，无内联测试体。
- 验证：`cargo test -p hio_mock --all-features --lib` 三个用例全通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
