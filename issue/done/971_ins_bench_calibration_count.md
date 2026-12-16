# 971 指令基准漏计校准前序批次的工作量
优先级: P1
批次: R15
前置依赖: 无

## 现象
- `tool/insBench.js:370–401` 使用 perf stat 计入整个进程，`bench/suite/src/report.rs:287–309` 校准时从 1 开始按耗时放大，每轮至少翻倍，直到耗时达标或达到上限。`tool/insBench.js:77–81,334–350` 只按最后一批的 iter 计算校准工作，漏掉前序各轮。
- 例如校准依次运行 1、500000、1000000 次，再运行 15 个样本，若无重试且尾部探测批次很小，旧算法少算 500001 次，指令数每单位高估约 3.125%，已超过默认 3% 漂移带。同一轮低离散度无法消除该偏差。
- n1 初测中部分行超出指令漂移带，包括不使用 SleepGate 的单线程 queue/mpmc_seg_round。该计数问题可独立验证，不据此将所有偏移归因于校准。

## 目标
- 新报告提供所有校准轮次的实际迭代总数，整进程计数的分母包括预热、全部校准、采样及重试和尾部探测。

## 改法
- 在 measure_inner 校准循环累计实际迭代数，序列化为 cal_iter。insBench 读取该值，旧报告缺失字段时沿用原估计。保留基线格式，不改已录入主机的阈值或计数值。

## 验收
- 用实际测量记录每次运行的迭代数，核对新字段等于全部校准之和。用 Bun 测试多轮校准、重试、单批与旧报告兼容。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_bench`、`bun test`、`bun fmt --check`。在 Linux 主机复测相同场景的 `bun tool/insGuard.js`。

标签: benchmark, perf, calibration

## 结论
- 在每轮校准计时结束后累加实际迭代数，报告新增 cal_iter。单位工作量计入预热、所有校准轮、采样含重试、尾部探测。旧报告没有该字段时保留原有估计。
- `cargo +nightly fmt --all -- --check`、hio_bench 定向 clippy、`./test.sh -p hio_bench` 14 项、工具工作树 Bun 测试 56 项与格式检查通过。主仓合入后重跑工具测试，Linux 同机对照另随总门禁复测。
