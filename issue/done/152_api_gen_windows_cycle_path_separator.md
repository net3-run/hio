# 152: `hio_api_gen` 模块循环诊断在 Windows 使用反斜杠路径，跨平台测试失配

优先级: P2
批次: R11
前置依赖: 无

## 结论（Windows 实机 `f0d3476` 复现）

有效。Windows 全量 `cargo nextest run --all-features` 在
`hio_api_gen::scan module_file_cycle_is_rejected` 失败，错误文本为：

```text
\\?\C:\...\src\api\mod.rs:2: module `again` resolves to `\\?\...\src\api\mod.rs`, ...
```

测试断言 `text.contains("api/mod.rs:2:")`，而 `GenErr::at` 直接使用
`Path::display()`，在 Windows 上输出 `\`。循环错误内嵌的目标路径同样来自
`file.display()`。Linux 上路径本就用 `/`，因此该用例只在 Windows 失败。

## 触发条件

Windows 上运行 `hio_api_gen` 的 `module_file_cycle_is_rejected`，或运行会
命中该用例的全量测试。

## 影响

Windows 全量测试在第 180/2357 条提前中止，剩余 2177 条未执行；诊断文本与
生成代码、文档中统一使用的 `/` 不一致，跨平台测试无法共用同一断言。

## 修复方案

- `api/gen/src/err.rs` 新增 `path_text(&Path) -> String`：Windows 下把
  `\` 替换为 `/`，其他平台原样返回；`GenErr::at` 用它渲染位置前缀。
- `api/gen/src/scan/mod.rs` 的模块循环错误内嵌路径改用 `path_text`。
- 不改 `Path` 的解析与比较逻辑，仅统一人类可读诊断。

## 验收标准

- Windows 实机 `cargo nextest run -p hio_api_gen module_file_cycle_is_rejected`
  通过。
- macOS `./test.sh -p hio_api_gen` 通过。
- Windows 全量 `--no-fail-fast` 不再因该用例失败。

## 开发记录

- 2026-12-12：新增 `path_text` 并接入 `GenErr::at` 与循环诊断；macOS 与
  Windows 的聚焦用例均通过。

## 修复记录

- `api/gen/src/err.rs`：新增 `path_text`，Windows 下把 `\` 统一为 `/`；
  `GenErr::at` 的位置前缀改用它。
- `api/gen/src/scan/mod.rs`：模块循环错误内嵌的目标路径改用 `path_text`。
- 验证：macOS `hio_api_gen::scan module_file_cycle_is_rejected` 通过；
  Windows 实机同一用例通过；`hio_api_gen` 的 clippy `-D warnings` 通过。
- winyx 全量 `--no-fail-fast` 为 2361 passed、11 skipped，该用例不再失败。
