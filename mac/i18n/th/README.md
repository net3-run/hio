# hio_mac

เบ็กเอนด์ macOS ของ hio runtime พัฒนาโดยตรงบนอินเทอร์เฟซ `kevent64` ของ `kqueue` ให้บริการจัดการโทโพโลยีและ QoS การปลุกข้ามเธรด แคชสถานะพร้อมของซ็อกเก็ต TCP UDP ซ็อกเก็ตดอมเมน Unix และพูลไฟล์ที่เริ่มตามความต้องการ สำหรับลูปประมวลผลคอร์เดียว

macOS ไม่มี `eventfd` และไม่รองรับการส่งคำสั่งแบบ asynchronus ไปยังซ็อกเก็ต `hio_mac` ใช้ดีสคริปเตอร์ `kqueue` เดียวเป็นพาหะของลูป การ submit harvest และ wake-up รวมลงสู่เส้นทางเดียว; ไฟล์ปกติขับเคลื่อนด้วย `kqueue` ไม่ได้ จึงมอบให้เธรดพูลไฟล์ที่เริ่มตามความต้องการ

## จุดเด่นหลัก

- Single-descriptor event loop: submit, reclaim และ wake ใช้ `kqueue` เดียวร่วมกัน; การเปลี่ยนแปลงส่งเข้า kernel เป็น batch 128 รายการ พร้อมอ่าน `EV_ERROR` acknowledgment, event batch limit ก็ 128
- ความพร้อมแบบ edge-trigger: เมื่อรับดูแลเป็นครั้งแรก เก็บ `EVFILT_READ` และ `EVFILT_WRITE` (`EV_CLEAR`) ไว้ชั่วคราว แล้วส่งเข้าระบบพร้อมกันในรอบ `submit_wait` ถัดไป; สภาวะคงที่การส่ง-รับไม่ส่งการเปลี่ยนแปลงอีก; ตัวหุ้ม handle ใช้ `hio_reactor::Sock` จากเอนจินร่วมกัน เชื่อมตรงเข้า `Rc<SockReady>` แคชคอร์เดียว แพลตฟอร์มร้อนปราศจากล็อก; หลัง submit สำเร็จ เขียน `set_registered(true)` โดยตรงตาม prefix ที่ใช้ไปแล้ว ไม่ต้องถอดรหัส `udata` หรือค้นตาราง ค่าใช้จ่ายเครื่องหมายตัวกรองแบบคู่ไม่ขึ้นกับความยาวการเปลี่ยนแปลง; prefix ที่ใช้แล้วเลื่อนด้วย cursor ของ `change_head` ไม่ต้องย้ายส่วนท้าย; เมื่อ prefix ตัดกลางคู่ คู่นั้นคง pending และหักเฉพาะจำนวนที่ใช้แล้ว; การปล่อยซ็อกเก็ตเพียงทำ tombstone ให้การเปลี่ยนแปลงของมันและลบรายการ pending ที่สอดคล้อง ส่วนท้ายบีบอัดครั้งเดียวในรอบ submit ถัดไป ไม่ต้องจัดเรียงดัชนีอื่นใหม่สำหรับซ็อกเก็ตแต่ละตัว
- การปล่อยแบบแบ่งส่วนหน่วงเวลา: เมื่อลูปที่ borrow ดีสคริปเตอร์อยู่ถูกปิด รายการปล่อยเข้าคิวแยกตามลูปเจ้าของ; แต่ละรอบรับเฉพาะกลุ่มของลูปตนเอง รายการ pending ของลูปอื่นไม่เข้าร่วมการสแกน กลุ่มของลูปที่หายไปแล้วจะปล่อยรวมโดยเธรดนี้ก่อน kernel เสร็จ
- การปรับตัวตามหน้าพื้นฐานและ alignment: buffer แบบ batch ของ `getattrlistbulk` ปัดขึ้นตาม `hio_buf::page_byte()` ข้อมูล volume fallback เป็นหน้าพื้นฐานเมื่อ `statfs` ไม่รายงานขนาดบล็อก; ช่วง `F_PREALLOCATE` ปัดออกนอกตาม `hio_buf::io_align()` (หน้าพื้นฐานไม่น้อยกว่า 4 KiB) ไม่ใช้ 4 KiB เป็นขนาดหน้าของ Apple Silicon อีกต่อไป
- Cross-thread wake: `MacWake` ถือ shared awake flag และ `EVFILT_USER` ที่ register อยู่; เมื่อ target loop กำลัง run จะเปลี่ยนเฉพาะ flag, ค่อยส่ง `NOTE_TRIGGER` เข้า kernel เฉพาะเมื่อ target asleep หรือกำลังจะ asleep
- การจัด QoS: `MacTopo` วิเคราะห์คอร์ประสิทธิภาพและคอร์ประหยัดจาก `hw.perflevel*` ตั้ง QoS class ของ `pthread` ตอนจัดวาง และเพิ่ม Mach cache affinity hint; ลูปเหตุการณ์ใช้ `QOS_CLASS_USER_INTERACTIVE` เธรด worker แบบ blocking ใช้ `background_worker_init` เพื่อรับ `QOS_CLASS_UTILITY` เมื่อ kernel ปฏิเสธจะคง class ที่รับมามีอยู่; class ของ worker ในพูลดิสก์ให้ `hio_fsblock` ตรวจเอง
- พูลดิสก์แบบไม่บังคับ: `hio_fsblock::FsPool` เริ่มทำงานเมื่อมีการใช้งานไฟล์ครั้งแรก เธรด worker อยู่บนคอร์ประสิทธิภาพด้วย `QOS_CLASS_USER_INITIATED` หลีกเลี่ยง latency จากการปลุกข้าม cluster ของ burst แบบ sync; คอร์และเธรด worker สื่อสารผ่าน ring SPSC สองเส้น ฐาน alignment 128 ไบต์ slot ใน ring จำกัดที่ cache line เดียว (`FsOp` ≤ 48 ไบต์, `SubJob` และ `DoneJob` ≤ 64 ไบต์) กล่อง `OpenPath` และ `IovSet` ที่ว่างคืนพูลเพื่อใช้ซ้ำ
- การทำลายแบบซิงโครนัส: `Drop` ของ `MacFile` และ `MacSock` ปลดปล่อยดีสคริปเตอร์และการลงทะเบียนความพร้อมในเธรดที่เรียกผ่าน `file_drop` / `sock_drop` โดยค่าเริ่มต้น ไม่จัดสรรงาน และไม่พึ่งพาการทำงานของวงจร
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` ต่างมี gate ของตัวเอง, pull in primitives ตามต้องการ

## Feature gates

| ชื่อฟีเจอร์ | เปิดใช้งานตาม | ความสามารถใหม่                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| feature ว่างเริ่มต้น | ไม่มี | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain` |
| `net` | ไม่มี | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ตารางพร้อมใช้งานร่วมของ `hio_reactor` |
| `tcp` | `net` | ตัว implement ของ `TcpDriver`、สร้างการเชื่อมต่อด้วย `connectx`、การส่ง/รับแบบเวกเตอร์、การรับแพ็กเก็ตแบบจัดการตามคำแนะนำจาก `kevent64_s::data`                    |
| `udp` | `net` | ตัว implement ของ `UdpDriver`、การส่ง/รับแบบแบทช์ 64 แพ็กเก็ต、การส่ง/รับ ECN、การตรวจสอบปลายทางของซ็อกเก็ตเชื่อมต่อ                                        |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（การส่ง handle หลายตัวแบบอะตอมผ่าน `SCM_RIGHTS`）                                    |
| `fs` | ไม่มี | `MacFile`, `FsOp`/`FsPool` ของ `hio_fsblock`, ชุดไฟล์ asynchronus ทั้งหมดและ `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | ไม่มี | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/pipe）และ `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | ไม่มี | `ShmDriver` และ `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc` | ไม่มี | `ProcSpawnDriver`（การสืบทอด whitelist ของ `posix_spawnp`、`Suspend`/`Resume`/`Kill`）                            |
| `tty` | ไม่มี | `TtyDriver` และ `MacRawGuard`                                                                         |
| `signal` | ไม่มี | `SignalDriver` และ `MacSignal`（`EVFILT_SIGNAL`）                                                     |

