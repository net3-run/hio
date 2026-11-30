[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

backend ระดับ Linux ของ hio runtime ซึ่งสร้างขึ้นบนอินเทอร์เฟซเคอร์เนลดิบของ `io_uring` โดยตรง โดยให้ข้อมูล topology, hybrid wakeup, fixed file slot, TCP, kernel TLS, UDP batch processing และ segment aggregation, Unix domain socket รวมถึง primitive อсинхронของไฟล์ สำหรับ single-core execution loop

kernel request แบบ completion จะกักเก็บ buffer และ describe state ไว้จนกว่าจะกลับคืน ส่วน thread ระบบทั่วไปไม่สังกัด ring ใด ๆ `hio_linux` จะ pin ring instance, in-flight slot และ buffer pool ไว้ที่ worker core ตัวเดียว และแบ่งปัน wake handle `LinuxWake` ข้าม thread เท่านั้น; การ wake จะใช้ shared atomic awake flag เป็นหลัก worker core ใน process เดียวกันสามารถส่ง completion event ผ่าน message ring ได้โดยตรง

## จุดเด่นหลัก

- อินเทอร์เฟซเคอร์เนลแบบ zero-wrapper: SQE, CQE และ shared ring header ถูก map แบบ byte-by-byte ตาม kernel ABI ตรวจสอบด้วย compile-time size และ offset assertion โดยไม่ผ่าน wrapper library ของบุคคลที่สาม
- การเจรจาฟีเจอร์แบบขั้นบันได: ring initialization จะ fallback flag `EINVAL` ตามระดับการสนับสนุนของเวอร์ชันเคอร์เนล opcode probing และ ring descriptor registration พยายามเปิดใช้เท่าที่จะทำได้ และถอยไปใช้ general path เมื่อไม่รองรับ
- hybrid cross-core wakeup: `LinuxWake` ถือ awake flag, `eventfd` และ target ring descriptor; เมื่อ target core ไม่ได้นอนจะไม่ trigger system call การข้าม worker core ใช้ `IORING_OP_MSG_RING` zero-handle delivery เป็นหลัก ส่วน thread ทั่วไปจะ fallback ไปใช้ `eventfd`
- async cancel และ orphan reclaim: `OpFuture` เมื่อถูก discard ในสถานะ in-flight จะโอน ownership ของ buffer ไปยัง slot context และ queue async cancel, หลังจาก kernel delayed return จึงจะ release buffer, buf-ring borrowed chunk หรือ new receive descriptor
- การรอการส่งครั้งเดียว: การปลุก polling และการส่งที่ค้างจะเข้าสู่ kernel ผ่าน `submit_and_wait(1, ...)` เดียวกัน ทำให้รอบการรอไม่ต้องเสีย syscalls เพิ่มสำหรับการส่งอีก
- การนำ buffer ชั่วคราวมาใช้อีก: การเปิดไฟล์แบบ path สั้นและการกระจาย-รวมข้อมูลขนาดเล็กใช้ `ScratchPool` ใน driver ร่วมกัน buffer path และตาราง `iovec` จะถูกนำกลับมาใช้ซ้ำตามรอบ และเมื่อว่างจะเก็บคืนแบบ throttled ตามขีดจำกัดการเก็บ
- การค้นหา slot ครั้งเดียว: เหตุการณ์ completion ใช้ `get_checked_mut` ครั้งเดียวทั้งตรวจสอบ generation และรับ slot พร้อมกัน completion ที่ถูกปล่อยหรือหมดอายุจะถูกทิ้งทันทีโดยไม่ต้องค้นหาตารางซ้ำ
- การทำลายแบบซิงโครน: `LinuxFile` และ `LinuxSock` แชร์ `Rc<OwnedFd>` แกนเดียว การทำงานค้างแต่ละรายการถือ clone ของมัน; `Drop` ผ่าน `file_drop` / `sock_drop` เริ่มต้น ปล่อยอย่างปลอดภัยต่อการยกเลิกใน thread ที่เรียกโดยไม่จัดคิวงาน
- การเก็บคืนแบบมีเงื่อนไข: `has_dirty_reclaim` จะเป็น true ก็ต่อเมื่อ slab มี pages ที่เก็บคืนได้ มีการลงทะเบียน hook เก็บคืน หรือ buffer ที่ค้างเกินขีดจำกัดการเก็บเท่านั้น ทำให้ลูป idle สามารถ block ได้ไม่จำกัดโดยไม่ spin เปล่า
- feature slice แบบ orthogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` แยก gate compilation เป็นอิสระแต่ละตัว; non-Linux target สามารถ compile ได้ปกติ โดย export เฉพาะ `LinuxError`

## Feature Gate

| ชื่อยูเทอ              | เปิดอัตโนมัติ                 | ความสามารถใหม่                                                                                                             |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ฟีเจอร์ว่างค่าเริ่มต้น | ไม่มี                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                       |
| `net`                  | ไม่มี                         | sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                |
| `tcp`                  | `net`                         | `TcpDriver` implementation, buf-ring managed receive (พร้อม `ENOBUFS` replenish) และ `SEND_ZC` zero-copy write fallback    |
| `ktls`                 | ไม่มี (ต้องเปิด `tcp` ควบคู่) | `SOL_TLS` / `TCP_ULP` key installation และ `AsKtlsFd`                                                                      |
| `udp`                  | `net`                         | `UdpDriver` implementation, batch 64-packet send/receive, GSO/GRO segment aggregation และ non-blocking burst fast path     |
| `uds`                  | `net`                         | `UdsDriver` implementation, `AF_UNIX` path และ abstract socket async connect/send/receive                                  |
| `fs`                   | ไม่มี                         | `LinuxFile`, `FsDriver` fixed-position read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation และ directory management |

เมื่อเปิด `fs` และ `tcp` พร้อมกัน `LinuxDriver` จะ implement `SendFileDriver` เพิ่มเติม โดยใช้ pipe pool ผ่าน `splice` เพื่อทำ zero-copy transfer จากไฟล์ไป socket

## โครงสร้างไฟล์

- `src/lib.rs`: การจัดโครงสร้าง module, feature gate และ public export ที่ root ของ crate
- `src/error.rs`: `LinuxError` และการแปลงไป `io::Error`
- `src/topo.rs`: `LinuxTopo` topology resolution (ตาม cgroup/cpuset quota) และ `LinuxClock`
- `src/uring/abi.rs`: kernel struct, constant, `op_code` และ system call wrapper ของ `io_uring`
- `src/uring/ring.rs`: ring memory mapping, submit และ completion cursor advance
- `src/uring/mod.rs`: implementation ของ event loop สำหรับ `LinuxPlatform` และ `LinuxDriver`
- `src/wake.rs`: atomic awake flag, `eventfd` และ message ring wake implementation ของ `LinuxWake`
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel/reclaim state machine และ timeout primitive
- `src/net.rs`: sparse fixed file slot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` และ `NetDriver`
- `src/bufring.rs`: kernel-registered buffer ring `PbufRing` และ slot reclaim
- `src/tcp.rs`: `TcpDriver`, vector send/receive และ `MSG_FASTOPEN` connect
- `src/tcp_zc.rs`: managed receive, buf-ring `ENOBUFS` self-heal และ `SEND_ZC` zero-copy send
- `src/ktls.rs`: `SOL_TLS` key struct และ `install_ktls_key`
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encode/decode และ auto-fallback เมื่อ kernel ไม่รองรับ
- `src/uds.rs`: `UdsDriver` และ orphan connection receive descriptor reclaim
- `src/fs.rs`: `LinuxFile` และ `FsDriver` พร้อม async file, directory และ synchronization primitive ครบชุด
- `src/splice.rs`: pipe pool management และ `SendFileDriver`
- `examples/wake_cancel.rs`: ตัวอย่าง cross-thread wake, async nop และ timeout buffer return

## การใช้งานและอินเทอร์เฟซ

ตัวอย่าง runnable ครบถ้วนด้านล่างตรงกับ `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Driver พื้นฐานและการข้าม core

- `LinuxPlatform` implement `Platform` โดย `new_driver` สร้าง `Rc<LinuxDriver>` ที่ bind กับ thread ปัจจุบัน และ `LinuxWake` ที่ส่งข้าม thread ได้
- `LinuxDriver` รองรับ `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) และให้ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` พร้อมทั้งวิธีการสังเกตสถานะ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)
- `LinuxWake` implement `RemoteWake` โดย `wake` สำหรับ thread ทั่วไป และ `wake_from_core` จะใช้ message ring direct投递 เป็นหลัก เมื่อ thread ที่เรียกมี driver
- `op_code` เผย constant ของ `io_uring` opcode ที่ใช้โดย internal probe

### Topology Detection และ Clock

- `LinuxTopo` implement `Topology` อ่าน CPU ของระบบ, NUMA node, hyperthread group และ cpuset/cgroup restriction พร้อมให้ core affinity binding
- `LinuxClock` implement `Clock` โดย `mono_now_ns` คืนค่า monotonic nanosecond timestamp
- `platform::IS_NATIVE` ระบุว่า build ปัจจุบัน targeted ไปที่ Linux platform หรือไม่

### Socket ทั่วไปและ Fixed File Table

ต้องเปิด feature `net`

- `UnboundSock` wrap raw socket descriptor ที่ยังไม่ได้ bind กับ `io_uring` ring โดยเฉพาะ (implement `AsRawFd` และ `AsFd`, ใช้ `domain` / `sock_type` ดู protocol family และ type) และย้ายไป target core ผ่าน `sock_adopt` ได้
- `LinuxSock` มี optional fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) โดยเมื่อ ownership destruct จะ deregister slot และปิด descriptor อัตโนมัติ
- `LinuxBufPool` และ `LinuxManagedBuf` จัดการ receive buffer แบบ page arena; รองรับ kernel buffer ring registration (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)
- `LinuxDriver` รองรับ `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` เริ่มต้น) และให้อินเทอร์เฟซสังเกตตารางไฟล์คงที่และ polling (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`)

