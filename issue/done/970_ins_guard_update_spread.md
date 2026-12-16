# 970 指令基线更新接受超过离散度上限的样本
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：`tool/insBench.js:848-859`、`tool/insGuard.js:310-325`、`tool/insGuard.js:464-485`、`tool/insGuard.js:531-555`、`tool/insGuard.js:590-599`。
- 证据：单行 insBench 在 `cv_instr > cv_max` 时只输出警告，仍返回完整测量行。insGuard 将其放入 `cur_li`。更新分支先写文件并退出，只有普通比较路径才检查指令离散度。#151、#510 已处理测量失败和显式跳过，本例返回成功且数值齐全。
- 实测：使用 `tool/insGuard.test.js` 的模拟测量脚本和临时基线，设 `INS_FAKE_CV_INSTR=20`，传入 `--cv-max 10 --only mpmc4 --exe /bin/true`。附加 `--update` 时写入 `measured_cv_instr: 20` 并退出 0。相同输入去掉 `--update` 时报告 `spread FAIL` 并退出 1。
- 影响：比较阶段认定无法判断回归的样本可成为以后比较的依据，导致稳定版本误报或实际退化被掩盖。

## 目标
- 任一选中行的指令离散度超过用户设置的上限时，更新失败，已有基线逐字节不变，新基线不创建。

## 改法
- 在采样后将指令离散度判定提到更新与比较分流之前，复用当前比较分支的超限报告并从 `cur_li` 排除该行。更新时将超限行与未测得行一起纳入完整性检查，在合并和写入前退出非零。保留普通比较路径对其余有效行的检查与周期离散度规则。

## 验收
- 在 `tool/insGuard.test.js` 复用模拟脚本，覆盖 `--update --only mpmc4` 与全量更新。有超限行时已有基线逐字节不变，缺失的基线仍不存在，退出码非零。等于上限时可写入。普通比较应继续检查其余有效行，全部被跳过时按 `tool/insGuard.js:722-730` 退出非零。
- 运行 `bun test tool/insGuard.test.js`，再在已录入 Linux 主机用临时基线和匹配的 CPU 配置运行 `bun tool/insGuard.js --baseline "$TMP_BASELINE" --update --only mpmc4 --cpu 20-31`，核对判定与采样值。

标签: benchmark, baseline, gate

## 结论
- 测量结束时统一排除缺失或指令离散度超限的行。更新分支在写入前拒绝存在任一无效行的批次，普通比较继续检查有效行，周期离散度规则不变。
- `bun test tool/insGuard.test.js` 通过 9 项。使用模拟测量覆盖全量及局部更新，验证旧文件逐字节不变、新文件不创建、等于上限可写入、混合与全部跳过的比较。`bun test` 通过 59 项，`bun fmt --check` 通过。Linux 真机采样另验。
