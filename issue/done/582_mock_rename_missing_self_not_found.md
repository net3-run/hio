# 582 MockFs::fs_rename 对不存在路径同路径重命名静默返回成功

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/fs/tree.rs:171-188`（`MockFs::fs_rename`）
- 证据：
  - `fs_rename` 在第 177–179 行先执行：
    ```rust
    if src == dst {
      return Ok(());
    }
    ```
    随后才在第 185–188 行检查 `self.node_map.get(&src)` 是否存在并返回 `ErrorKind::NotFound`。
  - 当调用 `fs_rename("/missing", "/missing")` 时，未查询 `node_map` 即直接返回 `Ok(())`；而在 POSIX / 宿主文件系统上，对不存在路径执行自重命名返回 `ENOENT`（`ErrorKind::NotFound`）。
- 影响：仿真文件系统掩盖了对不存在路径自重命名的 `NotFound` 错误，与宿主后端行为不一致。

## 目标
- `MockFs::fs_rename` 仅在源路径存在时允许同路径重命名成功，对不存在路径执行 `fs_rename(p, p)` 返回 `ErrorKind::NotFound`。

## 改法
- 在 `kernel/mock/src/fs/tree.rs:177-188`，将 `if src == dst { return Ok(()); }` 移到 `let src_is_dir = match self.node_map.get(&src) { ... };` 存在性校验之后执行。

## 验收
- 在 `kernel/mock/tests/fs_open.rs`（或 `kernel/mock/tests/driver.rs`）补充回归测试：对不存在路径 `/missing` 调用 `fs_rename("/missing", "/missing")` 返回 `ErrorKind::NotFound`；对已存在文件与目录调用同路径 `fs_rename` 仍返回 `Ok(())` 且内容/元数据不变。
- 执行：
  - `./test.sh -p hio_mock -p hio_fs`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, fs, rename

## 甄别结论

核对成立：`fs_rename` 的 `src == dst` 提前返回在 `node_map` 存在性校验之前。

## 完成情况（2026-12-14）

- 修复：`MockFs::fs_rename`（`kernel/mock/src/fs/tree.rs`）把 `src == dst` 的早退从 `node_map` 存在性校验之前移到之后。现在同路径重命名先查源节点，缺失时返回 `ErrorKind::NotFound`，存在时才走无操作路径；`dst.starts_with(src_prefix)` 的自嵌套校验仍在存在性校验之前，语义不变。
- 回归测试：`kernel/mock/tests/driver.rs` 新增 `fs_rename_same_path_requires_existing_source`：
  - `fs_rename("/missing", "/missing")` 返回 `NotFound`；
  - 已存在文件同路径重命名返回 `Ok(())`，`size` 与内容均为 `keep` 不变；
  - 已存在目录同路径重命名返回 `Ok(())` 且仍是目录。
- 验证：`cargo test -p hio_mock --all-features --test driver fs_rename_same_path` 通过；`cargo test -p hio_fs --all-features` 全通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