### TCP Transport และ Kernel Encryption

- เมื่อเปิด feature `tcp` แล้ว `LinuxDriver` จะ implement `TcpDriver` ครอบคลุม `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (รองรับ TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- เมื่อเปิด `tcp` และ `ktls` พร้อมกัน จะ export `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constant และ `TlsCryptoInfo` struct series โดย `LinuxSock` ให้ใช้ `AsKtlsFd` เพื่อ inject key รับ/ส่ง ไปยัง kernel

### UDP Batch Processing และ Segment Aggregation

ต้องเปิด feature `udp`

- `LinuxDriver` implement `UdpDriver` ครอบคลุม sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet และ batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) รวมถึง non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- batch สูงสุด 64 datagram GSO single-packet payload upper limit จะ converge ตาม protocol family เป็น IPv4 65507 bytes / native IPv6 65487 bytes (`gso_max_seg` probe fail หรือ degrade แล้วจะ return 1); เมื่อ kernel ไม่รองรับ `UDP_SEGMENT` หรือ超限报错 จะ split อัตโนมัติหรือสลับไปใช้ `sendmmsg` path

### Unix Domain Socket

ต้องเปิด feature `uds`

- `LinuxDriver` implement `UdsDriver` ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown` รองรับ path และ abstract namespace socket

### File Operations และ Zero-Copy Send

- เมื่อเปิด feature `fs` จะ export `LinuxFile` (`raw_fd` และ `AsRawFd`) `LinuxDriver` รองรับ `FsDriver` ให้การตรวจว่ารองรับ direct (`direct_supported`) `file_open` `file_read_at` `file_write_at` `file_sync` (`SyncMode::Data` และ `SyncMode::Barrier` ใช้ `IORING_FSYNC_DATASYNC`) `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` เริ่มต้น และ `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- เมื่อเปิด `fs` และ `tcp` พร้อมกัน `LinuxDriver` implement `SendFileDriver::send_file_raw` โดย cache in-core pipe pair และใช้ `splice` ส่ง file range ไปยัง stream socket แบบ async

### Cross-build นอก Linux

บน target นอก Linux จะไม่ export driver, network และ file type โดยเหลือเฉพาะ `LinuxError` กับ `From<LinuxError> for io::Error` เพื่อให้ workspace ระดับบน compile และ check ได้ใน macOS, Windows และแพลตฟอร์มอื่น ๆ
