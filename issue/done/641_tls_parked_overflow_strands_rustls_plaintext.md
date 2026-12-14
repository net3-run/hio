# 641 TLS 写入或握手期间 PlainBuf 满载退回时遗留已解密数据在 rustls 内导致后续读取永久挂起或误报 EOF
优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `crypto/tls/src/stream/record/decrypt.rs:111-203`（`drain_record_li`、`copy_traffic`、`copy_vec_traffic`、`park_traffic`）
  - `crypto/tls/src/stream/record/mod.rs:23-45`（`record::handle`）
  - `crypto/tls/src/stream/state.rs:130-139,206-213,226-238,451-563`（`TlsCore::has_buffered_read`、`TlsCore::has_read_step`、`TlsCore::can_offload`、`UserTlsState`、`UserTlsState::fail`、`UserTlsState::step`）
  - `crypto/tls/src/stream/rw.rs:204-242,315-341`（`read_via`、`read_vec_via`）
  - `crypto/tls/src/stream/mod.rs:291-305,437-445`（`TlsStream::readable`、`AsyncReadable`）
- 证据：
  - 在 `Want::Park`、`Want::Encrypt`、`Want::EncryptVec` 或 `Want::Close` 期间，`record::handle` 调用 `park_traffic`（`D::COPY == false`）将到达的密文记录解密并暂存进 `UserTlsState::plain`（`PlainBuf`）。
  - `drain_record_li`（`decrypt.rs:131-133`）在 `plain.reserve(len - free, pool)` 返回 `false`（已暂存数据加上新记录超过最大缓冲档 `SizeClass::K64`）时直接 `return Ok((got, true))`，**未调用 `traffic.next_record()`**。此时该记录已由 `rustls` 的 `process_tls_records` 解帧并缓存在其内部 `received_plaintext` 队列中，同时 `UserTlsState::step`（`state.rs:549-554`）仍按 `conn.process(span)` 返回的 `discard` 消费 `rx_buf` 并在 `*rx_pos >= *rx_len` 时将 `user.rx_buf` 清空为 `None`。
  - 同理，在 `copy_traffic`（`decrypt.rs:164`）与 `copy_vec_traffic`（`decrypt.rs:188`）中，`let (got, _) = drain_record_li(...)` 丢弃了剩余标记且 `Step::Read(usize)` 不携带剩余信息；当单块 `rx_buf` 含多条记录且 `drain_record_li` 在 `D::COPY && free == 0`（`decrypt.rs:122`）或首条记录拆分填满 `dst` 后（`decrypt.rs:142`）退出时，`rx_buf` 耗尽同样会在 `rustls` 内残留未消费明文记录。
  - 随后调用方读走 `user.plain` 中暂存的数据直到 `user.plain.is_empty()` 为 `true`；在下一次调用 `read` / `read_vec` / `readable` 时：
    - `user.plain.is_empty()` 为 `true`；
    - `user.rx_buf` 为 `None`（`user.rx_len == user.rx_pos`）；
    - `user.conn.is_handshaking()` 与 `user.conn.wants_write()` 均为 `false`。
  - 结果 `TlsCore::has_buffered_read`（`state.rs:130-139`）与 `TlsCore::has_read_step`（`state.rs:206-213`）均返回 `false`。`read_via`（`rw.rs:216-241`）与 `read_vec_via`（`rw.rs:324-340`）跳过 `drive_read_via` 直接进入 `session.fill().await` 等待底层传输可读，`TlsStream::readable`（`mod.rs:301-305`）直接等待 `self.io.readable().await`。
- 影响：
  - 若对端在发出该批数据后等待本端响应，`read` / `read_vec` / `readable` 将永久挂起（死锁），至多 16 KiB 已解密明文被困在 `rustls` 内部无法读出；若对端关闭传输，底层 `fill` 读到 0 字节后直接返回 `TlsError::UnexpectedEof`，丢失该部分已解密数据。

## 目标
- 只要 `rustls` 内部 `ReadTraffic` 仍保有未取出的已解密记录，`has_buffered_read` 与 `has_read_step` 必须返回 `true`（且 `can_offload` 返回 `false`），使下一次 `read` / `read_vec` 无需接触底层传输即可取出该明文并推进状态。

