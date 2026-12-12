# 074: `hio_win` `name_of_wide` 对奇地址 UTF-16LE 切片使用 `align_to::<u16>()` 导致解码错位

优先级: P2
批次: R7
前置依赖: 无

## 结论（HEAD `e265829` 复核）

有效，但影响范围需要修正：当前所有调用点都传入偶地址切片，缺陷是
私有辅助的契约违例与潜伏的正确性问题，而不是现网可触发的文件名损坏。
原题按 P1 处理偏高，本 issue 按 P2 跟踪。

`kernel/win/src/path.rs:142-159` 的 `name_of_wide` 用
`unsafe { byte_li.align_to::<u16>() }` 解码 UTF-16LE：

- 基址为奇地址时，`head` 是 1 字节，`wide` 从 `byte_li[1]` 起按
  `u16` 解释，码元变成 `(b1, b2)`、`(b3, b4)`，整体错位一个字节；
- `head.chunks_exact(2)` 与 `tail.chunks_exact(2)` 都直接丢弃单字节，
  于是 `b0` 与末尾字节一起消失。

函数文档声称"rare unaligned head or trailing odd byte is decoded unit
by unit instead"，实现与契约不符。

## 调用点对齐核查

- `fs_bulk.rs:172`、`:210`：`name_raw` 来自 `FILE_ID_BOTH_DIR_INFO`
  的 `FileName` 字段，记录偏移按 `NextEntryOffset` 四字节对齐，字段
  偏移为偶数；缓冲区来自堆分配，基址至少 8 字节对齐。
- `watch/dir.rs:141`：`FILE_NOTIFY_INFORMATION.FileName` 位于记录内
  偶数偏移，记录之间同样四字节对齐。
- 因此当前调用点都是偶地址，缺陷不会在现有路径上显现；但辅助函数
  的签名接受任意 `&[u8]`，文档也承诺处理未对齐情况，后续调用方或
  缓冲区切分变化就会静默产出错位文件名。

## 修复方案

移除 `align_to`，用安全且无额外分配的 `chunks_exact(2)` 解码：

```rust
pub(crate) fn name_of_wide(byte_li: &[u8]) -> PathOwned {
  let mut out = Vec::with_capacity(byte_li.len());
  let units = byte_li
    .chunks_exact(size_of::<u16>())
    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
  push_wtf8(&mut out, units);
  PathOwned::new(out)
}
```

- 任意对齐都严格正确；x86_64 / aarch64 上 `chunks_exact(2)` 加
  `from_le_bytes` 会被 LLVM 折叠为 16 位加载，没有性能回退。
- 末尾奇数字节仍按现有语义丢弃，与 `align_to` 版本的 tail 行为一致。
- 删除不再需要的 `// SAFETY` 注释；`size_of` 导入保留并继续使用。

## 验收标准

1. 新增 `kernel/win/tests/unit/path.rs`（由 `src/path.rs` 以
   `#[cfg(test)] #[path = "../tests/unit/path.rs"] mod test;` 引入），
   覆盖：
   - `&buf[1..]` 的奇地址 UTF-16LE 切片解码结果与偶地址一致；
   - 普通偶地址切片与末尾奇数字节的行为不变；
   - 代理对与未配对高位代理的 WTF-8 结果与现有 `push_wtf8` 语义一致。
2. `cargo fmt -p hio_win -- --check`、`cargo check` 与 `cargo clippy`
   的 `--target x86_64-pc-windows-msvc --all-features --tests` 通过。
3. 本机为 macOS，Windows 单测只能交叉编译；实机运行待 Windows CI。

## 修复记录

- `kernel/win/src/path.rs`：`name_of_wide` 删除 `align_to::<u16>()` 与相关
  `// SAFETY` 注释，改为 `as_chunks::<{ size_of::<u16>() }>()`（与
  `chunks_exact(size_of::<u16>())` 同义）加 `u16::from_le_bytes` 安全解码；
  任意对齐都严格正确，末尾奇数字节仍按原语义丢弃，`size_of` 导入继续使用。
- 新增 `kernel/win/tests/unit/path.rs`，由 `src/path.rs` 的
  `#[cfg(test)] #[path = "../tests/unit/path.rs"] mod test;` 引入，覆盖奇地址
  子切片、偶地址、末尾奇数字节、代理对与未配对高位代理的 WTF-8 结果。
- 验证：`cargo fmt -p hio_win -- --check`、`cargo check` 与 `cargo clippy
  -- -D warnings` 的 `--target x86_64-pc-windows-msvc --all-features --tests`
  均通过；本机 macOS 只能交叉编译，Windows 实机单测待 CI。
