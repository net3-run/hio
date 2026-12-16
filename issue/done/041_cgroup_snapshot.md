# 041 Linux CPU 配额探测重复读取进程的 cgroup 归属

优先级: P2
批次: R4
前置依赖: 无

## 甄别结论
- 成立：`kernel/linux/src/tune.rs` 的 `cgroup_cpu_quota` 先调用 `self_cgroup_rel("")` 查 v2，再调用 `self_cgroup_rel("cpu")` 查 v1。`self_cgroup_rel` 每次都读取并扫描 `/proc/self/cgroup`，匹配后 `to_owned()` 分配。
- 影响成立：纯 v2 且无配额时，遍历完祖先后仍第二次打开同一文件找 v1 条目；混合层级两次读取之间文件内容可能变化。
- 可达性：`cgroup_cpu_quota` 由 `hio/src/rt/builder.rs` 在未强制指定配额时调用。
- 修订：`kernel/linux::tune` 只在 `target_os = "linux"` 下编译，单测只能在 Linux 主机运行；本机验收以交叉编译与代码审查为准。

## 目标
- 每次公开的 `cgroup_cpu_quota()` 调用只读一次进程归属。
- 在同一份内容上确定 v2 与 v1 的相对路径，保留现有祖先遍历顺序与提前返回。
- 公开接口不变，每次调用仍重新探测。

## 改法
- 把读取移到 `cgroup_cpu_quota` 入口，得到一个 `String` 文本。
- 新增私有解析函数，单次遍历文本，分别保存首个 v2 行（控制器列表为空）与首个包含 `cpu` 控制器的 v1 行的借用切片。
- `walk_quota` 接受 `&str` 相对路径，不再拥有 `String`；v2 与 v1 分支复用同一份文本。
- 解析函数保持无分配（除入口一次读取）。

## 验收
- 为解析函数补单测：纯 v1、纯 v2、两种顺序混合、路径含冒号、无 `cpu` 控制器。
- 运行 `bun tool/sliceCheck.js`，并对 `hio_linux` 的 Linux 目标做 `cargo +nightly check --all-targets --all-features --target aarch64-unknown-linux-gnu`。
- 在 Linux 主机上用 `strace -e openat` 跟踪一次 `cgroup_cpu_quota()`，确认只打开一次 `/proc/self/cgroup`，既有祖先链配额测试保持通过。

标签: linux, cgroup, startup
