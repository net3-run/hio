# 052 macOS 仅订阅重命名时漏掉目录内条目改名

优先级: P1
批次: R5
前置依赖: 051
同文件: 与 051 共用 `kernel/mac/src/watch.rs`，由同一代理顺序完成

## 甄别结论
- 成立：`kernel/mac/src/watch.rs` 的 `filter_to_vnode_flag` 只在 `contains_rename()` 时订阅 `NOTE_RENAME`。XNU 对“被监视 vnode 自身改名”发 `NOTE_RENAME`，对“目录内条目改名”发目录的 `NOTE_WRITE`，因此只订阅 RENAME 的目录监听收不到条目改名。
- 成立：原文的本机实验结果（同时注册 `NOTE_WRITE | NOTE_RENAME`，目录内文件改名只返回 `0x02`）与 XNU 语义一致。
- 更正：`push_flag_event` 末尾已有兜底分支，任何未匹配的 flag 都会产生一次空名称的 `Write` 事件，所以问题不是“完全无事件”，而是内核根本没订阅 `NOTE_WRITE`，且即使到达也会被归类为 `Write` 而不是 `RenameTo`。
- 影响成立：`kernel/mac/tests/watch.rs` 的改名用例使用 `ALL`，无法检出单一过滤器缺失。

## 目标
- 只设置 `WatchFilter::RENAME` 时，同目录内条目改名可唤醒等待者并产生空名称的 `RenameTo` 重扫提示。
- 同批同时到达的 `NOTE_WRITE` 与 `NOTE_RENAME` 只提示一次。
- 其他过滤器的处理与兜底行为不变。

## 改法
- `filter_to_vnode_flag` 在 `contains_rename()` 时同时订阅 `NOTE_WRITE | NOTE_RENAME`。
- `push_flag_event` 的 `NOTE_WRITE | NOTE_EXTEND` 分支：仅当未请求 write/create/remove 且请求了 rename 时，产生一次空名称的 `RenameTo`；同批已有 `NOTE_RENAME` 时不重复。
- 保留末尾兜底分支与其他过滤器的优先级。

## 验收
- 在 macOS 先创建文件，再只订阅 `RENAME`，将文件改名，在有界等待内收到空名称的 `RenameTo`。
- 补测 `NOTE_WRITE` 与 `NOTE_RENAME` 合并到达不重复通知。
- 保留 `WatchFilter::ALL` 的既有用例与 051 的并发取消用例。
- 运行 `./test.sh -p hio_mac` 与 `bun tool/sliceCheck.js`。

标签: macos, watch, rename