เมื่อเปิดทั้ง `fs` กับ `tcp` พร้อมกัน, `MacDriver` จะ implement `SendFileDriver` เพิ่ม โดยผ่าน Darwin `sendfile` เพื่อส่ง file range เข้า socket

## โครงสร้างไฟล์

- `src/lib.rs`: module organization, feature gates และ public export ของ crate root
- `src/tune.rs`: การคำนวณแบบ platform-independent ล้วน: การ mapping QoS class การปัด timeout เป็น tick การปัดช่วง `io_align` และการ fallback ของการตรวจวัด ทดสอบ unit test บน host ที่ไม่ใช่ Darwin ได้
- `src/topo.rs`: `MacTopo` วิเคราะห์โทโพโลยีและจัด QoS ตรวจหน้าพื้นฐานและโหมดประหยัดไฟฟ้า `MacClock` `mono_now_ns`
- `src/wake.rs`: shared awake flag และ `EVFILT_USER` wake impl `MacWake`
- `src/kqueue.rs`: `MacPlatform` `MacDriver` และลูปเหตุการณ์ `kevent64` สถานะพร้อมใช้งานร่วม `ReactorInner`; รายการ staging ใช้ cursor ของ `change_head` และ tombstone mark เพื่อกำจัด การย้ายทีละซ็อกเก็ต การลงทะเบียน aux drain ใช้ `hio_posix::aux` ร่วม
- `src/watch.rs`: `WatchDriver` สำหรับ watch โฟลเดอร์ กระบวนการปิด และดีสคริปเตอร์เปล่า; ตาราง slot ใช้ `hio_slab::GenSlab` ร่วม watch token คงบิตสูงเป็นเครื่องหมาย watch
- `src/net.rs`: `UnboundSock` `MacSock` `MacBufPool` `MacManagedBuf` `ReactorHost` implementation และ forwarding ของ `NetDriver` / `NetStdDriver` ไปยังเอนจินร่วม
- `src/tcp.rs`: forwarding ของ `TcpDriver` การ connect ด้วย `connectx` การส่งแบบ scatter ของ `sendfile` และ `StreamVecHost` ด้วย `writev`
- `src/udp.rs`: forwarding ของ `UdpDriver` และการ batch ของ `UdpBatchHost` ด้วย `recvmsg_x`/`sendmsg_x` และการ fallback ทีละ packet
- `src/uds.rs`: forwarding ของ `UdsDriver`; ที่อยู่ดอมเมน Unix การ bind และการ回収เส้นทางล้าสมัย ให้โดยเอนจินร่วมและ `hio_posix::uds`
- `src/fs.rs`: handle `MacFile` ไม่โปร่งใส การ bind `FsBlockHost` forwarding ของ `FsDriver` และ `SendFileDriver`; `file_alloc` ปัดช่วงตาม `io_align` ก่อนมอบให้พูลดิสก์ พูลดิสก์และการใช้งานไฟล์ทั่วไปมาจาก `hio_fsblock` ฟีเจอร์ไฟล์ POSIX มาจาก `hio_posix`
- `src/fs_bulk.rs`: การสแกนแบบ batch ของ `getattrlistbulk` และการอ่านข้อมูล volume ของ `FsBulkDirDriver`; buffer batch ปัดขึ้นตามหน้าพื้นฐาน
- `src/mount.rs`: snapshot ตาราง mount และ merge diff ของ `EVFILT_FS` + `getfsstat` (ใช้ `hio_trait::diff_mount_li` ร่วม การเปลี่ยนแปลงเหลือและ capacity ทั้งหมดไม่ถือเป็น remount); slot ของ handle ใช้ `hio_slab::GenSlab` ร่วม เมื่อไม่มีขนาดบล็อก volume fallback เป็น `hio_buf::page_byte()`
- `examples/wake_cancel.rs`: cross-thread wake, auxiliary drain, staged submit และ idle reclaim demo

