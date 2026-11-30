[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

แบ็กเอนด์ macOS ของรันไทม์ hio เขียนบนอินเทอร์เฟซ `kevent64` ของ `kqueue` โดยตรง ให้บริการการจัดการโทโพโลยีและระดับคุณภาพการบริการ การปลุกข้ามเธรด แคชความพร้อมของซ็อกเก็ต TCP UDP ซ็อกเก็ตดอมเมน Unix และพูลไฟล์ที่เริ่มต้นตามความต้องการ แก่วงจรการดำเนินงานบนคอร์เดียว

macOS ไม่มี `eventfd` และไม่สามารถส่งคำขอแบบอสังโครนัสไปยังซ็อกเก็ตได้ `hio_mac` ใช้ดีสคริปเตอร์ `kqueue` ตัวเดียวแบกรับวงจร การส่ง การเก็บเกี่ยว และการปลุกทั้งหมดรวมลงเส้นทางเดียว; ไฟล์ปกติไม่สามารถขับเคลื่อนด้วย `kqueue` ได้จึงมอบให้เธรดพูลไฟล์ที่เริ่มต้นตามความต้องการ

## จุดเด่นหลัก

- Single-descriptor event loop: submit, reclaim และ wake ใช้ `kqueue` เดียวร่วมกัน; การเปลี่ยนแปลงส่งเข้า kernel เป็น batch 128 รายการ พร้อมอ่าน `EV_ERROR` acknowledgment, event batch limit ก็ 128
- ความพร้อมแบบขอบสัญญาณ (edge-triggered): เมื่อรับเลี้ยงครั้งแรกให้จัดเก็บ `EVFILT_READ` และ `EVFILT_WRITE` (`EV_CLEAR`) ไว้ชั่วคราว แล้วส่งการลงทะเบียนแบบกลุ่มพร้อม `submit_wait` รอบถัดไป; ในสภาวะปกติไม่มีการส่งการเปลี่ยนแปลงเพิ่มเติมอีก; ซ็อกเก็ตแต่ละตัวเชื่อมต่อโดยตรงกับแคชนิคอร์ `Rc<SockReady>` ทางด่วนไม่มีล็อก
- Cross-thread wake: `MacWake` ถือ shared awake flag และ `EVFILT_USER` ที่ register อยู่; เมื่อ target loop กำลัง run จะเปลี่ยนเฉพาะ flag, ค่อยส่ง `NOTE_TRIGGER` เข้า kernel เฉพาะเมื่อ target asleep หรือกำลังจะ asleep
- QoS placement: `MacTopo` parse `hw.perflevel*` เพื่อแยก performance core กับ efficient core, ตอน place จะ set `pthread` QoS class และแนบ Mach cache affinity hint
- พูลดิสก์แบบเลือกได้: `FsPool` เริ่มต้นเมื่อมีการปฏิบัติการไฟล์ครั้งแรก เธรดทำงานพำนักบนคอร์ประสิทธิภาพด้วย `QOS_CLASS_USER_INITIATED` เพื่อหลีกเลี่ยงค่าความล่าช้าในการปลุกข้ามคลัสเตอร์จากการกระชากแบบซิงโครนัส; คอร์หลักกับเธรดทำงานสื่อสารกันผ่านริงแบบผู้ผลิตเดียว-ผู้บริโภคเดียว 2 วงที่จัดแนว 128 ไบต์ โดยสล็อตริงจำกัดอยู่ในแคชไลน์เดียว (`FsOp` ≤ 48 ไบต์, `SubJob` และ `DoneJob` ≤ 64 ไบต์) กล่อง `OpenPath` และ `IovSet` ที่ว่างถูกส่งคืนพูลเพื่อใช้ซ้ำ
- การทำลายแบบซิงโครนัส: `Drop` ของ `MacFile` และ `MacSock` ปลดปล่อยดีสคริปเตอร์และการลงทะเบียนความพร้อมในเธรดที่เรียกผ่าน `file_drop` / `sock_drop` โดยค่าเริ่มต้น ไม่จัดสรรงาน และไม่พึ่งพาการทำงานของวงจร
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` ต่างมี gate ของตัวเอง, pull in primitives ตามต้องการ

## Feature gates

| ชื่อฟีเจอร์ | เปิดใช้งานตาม | ความสามารถใหม่                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ฟีเจอร์ว่างโดยปริยาย | ไม่มี | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | ไม่มี | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ตารางความพร้อมของซ็อกเก็ต                                |
| `tcp` | `net` | ตัว implement ของ `TcpDriver`、สร้างการเชื่อมต่อด้วย `connectx`、การส่ง/รับแบบเวกเตอร์、การรับแพ็กเก็ตแบบจัดการตามคำแนะนำจาก `kevent64_s::data`                    |
| `udp` | `net` | ตัว implement ของ `UdpDriver`、การส่ง/รับแบบแบทช์ 64 แพ็กเก็ต、การส่ง/รับ ECN、การตรวจสอบปลายทางของซ็อกเก็ตเชื่อมต่อ                                        |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（การส่ง handle หลายตัวแบบอะตอมผ่าน `SCM_RIGHTS`）                                    |
| `fs` | ไม่มี | `MacFile`、`FsOp`、`FsPool`、ชุดไฟล์แบบ asynchronize ทั้งหมด、`FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch` | ไม่มี | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/pipe）และ `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | ไม่มี | `ShmDriver` และ `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc` | ไม่มี | `ProcSpawnDriver`（การสืบทอด whitelist ของ `posix_spawnp`、`Suspend`/`Resume`/`Kill`）                            |
| `tty` | ไม่มี | `TtyDriver` และ `MacRawGuard`                                                                         |
| `signal` | ไม่มี | `SignalDriver` และ `MacSignal`（`EVFILT_SIGNAL`）                                                     |

เมื่อเปิดทั้ง `fs` กับ `tcp` พร้อมกัน, `MacDriver` จะ implement `SendFileDriver` เพิ่ม โดยผ่าน Darwin `sendfile` เพื่อส่ง file range เข้า socket

## โครงสร้างไฟล์

- `src/lib.rs`: module organization, feature gates และ public export ของ crate root
- `src/error.rs`: `MacError` และการแปลงเป็น `io::Error`
- `src/topo.rs`: `MacTopo` topology parsing กับ QoS placement, `MacClock`, `mono_now_ns`
- `src/wake.rs`: shared awake flag และ `EVFILT_USER` wake impl `MacWake`
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` และ `kevent64` event loop
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket address encoding กับ readiness wait
- `src/tcp.rs`: `TcpDriver`, `connectx` connect, vectored I/O, managed receive และ `sendfile`
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` batch processing กับ per-packet fallback
- `src/uds.rs`: `UdsDriver`, Unix domain address encoding กับ stale path reclaim
- `src/fs_pool.rs`: `FsPool`, single-producer single-consumer ring, `FsOp`, `FsFuture`, `FsOutcome`
- `src/fs.rs`: `MacFile`, `FsDriver` และ `SendFileDriver`
- `examples/wake_cancel.rs`: cross-thread wake, auxiliary drain, staged submit และ idle reclaim demo

## การใช้งานและ interface

ตัวอย่างต่อไปนี้รันได้ครบถ้วนตาม `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Basic driver และ cross-thread wake

- `MacPlatform` implement `Platform`, `probe_topo` return `MacTopo`, `new_driver` สร้าง `Rc<MacDriver>` ที่ bind กับ thread ปัจจุบัน และ `MacWake` ที่ส่งข้าม thread ได้; `MacDriver::new` ใช้งานเทียบเท่า
- `MacDriver` implement `IoDriver`, ให้ `flush_submit`, `submit_wait`, `reclaim_idle` และ `local_wake`; `submit_wait(None)` รอจน complete, wake หรือ signal, `Some(d)` จำกัดเวลา; timeout เกิน `i32::MAX` วินาทีจะถูก truncate
- `MacDriver` มี `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` และ `register_aux_drain` เพิ่มเติม; เปิด `net` แล้วมี `ready_live_cnt`, `ready_seg_cnt`; เปิด `fs` แล้วมี `fs_pool_started` และ `fs_pool`
- `AuxDrain::drain` return จำนวนรายการที่ process รอบนี้; `submit_wait` drain registered source ก่อน asleep กับหลัง return แต่ละครั้ง, รายการที่ core thread push จึงไม่ต้องรอตIMER, รายการจาก thread อื่นถึงพร้อม wake
- `MacWake` implement `RemoteWake`, `wake` เรียกได้จาก thread ใดก็ได้; หลัง handle ปิด, invocation เป็น no-op; เมื่อ target loop กำลัง run จะ set shared flag เฉพาะ, trigger `EVFILT_USER` เฉพาะเมื่อ target idle

### Topology probing และ clock

- `MacTopo` implement `Topology`, อ่าน `hw.nperflevels` และ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ป้าย level 0 เป็น performance core, 其余เป็น efficient core; เมื่อไม่มี tree นี้ fallback เป็น `hw.logicalcpu`, `hw.ncpu` และ `hw.physicalcpu`
- `pin_current` set `QOS_CLASS_USER_INTERACTIVE` หรือ `QOS_CLASS_UTILITY` ตาม core type, และใช้ `thread_affinity_policy` เขียน cache affinity label; `pin_verify` อ่าน affinity policy กลับ, เมื่อ kernel ไม่ support query ใช้ QoS hint ของ thread นั้นเอง
- `MacClock` implement `Clock`, `now_ns` กับ `mono_now_ns` อ่าน `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`; clock นี้ให้โดย commpage, sampling ไม่เข้า syscall, และคง monotonic ตลอด process lifetime
- `platform` module อยู่เฉพาะ macOS build, `IS_NATIVE` เป็น true เสมอ

### Generic socket และ buffer

ต้องเปิด `net` feature

- `UnboundSock` encapsulate descriptor ที่ยังไม่ได้ bind loop, implement `AsRawFd` กับ `AsFd`, ใช้ `domain`, `sock_type` ดู protocol family กับ type, และ migratable across cores by value
- `MacSock` คือ socket ที่ถูก adopt โดย loop แล้ว, ให้ `raw_fd`, `domain`, `sock_type` และ `AsRawFd`; type นี้ไม่ข้าม thread, ตอน drop จะ reclaim readiness slot
- `MacBufPool` ให้ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` และ `mapped_byte_cnt`; `MacManagedBuf` ให้ `len`, `cap`, `is_empty`, `class`, `as_slice`, และ implement `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` และ `SetLen`
- `MacDriver` ดำเนินการ `NetDriver` โดยให้ `sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` และ `sock_drop` โดยค่าเริ่มต้น ดีสคริปเตอร์ใหม่ตั้งค่าเป็นแบบไม่บลอ็ก `FD_CLOEXEC` และ `SO_NOSIGPIPE` เสมอ และประยุกต์การรีใช้ที่อยู่ `TCP_NODELAY` บัฟเฟอร์ส่ง-รับ และ `IPV6_V6ONLY` ตาม `SockCfg`
- Address encoding เขียน `sin_len` หรือ `sin6_len`; ตอน decode ตรวจสอบ length ครอบคลุม address family กับ variant ก่อน แล้วค่อยอ่าน field

### TCP transport และ file send

- เปิด `tcp` feature แล้ว, `MacDriver` implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_connect_with` พยายามใช้ `connectx` ส่ง packet แรกพร้อม SYN; เมื่อ kernel reject fallback เป็น `connect` ธรรมดาแล้ว send; async connect complete ใช้ `SO_ERROR` แยก success กับ refused
- Vectored I/O ใช้ `readv` กับ `writev`; `iovec` ไม่เกิน 16 ตัววางบน stack, เกินนั้นย้ายไป heap และถูกจำกัดด้วย `IOV_MAX`; `tcp_send_zc` บน Darwin ไม่มี zero-copy path, เหมือน `tcp_send`
- `tcp_recv_managed` อ่าน byte hint จาก readiness event, ใช้ `FIONREAD` กับ `MSG_PEEK` ครั้งเดียวตรวจ, แล้ว borrow pool block ขนาดที่จำเป็นที่สุดตาม hint; เมื่อ hint miss คืน pool block แล้ว sleep อีกครั้ง
- เปิดทั้ง `fs` กับ `tcp`, `MacDriver::send_file_fd` และ `SendFileDriver::send_file_raw` ใช้ `sendfile` ส่ง file range; kernel `EAGAIN` หรือ signal interrupt ยังเขียน bytes ที่ advance แล้ว, loop ใช้ advance offset; zero-length request return ตรง ๆ ก่อนเรียก

### UDP batching และ ECN

ต้องเปิด `udp` feature

- `MacDriver` implement `UdpDriver`, มี sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single & batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) และ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- Batch limit 64 datagram; `recvmsg_x` และ `sendmsg_x` resolve ผ่าน `dlsym(RTLD_DEFAULT, ...)` ครั้งแรกแล้ว cache ต่อ process; เมื่อ symbol ไม่มีหรือ return `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` fallback เป็น `recvmsg` และ `sendmsg` ทีละ packet; debug build ตั้ง `HIO_MAC_UDP_NO_MSG_X` บังคับใช้ fallback
- `MsghdrX` declare ตาม XNU `struct msghdr_x`, compile-time assertion ผูก offset ทุก field ของ public `msghdr` กับ overall size/alignment ไว้กับ struct นี้
- Receiver อ่าน per-packet traffic class ผ่าน `IP_RECVTOS` หรือ `IPV6_RECVTCLASS`, take 2 bit สุดท้ายเป็น ECN codepoint; `set_tos_ecn` เขียน `IP_TOS` กับ `IPV6_TCLASS` แยกกัน
- Connected socket batch send ใช้ `getpeername` อ่าน peer ก่อนแล้ว compare ทีละ packet, เมื่อ mismatch รายงาน `EISCONN`, กัน `sendmsg_x` ซ่อน destination บน connected fast path
- `set_gro` รับ request แต่ไม่ทำ coalescing, `gso_max_seg` return 1; `udp_send_gso` ส่งแต่ละ segment เป็น datagram แยกผ่าน batch call

### Unix domain socket

ต้องเปิด `uds` feature

- `MacDriver` implement `UdsDriver`, ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`
- Path ต้องเป็น filesystem path ที่ไม่ว่าง: abstract name ที่ byte แรกเป็น NUL ถูก reject, internal NUL กับ path ที่รวม trailing NUL ไม่ลง `sun_path` ก็ error; ตอน encode เขียน `sun_len`, length ครอบคลุม address family, path และ trailing NUL
- `uds_bind` เจอ `EADDRINUSE` จะ probe ด้วย datagram connect ต่อ path นั้น: เฉพาะ stale entry ที่ยังเป็น socket file และ return `ECONNREFUSED` จะถูก delete แล้ว retry, active listener, regular file, directory และ symlink อยู่เหมือนเดิม

### File I/O และ disk pool

ต้องเปิด `fs` feature

- `MacFile` ให้ `raw_fd`, `AsRawFd` และ `Debug`; descriptor เก็บใน `Rc<OwnedFd>`, in-flight op ถือ clone ส่วนตัว, cancel future แล้ว drop handle, ผู้ถือคนสุดท้ายยัง close
- `FsPool` เริ่มโดย `MacDriver::fs_pool` on-demand; `submit` return `FsFuture`, `submit_batch` return `Vec<FsFuture<R>>` เรียงตาม input order, output เป็น `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` และ `worker_qos` ใช้ observe
- `FsOp` ให้ `nop`, `callback`, และ unsafe constructor `read_at`, `write_at` ที่ผู้เรียกต้อง guarantee descriptor กับ buffer alive; เมื่อ future ถูก drop ล่วงหน้า short-circuit ด้วย ring slot cancel flag, payload ที่ถูก abandon ปักอยู่ข้าง slot, core thread release ตอน drain complete event
- ระหว่าง core กับ worker เป็น 2 ring ขนาด 256 slot แบบ single-producer single-consumer, สอง index แต่ละตัวอยู่ cache line 128 byte; worker thread ก่อน asleep และ core thread ก่อน ring ต่างทำ `SeqCst` fence, กัน ARM64 store/load reordering ทำลาย wake; worker thread capture op panic แล้ว publish error complete, กัน ring slot หายถาวร
- `MacDriver` ดำเนินการ `FsDriver`: `direct_supported` `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` โดยค่าเริ่มต้น รวมถึง `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- Darwin ไม่มี `O_DIRECT`, `direct_supported` return true, ตอน open ใช้ `F_NOCACHE` ปิด unified buffer cache ของ descriptor, reject hint นี้จะ make open fail; `no_cache` แค่พยายามปิด cache; regular read/write ใช้ `pread` กับ `pwrite` มอบให้ worker thread, single length ไม่เกิน `i32::MAX`; handle ที่มี `O_APPEND` ใช้ `write` แทน, เพราะ XNU drop append semantics บน `pwrite`
- `file_sync` `SyncMode::Data` กับ `SyncMode::Barrier` ใช้ `F_BARRIERFSYNC`, `SyncMode::Full` ใช้ `F_FULLFSYNC`; เมื่อ volume ไม่ support command นั้น fallback เป็น `fsync`; `fs_sync_dir` open directory ด้วย `O_DIRECTORY` แล้วทำ `F_FULLFSYNC`
- `file_alloc` ใช้ `F_PREALLOCATE` กับ `F_PEOFPOSMODE` reserve ถึง target end, ทำ sequential ก่อน, fail แล้วค่อย non-sequential; `file_advise` ใช้ `F_RDAHEAD` สลับ sequential pread, `Advise::DontNeed` return ตรง ๆ

### Cross-build บน non-macOS

Non-macOS target ไม่ compile driver, network และ file module, export เฉพาะ `MacError` กับ `From<MacError> for io::Error`, `platform` module ไม่มี; upper workspace จึง compile กับ check ได้ cross-platform บน Linux, Windows ฯลฯ
