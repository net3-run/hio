# [P1] HTTP/2 出站控制帧队列无上限（PING/SETTINGS/RST 洪泛导致 OOM）

## 元信息
- **层级**：R11 (`http/h2`)
- **严重度**：P1（公网不可信输入边界 DoS / OOM，CVE-2019-9512 / CVE-2019-9515 同类问题）
- **结论**：VALID（HEAD 38c84f4 仍复现）
- **位置**（已核对 HEAD）：
  - `http/h2/src/mux/out.rs:33-38` (`Out { queue: VecDeque<LocalBuf> }`，无任何计数)
  - `http/h2/src/mux/out.rs:59-65` (`Out::push_frame`，控制帧无条件入队)
  - `http/h2/src/mux/conn.rs:391-417` (`Conn::on_setting`，每个非 ACK SETTINGS 回一条 ACK)
  - `http/h2/src/mux/conn.rs:478-490` (`Conn::on_ping`，每个非 ACK PING 回一条 ACK)
  - `http/h2/src/mux/conn.rs:259-263` / `:288-292` (`push_window`：`WINDOW_UPDATE` 同样走控制队列)
  - `http/h2/src/mux/pump.rs:26-37` (`fill_batch` 出队；`write_pump` 在 `write_vec_all` 上被对端零读阻塞)
  - `http/srv/src/h2/conn/pump.rs:72-77`、`http/req/src/h2/pump.rs:25-30` (`read_pump` 逐帧调度，无背压)

## 问题描述
`Out` 的出站帧队列完全无界，而读泵与写泵解耦：对端建立连接后停止读取，使 `write_pump` 阻塞在 `tx.write_vec_all`，同时持续发送 9 字节空 `SETTINGS` 或 17 字节 `PING`（均不带 ACK）。`read_pump` 无条件下行 `Conn::handle_frame`，`on_setting` / `on_ping` 每帧追加一条 ACK 到 `out.queue`；此外流级错误触发的 `RST_STREAM` 与数据消费产生的 `WINDOW_UPDATE` 也走同一队列。写端无法消费，`VecDeque` 无上限增长直至 OOM，且无需打开任何业务流即可触发。

## 根因
`hio-h2` 只限制了单帧大小与头块重组大小，没有对“由对端入站帧触发、需本端排队回复的控制帧”积压设上限（RFC 9113 §10.5 要求实现对此类洪泛做防护）。

## 最优修复（单一权威防护，已实现）
在 `hio-h2` 共享连接核心做一处判定，`hio-srv` 与 `hio-req` 自动受益，不加任何 per-caller 上限：

1. `Out` 内部记录 `ctrl_pending`：`push_frame`（控制帧唯一入口，含 `PING/SETTINGS/RST_STREAM/GOAWAY/WINDOW_UPDATE`）自增，新增 `Out::pop` 出队时对控制帧自减，`fill_batch` 改走 `Out::pop`。`queue` 字段改为私有，外部只能经 `push`（数据帧/一次性帧）与 `push_frame`（控制帧）入队。
2. `Out` 侧常量 `MAX_PENDING_CTRL = 1024`，错误文案 `Conn::TXT_CTRL_FLOOD`。
3. `Conn::handle_frame` 入站边界处（`closed` 检查之后、`role.begin` 之前）判定 `out.ctrl_pending() >= MAX_PENDING_CTRL`：先 `out.clear()` 丢弃全部积压（含数据帧，连接即将失败），再 `fail_conn(role, CODE_CALM, TXT_CTRL_FLOOD)` 仅排队最后一条 `GOAWAY(ENHANCE_YOUR_CALM)` 并立即返回 `false`。单个入站帧最多新增常数条回复，故积压超限不超过常数条即被捕获，内存占用有界。
4. 回归测试：`http/h2/tests/mux.rs` 用最小 `Role` 驱动连接，写端不消费，连续投递 `MAX_PENDING_CTRL + 1` 个 PING，断言连接以 `CODE_CALM` 关闭、`ctrl_pending() == 1`、队列仅剩 GOAWAY；并断言 `ctrl_pending` 只统计控制帧且随 `pop` 归零。

说明：`Out::push` 直推的帧（连接前置 `SETTINGS`、连接级 `GOAWAY`、请求 Drop 时每流最多一条 `RST_STREAM`、`DATA`/`HEADERS` 片段）为一次性或按并发流数有界，不参与洪泛计数。

## 验收
```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target
cargo +nightly fmt --all -- --check
cargo +nightly clippy -p hio_h2 --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_h2
cargo +nightly clippy -p hio_srv -p hio_req --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_srv
./test.sh -p hio_req

## 结论

- **判定**：VALID（HEAD `38c84f4` 仍可复现无界控制帧积压）。
- **已推送提交**：`37d490c`（cherry-pick 自 `3ece228`，保留 `-x` 溯源信息）。
- **门禁结果**：
  - `cargo +nightly clippy -p hio_h2 --tests --all-targets --all-features -- -D warnings`：通过。
  - `./test.sh -p hio_h2`：34 passed；`./test.sh -p hio_srv`：80 passed；`./test.sh -p hio_req`：157 passed。
- **修订说明**：范围收窄为 `http/h2` 单点防护；行号按 HEAD 重新核对（`Out::push_frame`、`Conn::on_setting`、`Conn::on_ping` 等）；修复采用 `Out::ctrl_pending` 计数 + `MAX_PENDING_CTRL=1024`，在 `Conn::handle_frame` 入口统一拒绝并回 `GOAWAY(ENHANCE_YOUR_CALM)`；新增 `http/h2/tests/mux.rs` PING 洪泛回归。
