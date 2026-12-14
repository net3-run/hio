# 826 AArch64 原子审计遗漏 LSE 写入别名
优先级: P1
批次: R0
前置依赖: 无

## 现象
- 位置：`tool/lib/build/disasm.js:16-19`、`tool/lib/build/disasm.js:56-63`、`tool/lib/build/disasm.js:81-84`、`tool/lib/build/disasm.js:141-151`、`tool/auditAtomic.js:204-211`。
- 证据：macOS arm64 上用 `clang -arch arm64 -x assembler -c` 汇编含 `stadd x8, [x0]`、`stsetl w8, [x0]` 的普通符号 `_hot_example`。仓库的 `disasmRun` 调用 llvm-objdump，原样输出这两个助记符。调用 `atomicScan(blockParse(text), ['hot_example'], 'aarch64', 2)` 访问了该符号，但命中与缺失列表均为空。
- 影响：LSE 原子读改写丢弃旧值时可用写入别名。当前只匹配对应的 `ldadd`、`ldset` 等形式，直接出现在热点内部的原子指令也能通过审计。此例不涉及函数调用或豁免。

## 目标
- 对同一 LSE 操作的返回旧值形式和丢弃旧值形式采用相同判定。

## 改法
- 在 `ARM_ATOMIC` 中为 `add/clr/eor/set/smax/smin/umax/umin` 的 `st` 形式补充精确匹配，覆盖可选的 release 后缀 `l` 与宽度后缀 `b/h`，保留助记符边界。

## 验收
- 在 `tool/lib/build/disasm.test.js` 输入真实格式的反汇编，覆盖上述两条指令及字节、半字写入别名，断言逐条命中。普通 `str`、`stp`、`sturb` 不得误报。
- 运行 `bun test tool/lib/build/disasm.test.js` 和 `bun tool/auditAtomic.js`，检查默认目标的审计结果。

标签: audit, aarch64, lse

## 结论
- `ARM_ATOMIC` 补齐丢弃旧值的 LSE 写入别名，限制可选的 release 与字宽后缀。
- `bun test tool/lib/build/disasm.test.js` 通过全部回归。用 `clang -arch arm64` 汇编，再经 `disasmRun` 和 `atomicScan` 实测，八类写入别名逐条命中，`str`、`stp`、`sturb` 均未误报。默认目标审计随总门禁执行。
