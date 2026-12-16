# 941 负缓存容量上限过大时首次插入即溢出
优先级: P1
批次: R12
前置依赖: 无

## 现象
- `crypto/cert/src/lib.rs:203-208` 的 with_max_neg_cnt 接受任意 usize，`crypto/cert/src/store.rs:204` 原样保存该值。`crypto/cert/src/store.rs:976-993,1034-1039` 对空结果和错误调用 neg_insert。
- `crypto/cert/src/store.rs:333-354` 首次插入负缓存时就以 `self.max_neg_cnt * 2 + 64` 计算队列清理阈值。macOS arm64 本地路径消费者设置 usize::MAX，让 CertLoader 返回 Ok(None)，debug 构建在 store.rs:352 乘法溢出，进程退出码 101。
- 关闭溢出检查时，若设置 `usize::MAX / 2 - 31`，加法回绕得到 0，`crypto/cert/src/store.rs:361-368` 立即移除刚插入的负缓存。同一主机持续回源。

## 目标
- 任意可表示的配置上限都能按原有容量语义工作，清理阈值的计算不发生 panic 或回绕。

## 改法
- 用命名常量表示队列倍率和余量，在 State::new 以 saturating_mul 和 saturating_add 预计算队列清理上限。数学结果超过 usize 时没有可达到该阈值的队列，保留原 max_neg_cnt 作为实际条目数上限，插入只比较预计算值。

## 验收
- 在 crypto/cert/tests/store.rs 用 usize::MAX、usize::MAX / 2 - 31 分别测试。连续解析同一缺失主机两次，加载一次且 neg_cnt 为 1。容量 0 禁用和小容量淘汰继续通过。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_cert`、`cargo +nightly test --release -p hio_cert --test store`。

标签: hio_cert, cache, overflow

## 结论
- 在构造缓存时用饱和乘加预计算负缓存队列清理上限，实际容量不变。测试覆盖乘法溢出、加法溢出和禁用缓存。
- `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过，`./test.sh -p hio_cert` 通过 47 项。`cargo +nightly test --release -p hio_cert --test store` 通过 35 项。
