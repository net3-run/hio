# 990 为 hio_chan Multiplex 补充 bounded_async_tx 并开放 Tcp 窥视与缓冲池配置
优先级: P1
批次: R9, R10, R14
前置依赖: 980, 983

## 现象
- `kernel/chan/src/mux.rs:88-120` 中 `Multiplex::bounded_tx` 强绑 `F: FlavorMp` 且只返回阻塞 `MTx<F>`，阻碍 AnyDB 用 `Mux<spsc::Ring<T>>` 构造每对核独占缓存行、零 CAS、`'static` 且支持异步背压的核间扇入通道（而 `hio_mesh::MeshSpscMatrix::split` 仅返回借用生命周期且无背压）。
- `network/tcp/src/stream.rs:150-158,713-721` 的 `AsyncReadManaged` 缺少只读窥视接口（如 `buffered_slice(&self) -> &[u8]`），迫使返回借用切片的上层协议解析器维护额外延迟消费状态机。
- `hio/src/rt/mod.rs:274-281` 硬编码默认 64 × 4 KiB 的 `NetBufPoolCfg`（仅 256 KiB/核），高并发启用 `MultiRecv` 时易触发 `ENOBUFS`。
- `network/tcp/src/stream.rs:41` 与 `kernel/uring/src/tcp_zc.rs:40` 的 `SEND_ZC_THRESHOLD` / `SEND_ZC_MIN_LEN` 为 4096，与 `hio#985` 小帧合并阈值撞车。

## 目标
- 为 thread-per-core 数据库提供零 CAS `'static` 异步扇入 SPSC 复用通道、零拷贝只读窥视接收缓冲、可配置每核 `PbufRing` 规格，并避免小合并帧误触 `SEND_ZC`。

## 改法
- 在 `kernel/chan/src/mux.rs` 新增不要求 `FlavorMp` 的 `bounded_async_tx(&mut self, cap: usize) -> AsyncTx<F>`（支持 `Mux<spsc::Ring<T>>`）。
- 在 `hio_tcp::TcpStream` 新增只读 `buffered_slice(&self) -> &[u8]` 暴露当前已填充但未消费的 `ManagedBuf` 切片。
- 在 `hio::rt::RuntimeBuilder` 暴露 `net_buf_pool_cfg(NetBufPoolCfg)`（并修正 `numa_local: Option<bool>` 与 `HIO_NO_NUMA_LOCAL=1` 在 `pin_current` 的生效逻辑，配合 `984`）。
- 将 `SEND_ZC_THRESHOLD` / `SEND_ZC_MIN_LEN` 抬升至 16 KiB（或严格大于 `hio_h2` 合并阈值 2048/4095）。

## 验收
- 在 `hio_chan` 新增 `Mux<spsc::Ring<T>>` 多核异步扇入与满环背压测试。
- 在 `hio_tcp` / `hio` 新增 `buffered_slice` 与 `net_buf_pool_cfg` 测试。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_chan -p hio_tcp -p hio`、`bun tool/sliceCheck.js`。

标签: chan, mux, spsc, tcp, pbuf-ring, send-zc
