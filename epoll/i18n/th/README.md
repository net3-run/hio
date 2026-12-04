# hio_epoll

Linux backend แบบ readiness ของ hio runtime ใช้ descriptor เดียวของ `epoll` รองรับ event loop แบบ single-core ให้บริการ cross-thread wakeup, topology กับ clock, socket readiness management, TCP, UDP, Unix domain sockets, file operations, signal monitoring และ `sendfile`

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ใช้ crate นี้ได้โดยตรง หรือใน automatic mode สามารถ fallback มาที่ crate นี้ได้เมื่อ kernel ไม่รองรับ `io_uring` (เช่น ต่ำกว่า 5.1) หรือเมื่อ container มีข้อจำกัดสิทธิ์ ทั้งสองแชร์ public types ชุดเดียวกันและ driver contract ของ [hio_trait](https://docs.rs/hio_trait) โปรโตคอลระดับบนไม่จำเป็นต้องรู้ว่าใช้ backend ใด

`epoll` ไม่สามารถขับเคลื่อนไฟล์ธรรมดาได้ การเรียกที่เกี่ยวข้องกับ disk จะส่งต่อให้ shared disk pool threads ที่ start แบบ on-demand และ completion events จะกลับเข้า event loop เมื่อ wake

## ฟีเจอร์หลัก

- Event loop แบบ single-descriptor: สร้าง loop ด้วย `epoll_create1`, เก็บ readiness ด้วย `epoll_pwait2` แบบ nanosecond timeout (kernel เก่าจะ fallback ไป `epoll_wait` แบบ roundup เป็น millisecond), ทุกรอบสูงสุด 128 events, หลัง reclaim ว่างจะคง slot ไว้ 32
- Edge-triggered: เมื่อ adopt socket จะลงทะเบียน read interest `EPOLLIN | EPOLLET | EPOLLRDHUP` หนึ่งครั้ง, read-side edge จะรายงานเฉพาะ state transition จริง; `HIO_EPOLL_ET=0` ใช้ fallback เป็น level-triggered ได้ตอนสร้าง loop. `EPOLLOUT` คงเป็น level-triggered และติดตั้งเฉพาะเมื่อ writer stall อยู่ ป้องกัน writable state ที่เป็นจริงเกือบตลอดเวลาทำให้ loop ไม่สามารถ sleep ได้. แต่ละ socket จดบันทึก interest pattern ที่ kernel ลงทะเบียนไว้แล้ว ส่ง `EPOLL_CTL_MOD` เฉพาะเมื่อ pattern เปลี่ยน; ถ้า modify ล้มเหลวจะล้าง cached readiness bits และส่ง error ให้รอบ wait ถัดไป ไม่ถือเป็น readiness เด็ดขาด
- Read-side readiness cache gating: เมื่อ read ครั้งหนึ่งสั้นกว่า buffer capacity จะพิสูจน์ว่า socket ถูก drain แล้ว ล้าง `RD_READY` / `RD_ASSUMED` ทันที รอบ receive ถัดไปจะ stall ที่ `epoll_pwait2`; เมื่ออ่านเต็ม window จะคง cache bits ไว้ kernel แบบ edge-triggered จะไม่รายงาน readable state เดิมซ้ำ cache bits ทำให้รอบ receive ถัดไปเข้า kernel โดยตรงและไม่ stall ถาวร. ผล 0 byte (peer half-close) ก็คง cache bits ไว้ read ถัดไปจะ return 0 ต่อ. โมดูล doc ระบุ invariant นี้ไว้ว่า "drain ถึง `EAGAIN` หรือคงเต็ม window"
- แคชสถานะพร้อมใช้และการตรวจสอบรุ่น: การห่อหุ้ม handle ใช้ร่วมกันกับ `Sock` ของ [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) โดยตรง ถือ `Rc<SockReady>` ในตัว อ่านบิตแคชใน hot path โดยไม่ยืม driver และไม่ค้นหาตาราง; `SockReadyTable` ตรวจสอบรุ่น `ReadyKey` ของแต่ละสล็อต เหตุการณ์จาก kernel ที่มาถึงล่าช้าจะไม่ตรงกับสล็อตที่ถูกปล่อยหรือใช้ซ้ำแล้ว
- Half-close และ stale error isolation: `EPOLLRDHUP` จดเป็น `RD_EOF` บอกเฉพาะว่า peer ปิด write-side ไม่ wake writer ที่รออยู่; เมื่อพบ `WouldBlock` จะล้าง cache bits กับ `RD_ERR` ที่ stale error ที่ยังอยู่จะถูก report โดย `EPOLLERR` รอบถัดไป
- Signal-free send: ทุก `send` path ใช้ `MSG_NOSIGNAL` โดยรวม peer reset จะ return เป็น error ไม่เกิด `SIGPIPE`
- Socket busy-polling: เมื่อ `DriverCfg.net_busy_poll_us` ไม่เป็นศูนย์ socket ที่ถูก adopt (รวม `sock_from_std_tcp` / `sock_from_std_udp`) จะ set `SO_BUSY_POLL` หนึ่งครั้ง และ set `SO_INCOMING_CPU` ตาม core ที่ calling thread อยู่ ให้ network stack คง soft interrupt ของการรับ packet ของ socket นี้ไว้ที่ core เดียวกัน. ถ้า kernel ไม่รองรับหรือปฏิเสธ option ใด จะคง default interrupt path ไว้ adoption ยังสำเร็จ
- Cross-thread wakeup: `EpollWake` ประกอบด้วย `eventfd` และ shared `AwakeFlag`. เมื่อ target loop ทำงานอยู่จะ set flag เท่านั้น เขียน counter เฉพาะเมื่อ target กำลังจะ sleep; wake หลัง loop ปิดจะเป็น no-op
- Clean round zero-borrow: signal arming state ถูก cache ใน `EpollDriver` เมื่อไม่มี listener ทั้งรอบจะ skip การ borrow signal state; thread-local deferred release queues สี่ตัวจะ check ว่างก่อน รอบว่างไม่ทำ weak-ref downgrade และไม่ borrow queue
- การ reuse ตารางสล็อตตามรุ่น: สล็อตสำหรับ directory / process / raw descriptor listener และ mount listener ถูกดูแลโดย `GenSlab` ของ [hio_slab](https://docs.rs/hio_slab) กำหนดตำแหน่ง O(1) ด้วย index และรุ่น เหตุการณ์จาก kernel ที่มาถึงล่าช้าจะไม่ตรงกับสล็อตที่ถูกปล่อยหรือใช้ซ้ำแล้ว
- Reuse shared foundation: [hio_posix](https://docs.rs/hio_posix) ให้ file thread pool และ socket helper, [hio_linux_sys](https://docs.rs/hio_linux_sys) ให้ topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch และ raw descriptor polling Linux backend ทั้งสองใช้ implementation ชุดเดียวกัน
- Kernel zero-copy: เมื่อเปิด `fs` และ `tcp` พร้อมกัน จะ implement `SendFileDriver` ส่ง file range เข้า stream socket ผ่าน `libc::sendfile` ครั้งละสูงสุด 1 MiB เมื่อ send buffer เต็มจะ stall ที่ writable readiness แล้ว resume ต่อ
- Synchronous drop: `Drop` ของ `EpollSock` ทำ cancel-safe บน calling thread — unregister interest, คืน slot, ปิด descriptor และ wake stalled tasks; `EpollFile` แชร์ descriptor ด้วย `Rc<OwnedFd>`, in-flight operations แต่ละตัวถือ clone ผู้ถือคนสุดท้ายปิด. ระดับบน discard handle โดยตรงผ่าน default `sock_drop` / `file_drop`, drop ไม่ dispatch task
- สไลซ์คุณลักษณะเชิงตั้งฉาก: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` แต่ละตัวมีเกตควบคุมแยกกัน นำพาหิฐานที่สอดคล้องเข้ามาตามความจำเป็น; เป้าหมายที่ไม่ใช่ Linux ยังคงคอมไพลล์ได้

## Feature gates

| Feature | เปิดตาม | ฟีเจอร์ที่เพิ่ม |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Feature ว่างเริ่มต้น | ไม่มี | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、สถานะพร้อมของซ็อกเก็ตและ `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | การ implement `TcpDriver`、การรับ-ส่งแบบเวกเตอร์、การรับข้อมูลแบบจัดการที่จัดสรรบล็อกตามหมวดขนาดแบบปรับตัวเอง                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | การ implement `UdpDriver`、การรับ-ส่งแบบแบทช์ 64 แพ็กเก็ต、การรับ-ส่ง ECN และการส่งแบบแบ่งส่วน                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | การ implement `UdsDriver`、ซ็อกเก็ตแบบพาทและพื้นที่ชื่อแบบนามธรรม                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`、ใช้ [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) เอนจินร่วมกัน                              |
| `ktls`     | `hio_linux_sys/ktls` | เมื่อเปิด `tcp` ด้วยกัน `EpollSock` implement `AsKtlsFd`: `ktls_supported` รายงานผลการตรวจหา、`install_ktls` ติดตั้งคีย์รับ-ส่งผ่าน `install_ktls_stream` |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`、แฮนเดิลสัญญาณคือ `LinuxSignal` ของ hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` และ `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` และ `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` และ `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`、การฟังเฝ้าไดเรกทอรี、การรอการสิ้นสุด process、การเฝ้าดอสคริปเตอร์ raw และการฟังเฝ้าตาราง mount `EpollMountWatch`            |

เมื่อเปิด `fs` และ `tcp` พร้อมกัน `EpollDriver` จะ implement `SendFileDriver` เพิ่ม

## File layout

- `src/lib.rs`: module organization, feature gates และ public exports ที่ root ของ crate
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、ลูปเหตุการณ์ `epoll`、สถานะพร้อมร่วมกัน `ReactorInner`、การระบายช่วยและคิว defer `hio_slab::DeferQueue` (การเปลี่ยนความสนใจการเขียน、การปลดปล่อยซ็อกเก็ต/listener)
- `src/wake.rs`: `EpollWake` ประกอบด้วย `eventfd` และ `AwakeFlag`
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, forwarding `NetDriver` / `NetStdDriver` ไปยัง shared engine และ read-side readiness cache gating (`note_stream_read`)
- `src/tcp.rs`: forwarding `TcpDriver` และ `MSG_NOSIGNAL` scatter send ของ `StreamVecHost`
- `src/udp.rs`: forwarding `UdpDriver` และ per-packet fallback ของ `UdpBatchHost`
- `src/uds.rs`: forwarding `UdsDriver`; path และ abstract namespace ถูก encode โดย shared engine
- `src/fs.rs`: opaque `EpollFile` handle, `FsBlockHost` binding และ forwarding `FsDriver`; general operations ให้โดย `hio_fsblock::op`
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range lock, link และ timestamp
- `src/fs_bulk.rs`: ส่ง batch directory scan และ volume info query ของ hio_linux_sys ให้ disk pool ทำงาน
- `src/signal.rs`: `SignalDriver`, เชื่อมกับ process-level signal registry ของ hio_linux_sys
- `src/watch.rs`: `WatchDriver` และ token slot table แบบ `GenSlab`; directory, process exit และ raw descriptor wait
- `src/mount.rs`: mount table watcher `EpollMountWatch` และ wait slot table แบบ `GenSlab`
- `src/proc.rs`: `ProcSpawnDriver`, bind กับ process spawn implementation ของ hio_linux_sys
- `src/shm.rs`: `ShmDriver` และ `EpollShm`
- `src/splice.rs`: `SendFileDriver`, ขน file range ผ่าน `libc::sendfile`
- `src/net_ext.rs`: socket tuning และ native handle export ของ `NetExtDriver`
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` และ I/O helper มาจาก shared engine
- `src/tty.rs`: terminal raw mode และ read/write terminal size
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` และ `epoll.rs` ครอบคลุมเกตควบคุมสถานะพร้อม、ตารางสล็อตและคิว defer; การทดสอบแบบบูรณาการอยู่ทีรากลของ `tests/`
- Topology และ clock ให้โดย hio_linux_sys crate นี้ไม่ export ซ้ำ

## Usage และ Interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // thread อื่นสามารถ clone `EpollWake` แล้วเรียก `wake` ได้
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Base driver และ cross-thread wakeup

- `EpollPlatform` implement `Platform`: `probe_topo` return `LinuxTopo` ของ hio_linux_sys, `new_driver` สร้าง `Rc<EpollDriver>` ที่ bind กับ thread ปัจจุบัน และ `EpollWake` ที่ clone คร่อม thread ได้. `EpollDriver::new` เป็น private การสร้างต้องผ่าน entry point นี้เท่านั้น
- `EpollDriver` implement `IoDriver`: `flush_submit` (readiness model ไม่มี submission queue return จำนวน signal deliveries ที่ถูก latch ในรอบนี้), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (return `epoll` descriptor) และ `local_wake`
- `EpollDriver::cfg()` return `DriverCfg` ตอนสร้าง; `register_aux_drain` ลงทะเบียน weak-ref aux drain hook; เมื่อเปิด `fs`, `fs_pool_started` และ `fs_pool` รายงานและเริ่ม disk pool ของ loop นี้
- `EpollWake` implement `RemoteWake`, `wake` เรียกได้ใน thread ใดก็ได้. Handle สร้างโดย `new_driver` clone แชร์ `eventfd` ตัวเดียวกัน เรียกหลัง loop ปิดจะเป็น no-op
- `hio_posix::aux::AuxDrain::drain` return จำนวน items ที่ถูกประมวลผลในรอบนี้. `submit_wait` drain แหล่งที่ลงทะเบียนก่อน sleep และหลัง return, items ที่ core thread push เข้ามาไม่ต้องรอ timer

### Topology และ Clock

- `LinuxTopo` ของ hio_linux_sys implement `Topology` อ่าน logical CPUs ที่ได้รับอนุญาตและให้ `pin_current`, `pin_verify` สำหรับ core pinning
- `LinuxClock` ของ hio_linux_sys implement `Clock`, `now_ns` อ่าน monotonic clock; `mono_now_ns` return nanosecond timestamp จาก clock เดียวกัน
- `platform::IS_NATIVE` ระบุว่า build ปัจจุบันเป็น Linux platform หรือไม่

### Sockets และ Buffers

ต้องเปิด feature `net`

- `UnboundSock` encapsulate descriptor ที่ยังไม่ถูก assign ให้ loop ใด, implement `AsRawFd` และ `AsFd`, ตรวจสอบ protocol family และ type ด้วย `domain`, `sock_type` และ move ไป target core โดย value
- `EpollSock` คือ socket ที่ถูก loop adopt แล้ว, ให้ `raw_fd`, `domain`, `sock_type` และ `AsRawFd`. ประเภทนี้ไม่ข้าม thread หลังปิด `raw_fd` return `-1`
- `EpollBufPool` และ `EpollManagedBuf` คือ type alias ของ `ManagedBufPool` และ `ManagedBuf` ใน [hio_buf](https://docs.rs/hio_buf) ตามลำดับ ใช้ implementation เดียวกับ backend อื่น
- `EpollDriver` implement `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` และ default `sock_drop`; implement `NetStdDriver` เพิ่ม ให้ `sock_from_std_tcp` และ `sock_from_std_udp`
- Descriptor ใหม่ทั้งหมดถูก set เป็น non-blocking และ `FD_CLOEXEC` และ apply options ตาม `SockCfg` เช่น address reuse, I/O buffers และ `IPV6_V6ONLY`

### TCP และ Sendfile

ต้องเปิด feature `tcp`

- `EpollDriver` implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_connect_with` สร้าง connection มาตรฐานก่อนแล้วจึงส่ง packet แรก; async connection ใช้ writable readiness เป็น signal และใช้ `SO_ERROR` แยก success จาก reject
- `tcp_recv_managed` รับเฉพาะ read readiness ที่ kernel ส่งมาเท่านั้น จ้างบล็อกจากพูลตามคลาสขนาดปรับได้ 3 บิตต่อ socket (K1/K2/K4/K16/K64, เริ่มต้น K4): เมื่ออ่านเต็มความจุบล็อกให้เลื่อนขึ้นคลาสหนึ่ง เมื่ออ่านสั้นติดต่อกันให้เลื่อนลงคลาสหนึ่ง `EAGAIN` ให้คงคลาสเดิม; hot path ไม่เรียก `FIONREAD` อีก และไม่จำเป็นต้องตรวจสอบ stale edge ด้วย `MSG_PEEK` แล้ว; `FIONREAD` คงเหลือเฉพาะเป็น public API ของ `NetExtDriver::sock_fionread` สำหรับสอบถามความสามารถ
- Vector receive ใช้ `readv`, vector send ใช้ `sendmsg` พร้อม `MSG_NOSIGNAL`, `iovec` ไม่เกิน 16 ตัววางบน stack, เกินนั้นย้ายไป heap และถูกจำกัดด้วย `UIO_MAXIOV`. `tcp_send_zc` ใน `epoll` ไม่มี zero-copy path เหมือน `tcp_send`
- เมื่อเปิด `fs` และ `tcp` พร้อมกัน `SendFileDriver::send_file_raw` ขน file range ด้วย `sendfile`; offset เกิน range ที่ `i64` แสดงค่าได้จะ report error, length ถูก truncation ตาม remaining representable range, zero-length request return ทันที
- เมื่อเปิดใช้งาน `ktls` แล้ว implementation ของ `AsKtlsFd` ใน `EpollSock` จะรายงานผล cached ของ `probe_kernel_tls` ผ่าน `ktls_supported` และ `install_ktls` จะปฏิเสธ handle ที่ไม่ใช่ stream แล้วติดตั้งคีย์รับ-ส่งผ่าน `install_ktls_stream`; เมื่อไม่เปิดใช้ feature นี้ `AsKtlsFd` เป็น implementation ว่าง และ capability bit เป็น false

### UDP Transport

ต้องเปิด feature `udp`

- `EpollDriver` implement `UdpDriver`: การตั้งค่าแบบซิงโครนัส `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；การรับ-ส่งแบบอสังคronic `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；พาทแบบไม่บล็อก (fast path) `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`
- batch ละสูงสุด 64 datagrams. Batch I/O พยายามใช้ `recvmmsg`, `sendmmsg` ครั้งเดียวทั้ง batch ถ้า kernel ไม่ implement จะ fallback เป็น per-packet `recvmsg`, `sendmsg`
- `set_gro` set `UDP_GRO`; `gso_max_seg` probe `UDP_SEGMENT` support ด้วยการ trial set ครั้งเดียว return payload upper limit ตาม address family (IPv4 65507, IPv6 65487), probe ล้มเหลวหรือ reset ล้มเหลว return 1; `udp_send_gso` รวม segments ไม่เกิน 64 ตัวเข้า `sendmsg` ครั้งเดียวพร้อม `UDP_SEGMENT`
- Destination address ของ connected sockets ถูก verify จาก peer ที่ถูก cache ตอน adopt และ `udp_connect`, batch send ไม่เรียก `getpeername` ทุก batch; destination address ไม่ match จะถูก reject ด้วย `EISCONN`

### Unix Domain Sockets

ต้องเปิด feature `uds`

- `EpollDriver` implement `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown` รองรับ filesystem path และ abstract name ที่ byte แรกเป็น NUL
- `uds_bind` เมื่อพบ `EADDRINUSE` จะ probe path ก่อน; เฉพาะ stale entries ที่ยังเป็น socket file และ reject การเชื่อมต่อจะถูกลบแล้ว retry, active listeners และ regular files คงเดิม

### File Operations

ต้องเปิด feature `fs`

- `EpollFile` ให้ `raw_fd`, `AsRawFd` และ `Debug`. หลังปิด `raw_fd` return `-1`
- `EpollDriver` implement `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop` และ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`
- `file_open` รองรับ `O_DIRECT` และ hint ปิด cache; positioned I/O ใช้ `pread` และ `pwrite` ไม่เลื่อน shared file cursor; `SyncMode::Data` และ `Barrier` ของ `file_sync` ใช้ `fdatasync`, `Full` ใช้ `fsync`
- `EpollDriver` implement `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` และ `fs_set_time`

### Signals

ต้องเปิด feature `signal`

- `EpollDriver` implement `SignalDriver`, `Cap::signal` เป็น `POSIX_SUPPORTED`, ให้ `signal_open`, `signal_next` และ `signal_close`; signal handle คือ `hio_linux_sys::signal::LinuxSignal` แบ่งปัน process-level signal registration และ handler เดียวกับ `io_uring` backend
- Arming state ถูก cache ใน driver, `signal_open` set true, `signal_close` และตอนปิด loop refresh ตาม state จริง; รอบที่ไม่มี listener ไม่ borrow signal state

### การ build ข้ามแพลตฟอร์ม

บน non-Linux targets ร่างหลักของ crate ว่าง types ของ driver, network, file และ signal ไม่มีอยู่ workspace ระดับบนจึง compile และ check คร่อม platform ได้ใน macOS, Windows ฯลฯ
