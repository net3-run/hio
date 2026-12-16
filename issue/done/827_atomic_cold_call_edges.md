# 827 原子审计误报标准库线程析构注册和 rustls 错误析构的冷调用
优先级: P1
批次: R0
前置依赖: 无

## 现象
- `tool/lib/build/disasm.js:85-98,142-157` 仅识别析构注册器与部分符号顺序。`hio/benches/audit_atomic.rs:27-32,57-66` 记载的一次性注册和错误析构会被编译器拆成独立被调函数。
- 78413d9 旧扫描器与本轮扫描器检查同一组发布产物均在 x86_64 musl 命中标准库线程析构注册器调用 LazyKey::lazy_init 的 lock，Darwin ARM64 命中 rustls 错误析构转入带 rustls 后缀的 Arc::drop_slow 的 ldaddl。ARM64 musl 无命中。独立构建基线也复现了 x86_64 命中。

## 目标
- 区分这两条已记录的冷调用和真正由热路径触发的原子指令。

## 改法
- 仅在已核实的调用方到对应目标的调用边应用豁免。避免全局跳过相同的被调用符号，保留同一目标经其他路径到达时的检查。同步审计说明。

## 验收
- 为两类实际符号建立正反例，同一目标从普通热路径调用时仍须报告。运行 `bun test tool/lib/build/disasm.test.js` 和 `bun tool/auditAtomic.js`，三个默认目标均无误报或缺失。

标签: audit, atomic, tooling

## 结论
- 仅识别标准库析构注册到首次建键、rustls 错误析构到对应 Arc 释放两条边。普通调用仍检查同一目标，基准注释同步说明。
- `bun test tool/lib/build/disasm.test.js` 新回归先失败，修复后 6 项、25 个断言通过。对三个目标和两份 78413d9 独立基线产物用 llvm-objdump 重放，五份均无误报或缺失。全量原子审计随主仓门禁另行复跑。
