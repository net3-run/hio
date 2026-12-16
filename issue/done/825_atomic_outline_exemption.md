# 825 AArch64 原子审计放过热点直接调用的原子辅助函数
优先级: P1
批次: R0
前置依赖: 无

## 现象
- 位置：`tool/lib/build/disasm.js:99-103`、`tool/lib/build/disasm.js:133-164`、`tool/auditAtomic.js:51-54`、`tool/auditAtomic.js:204-211`。
- 证据：在 macOS arm64 用 `rustc -O --target aarch64-unknown-linux-musl` 编译两个热点，分别对传入的 `&AtomicU64` 调用 `fetch_add(1, Relaxed)` 和 `fetch_or(1, Release)`。用 rust-lld 链接目标的 compiler_builtins 后，实际反汇编中有 `bl … <__aarch64_ldadd8_relax>` 和 `bl … <__aarch64_ldset8_rel>`。前者含 `ldadd` 和 `ldxr`、`stxr`。将该 ELF 的 `disasmRun` 输出送入 `blockParse` 和深度 2 的 `atomicScan`，两个热点和两个辅助函数均被访问，`hit_li`、`missing_li` 却均为空。
- 影响：`RUNTIME_ATOMIC_RE` 按被调符号全局豁免。即使没有经过获准豁免的外部析构代码，默认 Linux arm64 目标也会把这些真实原子操作判为通过。

## 目标
- 普通热点可达的原子辅助函数必须被报告，同一函数也被豁免代码调用时结果不受遍历顺序影响。

## 改法
- 将原子辅助函数的豁免从指令检查移到调用边筛选。仅在当前调用者属于已批准的外部豁免代码且目标命中 `RUNTIME_ATOMIC_RE` 时跳过此边，不把目标写入已访问表。其余调用按现有深度规则进入函数并检查其指令。

## 验收
- 在 `tool/lib/build/disasm.test.js` 用上述反汇编覆盖普通热点直调、仅豁免析构调用、两者共用同一辅助函数且交换根顺序。普通路径都须报告原子指令，仅豁免路径不报。
- 运行 `bun test tool/lib/build/disasm.test.js` 与 `bun tool/auditAtomic.js`，核对真实默认目标报告，逐一确认新增命中来源。

标签: audit, aarch64, atomic

## 结论
- 将运行时原子辅助函数的豁免限制在已获豁免调用者的出边。按调用者判断一次，扫描指令时同时记录命中和直接调用，同一函数仍能通过普通路径接受检查。
- `bun test tool/lib/build/disasm.test.js` 通过普通调用、仅豁免调用及共享目标交换根顺序的回归。用 `rustc -O --target aarch64-unknown-linux-musl` 和 `rust-lld` 生成 ELF，经 `disasmRun` 和 `atomicScan` 实测 `__aarch64_ldadd8_relax`、`__aarch64_ldset8_rel` 均报告原子指令。默认目标审计随总门禁执行。
