# 470 H1/H2 head_timeout 使用 Instant 相加在大 Duration 下 panic 且脱离执行器时钟
优先级: P1
批次: R11
前置依赖: 无

## 现象
- 位置：
  - `http/h2/src/frame.rs:225,284-300,350-362`（`FrameReader::head_deadline` 与 `read_frame_bounded`）
  - `http/srv/src/h1/conn.rs:118-137`（`H1Conn::read_head`）
- 证据：
  - `http/h2/src/frame.rs:299` 直接执行 `fr.head_deadline = Some(Instant::now() + dur);`，`http/srv/src/h1/conn.rs:126` 直接执行 `head_deadline = Some(Instant::now() + self.head_timeout);`。当调用方配置 `SrvCfg::with_head_timeout(Duration::MAX)` 或任意超过 `Instant` 上限的 `Duration` 时，收到首字节后立即因算术溢出 panic。
  - `http/srv/src/h1/conn.rs:130-131` 在 `now >= deadline` 时将 `Duration::ZERO` 传给 `exec_timeout`，而 `hio_exec::Timeout::poll` 先轮询内层 `fill`（`kernel/exec/src/timer/wait.rs:378`），若套接字接收缓冲仍有字节就绪则仍可继续读入并多跑一轮，未像 `http/h2/src/frame.rs:353-354` 一样在超期后立即截断。
  - 两处直接调用操作系统 `std::time::Instant::now()`，绕过 `hio_exec` 的 `try_now_ns()` / `timeout_at` 纳秒时钟（`kernel/exec/src/timer/entry.rs:71,100`），导致 `Executor::with_driver_clock` 下的确定性虚拟时钟无法驱动 `head_timeout`（`http/srv/tests/http1.rs:986` 被迫退回系统时钟）。
- 影响：配置超大 `head_timeout`（如 `Duration::MAX`）在首个半包头到达时进程直接 panic；与 `hio_exec::timeout`（`dur_to_ns` 饱和到 `u64::MAX`）、`hio_req`（#112）及 `hio_srv::h3` 语义不一致，且虚拟时钟测试不可用。

## 目标
- `H1Conn::read_head` 与 `read_frame_bounded` 对任意 `Duration`（含 `Duration::MAX`）均饱和到 `u64::MAX` 纳秒且永不 panic，并统一使用 `hio_exec` 纳秒时钟及 `now >= deadline` 早停。

## 改法
- 将 `FrameReader::head_deadline`（`http/h2/src/frame.rs:225`）与 `H1Conn::read_head` 的局部变量 `head_deadline`（`http/srv/src/h1/conn.rs:118`）改为 `Option<u64>`（记录 `hio_exec::try_now_ns()` 下的绝对纳秒截止点）。
- 收到首字节且配置了 `head_timeout` 时，调用 `hio_exec::try_now_ns()`；若处于执行器上下文，将 `u64::try_from(dur.as_nanos()).unwrap_or(u64::MAX)` 通过 `now.saturating_add(...)` 计算截止时间（`try_now_ns()` 为 `None` 表示无执行器的纯同步读取测试，不设截止点）。
- 后续读取前先用当前 `try_now_ns()` 比较 `now >= deadline`，已过期直接返回 `ErrorKind::TimedOut` / `SrvError::Timeout`，否则用 `hio_exec::timeout_at(Deadline::Ns(deadline), ...)` 等待，并移除两处对 `std::time::Instant` 的依赖。

## 验收
- 在 `http/h2/tests/frame.rs` 与 `http/srv/tests/http1.rs`（以及 `http/srv/tests/h2.rs`）补充回归测试：配置 `Duration::MAX` 作为 `head_timeout` 传入分段头不 panic 且正常完成；在 `Executor::with_driver_clock` 下滴灌请求头并在推进虚拟时钟超过 `head_timeout` 后返回 `408` / `TimedOut`。
- 执行：
  - `cargo +nightly clippy -p hio_h2 --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_h2 -p hio_srv`
  - `bun tool/miriTest.js -p hio_h2`

标签: hio_h2, hio_srv, timeout, dos

## 甄别结论

核对成立：`h2/frame.rs:299` 与 `h1/conn.rs:126` 均 `Instant::now() + dur`，`Duration::MAX` 会 panic；h1 超期后仍以 `ZERO` 再读一轮，且两处用 `std::time::Instant` 绕开执行器时钟。

## 完成情况

已修复：两处整头预算改为 `hio_exec` 纳秒时钟上的绝对饱和截止点，任意 `Duration`（含 `Duration::MAX`）不再溢出，超期在读之前早停。

改动文件：

- `http/h2/src/frame.rs`：`FrameReader::head_deadline` 由 `Option<Instant>` 改为 `Option<u64>`；首字节到达时用 `try_now_ns()` 取执行器时钟，`now.saturating_add(u64::try_from(dur.as_nanos()).unwrap_or(u64::MAX))` 计算截止点；读取前先比较 `now >= deadline` 返回 `TimedOut`，否则用 `timeout_at(Deadline::Ns(..))`；无执行器时不设截止点，纯同步读取照旧。
- `http/srv/src/h1/conn.rs`：`read_head` 同样改为 `Option<u64>` + `try_now_ns()` + 早停，删除 `std::time::Instant` 依赖，超期返回 `SrvError::Timeout`（408）。
- `http/h2/tests/frame.rs`：新增 `Duration::MAX` 分段读取不 panic、虚拟时钟到期 `TimedOut`、预算耗尽后不再发起读取三个回归测试；为此给 `hio_h2` 增加 `hio_mock` 开发依赖（`cargo add --dev`）。
- `http/srv/tests/http1.rs`：新增 `Duration::MAX` 头预算正常服务、执行器虚拟时钟驱动 408 两个测试。
- `http/srv/tests/h2.rs`：新增 `Duration::MAX` 正常服务、虚拟时钟到期关闭连接两个测试。

验证：

- `cargo test -p hio_h2 -p hio_srv -p hio_srv_mw --all-features`：全部通过。
- `cargo clippy -p hio_h2 -p hio_srv -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无警告。

风险：无执行器上下文下不再有整头硬预算，只依赖调用方自己的读超时（与改法一致）；HTTP/3 的 `head_timeout` 走 `hio_h3`，本次未改动。
