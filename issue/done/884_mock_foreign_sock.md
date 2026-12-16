# 884 MockDriver 直接操作异驱动套接字会读写或关闭同号端点
优先级: P0
批次: R6
前置依赖: #883

## 现象
- 基线 756e7e9。MockSock 已在 `kernel/mock/src/net/sock.rs:133-165` 保存创建者，但 `kernel/mock/src/driver/tcp.rs:96-146`、`kernel/mock/src/driver/net.rs:70-80` 直接以 ep_id 访问当前驱动。UDP、UDS、扩展选项和空闲监视也按本地编号寻址。
- 在 macOS arm64 用本地路径独立消费者创建 A、B 两个 MockDriver，各自执行一次 tcp_pair。B.tcp_send(&a_server, b"XY") 实测成功发送 2 字节，B 的客户端读到 XY。错误关闭也会先删除 B 的同号端点，再由 MockSock 析构删除 A 的端点。
- #920 修复的两个高层停泊入口对正常的 A 流实测都返回 InvalidInput。但经 `network/tcp/src/stream.rs:421` 公开的 from_raw_sock 将 B 的 NetCore 和 A 的 MockSock 组合，再交给 B 的 IdleTcpSet，`kernel/mock/src/idle.rs:48-59,129-140` 仍接受此流。实测该键读取到 B 客户端发送的 BB。#883 只处理文件边界。

## 目标
- Mock 套接字操作只访问本驱动创建或接管的端点，拒绝异驱动时保留租借缓冲与调用者状态。消耗型关闭只释放句柄真正的属主端点。

## 改法
- 隐藏 MockSock 的 ep_id，统一比较 Rc 属主身份后才能取号。TCP、UDP、UDS、句柄传递、套接字选项、send_file_raw 与 idle 均使用同一检查。异驱动返回 InvalidInput，非阻塞接口返回 Some(Err)，不支持返回错误的能力探测采用保守默认值。由 MockSock 的 Drop 通过属主关闭端点，避免重复释放。

## 验收
- 在 `kernel/mock/tests` 用两套同号连接覆盖直接收发、选项、关闭与丢弃、UDP 批量和非阻塞尝试、UDS 传柄、idle 停泊及异驱动轮询。断言租借缓冲原样归还、错误不产生跨实例读写、B 的同号连接仍可正常通信。复验上述独立消费者。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_mock -p hio_tcp -p hio_udp -p hio_uds -p hio_net --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_mock -p hio_tcp -p hio_udp -p hio_uds -p hio_net`、`bun tool/miriTest.js -p hio_mock --test foreign_sock`。

标签: mock, socket, ownership

## 结论
- 套接字编号改为私有，入口先检查属主，异驱动请求保留缓冲区。直接提交保持 Unpin，异步多步骤操作单独处理。关闭通过原句柄析构完成。
- 交叉复核发现两个关联入口。轮询状态与线程、驱动、轮询器一同绑定。`IdlePoll::idle_check_poll` 在移除槽位前校验，默认实现无额外操作。独立调用复验时错误取回返回 InvalidInput，长度仍为 1，端点数仍为 5，原属主成功取回元数据 55。
- 格式检查、七包定向 clippy 通过。`./test.sh -p hio_slab -p hio_trait -p hio_mock -p hio_tcp -p hio_udp -p hio_uds -p hio_net` 552 项通过。`bun tool/miriTest.js -p hio_mock --test foreign_sock` 四项及 hio_slab、hio_trait 的 Miri 均通过。
