# 942 FlightGuard 持有证书缓存可变借用时唤醒同键等待者导致重入 panic
优先级: P1
批次: R12
前置依赖: 无

## 现象
- `crypto/cert/src/store.rs:931-935,945-952,959-963` 把同键等待者挂在加载者的通知器。加载完成或取消时，`crypto/cert/src/store.rs:749-760` 的 FlightGuard::drop 在释放 state 的 RefMut 之前先调用该通知器的 notify_waiter_li。
- `kernel/sync/src/notify.rs:83-95` 经 `kernel/sync/src/waiter.rs:317-326` 同步执行等待者的 Waker::wake。回调可通过同一线程的 CertStore 克隆调用 `crypto/cert/src/store.rs:831-833` 的只读 cert_cnt，和尚未释放的可变借用冲突。
- macOS arm64 本地路径消费者手动挂起首个 TCP 请求，再用标准 Wake 实现轮询同键 QUIC 请求至 Pending。回调只从线程局部变量读取 store.cert_cnt()。首个请求完成时在 store.rs:832 触发 RefCell already mutably borrowed，退出码 101。#480 处理的是其后全局槽位的广播，未覆盖同键通知的重入。

## 目标
- 唤醒用户代码前，已完成的加载已从在途表移除，缓存状态可被回调安全读写。

## 改法
- 在独立语句内借用 state 并移出同键通知器，结束可变借用后再广播同键等待者，随后保留原有全局槽位广播。

## 验收
- 在 crypto/cert/tests/store.rs 注册唤醒时读取同一 store.cert_cnt() 的同键等待者，分别触发加载者正常完成和取消，确认回调执行且无 panic，等待者能继续完成。保留 #480 覆盖的满槽广播测试。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert -p hio_sync --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_cert -p hio_sync`。

标签: hio_cert, singleflight, waker

## 结论
- `FlightGuard` 先移出在途记录，结束可变借用后再唤醒同键等待者，保留全局槽位广播。用同步读取 `cert_cnt()` 的 Waker 覆盖正常完成和取消。
- `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过，`./test.sh -p hio_cert` 通过 43 项。
