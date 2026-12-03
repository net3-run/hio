# hio_linux

เบ็คเอนด์ Linux ของรันไทม์ hio ให้วงจรเหตุการณ์แบบ completion ของ `io_uring` และวงจรเหตุการณ์แบบ readiness ของ `epoll` พร้อมกัน โดยป้อนการตรวจจับโทโพโลยี การปลุกข้ามเธรด สล็อตไฟล์แบบตรึง TCP kernel TLS UDP แบบ batch และ aggregation ของ segmentation socket โดเมน Unix และ primitive แบบ async ของไฟล์ เข้าสู่วงจร execution แบบ core เดียว

artifact หนึ่งชุดเลือก backend ตามสภาพแวดล้อม runtime โดยอัตโนมัติ: kernel ใหม่เดิน `io_uring` kernel เก่าหรือ container ที่ถูกจำกัดจะ fallback เป็น `epoll` ทั้งสองวงจรใช้ชุด public types เดียวกัน `LinuxDriver` และ handle แต่ละตัวเป็น enum ของ backend ระดับ compile-time ส่วน protocol layer ไม่ต้องรับรู้การ真正实现

คำขอ kernel แบบ completion จะยึด buffer กับสถานะ descriptor ไว้จนกว่าจะคืนค่า เธรดระบบทั่วไปไม่สังกัด ring ใด `hio_linux` จะตรึง instance ของ ring สล็อตใน途 และ buffer pool ไว้ที่ worker core เดียว แชร์ handle ปลุก `LinuxWake` ข้ามเธรดเท่านั้น; การปลุกจะเดินผ่าน shared atomic awake flag ก่อน worker core ใน process เดียวกันสามารถส่ง completion event โดยตรงผ่าน message ring ได้

## จุดเด่นหลัก