## การใช้งานและ interface

ตัวอย่างต่อไปนี้รันได้ครบถ้วนตาม `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake-up, aux drain และ staging submit บน macOS event loop เดียว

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

  /// ระยะเวลาที่อนุญาตให้ sender ทำงาน
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// ช่วงเวลาว่างระหว่าง wake-up สองครั้งของ sender
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ค่า timeout สั้นสำหรับสิ้นสุด demo
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// จำนวน entry ที่ producer push ต่อ wake-up หนึ่งครั้ง
  const ITEM_CNT: usize = 3;

  /// แหล่ง aux ที่ลูป drain ก่อนและหลังแต่ละรอบ wait
  struct DrainHook {
    /// จำนวน entry ที่ producer push ไปแล้วแต่ลูปยังไม่ reclaim
    pending: Arc<AtomicUsize>,
    /// จำนวน entry ที่ hook นี้ reclaim ภายใน lifecycle ของลูป
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// รัน demo
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ไม่สามารถ fix thread id ได้ ตอนจัดวางจึงเปลี่ยนเป็นขอ QoS class ของคอร์ที่เลือก
    // และเพิ่ม Mach cache affinity hint ไว้ข้าง ๆ
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // ลูปถือเพียง weak reference แหล่งจัดการ lifecycle ของตัวเองเอง
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // เธรด OS ปกติไม่ถือลูป จึงเพียงเพิ่ม wake-up count
    // และ push งานเข้า aux drain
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
    // การปลุกที่เข้ามาก่อนที่ลูป reset เป็น idle จะทำให้รอบถัดไปเป็น
    // non-blocking scan ที่ไม่มี kernel event ดังนั้น sender จึงปลุกต่อเนื่อง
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

    // build พื้นฐานไม่ stage kernel change ใด ๆ ดังนั้น flush ไม่ส่งอะไรเข้าระบบ
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // bounded wait ที่ไม่มี completion ก็กลับเมื่อ timer หมด
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // idle reclaim ปล่อย buffer ที่เหลือจาก burst ที่ drain แล้ว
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

- `MacPlatform` implement `Platform` `probe_topo` คืน `MacTopo` `new_driver` สร้าง `Rc<MacDriver>` ที่ bind เธรดปัจจุบันกับ `MacWake` ที่ส่งข้ามเธรดได้ และพยายามตั้งเธรดปัจจุบันเป็น `QOS_CLASS_USER_INTERACTIVE`; `MacDriver::new` ใช้แทนกันได้; `new_with_tick` รับ wait tick โดยตรง
- `MacDriver` implement `IoDriver` ให้ `flush_submit` `submit_wait` `reclaim_idle` และ `local_wake`; `submit_wait(None)` รอจน complete wake-up หรือ signal `Some(d)` จำกัดเวลา wait; หลังติดตั้ง tick wait ที่ไม่ใช่ศูนย์จะปัดขึ้นเป็น tick นั้น wait ศูนย์หรือไม่มีการติดตั้ง tick คงเวลาเดิม timeout ที่เกิน `i32::MAX` วินาทีจะถูกตัด
- `MacDriver` มี `cfg` `timer_tick_ns` `kq_fd` `wake_event_cnt` `pending_change_cnt` และ `register_aux_drain` เพิ่มเติม; เปิด `net` แล้วมี `ready_live_cnt` `ready_seg_cnt`; เปิด `fs` แล้วมี `fs_pool_started` และ `fs_pool`
- `AuxDrain::drain` return จำนวนรายการที่ process รอบนี้; `submit_wait` drain registered source ก่อน asleep กับหลัง return แต่ละครั้ง, รายการที่ core thread push จึงไม่ต้องรอตIMER, รายการจาก thread อื่นถึงพร้อม wake
- `MacWake` implement `RemoteWake`, `wake` เรียกได้จาก thread ใดก็ได้; หลัง handle ปิด, invocation เป็น no-op; เมื่อ target loop กำลัง run จะ set shared flag เฉพาะ, trigger `EVFILT_USER` เฉพาะเมื่อ target idle

### Topology probing และ clock

- `MacTopo` implement `Topology`, อ่าน `hw.nperflevels` และ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ป้าย level 0 เป็น performance core, 其余เป็น efficient core; เมื่อไม่มี tree นี้ fallback เป็น `hw.logicalcpu`, `hw.ncpu` และ `hw.physicalcpu`
- `pin_current` set `QOS_CLASS_USER_INTERACTIVE` หรือ `QOS_CLASS_UTILITY` ตาม core type, และใช้ `thread_affinity_policy` เขียน cache affinity label; `pin_verify` อ่าน affinity policy กลับ, เมื่อ kernel ไม่ support query ใช้ QoS hint ของ thread นั้นเอง
- `probe_page_byte` อ่าน `hw.pagesize` เป็นอันดับแรก fail แล้ว fallback เป็น `hio_buf::page_byte()` fail อีก fallback เป็น 4 KiB; `probe_low_power` อ่านเฉพาะ `HIO_LOW_POWER` ไม่มีหรือเป็น `0` คือ `false` ไม่เปิด busy-poll โดย mistake เมื่อ probe fail
- `profile_env` รวมหน้าพื้นฐาน low power และ preset เป็น `ProfileEnv`; macOS ไม่มี NUMA และ cgroup ทั้งสองคงปิด
- `background_worker_init` ส่งให้ `hio_exec::BlockingCfg::with_worker_init` ได้โดยตรง; ตอนสร้าง `MacDriver` ใช้ primitive เดียวกันตั้งเثرดปัจจุบันเป็น interactive class; ทั้งสองใช้ `pthread_set_qos_class_np` ตั้งเธรดปัจจุบัน fail แล้วคง class ที่รับมามี
- `MacClock` implement `Clock`, `now_ns` กับ `mono_now_ns` อ่าน `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`; clock นี้ให้โดย commpage, sampling ไม่เข้า syscall, และคง monotonic ตลอด process lifetime
- `platform` module อยู่เฉพาะ macOS build, `IS_NATIVE` เป็น true เสมอ

### ระดับปรับตาม hardware

- ขนาดหน้าเป็นไปตาม `hw.pagesize` `io_align` ใช้ `max(4 KiB, page_byte)`; หน้า 16 KiB ของ Apple Silicon จึงจำกัดทั้ง buffer I/O โดยตรงและช่วง pre-allocation
- ลูปเหตุการณ์โดยพื้นฐานคงเวลา wait ที่ caller ส่งมา; เมื่อ `new_with_tick` รับ tick ไม่ศูนย์ bounded timeout จะปัดขึ้นเป็น tick นั้น timeout ศูนย์ยังคงทำ non-blocking scan ครั้งเดียว
- คอร์ P/E วินิจฉัยจาก `hw.perflevel*` ไม่มี fallback เป็น performance core ทั้งหมด; ลูปเหตุการณ์ใช้ interactive class เธรด blocking ติดตั้ง utility class ได้ การตั้งค่า fail ปลอดภัยขณะรัน เธรดที่ bind core อยู่แล้วคง class ของ core นั้น
- low power ให้ startup side ประกาศผ่าน `HIO_LOW_POWER` (ไม่ว่างและไม่ใช่ `0` คือเปิด); ตั้งแล้ว runtime บังคับ `Interrupt` และปิด NAPI เบ็กเอนด์ macOS ไม่เดาสถานะแบตเอง

### Generic socket และ buffer

ต้องเปิด `net` feature

- `UnboundSock` encapsulate descriptor ที่ยังไม่ได้ bind loop, implement `AsRawFd` กับ `AsFd`, ใช้ `domain`, `sock_type` ดู protocol family กับ type, และ migratable across cores by value
- `MacSock` คือ socket ที่ถูก adopt โดย loop แล้ว, ให้ `raw_fd`, `domain`, `sock_type` และ `AsRawFd`; type นี้ไม่ข้าม thread, ตอน drop จะ reclaim readiness slot
- `MacBufPool` กับ `MacManagedBuf` เป็น type alias ของ `hio_buf::ManagedBufPool` กับ `ManagedBuf` ตามลำดับ ใช้ implementation เดียวกับเบ็กเอนด์อื่น พูลให้ `buf_cap` `buf_len` `live_block_cnt` `total_arena_cnt` และ `mapped_byte_cnt`; buffer ให้ `len` `cap` `is_empty` `class` `as_slice` และ implement `Deref<[u8]>` `AsRef<[u8]>` `IoBuf` `IoBufMut` และ `SetLen`
- `MacDriver` ดำเนินการ `NetDriver` โดยให้ `sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` และ `sock_drop` โดยค่าเริ่มต้น ดีสคริปเตอร์ใหม่ตั้งค่าเป็นแบบไม่บลอ็ก `FD_CLOEXEC` และ `SO_NOSIGPIPE` เสมอ และประยุกต์การรีใช้ที่อยู่ `TCP_NODELAY` บัฟเฟอร์ส่ง-รับ และ `IPV6_V6ONLY` ตาม `SockCfg`
- Address encoding เขียน `sin_len` หรือ `sin6_len`; ตอน decode ตรวจสอบ length ครอบคลุม address family กับ variant ก่อน แล้วค่อยอ่าน field

### TCP transport และ file send

- เปิด `tcp` feature แล้ว, `MacDriver` implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_connect_with` พยายามใช้ `connectx` ส่ง packet แรกพร้อม SYN; เมื่อ kernel reject fallback เป็น `connect` ธรรมดาแล้ว send; async connect complete ใช้ `SO_ERROR` แยก success กับ refused
- Vectored I/O ใช้ `readv` กับ `writev`; `iovec` ไม่เกิน 16 ตัววางบน stack, เกินนั้นย้ายไป heap และถูกจำกัดด้วย `IOV_MAX`; `tcp_send_zc` บน Darwin ไม่มี zero-copy path, เหมือน `tcp_send`
- `tcp_recv_managed` อ่าน byte hint จาก readiness event, ใช้ `FIONREAD` กับ `MSG_PEEK` ครั้งเดียวตรวจ, แล้ว borrow pool block ขนาดที่จำเป็นที่สุดตาม hint; เมื่อ hint miss คืน pool block แล้ว sleep อีกครั้ง
- เปิด `fs` กับ `tcp` พร้อมกัน `MacDriver::send_file_fd` กับ `SendFileDriver::send_file_raw` ใช้ `sendfile` ย้ายช่วงไฟล์ kernel จะเขียนจำนวนไบต์ที่ก้าวหน้าแล้วเมื่อ `EAGAIN` หรือ signal interrupt ลูปจึง advance offset ตามนั้น; คำขอความยาวศูนย์กลับตรงก่อนเรียก ซ็อกเก็ตที่ไม่ใช่ stream รายงาน `InvalidInput`