## 改法
- 在 `UserTlsState`（`crypto/tls/src/stream/state.rs:451-496`）新增 `rustls_plain: bool` 字段（初始为 `false`）。
- 修改 `drain_record_li`（`crypto/tls/src/stream/record/decrypt.rs:111-148`），在 `plain.reserve` 退回与循环正常退出两处均以 `traffic.peek_len().is_some()` 作为返回元组第二项（是否仍有未消费明文记录）；经由 `copy_traffic`、`copy_vec_traffic`、`park_traffic` 与 `record::handle`（`record/mod.rs:23-45`）传入 `rustls_plain: &mut bool`：在 `ConnectionState::ReadTraffic` 分支同步写入 `*rustls_plain = left`，在非 `ReadTraffic` 分支统一清零 `*rustls_plain = false`；同时在 `UserTlsState::fail`（`state.rs:512-520`）中将 `rustls_plain` 清零。
- 在 `TlsCore::has_buffered_read`（`state.rs:132-134`）与 `TlsCore::has_read_step`（`state.rs:208-210`）中并入 `|| user.rustls_plain`；在 `TlsCore::can_offload`（`state.rs:228-235`）中并入 `&& !user.rustls_plain`。

## 验收
- 在 `crypto/tls/tests/unit/stream.rs` 新增回归测试：
  1. 让 `PlainBuf` 先暂存超过 `SizeClass::K64 - RECORD_PLAIN_MAX` 的数据，再向 `UserTlsState::step(Want::Park)` 投递一条恰好耗尽 `rx_buf` 的合法 TLS 应用数据记录触发 `Step::Parked { left: true }`（且 `rx_buf` 已清空）；读空 `PlainBuf` 后，断言 `core.has_buffered_read()`、`core.has_read_step()` 仍为 `true`，且对 `Untouched`（一旦读传输即 panic）包装的 `read_via` 能无阻塞读出困在 `rustls` 内的最后一条明文记录，读完后 `has_buffered_read()` 恢复 `false`。
  2. 构造单块 `rx_buf` 内含多条记录的场景，通过小容量 `dst` 调用 `copy_traffic`（`Want::Copy`）在首条拆分或 `free == 0` 处退出且耗尽 `rx_buf`，断言 `rustls_plain` 为 `true`（`has_buffered_read()`、`has_read_step()` 均为 `true`），随后 `read_via` 可不触碰传输继续读出全部剩余明文。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_tls --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_tls`
  - `bun tool/miriTest.js -p hio_tls`

标签: hio_tls, rustls, deadlock, read, buffered

## 甄别结论

**成立（P1）**。核对 `crypto/tls/src/stream/record/decrypt.rs:110-155`：`drain_record_li` 有三条提前退出路径会留下未 `next_record()` 的记录——`plain.reserve` 失败（`:131-133`）、`D::COPY && free == 0`（`:122`）、拆条后 COPY 目标填满（`:142-144`）；`copy_traffic`/`copy_vec_traffic` 丢弃第二个返回值，`Step::Read(usize)` 不携带剩余信息。`state.rs:130-139`（`has_buffered_read`）只看 `plain`/`rx_buf`/`peer_closed`，`:206-213`（`has_read_step`）只看 `rx_buf`/握手/`wants_write`，确实都没有覆盖"rustls 内部还压着已解密记录"。因此下一次 `read_via`（`rw.rs:216-241`）/`read_vec_via` 会跳过 step 直接 `fill().await`，形成挂起或 EOF 丢数据。

改法确认可行：`ReadTraffic::peek_len()` 已是现有用法（`:125`），可直接作为"仍有剩余记录"判据；新增 `UserTlsState::rustls_plain` 并在 `record::handle` 的 `ReadTraffic` 分支写入、其它分支清零，同时在 `fail` 清零，再把该标志并入 `has_buffered_read`/`has_read_step` 与 `can_offload`（`!rustls_plain`）。注意 `Step::Parked { left }` 语义（池不足）与"rustls 还有记录"是两件事，不要合并成一个布尔。

## 完成情况

- `crypto/tls/src/stream/state.rs`：新增 `rustls_plain` 标志，语义为"rustls 内部还有已解密但未搬出的明文"；它与表示 `Parked` 拷贝缓冲耗尽的 `Step::Parked { left }` 完全解耦。取记录前后、`Parked` 回填后都按实际剩余量重算它。
- `crypto/tls/src/stream/record/decrypt.rs`：三条搬运路径（`copy_traffic` / `copy_vec_traffic` / `park_traffic`）在返回剩余量时一并回写 `rustls_plain`，读空后置 `false`；`record/mod.rs` 只在 `rustls_plain` 为真时继续向 rustls 取记录。
- `crypto/tls/src/stream/state.rs`：可读性判断、`poll_read` 快路径与 `poll_write` 的 `flush` 需要都改用 `rustls_plain`，因此整窗拷满导致 `Parked` 计数归零后仍能取到那条记录。
- 回归测试 `crypto/tls/tests/unit/stream.rs`：
  - `a_full_park_window_keeps_the_queued_record_readable`
  - `a_full_copy_drain_keeps_the_queued_record_readable`
- 验证：`cargo test -p hio_tls --all-features` 通过；clippy 无警告。
