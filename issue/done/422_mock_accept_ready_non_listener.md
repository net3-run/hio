# 422 MockNet::accept_ready 对未监听套接字返回 false 导致 accept 永久挂起

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/net/stream.rs:133-141`（`MockNet::accept_ready`）
  - `kernel/mock/src/net/stream.rs:144-157`（`MockNet::accept`）
  - `kernel/mock/src/driver/inner.rs:305-321`（`MockInner::is_op_ready`）
- 证据：
  - `MockInner::is_op_ready`（`inner.rs:310`）仅在 `self.net.accept_ready(*ep_id)` 为 `true` 时才调度 `exec_op` 执行 `self.net.accept(*ep_id)`。
  - `MockNet::accept`（`stream.rs:155-157`）显式校验 `if !listener { return Err(err(io::ErrorKind::InvalidInput, TXT_NOT_LISTENER)); }`，但 `accept_ready`（`stream.rs:140`）返回 `end.listener && end.accept_sq.iter().any(|id| self.ep_map.contains_key(id))`。
  - 当套接字为流套接字但尚未调用 `listen`（`!end.listener`）时，`accept_ready` 返回 `false`，与同文件第 134–139 行（已关闭端点与非流套接字均返回 `true` 以便立即暴露错误）及 `kernel/mock/src/net/udp.rs:171-178`（`udp_recv_connected_ready` 对未连接端点返回 `true` 以避免永久挂起）不一致。
- 影响：对未处于监听状态的 TCP/UDS 套接字调用 `tcp_accept_unbound` 或 `uds_accept_unbound` 时，操作永远无法完成并无限挂起，`MockNet::accept` 中的 `TXT_NOT_LISTENER` 错误路径不可达。

## 目标
- 未调用 `listen` 的流套接字在模拟 `accept` 时立即被调度并返回 `ErrorKind::InvalidInput`，不再无限挂起。

## 改法
- 在 `kernel/mock/src/net/stream.rs:140` 将 `MockNet::accept_ready` 的末行改为：
  ```rust
  !end.listener || end.accept_sq.iter().any(|id| self.ep_map.contains_key(id))
  ```

## 验收
- 在 `kernel/mock/tests/driver.rs` 补充对未监听的 TCP 与 UDS 流套接字调用 `tcp_accept_unbound` / `uds_accept_unbound` 的测试，断言驱动一次 `tick()` 后立即完成并返回 `InvalidInput`。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, net, accept

## 甄别结论

核对成立：`accept_ready` 对 `!listener` 返回 false，`TXT_NOT_LISTENER` 路径不可达。

## 完成情况

- `kernel/mock/src/net/stream.rs::MockNet::accept_ready` 末行改为 `!end.listener || end.accept_sq.iter().any(...)`，未 `listen` 的流套接字立即被调度，使 `accept` 的 `TXT_NOT_LISTENER` 路径可达并返回 `InvalidInput`，不再无限挂起；函数与方法注释同步说明该语义。
- `kernel/mock/tests/driver.rs` 新增 `accept_without_listen_reports_invalid_input`：绑定但未监听的 TCP 与 UDS 流套接字调用 `tcp_accept_unbound` / `uds_accept_unbound` 均在驱动推进后立即以 `InvalidInput` 完成。
- 文档补充：`kernel/mock/i18n/en/README.md` 与 `i18n/zh/README.md` 记录该错误语义。
- 验证：`cargo test -p hio_mock --all-features` 全部通过；`cargo +nightly clippy -p hio_mock --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警。