### UDP batching และ ECN

ต้องเปิด `udp` feature

- `MacDriver` implement `UdpDriver`, มี sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single & batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) และ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- จำกัด batch เดียวที่ 64 datagram `recvmsg_x` กับ `sendmsg_x` resolve ผ่าน `dlsym(RTLD_DEFAULT, ...)` ครั้งแรกที่ใช้และ cache ต่อ process; เมื่อไม่มี symbol หรือคืน `ENOSYS` `ENOTSUP` `EOPNOTSUPP` จะ fallback ทีละ packet ด้วย `recvmsg` กับ `sendmsg`; build แบบ debug ตั้ง `HIO_MAC_UDP_NO_MSG_X` ได้เพื่อบังคับใช้ fallback path ตัวแปรอ่านต่อ process ครั้งเดียว
- `udp_send_connected` กับ `try_send_connected` ข้าม destination address บนซ็อกเก็ตที่ connect แล้ว หลีกเลี่ยง XNU ปฏิเสธ address ชัดเจนด้วย `EISCONN`
- `MsghdrX` declare ตาม XNU `struct msghdr_x`, compile-time assertion ผูก offset ทุก field ของ public `msghdr` กับ overall size/alignment ไว้กับ struct นี้
- Receiver อ่าน per-packet traffic class ผ่าน `IP_RECVTOS` หรือ `IPV6_RECVTCLASS`, take 2 bit สุดท้ายเป็น ECN codepoint; `set_tos_ecn` เขียน `IP_TOS` กับ `IPV6_TCLASS` แยกกัน
- Connected socket batch send ใช้ `getpeername` อ่าน peer ก่อนแล้ว compare ทีละ packet, เมื่อ mismatch รายงาน `EISCONN`, กัน `sendmsg_x` ซ่อน destination บน connected fast path
- `set_gro` รับ request แต่ไม่ทำ coalescing, `gso_max_seg` return 1; `udp_send_gso` ส่งแต่ละ segment เป็น datagram แยกผ่าน batch call