- การปรับตัวอัตโนมัติสอง backend: `LinuxBackend` แยก auto บังคับ `io_uring` และบังคับ `epoll`; โหมด auto จะเก็บผลการตรวจจับลง cache สามสถานะระดับ process (ไม่ทราบ ใช้ได้ ใช้ไม่ได้) เมื่อไม่ทราบ จะตรวจ `io_uring_disabled` ก่อนแล้วจึงสร้าง ring จริง สำเร็จลงว่าใช้ได้ ถูกปฏิเสธ capability ลงว่าใช้ไม่ได้; เมื่อใช้ได้อยู่แล้วสร้าง ring ทันที หากถูก disable ใน runtime ให้ลงว่าใช้ไม่ได้ใหม่; เมื่อใช้ไม่ได้เดิน `epoll` ทันที ความขาดแคลนทรัพยากรแบบ transient เพียง fallback เท่านั้น ไม่แก้ cache
- ล้มเหลวคือ fallback: เมื่อ `io_uring_setup` คืนค่า `ENOSYS` `EPERM` `EACCES` หรือ `EINVAL` จะลงว่าใช้ไม่ได้ถาวรแล้วสลับเป็น `epoll`; ระบบที่มี `io_uring_disabled=2` ไม่ probe ข้อผิดพลาดอื่นนอกเหนือจากความขาดแคลน transient จะส่งต่อตามที่เป็นและไม่ cache
- handle ข้าม backend จะรายงาน error ทันที: ส่ง socket หรือไฟล์ของวงจร `epoll` ไปให้ driver `io_uring` จะได้ `InvalidInput` ไม่แตะ descriptor ที่ไม่ใช่ของวงจรนั้น
- อินเทอร์เฟซเคอร์เนลแบบ zero-wrapper: SQE, CQE และ shared ring header ถูก map แบบ byte-by-byte ตาม kernel ABI ตรวจสอบด้วย compile-time size และ offset assertion โดยไม่ผ่าน wrapper library ของบุคคลที่สาม
- การเจรจาฟีเจอร์แบบขั้นบันได: ring initialization จะ fallback flag `EINVAL` ตามระดับการสนับสนุนของเวอร์ชันเคอร์เนล opcode probing และ ring descriptor registration พยายามเปิดใช้เท่าที่จะทำได้ และถอยไปใช้ general path เมื่อไม่รองรับ
- hybrid cross-core wakeup: `LinuxWake` ถือ awake flag, `eventfd` และ target ring descriptor; เมื่อ target core ไม่ได้นอนจะไม่ trigger system call การข้าม worker core ใช้ `IORING_OP_MSG_RING` zero-handle delivery เป็นหลัก ส่วน thread ทั่วไปจะ fallback ไปใช้ `eventfd`
- async cancel และ orphan reclaim: `OpFuture` เมื่อถูก discard ในสถานะ in-flight จะโอน ownership ของ buffer ไปยัง slot context และ queue async cancel, หลังจาก kernel delayed return จึงจะ release buffer, buf-ring borrowed chunk หรือ new receive descriptor
- การรอการส่งครั้งเดียว: การปลุก polling และการส่งที่ค้างจะเข้าสู่ kernel ผ่าน `submit_and_wait(1, ...)` เดียวกัน ทำให้รอบการรอไม่ต้องเสีย syscalls เพิ่มสำหรับการส่งอีก
- การนำ buffer ชั่วคราวมาใช้อีก: การเปิดไฟล์แบบ path สั้นและการกระจาย-รวมข้อมูลขนาดเล็กใช้ `ScratchPool` ใน driver ร่วมกัน buffer path และตาราง `iovec` จะถูกนำกลับมาใช้ซ้ำตามรอบ และเมื่อว่างจะเก็บคืนแบบ throttled ตามขีดจำกัดการเก็บ
- การค้นหา slot ครั้งเดียว: เหตุการณ์ completion ใช้ `get_checked_mut` ครั้งเดียวทั้งตรวจสอบ generation และรับ slot พร้อมกัน completion ที่ถูกปล่อยหรือหมดอายุจะถูกทิ้งทันทีโดยไม่ต้องค้นหาตารางซ้ำ
- การทำลายแบบซิงโครน: `LinuxFile` และ `LinuxSock` แชร์ `Rc<OwnedFd>` แกนเดียว การทำงานค้างแต่ละรายการถือ clone ของมัน; `Drop` ผ่าน `file_drop` / `sock_drop` เริ่มต้น ปล่อยอย่างปลอดภัยต่อการยกเลิกใน thread ที่เรียกโดยไม่จัดคิวงาน
- การเก็บคืนแบบมีเงื่อนไข: `has_dirty_reclaim` จะเป็น true ก็ต่อเมื่อ slab มี pages ที่เก็บคืนได้ มีการลงทะเบียน hook เก็บคืน หรือ buffer ที่ค้างเกินขีดจำกัดการเก็บเท่านั้น ทำให้ลูป idle สามารถ block ได้ไม่จำกัดโดยไม่ spin เปล่า
- feature แบบ ortho: `uring` `poll` และ `net` `tcp` `udp` `uds` `fs` `ktls` `signal` `shm` `proc` `tty` `watch` แต่ละตัวถูก gate compile แยกกัน; target ที่ไม่ใช่ Linux จะ compile เป็น library ว่าง เพื่อให้ workspace ระดับบนสามารถตรวจ cross-platform ได้
- การตรวจจับฮาร์ดแวร์และสภาพแวดล้อม: โมดูล `tune` อ่าน `topology/core_type` กับ `cpu_capacity` เพื่อแยก core แบบ Perf/Eff (ไฟล์หายหรือค่าไม่ทราบจะนับเป็น Perf ทุกตัว) เดินตาม ancestor chain ของ cgroup v2 `cpu.max` (หรือ `cpu.cfs_quota_us` ภายใต้ mount `cpu,cpuacct` ของ v1) ของ process ปัจจุบันเพื่อกำหนด quota CPU และระบุโหมดประหยัดพลังงานจากโปรไฟล์แพลตฟอร์ม ACPI หรือสถานะแบตเตอรี่; `profile_env` ประกอบผลเป็น `ProfileEnv` `probe_eff_cpu_li` ให้รายชื่อ core ประหยัดพลังงานภายในครั้ง probe เดียว `confine_eff_cpu` จำกัด worker แบบ blocking ไว้ในเซตนั้น `bind_local_numa` ตั้ง `MPOL_PREFERRED` ให้ NUMA node ของ core ที่ได้รับอนุญาตตัวแรก ส่วน caller ที่ถือ topology อยู่แล้วเปลี่ยนใช้ `bind_local_numa_node` ระบุ node โดยตรง; เมื่อ kernel ไม่รองรับ สิทธิ์ไม่พอ หรือ node เกินขอบเขต จะคืน `false` โดยไม่ fail
- Linux primitive ที่ใช้ร่วมกัน: โทโพโลยี นาฬิกา signal engine directory scan แบบ batch process spawn shared memory file watch และ kernel TLS ถูก implement รวมใน [hio_linux_sys](https://docs.rs/hio_linux_sys) crate นี้ทำหน้าที่ bind contract กับ re-export เท่านั้น

## Feature Gate

| ชื่อ feature   | เปิดตาม              | ความสามารถที่เพิ่ม                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Feature เริ่มต้น | `uring` `poll`       | เลือกได้ทั้ง backend สองแบบ                                                                                   |
| `uring`  | ไม่มี                    | วงจร completion ของ `io_uring` opcode แบบ raw ring `op_code`                                                  |
| `poll`   | `hio_epoll`           | วงจร readiness ของ `epoll`                                                                             |
| `net`    | ไม่มี                    | `UnboundSock` `LinuxSock` `LinuxBufPool` `LinuxManagedBuf` ที่ใช้ร่วมกันสอง backend; ตารางสล็อตไฟล์ตรึงของ `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer ring จัดการรับ (รวม `ENOBUFS` เติมใหม่) กับ `SEND_ZC` `epoll` drive รับ-ส่งแบบ readiness   |
| `ktls`   | ไม่มี                    | ติดตั้ง key แบบ `SOL_TLS` / `TCP_ULP`; เมื่อเปิด `tcp` ด้วย `LinuxSock` จะ implement `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver` รับ-ส่ง batch 64 แพ็กเก็ต กับ fast path แบบ non-blocking burst; `io_uring` มี GSO/GRO segmentation aggregation เพิ่ม                   |
| `uds`    | `net`                 | `UdsDriver` `AF_UNIX` path กับ abstract socket async connect รับ-ส่ง                                       |
| `fs`     | ไม่มี                    | `LinuxFile` `FsDriver` อ่าน-เขียนแบบสุ่มจุด `O_DIRECT` `fsync`/`fdatasync` preallocation และจัดการ directory            |
| `signal` | ไม่มี                    | `SignalDriver` `LinuxSignal`; สอง backend แชร์ `sigaction` handler กับสล็อต descriptor ปลุก                   |
| `shm`    | ไม่มี                    | `ShmDriver` กับ `LinuxShm`                                                                      |
| `proc`   | ไม่มี                    | `ProcSpawnDriver` `proc_spawn` กับ `proc_kill`                                                  |
| `tty`    | ไม่มี                    | `TtyDriver` กับ `LinuxRawGuard`                                                                 |
| `watch`  | ไม่มี                    | `WatchDriver` watch directory รอ process เสร็จ กับรอ raw descriptor                                           |

ต้องมี `uring` หรือ `poll` อย่างน้อยหนึ่งอย่าง มิฉะนั้น target Linux จะ compile ไม่ผ่าน เมื่อเปิดทั้ง `fs` กับ `tcp` พร้อมกัน `LinuxDriver` จะ implement `SendFileDriver` เพิ่ม: `io_uring` เดิน pipe pool `splice` ส่วน `epoll` เดิน `sendfile`

## โครงสร้างไฟล์

crate นี้เก็บเพียง layer เลือก backend กับ handle แบบพกพา การ implement วงจรเหตุการณ์ทั้งสองอยู่ที่ backend crate ของพวกมันตามลำดับ

- `src/lib.rs`: การจัดโครงสร้าง module, feature gate และ public export ที่ root ของ crate
- `src/tune.rs`: ประเภท core P/E กับรายชื่อ core ประหยัดพลังงาน CPU quota จาก cgroup สถานะประหยัดพลังงาน กับ probe การ bind NUMA แบบ local
- `src/select/mod.rs`: การเลือก `LinuxBackend` probe หนึ่งครั้ง `LinuxDriver` / `LinuxWake` / `LinuxPlatform` กับ contract forwarding ของ handle enum แต่ละตัว
- `src/select/net.rs`: `UnboundSock` `LinuxSock` `LinuxBufPool` `LinuxManagedBuf` ที่ใช้ร่วมกันสอง backend รวมถึง key installation ของ `AsKtlsFd` บน `LinuxSock`
- `src/select/tcp.rs` `udp.rs` `uds.rs` `fs.rs` `ext.rs` `mount.rs`: forward contract ของ driver แต่ละตัวไปยัง `io_uring` หรือ `epoll` ตาม backend ปัจจุบัน
- โทโพโลยี นาฬิกา signal engine directory scan แบบ batch process spawn shared memory file watch กับ kernel TLS ถูก implement โดย hio_linux_sys ส่วน crate root re-export เฉพาะ `LinuxTopo` `LinuxClock` `mono_now_ns` `LinuxSignal` `LinuxShm` `LinuxDirWatch` กับ kTLS interface เท่านั้น
- การ implement แบบ completion ของ `io_uring` (kernel ABI ring cancellation wake-up socket buffer ring และ file primitive) อยู่ใน [hio_uring](https://docs.rs/hio_uring)
- การ implement แบบ readiness ของ `epoll` อยู่ใน [hio_epoll](https://docs.rs/hio_epoll)
- `examples/wake_cancel.rs`: ตัวอย่าง cross-thread wake, async nop และ timeout buffer return

## การใช้งานและอินเทอร์เฟซ

ตัวอย่าง runnable ครบถ้วนด้านล่างตรงกับ `examples/wake_cancel.rs`:

```rust
//! การปลุกแบบผสม async no-op และการคืน buffer ตอนหมดเวลา บนวงจรเหตุการณ์ Linux ตัวเดียว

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// รัน demo
  pub fn run() -> io::Result<()> {
    // raw no-op กับสล็อตหมดเวลามีเฉพาะ backend แบบ completion
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // เธรดระบบทั่วไปไม่ถือ ring จึงทำได้เพียงเพิ่ม event count
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // async no-op เสร็จผ่านวงจรเดียวกัน
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // หมดเวลาจะรักษา buffer ไว้ คืนกลับตามเดิมเมื่อครบกำหนด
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

### การเลือก backend

- `LinuxBackend::Auto` ค่าเริ่มต้นจะ auto-detect: ตัวแปรสภาพแวดล้อม `HIO_LINUX_BACKEND` มีลำดับก่อน แล้วอ่าน `/proc/sys/kernel/io_uring_disabled` สุดท้ายยืนยันด้วย `io_uring_setup` จริงหนึ่งครั้ง; ring ที่สร้างสำเร็จจะใช้ทันที ไม่สร้าง ring สำหรับ probe เพิ่ม
- `HIO_LINUX_BACKEND` รับค่า `auto` `uring` `io_uring` `epoll` กับ `poll` ค่าอื่นคืน `InvalidInput`
- `LinuxDriver::with_backend` บังคับ backend ได้ชัด; ขอ backend ที่ไม่ได้ compile ไว้จะคืน `Unsupported`
- `LinuxDriver::backend` คืนค่า `IoUring` หรือ `Epoll` ที่ใช้จริง
- `LinuxPlatform::new_driver` เท่ากับ `LinuxDriver::new` ใช้โหมด auto

### Driver พื้นฐานและการข้าม core

- `LinuxPlatform` implement `Platform` โดย `new_driver` สร้าง `Rc<LinuxDriver>` ที่ bind กับ thread ปัจจุบัน และ `LinuxWake` ที่ส่งข้าม thread ได้
- `LinuxDriver` implement `IoDriver` (`submit_wait` `flush_submit` `reclaim_idle` `has_dirty_reclaim` `local_wake`) และให้ `nop` `timeout_with_buf` `submit_nop` `submit_poll_in` `take_slot_res` รวมถึงวิธีสังเกตสถานะ (`setup_flag` `feat_flag` `supports_op` `ring_registered` `no_iowait` `live_slot_cnt` `live_page_cnt` `msg_wake_cnt` `event_wake_cnt`) backend `epoll` ไม่มี raw ring slot วิธีสังเกตเหล่านี้คืนศูนย์หรือ `false` ส่วนวิธี submit คืน `Unsupported`
- `LinuxWake` implement `RemoteWake` `wake` สำหรับเธรดทั่วไป ส่วน `wake_from_core` เมื่อเธรดที่เรียกถือ driver อยู่และสองฝั่งเป็น `io_uring` จะส่งผ่าน message ring โดยตรงก่อน มิเช่นนั้นจะ fallback เป็น `eventfd`
- `op_code` เผย constant ของ `io_uring` opcode ที่ใช้โดย internal probe

### Topology Detection และ Clock

- `LinuxTopo` implement `Topology` อ่าน CPU ของระบบ, NUMA node, hyperthread group และ cpuset/cgroup restriction พร้อมให้ core affinity binding
- `LinuxClock` implement `Clock` โดย `mono_now_ns` คืนค่า monotonic nanosecond timestamp
- `platform::IS_NATIVE` ระบุว่า build ปัจจุบัน targeted ไปที่ Linux platform หรือไม่

### Socket ทั่วไปและ Fixed File Table

ต้องเปิด feature `net`

- `UnboundSock` ครอบ raw socket descriptor ที่ยังไม่ได้ bind กับวงจรเหตุการณ์ใด (implement `AsRawFd` กับ `AsFd` ดู protocol family และ type จาก `domain` / `sock_type`) ย้ายไป target core ได้ผ่าน `sock_adopt`
- `LinuxSock` ประกอบด้วย variant `io_uring` หรือ `epoll` ให้ `raw_fd` `domain` `sock_type` กับ `detach_fd`; variant `io_uring` มี index สล็อตไฟล์ตรึง `fixed_idx` เพิ่ม เมื่อ ownership destruct จะ deregister สล็อตกับปิด descriptor อัตโนมัติ
- `LinuxBufPool` กับ `LinuxManagedBuf` ให้ buffer รับที่จัดการด้วย page arena สังเกตค่า `buf_cap` `buf_len` `live_buf_cnt` `live_arena_cnt` `mapped_byte_cnt`; variant `io_uring` มี `pbuf_active` `enobuf_cnt` กับ `alloc` ตรง ๆ ส่วน variant `epoll` ช่าตามต้องการผ่าน byte hint ของ kernel
- backend ทั้งสองของ `LinuxDriver` implement `NetDriver` (`sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` `sock_drop` ค่าเริ่มต้น); การสังเกตตารางไฟล์ตรึง (`fixed_fd_cap` `fixed_fd_live_cnt` `fixed_fd_active`) คืนศูนย์ภายใต้ `epoll`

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

- เมื่อเปิด feature `fs` จะ export `LinuxFile` (`raw_fd` กับ `AsRawFd`) `LinuxDriver` implement `FsDriver` โดยมี `Cap::direct_io` เป็นจริง `file_open` `file_read_at` `file_write_at` `file_sync` (ภายใต้ `io_uring` `SyncMode::Data` กับ `SyncMode::Barrier` เดิน `IORING_FSYNC_DATASYNC` ภายใต้ `epoll` ตรงกับ `fdatasync` `SyncMode::Full` เดิน `fsync`) `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` ค่าเริ่มต้น รวมถึง `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- เมื่อเปิดทั้ง `fs` กับ `tcp` `LinuxDriver` จะ implement `SendFileDriver::send_file_raw`: `io_uring` cache pipe คู่ภายใน core แล้ว async ส่งช่วงไฟล์ไป streaming socket ผ่าน `splice` ส่วน `epoll` เปลี่ยนใช้ `sendfile(2)` ทำ zero-copy send แบบเดียวกัน
- `io_uring` รองรับ buffer ตรึง: `register_buf_li` ลงทะเบียน `IORING_REGISTER_BUFFERS` ด้วย list ของ `IoSliceRaw` `file_read_fixed_at` กับ `file_write_fixed_at` เดิน `READ_FIXED` / `WRITE_FIXED` ตาม index สล็อต ลด overhead lock page ต่อ transfer; `unregister_buf_li` deregister และเมื่อ driver destruct จะ deregister อัตโนมัติก่อนปิด ring
- `register_buf_li` เป็นวิธี `unsafe`: ระหว่างลงทะเบียน address กับความยาวของ buffer ต้องคง valid อยู่เสมอ ห้าม free หรือ realloc; backend `epoll` ไม่มีตาราง buffer ตรึง การลงทะเบียนคืน `Unsupported` ส่วน deregister เป็น no-op

### Cross-build นอก Linux

ภายใต้ target ที่ไม่ใช่ Linux จะไม่ export driver network และ file types เนื้อหา crate ว่างเปล่า ทำให้ workspace ระดับบนสามารถ compile และตรวจ cross-platform บน macOS Windows ฯลฯ ได้
