# 134 `hio_api_gen` 子模块语法错误重复拼接父模块位置且诊断路径未归一化

优先级: P2
批次: R13
前置依赖: 无

## 甄别结论

有效。`syn::parse_file` 的 `Display` 不带文件名，`collect_file_body` 手工拼
`file:line` 是必要的；但该错误保持 `located = false`，子模块通过
`collect_item` 的 `mod child;` 分支返回时会被外层 `locate` 再拼一次父模块位置。
路径方面，`#152` 只把 `GenErr::at` 与循环模块诊断切到 `path_text`，仍有 18 处
`display()` 直接进入错误文本；原 issue 的行号与数量基本准确。

## 现象
- 位置：`api/gen/src/scan/mod.rs:86,93-94,172,201-203,324-326`、
  `api/gen/src/scan/file.rs:83,101,154-155`、
  `api/gen/src/rustgen.rs:109-110,115,287,290`、
  `api/gen/src/util.rs:191,193,196`
- 证据：
  - `api/gen/src/scan/mod.rs:201-203` 在 `syn::parse_file` 失败时构造
    `GenErr::new(format!("{}:{}: {e}", file.display(), e.span().start().line))`，
    `located` 为 `false`。
  - `api/gen/src/scan/mod.rs:324-326` 在 `mod child;` 加载子文件失败时执行
    `.map_err(|e| locate(e, file, span_line(m.ident.span())))`；由于子文件语法
    错误未标记 `located`，`locate` 会把父模块位置再次前置，得到
    `src/api/mod.rs:3: src/api/broken.rs:1: ...`。
  - `GenErr::at`（`api/gen/src/err.rs:47-53`）使用 `path_text`，而上述 18 处
    仍使用 `Path::display()`；Windows 上会输出 `\` 与 `\\?\`，与 `#152` 已统一
    的格式不一致。
- 影响：子模块语法错误的第一个位置指向父模块，真正出错的子文件位置被挤到第二
  段；Windows 用户看到的路径分隔符与 `GenErr::at` 诊断不一致，按路径搜索困难。

## 目标
- 子模块语法错误只出现一次 `子文件:行号:`，不再叠加父模块位置。
- `hio_api_gen` 全部错误文本中的路径统一使用 `/`，与 `GenErr::at` 一致。

## 改法
- `api/gen/src/err.rs` 新增：
  - `pub fn path(path: &Path, msg: impl Display) -> Self`：内部
    `msg: format!("{}: {msg}", path_text(path))`，保持 `located = false`，用于
    文件读写、清单解析、目录扫描等没有行号的诊断。
  - 不改 `GenErr::at` / `locate` 的既有语义。
- `api/gen/src/scan/mod.rs`：
  - 201-203 行的 `syn::parse_file` 错误改为
    `GenErr::at(e, file, e.span().start().line)`，让 `located = true`，外层
    `locate` 不再拼接父模块位置。
  - 86、172 行的 `GenErr::new(format!("{}: {e}", ...display()))` 改用
    `GenErr::path(...)`；93-94 行的双路径消息改为
    `GenErr::path(api_dir, format!("is not inside the package source directory {}", path_text(src_root)))`。
- `api/gen/src/scan/file.rs`：83、101、154、155 行改用 `GenErr::path`。
- `api/gen/src/rustgen.rs`：109-110、115、287、290 行改用 `GenErr::path`；多路径
  消息保留 `format!` 但每个路径都走 `path_text`。
- `api/gen/src/util.rs`：191、193、196 行改用 `GenErr::path`。
- 测试：
  - 在 `api/gen/tests/scan.rs` 新增 `child_syntax_error_is_located_once`：
    写入 `src/api/mod.rs` 的 `pub mod broken;` 与
    `src/api/broken.rs` 的非法语法，断言错误文本包含 `broken.rs:1:`，且不包含
    `mod.rs:`；同时断言文本不含 `\\`（Windows 上也成立）。
  - 保留 `modcycle` 与 `#152` 的既有路径测试，确认 `GenErr::at` 的格式未变。

## 验收
- `cargo +nightly clippy -p hio_api_gen --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_api_gen`
- 新增单测通过：父模块 `mod broken;` 指向含语法错误的 `broken.rs` 时，报错只出现
  一次 `broken.rs:<line>:`，不含父模块 `mod.rs:<line>:`，路径分隔符为 `/`。
- `rg -n "\.display\(\)" api/gen/src` 的结果只剩 `err.rs` 的 `path_text` 内部
  实现，错误构造不再直接使用 `Path::display`。

标签: bug, api_gen, diagnostics, windows

## 结论

已在 `fc3a280` 实现并验证：子模块语法错误经 `GenErr::at` 只定位一次；18 处
`Path::display()` 错误构造改为 `GenErr::path` / `path_text`；新增
`child_syntax_error_is_located_once`。`./test.sh -p hio_api_gen` 86 通过。