### Unix domain socket

ต้องเปิด `uds` feature

- `MacDriver` implement `UdsDriver`, ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`
- Path ต้องเป็น filesystem path ที่ไม่ว่าง: abstract name ที่ byte แรกเป็น NUL ถูก reject, internal NUL กับ path ที่รวม trailing NUL ไม่ลง `sun_path` ก็ error; ตอน encode เขียน `sun_len`, length ครอบคลุม address family, path และ trailing NUL
- `uds_bind` เจอ `EADDRINUSE` จะ probe ด้วย datagram connect ต่อ path นั้น: เฉพาะ stale entry ที่ยังเป็น socket file และ return `ECONNREFUSED` จะถูก delete แล้ว retry, active listener, regular file, directory และ symlink อยู่เหมือนเดิม

### การปล่อย handle แบบหน่วงเวลา

- Handle ของ directory watch และ mount watch ที่ destruct ขณะลูป state ถูก borrow จะส่ง slot และดีสคริปเตอร์ให้ local delayed queue ของเธรด ปิดในรอบ `submit_wait` ถัดไป; ดีสคริปเตอร์คงเปิดจน `EV_DELETE` เสร็จ หลีกเลี่ยงการลบ reuse ดีสคริปเตอร์ที่มีเลขเดียวกัน
- เมื่อ queue ของการปล่อยซ็อกเก็ตว่าง ข้ามการลด weak reference และการตรวจสอบ owner; รอบ idle ไม่ต้องเสียค่าใช้จ่ายส่วนนี้

### File I/O และ disk pool

ต้องเปิด `fs` feature

- `MacFile` ให้ `raw_fd`, `AsRawFd` และ `Debug`; descriptor เก็บใน `Rc<OwnedFd>`, in-flight op ถือ clone ส่วนตัว, cancel future แล้ว drop handle, ผู้ถือคนสุดท้ายยัง close
- `hio_fsblock::FsPool` เริ่มจาก `MacDriver::fs_pool` ตามความต้องการ `submit` คืน `FsFuture` `submit_batch` คืน `Vec<FsFuture<R>>` ตามลำดับ input output ทั้งสองเป็น `(FsOutcome, R)`; `live_slot_cnt` `in_flight_cnt` `skipped_cancel_cnt` และ `worker_qos` สำหรับ observing
- `FsOp` ให้ `nop`, `callback`, และ unsafe constructor `read_at`, `write_at` ที่ผู้เรียกต้อง guarantee descriptor กับ buffer alive; เมื่อ future ถูก drop ล่วงหน้า short-circuit ด้วย ring slot cancel flag, payload ที่ถูก abandon ปักอยู่ข้าง slot, core thread release ตอน drain complete event
- ระหว่าง core กับ worker เป็น 2 ring ขนาด 256 slot แบบ single-producer single-consumer, สอง index แต่ละตัวอยู่ cache line 128 byte; worker thread ก่อน asleep และ core thread ก่อน ring ต่างทำ `SeqCst` fence, กัน ARM64 store/load reordering ทำลาย wake; worker thread capture op panic แล้ว publish error complete, กัน ring slot หายถาวร
- `MacDriver` implement `FsDriver`: `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` default `file_drop` และ `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- Darwin ไม่มี `O_DIRECT` `Cap::direct_io` เป็น true ตอน open ใช้ `F_NOCACHE` ปิด unified buffer cache ของดีสคริปเตอร์นั้น ปฏิเสธ hint นี้จะทำให้ open fail; `no_cache` พยายามปิดแคชเท่านั้น การอ่าน-เขียนปกติมอบให้เธรด worker ด้วย `pread` และ `pwrite` ตามลำดับ ความยาวครั้งเดียวไม่เกิน `i32::MAX`; handle ที่มี `O_APPEND` ใช้ `write` แทน เพราะ XNU จะทิ้ง semantics การ append บน `pwrite`
- `file_sync` `SyncMode::Data` กับ `SyncMode::Barrier` ใช้ `F_BARRIERFSYNC`, `SyncMode::Full` ใช้ `F_FULLFSYNC`; เมื่อ volume ไม่ support command นั้น fallback เป็น `fsync`; `fs_sync_dir` open directory ด้วย `O_DIRECTORY` แล้วทำ `F_FULLFSYNC`
- `file_alloc` ปัด `[off, off + len)` ตาม `io_align` ออกนอกก่อน แล้วใช้ `F_PREALLOCATE` และ `F_PEOFPOSMODE` reserve ถึงท้าย target ขอ contiguous ก่อน fail แล้วลองแบบไม่ contiguous; เมื่อการปัดจะเกิน `i64::MAX` คงช่วงเดิมให้ range check ตัดสิน คำขอที่เกินขอบเขตเดิมกลับ invalid input ไม่ wrap-around
- ดีสคริปเตอร์ที่ open ด้วย `F_NOCACHE` ไม่ผ่าน unified cache buffer อ่าน-เขียนและช่วงไฟล์ควรอยู่บนขอบเขต `io_align`; ด้าน buffer ใช้ `hio_buf::AlignedBuf` รับรอง `file_advise` ใช้ `F_RDAHEAD` สลับ sequential pre-read `Advise::DontNeed` กลับตรง

### Cross-build บน non-macOS

บน target ที่ไม่ใช่ macOS ไม่ compile module driver network และไฟล์ module `platform` ไม่มีด้วย crate คงแค่ root module ว่าง; workspace บนจึง compile และ check แบบ cross-platform บน Linux Windows และอื่น ๆ ได้
