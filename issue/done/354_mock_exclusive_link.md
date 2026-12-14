# 354 Mock 独占创建会跟随悬空符号链接并创建目标
优先级: P1
批次: R6
前置依赖: 无

## 现象
- `fs/src/opt.rs:67-71,132` 和 `kernel/trait/src/fs.rs:36-37,118-123` 规定 create_new 独占创建。`kernel/posix/src/fs.rs:174-179` 对应 O_CREAT 和 O_EXCL。
- `kernel/mock/src/fs_ext.rs:221-229` 经 `kernel/mock/src/driver/inner.rs:673` 调用 `kernel/mock/src/fs/tree.rs:244-259`，可在根目录创建指向尚不存在的 /target 的 /link。
- 以 write 和 create_new 打开 /link。`kernel/mock/src/driver/fs.rs:46-55` 经 `kernel/mock/src/driver/inner.rs:425` 进入 `kernel/mock/src/fs/file.rs:70-84,88-131`。第 94 行在判断独占条件前把路径换成 /target，只有解析后命中普通文件才判断 create_new。目标不存在便落入创建分支并成功返回。
- 原目录项已经占用，Mock 却报告独占创建成功，还新建了另一个文件。现有 `fs/tests/file.rs:305-330` 只覆盖已有普通文件。

## 目标
- create_new 遇到已占用的最终路径即返回 AlreadyExists，不跟随末段链接，不改变链接目标。

## 改法
- 在 MockFs::file_open 的路径规范化后分流。独占创建直接检查原路径的 node_map 条目，已存在立即返回 AlreadyExists。缺失时进入现有创建逻辑。只有非独占打开执行 follow_link，移除普通文件分支里过晚的独占判断。

## 验收
- 在 Mock 下建立 /link 指向不存在的 /target。对 /link 独占创建必须返回 AlreadyExists，确认链接未变、目标不存在。普通 create 仍可通过该链接创建目标，随后独占打开 /link 仍失败。保留普通文件重复独占创建测试。
- 执行 `./test.sh -p hio_mock -p hio_fs` 和 `bun tool/miriTest.js -p hio_mock -p hio_fs`。

标签: mock, fs, symlink

## 甄别结论（2026-12-14）

- 成立：`file_open` 在判断 `create_new` 之前先 `follow_link`。悬空链接 `/link -> /target` 被解析成 `/target`，`node_map` 未命中便进入创建分支，于是独占创建成功并新建目标，而原目录项 `/link` 仍占用该名字；POSIX `O_CREAT|O_EXCL` 应返回 `AlreadyExists`。
- 目标与改法采纳：独占创建在 `normalize` 后直接检查原路径条目，存在即返回 `AlreadyExists`；缺失时进入创建分支。只有非独占打开才 `follow_link`，并移除普通文件分支里过晚的独占判断。
- 与 #351–#353 同属 mock，合并一个 lane。

## 完成情况（2026-12-14）

- 实现：`create_new` 在 `normalize` 后直接检查原路径条目，已存在（含悬空链接）返回 `AlreadyExists`；仅非独占打开才 `follow_link`。
- 验证：`fs_open.rs` 覆盖悬空链接独占创建失败、普通 create 可创建目标、随后独占打开仍失败。
