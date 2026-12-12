# 116: `hio_srv` 主 accept 循环未复用 `hio_net::retry_accept`，瞬态 accept 错误直接终止整个 HTTP 服务

优先级: P1
批次: R11
前置依赖: 无

## 现象

`http/srv/src/server.rs:386`（`Server::serve_shared`，函数起于 294，循环起于 347）在
`listener.accept()` 返回任意错误时直接中断整个服务器：

```rust
        Either::Left(Err(err)) => break Err(err),
        Either::Right(()) => break Ok(()),
```

上层驱动（`kernel/{uring,epoll,kqueue,iocp,mock}`）把内核 accept 队列的瞬态错误原样冒泡：
握手后客户端在 `accept()` 取出前发 RST 的 `ECONNABORTED`/`ECONNRESET`、`EINTR`、
`EAGAIN`/`WouldBlock`，以及高并发下短暂的 `EMFILE`/`ENFILE`/`ENOBUFS`/`ENOMEM`。

对照实现：`network/net/src/serve.rs:28`（`hio_net::retry_accept`）统一吸收不破坏 listener
的瞬态错误，FD/内存紧张时退避 10ms；仅当错误指向监听句柄本身（含已关闭）才返回 `Err`。
`network/net/src/serve.rs:52`（`accept_retry`）与 `network/tcp/src/listener.rs:269`
（`serve_dispatch`）已复用该逻辑，`TcpListener::serve/serve_with/serve_concurrent` 经
`accept_retry` 间接复用，唯独 `Server::serve_shared` 遗漏。

影响：外部客户端可在 SYN-ACK 后发 RST 远程触发停服；进程短暂触及 `RLIMIT_NOFILE`
时也会永久退出而非退避等待既有连接释放 FD。

## 改法

在 `serve_shared` 的 accept 错误分支内直接复用 `hio_net::retry_accept`，并与既有的
`shutdown` latch 做 `select`，使 10ms 退避期间到达的停机信号立即生效：

```rust
        Either::Left(Err(err)) => {
          match select(hio_net::retry_accept(err), shutdown.as_mut()).await {
            Either::Left(Ok(())) => continue,
            Either::Left(Err(err)) => break Err(err),
            Either::Right(()) => break Ok(()),
          }
        }
```

srv 内不新增第二套错误分类策略；错误路径无堆分配、无额外原子指令。

## 验收

`hio_mock` 增加 `MockDriver::inject_accept_err`（仅由 accept 路径消费，不改动 listener），
`http/srv/tests/accept_retry.rs` 覆盖：

- 注入 `ErrorKind::ConnectionAborted` 后循环继续，后续连接正常返回 200。
- 注入 `ErrorKind::PermissionDenied` 后 `serve` 立即返回该错误。
- 注入 `ErrorKind::OutOfMemory` 触发退避，期间的停机信号立即结束循环并返回 `Ok`。

命令（导出 `CARGO_TARGET_DIR=/Users/z/rs/io/hio/target CARGO_INCREMENTAL=0`）：

- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings`
- `./test.sh -p hio_srv`

通过标准：两条命令退出码 0，`hio_srv` 全量用例通过。

标签: srv, accept, availability, retry

## 结论（集成合入）

- 结论: VALID
- 提交: 0753e84（cherry-pick 自 baf4ae1，保留 -x 来源；基线 17d1b4e）
- 门禁结果:
  - `cargo +nightly clippy -p hio_srv -p hio_mock --tests --all-targets --all-features -- -D warnings`：通过（exit 0）
  - `./test.sh -p hio_srv -p hio_mock`：通过（180 passed, 0 skipped）
- 验证要点: `Server::serve_shared` 的 accept 错误分支复用 `hio_net::retry_accept`，并与 `shutdown` latch 做 `select`；`hio_mock` 新增 `inject_accept_err`，`http/srv/tests/accept_retry.rs` 覆盖瞬态继续、致命冒泡、退避期间停机即时返回三种情形。实现与改动说明一致，未另行引入错误分类策略。
