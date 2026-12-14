# 372 清理 hio_buf 中 exact_loop 不可达分支与 sys.rs 过时 bytes 特性注释

优先级: P3
批次: R1
前置依赖: 无

## 现象
- 位置：
  - `kernel/buf/src/comb.rs:219-242`（`exact_loop`）
  - `kernel/buf/src/sys.rs:3`
- 证据：
  - `kernel/buf/src/comb.rs:219-226` 的 `loop` 已过滤所有 `ErrorKind::Interrupted` 并在非 `Interrupted` 时才 `break (res, 0usize)`；紧随其后的 `match res` 第 240 行仍保留 `Err(err) if err.kind() == ErrorKind::Interrupted => {}` 不可达分支。
  - `kernel/buf/src/sys.rs:3` 注释写为 `Every #[cfg] in the crate outside the optional bytes feature lives in this module, so the rest of the source stays platform neutral.`，而 `kernel/buf/Cargo.toml` 已无 `bytes` 特性，且 `error.rs`、`aligned.rs` 等文件也存在平台无关的 `#[cfg(feature = "std")]` 与位宽门控。
- 影响：存在死分支与已失效特性名的过时注释，干扰代码与切片审查判断。

## 目标
- 删去 `exact_loop` 的不可达 `Interrupted` 分支并将 `sys.rs` 模块注释校准为当前实际门控边界。

## 改法
- 在 `kernel/buf/src/comb.rs` 删去第 240 行 `Err(err) if err.kind() == ErrorKind::Interrupted => {}` 分支（并顺带简化第 219 行循环直接产出的 `pos` 绑定）。
- 在 `kernel/buf/src/sys.rs:3` 更新模块注释，删去不存在的 `bytes` 特性描述，准确说明本模块仅收拢 OS 平台系统调用的 `#[cfg]`。

## 验收
- 确认 `kernel/buf/src/` 中不再出现 `bytes` 特性引用且 `exact_loop` 无不可达 `Interrupted` 分支。
- 执行：
  - `./test.sh -p hio_buf`
  - `bun tool/miriTest.js -p hio_buf`
  - `bun tool/sliceCheck.js`

标签: buf, cleanup, doc

## 甄别结论（2026-12-14）

- 成立：`exact_loop` 首个 `match res` 的 `Err(Interrupted) => {}` 分支不可达（循环已过滤）；`kernel/buf/src/sys.rs` 模块注释仍提已删除的 `bytes` 特性。
- 目标与改法采纳：删除不可达分支并简化 `pos` 绑定；注释改为“本模块收拢 OS 平台系统调用的 `#[cfg]`”。
- 与 #371 同属 `hio_buf`，合并一个 lane。

## 完成情况（2026-12-14）

- 实现：删除 `exact_loop` 不可达的 `Err(Interrupted)` 分支并简化 `pos` 绑定；`sys.rs` 注释去掉 `bytes` 特性，改为说明只收拢 OS 系统调用 `#[cfg]`。
- 验证：`hio_buf` 测试与 clippy 通过，`cargo fmt --check` 通过。
