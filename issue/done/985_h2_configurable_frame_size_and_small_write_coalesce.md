# 985 支持 hio_h2 可配置帧大小与写泵小帧合并直写
优先级: P1
批次: R11
前置依赖: 无

## 现象
- `http/h2/src/frame.rs:15, 282-284` 硬编码 `MAX_FRAME_SIZE = 16_384` 并直接拒绝任何更大的帧，`READ_AHEAD` 也固定为 32 KiB；在 TiKV Coprocessor 兆字节级响应场景下，迫使服务端与客户端切分/解析数百个 16 KiB 帧，高频触发读系统调用与 `WINDOW_UPDATE`。
- `http/h2/src/mux/out.rs:76-78` 与 `http/h2/src/mux/pump.rs:58-87` 对每个 `DATA` 帧都拆成头部与载荷两个 `LocalBuf`；即使单块写入或 60–200 B 的小控制/业务帧（如 YCSB `BatchCommands`），也经由 `Vec<LocalBuf>` 走 `write_vec_all`（`OP_WRITEV`）。
- `http/h2/src/mux/pump.rs:58-87` 保留了运行时的 `vec_ok` 动态降级分支（检测 `ErrorKind::Unsupported` 后切回逐帧写），与传输层应满足 `AsyncWriteRentVec` 契约且避免防御式回退的要求不符。
- `http/h2/src/frame.rs:274-360` 的 `FrameReader` 当前仅绑定 `AsyncReadRent`，每次读取必须将 `LocalBufMut` 移交内核并在空间不足时 `reserve` 扩容拷贝，未能复用 `hio_uring` 已具备的 `AsyncReadManaged`（`PbufRing` + `MultiRecv` 内核提供缓冲环）与大载荷 `IORING_OP_SEND_ZC` 零拷贝发送路径。

## 目标
- 支持 RFC 9113 合规的可配置帧大小上限（16 KiB..=16 MiB - 1）与匹配的大预读窗。
- 在 `write_pump` 热路径消除不必要的小帧 `writev` 开销，实现单缓冲直写与小帧连续合并，并删除多余的运行时 `vec_ok` 兜底降级。

## 改法
- `FrameReader` 新增 `max_frame_size` 配置（默认保持 `16_384`，严格校验 RFC 9113 合法区间 `16_384..=16_777_215`），同步支持按配置的预读窗扩容；在 `Conn` 收发 `SETTINGS_MAX_FRAME_SIZE` 时联动更新读写两端上限。
- 改造 `write_pump`：
  - 批次仅含 1 块 `LocalBuf` 时直接走 `tx.write_all`（单次 `OP_SEND`）；
  - 批次含多块但总字节不超过合并阈值（4 KiB）时，拷入可复用的连续 scratch `LocalBufMut` 并走单次 `tx.write_all`；
  - 较大零拷贝载荷继续走 `tx.write_vec_all`。
- 删除 `write_pump` 中 `vec_ok` 运行时兜底降级分支及 `write_one_by_one` 死路径，由 `W: AsyncWriteRentVec` 类型契约直接保证散射/聚集写能力。
- 为 `FrameReader` 增加对 `AsyncReadManaged` 的零拷贝接收路径（或在 `hio_h2` 提供 `read_frame_managed`），并确保大 `DATA` 帧（>= 4 KiB）经 `write_pump` 保持直通底层 `TcpStream` 触发 `IORING_OP_SEND_ZC`。

## 验收
- 在 `hio_h2` 新增 256 KiB / 1 MiB 大帧收发及非法 `SETTINGS_MAX_FRAME_SIZE` 越界拒绝测试。
- 新增 `write_pump` 单帧直写、多小帧合并写与大帧零拷贝 `write_vec_all` 分流测试。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_h2 -p hio_req -p hio_srv`、`bun tool/miriTest.js -p hio_h2`。

标签: h2, perf, frame-size, write-coalesce, zero-copy
