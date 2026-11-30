[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

ບັ້ນຫຼັງ macOS ຂອງ hio runtime, ສ້າງຂຶ້ນໂດຍກົງຈາກ interface `kevent64` ຂອງ `kqueue`, ໃຫ້ loop ດຳເນີນງານແຖບດຽວສາມາດໃຊ້ການຈັດການ topology ແລະ QoS, ການຕື່ນຕາຍຂ້າມ thread, cache ຄວາມພ້ອມຂອງ socket, TCP, UDP, Unix domain socket ແລະ ພືມໄຟລ໌ທີ່ເປີດຕາມຄວາມຕ້ອງການ.

macOS ບໍ່ມີ `eventfd`, ແລະ ບໍ່ສາມາດສົ່ງແບບ async ໄປຫາ socket ໄດ້. `hio_mac` ໃຊ້ `kqueue` file descriptor ເທົ່າໜຶ່ງໃນການສະໜັບສະໜູນ loop; ການສົ່ງ, ການຮັບ ແລະ ການຕື່ນຕາຍທັງໝົດລວມເຂົ້າໃນລາຍຊື່ດຽວກັນ; ໄຟລ໌ທຳມະດາບໍ່ສາມາດໃຊ້ `kqueue` ແຈບໄດ້, ໃຫ້ thread ຂອງພືມໄຟລ໌ທີ່ເປີດຕາມຄວາມຕ້ອງການຮັບຮອງ.

## ຂໍ້ສະເພາະຫຼັກ

- loop ວຽກເຈລະຈັກດ້ວຍ descriptor ດຽວ: ການ submit, ການ reclaim ແລະ ການ wake ໃຊ້ `kqueue` ໜຶ່ງຮ່ວມກັນ; ການປ່ຽນແປງແບ່ງ 128 ລາຍການສົ່ງໃຫ້ kernel ແລະ ຕື່ມຄຳຕອບ `EV_ERROR` ກັບຄືນ, ຈຳນວນສູງສຸດຂອງ batch ວຽກເຈລະຈັກກໍ່ເປັນ 128 ເຊັ່ນກັນ.
- ຄວາມພ້ອມແບບ edge-triggered: ເວລາ adopt ຄັ້ງທຳອິດ, ບັນທຶກ `EVFILT_READ` ແລະ `EVFILT_WRITE` (`EV_CLEAR`) ໄວ້ບ່ອນຫຼຸດຜ່ອນ, ສົ່ງບັນທຶກລວມເຂົ້າໃນ `submit_wait` ວຽນຕໍ່ໄປ, ສະຖານະປົກກະຕິການສົ່ງຮັບບໍ່ສົ່ງປ່ຽນແປງ; ແຕ່ລະ socket ຕັ້ງກັບ `Rc<SockReady>` cache ແຖບດຽວ, ວຽກເຮັງບໍ່ມີ lock.
- ການ wake ຂ້າມ thread: `MacWake` ຮັກສາ flag ຄວາມຕື່ນຮ່ວມ ແລະ `EVFILT_USER` ທີ່ລົງທະບຽນແລ້ວ; ເມື່ອ loop ປະເພດກຳລັງ run ຈະປ່ຽນແຕ່ flag, ເພື່ອຈະ trigger ເຂົ້າ kernel ດ້ວຍ `NOTE_TRIGGER` ຕ້ອງລໍຈົນກະທັ່ງປະເພດນັ່ງຢູ່ ຫຼື ຈະນັ່ງ.
- ການ pin QoS: `MacTopo` ຖອກຫາ performance core ແລະ efficiency core ຈາກ `hw.perflevel*`, ເມື່ອ pin ຈະຕັ້ງ QoS class ຂອງ `pthread` ແລະ ເພີ່ມ cache affinity hint ຂອງ Mach.
- ພືມ disk ທີ່ສາມາດເລືອກໄດ້: `FsPool` ເປີດຄັ້ງທຳອິດໃນການປະຕິບັດການເອີ້ນໄຟລ໌, thread ງານເຮັດງານດ້ວຍ `QOS_CLASS_USER_INITIATED` ຢູ່ໃນ performance core, ຫຼີກລ້າງລາຄາ latency ຂອງການຕື່ນຕາຍຂ້າມ cluster; thread ຄຳນຳ ແລະ thread ງານເຮັດງານສື່ສານກັນດ້ວຍ SPSC ring ກາງ 128 ໄບທຽມ, ຊາກ ring ລັບສະໝາກໃນ cache line ເທົ່າໜຶ່ງ (`FsOp` ≤ 48 ໄບທຽມ, `SubJob` ແລະ `DoneJob` ≤ 64 ໄບທຽມ), ລາກສ້າງ `OpenPath` ແລະ `IovSet` ທີ່ບໍ່ໃຊ້ແລ້ວຟອກເຂົ້າໄປໃນ pool ເພື່ອໃຊ້ກັບ.
- ການ dissolve ໂດຍ sync: `Drop` ຂອງ `MacFile` ແລະ `MacSock` ແກ້ໄຂຜ່ານ `file_drop` / `sock_drop` ໂດຍກົງໃນ thread ທີ່ເອີ້ນ, ບໍ່ສ້າງ work item, ແລະ ບໍ່ຄ້າຍໃນ loop ທຳເກີດງານ.
- ລາຍການ feature ຕັ້ງແຍກກັນ (orthogonal slices): `net`, `tcp`, `udp`, `uds`, `fs` ແຕ່ລະຂໍ້ gate ຕາມຕົນເອງ, ໃຊ້ primitives ທີ່ກົງກັນຕາມຕ້ອງການ.

## Feature gates

| ຊື່ລັກສະນະ     | ເປີດຮ່ວມ | ຄວາມສາມາດໃໝ່                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ລັກສະນະຫວ່າງໂດຍສະເໝີ | ບໍ່ມີ       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | ບໍ່ມີ       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ເປື້ອນຄວາມພ້ອມ socket                                |
| `tcp`      | `net`    | `TcpDriver` ຄຳປະຕິບັດ、`connectx` ການເຊື່ອມຕໍ່、ການສົ່ງ-ຮັບແບບ vector、ການຮັບ packet ແບບປົກປັບຕາມ hint ຂອງ `kevent64_s::data`                    |
| `udp`      | `net`    | `UdpDriver` ຄຳປະຕິບັດ、64 ແປ້ງສົ່ງ-ຮັບເປັນບັດ、ECN ສົ່ງ-ຮັບ、ການກວດສອບຈຸດເປົ້າຂອງ connection socket                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` ການສຳເລັດແບບ atomic ຂອງຫຼາຍ handle）                                    |
| `fs`       | ບໍ່ມີ       | `MacFile`、`FsOp`、`FsPool`、ເຟີລ໌ async ທັງໝົດ ແລະ `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | ບໍ່ມີ       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/pipe）ແລະ `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | ບໍ່ມີ       | `ShmDriver` ແລະ `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | ບໍ່ມີ       | `ProcSpawnDriver`（`posix_spawnp` ດູນມາຈາກ whitelist、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | ບໍ່ມີ       | `TtyDriver` ແລະ `MacRawGuard`                                                                         |
| `signal`   | ບໍ່ມີ       | `SignalDriver` ແລະ `MacSignal`（`EVFILT_SIGNAL`）                                                     |

ເມື່ອເປີດທັງ `fs` ແລະ `tcp`, `MacDriver` ຈະສ້າງ `SendFileDriver` ເພີ່ມ, ໃຊ້ Darwin `sendfile` ເພື່ອສົ່ງຊ່ວງໄຟລ໌ໄປ socket.

## ແຖບໄຟລ໌

- `src/lib.rs`: ການຈັດຕັ້ງ module, feature gates ແລະ ການ export ສາທິດຂອງ crate root.
- `src/error.rs`: `MacError` ແລະ ການ convert ໄປ `io::Error`.
- `src/topo.rs`: ການຖອກຫາ topology ຂອງ `MacTopo` ແລະ ການ pin QoS, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ແນວຄິດຄວາມຕື່ນຮ່ວມ ແລະ ການສ້າງ `EVFILT_USER` ຕື່ນ wake ໃນ `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ແລະ loop ວຽກເຈລະຈັກ `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ການ encode ບຸລັດ socket ແລະ ການລໍຄວາມພ້ອມ.
- `src/tcp.rs`: `TcpDriver`, ສ້າງເຊື່ອມຕໍ່ `connectx`, ການ read/write ເປັນ vector, ການ recv ແບບ managed ແລະ `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ການ batch ແລະ ການ fallback ຕາມແຕ່ລະດອກ.
- `src/uds.rs`: `UdsDriver`, ການ encode ບຸລັດ Unix domain ແລະ ການກູ້ path ປົ່ງ.
- `src/fs_pool.rs`: `FsPool`, SPSC ring, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ແລະ `SendFileDriver`.
- `examples/wake_cancel.rs`: ວິທີການ wake ຂ້າມ thread, aux drain, ການ submit ວາງຢູ່ (staged submit) ແລະ ການ reclaim idle.

## ວິທີໃຊ້ ແລະ ເຄື່ອງຈັກ (API)

ຕົວຢ່າງແບບ full ທີ່ run ໄດ້ຕາມນີ້ ຕັ້ງສຳປັນ `examples/wake_cancel.rs`:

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

### ຄອຍຮຽກພື້ນຖານ ແລະ ການ wake ຂ້າມ thread

- `MacPlatform` ສ້າງ `Platform`, `probe_topo` ຫຼັງກັບ `MacTopo`, `new_driver` ສ້າງ `Rc<MacDriver>` ທີ່ bind ແກ່ thread ຕັ້ງແຕ່ ແລະ `MacWake` ທີ່ສາມາດ move ຂ້າມ thread ໄດ້. `MacDriver::new` ໃຊ້ໄດ້ດ້ວຍກັນ.
- `MacDriver` ສ້າງ `IoDriver`, ໃຫ້ `flush_submit`, `submit_wait`, `reclaim_idle` ແລະ `local_wake`. `submit_wait(None)` ລໍຖ້າຈົນກະທັ່ງ complete, wake ຫຼື signal, `Some(d)` ກຳນົດເວລາລໍ; timeout ທີ່ເກີນ `i32::MAX` ວິນາທີ ຈະຖືກ truncate.
- `MacDriver` ມີ `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ແລະ `register_aux_drain` ເພີ່ມ. ເມື່ອເປີດ `net` ຈະໃຫ້ `ready_live_cnt`, `ready_seg_cnt`; ເມື່ອເປີດ `fs` ຈະໃຫ້ `fs_pool_started` ແລະ `fs_pool`.
- `AuxDrain::drain` ຫຼັງຈຳນວນ entries ທີ່ process ໃນ turn ນີ້. `submit_wait` ເຮັດ drain ສູດທັງທີ່ register ໄວ້ທັງກ່ອນ sleep ແລະ ຫຼັງ return, ດັ່ງນັ້ນ entries ທີ່ core thread push ເຂົ້າບໍ່ຈຳເປັນລໍ timer, entries ທີ່ thread ອື່ນ push ເຂົ້າຈະມາຮອດຮ່ວມກັບ wake.
- `MacWake` ສ້າງ `RemoteWake`, `wake` ສາມາດ call ໃນ thread ໃດກໍ່ໄດ້. ຫຼັງຈາກ handle ເປິດ, ການ call ກາຍເປັນ no-op; ເມື່ອ loop ປະເພດກຳລັງ run ຈະ set flag ຮ່ວມເທົ່ານັ້ນ, ເມື່ອປະເພດ idle ຈຶ່ງ trigger `EVFILT_USER`.

### ການຖອກຫາ topology ແລະ ໂມງ

- `MacTopo` ສ້າງ `Topology`, ຕື່ມ `hw.nperflevels` ແລະ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ຕັ້ງ level 0 ເປັນ performance core, ອື່ນໆເປັນ efficiency core; ເມື່ອບໍ່ມີ tree ນີ້ ຈະ fallback ໄປ `hw.logicalcpu`, `hw.ncpu` ແລະ `hw.physicalcpu`.
- `pin_current` ຕັ້ງ `QOS_CLASS_USER_INTERACTIVE` ຫຼື `QOS_CLASS_UTILITY` ຕາມປະເພດ core, ແລະ ເຂົ້າ cache affinity tag ໂດຍ `thread_affinity_policy`; `pin_verify` ຕື່ມ affinity policy ກັບຄືນ, ເມື່ອ kernel ບໍ່ support ການ query ຈຶ່ງໃຊ້ QoS hint ຂອງ thread ນີ້ທົດແທນ.
- `MacClock` ສ້າງ `Clock`, `now_ns` ແລະ `mono_now_ns` ຕື່ມ `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. ໂມງນີ້ supply ດ້ວຍ commpage, ການ sample ບໍ່ເຂົ້າ syscall, ແລະ ຮັກສາ monotonic ໃນ process lifetime.
- module `platform` ມີພຽງໃນ macOS build, `IS_NATIVE` ເປັນ true ສະເໝີ.

### Socket ງົງໄປ ແລະ buffer

ຕ້ອງເປີດ feature `net`.

- `UnboundSock` ຫມັງ descriptor ທີ່ຍັງບໍ່ຖືກ loop ໃດຮັບເອົາ, ສ້າງ `AsRawFd` ແລະ `AsFd`, ສາມາດເບິ່ງ protocol family ແລະ type ໂດຍ `domain`, `sock_type`, ແລະ move ຕາມຄ່າລ່າງ core ໄດ້.
- `MacSock` ແມ່ນ socket ທີ່ loop ຮັບເອົາແລ້ວ, ໃຫ້ `raw_fd`, `domain`, `sock_type` ແລະ `AsRawFd`. ຕຶກນີ້ບໍ່ສາມາດ move ຂ້າມ thread, ເມື່ອ drop ຈະສູບ slot ຄວາມພ້ອມກັບຄືນ.
- `MacBufPool` ໃຫ້ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ແລະ `mapped_byte_cnt`; `MacManagedBuf` ໃຫ້ `len`, `cap`, `is_empty`, `class`, `as_slice`, ແລະ ສ້າງ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ແລະ `SetLen`.
- `MacDriver` ເຮັດວຽກປະຕິບັດ `NetDriver`, ໃຫ້ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ແລະ `sock_drop` ທີ່ເປັນ default. ສ້າງ file descriptor ໃໝ່ທັງໝົດຖືກຕັ້ງເປັນ non-blocking, `FD_CLOEXEC` ແລະ `SO_NOSIGPIPE`, ແລະ ຕາມ `SockCfg` ໃຊ້ address reuse, `TCP_NODELAY`, ການສ້າງ send/receive buffer ແລະ `IPV6_V6ONLY`.
- ການ encode ບຸລັດຈະຂຽນໄປ `sin_len` ຫຼື `sin6_len`; ເວລາ decode ຈະກວດສອບຄວາມຍາວພໍກົງກັບ address family ແລະ variant ທີ່ກົງກັນກ່ອນ, ຈຶ່ງຕື່ມ field.

### ການສົ່ງ TCP ແລະ sendfile

- ເມື່ອເປີດ feature `tcp`, `MacDriver` ຈະສ້າງ `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`.
- `tcp_connect_with` ຈະໃຊ້ `connectx` ຕອນກ່ອນ ແລະ ສົ່ງ packet ທຳອິດຮ່ວມກັບ SYN; ເມື່ອ kernel ປະຕິເສດ ຈະ fallback ກັບ `connect` ປົກກະຕີ ກັບ send. ຫຼັງຈາກ async connect ສຳເລັດ ຈະໃຊ້ `SO_ERROR` ເພື່ອແຍກ success ກັບ rejected.
- ການ read/write ເປັນ vector ໃຊ້ `readv` ແລະ `writev`; `iovec` ບໍ່ເກີນ 16 ຈະວາງໃນ stack, ເກີນໄປ ຈະ move ໄປ heap ແລະ ຖືກຈຳກັດໂດຍ `IOV_MAX`. `tcp_send_zc` ໃນ Darwin ບໍ່ມີ zero-copy path, ເຮັດດຽວກັບ `tcp_send`.
- `tcp_recv_managed` ຕື່ມ byte hint ທີ່ມາຮ່ວມກັບ readiness event, ເມື່ອຈຳເປັນ ຈະໃຊ້ `FIONREAD` ແລະ `MSG_PEEK` ເທື່ອດຽວເພື່ອກວດຢູ່ອີກຄັ້ງ, ຈຶ່ງ borrow ບັບທີ່ນ້ອຍສຸດຈາກ pool; ເມື່ອ hint ບໍ່ຖືກ ຈະສູບບັບກັບ pool ແລ້ວ sleep ໃໝ່.
- ເມື່ອເປີດທັງ `fs` ແລະ `tcp`, `MacDriver::send_file_fd` ແລະ `SendFileDriver::send_file_raw` ຈະໃຊ້ `sendfile` ເພື່ອຍ້າງຊ່ວງໄຟລ໌. Kernel ຈະຂຽນຈຳນວນ byte ທີ່ advance ແລ້ວອອກມາເຖິງແມ່ນວ່າຮອດ `EAGAIN` ຫຼື signal interrupt, loop ຈະໃຊ້ຄ່ານີ້ເພື່ອ advance offset; ການ request ທີ່ມີຂະໜາດສູນ ຈະ return ແຕ່ກ່ອນ call.

### ການ batch UDP ແລະ ECN

ຕ້ອງເປີດ feature `udp`.

- `MacDriver` ສ້າງ `UdpDriver`, ລວມ configuration sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ການ read/write ດອກດຽວ ແລະ batch ແບບ async (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະ fast path non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ຈຳນວນສູງສຸດແຕ່ລະ batch ແມ່ນ 64 datagram. `recvmsg_x` ແລະ `sendmsg_x` ຈະ resolve ໂດຍ `dlsym(RTLD_DEFAULT, ...)` ເມື່ອໃຊ້ຄັ້ງທຳອິດ ແລະ cache ຕາມ process; ເມື່ອ symbol ບໍ່ມີ ຫຼື ຫຼັງກັບ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ຈະ fallback ເປັນ `recvmsg` ແລະ `sendmsg` ຕາມແຕ່ລະດອກ. ໃນ debug build ຕັ້ງ `HIO_MAC_UDP_NO_MSG_X` ໄດ້ເພື່ອ force ໃຊ້ fallback path.
- `MsghdrX` ຖືກ declare ຕາມ `struct msghdr_x` ຂອງ XNU, compile-time assertion ຈະ fix offset ຂອງແຕ່ລະ field ຂອງ `msghdr` ທີ່ public ແລະ overall size, alignment ໃສ່ກັບ structure ນີ້.
- ຕຶ່ງ recv ຈະໃຊ້ `IP_RECVTOS` ຫຼື `IPV6_RECVTCLASS` ເພື່ອຕື່ມ traffic class ຂອງແຕ່ລະດອກ, ເອົາ 2 bit ຕ່ຳເປັນ ECN codepoint; `set_tos_ecn` ຈະຂຽນໄປ `IP_TOS` ແລະ `IPV6_TCLASS` ແຍກກັນ.
- ການ batch send ຂອງ connected socket ຈະໃຊ້ `getpeername` ຕື່ມ peer ກ່ອນ ແລ້ວ compare ຕາມແຕ່ລະດອກ, ເມື່ອບໍ່ match ຈະ report `EISCONN`, ເພື່ອກ້າມຕ້ານ `sendmsg_x` ນັ່ງແນ່ ignore destination address ໃນ connected fast path.
- `set_gro` ຈະຮັບ request ແຕ່ບໍ່ເຮັດ coalesce, `gso_max_seg` ຫຼັງກັບ 1; `udp_send_gso` ຈະນຳແຕ່ລະ segment ຂອງກັນເປັນ datagram ແຍກກັນໄປໃຫ້ batch call.

### Socket ດ້ານ Unix

ຕ້ອງເປີດ feature `uds`.

- `MacDriver` ສ້າງ `UdsDriver`, ໃຫ້ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`.
- Path ຕ້ອງເປັນ filesystem path ທີ່ບໍ່ຫວ່າງ: abstract name ທີ່ byte ທຳອິດເປັນ NUL ຈະຖືກປະຕິເສດ, internal NUL ແລະ path ທີ່ຍາວຜ່ານ `sun_path` ພ້ອມ NUL ຕັ້ງທ້າຍກໍ່ error ດຽວກັນ; ເວລາ encode ຈະຂຽນ `sun_len`, ຄວາມຍາວເກີບ address family, path ແລະ NUL ຕັ້ງທ້າຍ.
- `uds_bind` ເມື່ອຮອດ `EADDRINUSE` ຈະໃຊ້ datagram probe ເຊື່ອມຕໍ່ path ນັ້ນກ່ອນ: ພຽງ stale entry ທີ່ຍັງເປັນ socket file ແລະ ຫຼັງກັບ `ECONNREFUSED` ເທົ່ານັ້ນ ຈະຖືກລ້າງອອກ ແລ້ວ retry, active listener, ໄຟລ໌ປົກກະຕິ, ດອກເຕີ ແລະ symbolic link ຈະເຫມືອງຢູ່ເດີມ.

### ການດຳເນີນໄຟລ໌ ແລະ ໂປງດິນ

ຕ້ອງເປີດ feature `fs`.

- `MacFile` ໃຫ້ `raw_fd`, `AsRawFd` ແລະ `Debug`. Descriptor ຖືກເກັບໄວ້ເປັນ `Rc<OwnedFd>`, ການດຳເນີນທີ່ຍັງຢູ່ໃນ process ຈະຮັກສາ clone ຂອງຕົນເອງ, ຫຼັງຈາກ cancel future ແລະ drop handle ກໍ່ຍັງປິດໂດຍ owner ທີ່ສຸດທ້າຍ.
- `FsPool` ຖືກເປີດໂດຍ `MacDriver::fs_pool` ຕາມຕ້ອງການ. `submit` ຫຼັງກັບ `FsFuture`, `submit_batch` ຫຼັງກັບ `Vec<FsFuture<R>>` ທີ່ຈັດຕາມລຳດັບ input, output ແຕ່ລະຕົວແມ່ນ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ແລະ `worker_qos` ໃຊ້ເພື່ອ observe.
- `FsOp` ໃຫ້ `nop`, `callback`, ແລະ unsafe constructor `read_at`, `write_at` ທີ່ຕ້ອງການໃຫ້ caller ຮັບປະກັນວ່າ descriptor ແລະ buffer ຍັງຢູ່. ເມື່ອ future ຖືກ drop ກ່ອນກວ່າ, ຈະ short-circuit ດ້ວຍ cancel flag ຂອງ ring slot, payload ທີ່ຖືກລ່າງຈະ park ຢູ່ຂ້າງ slot, ແລ້ວ core thread ຈະ release ເມື່ອ drain completion events.
- ລະຫວ່າງ core ແລະ worker thread ແມ່ນ SPSC ring 2 ແຖບ ມີ 256 slots, index 2 ຕົວ ຕົວແຕ່ລະເອົາ cache line 128 ບາຍໜຶ່ງ; worker thread ກ່ອນ sleep ແລະ core thread ກ່ອນ knock bell ຈະເຮັດ `SeqCst` fence ທັງສອງ, ເພື່ອກ້າມ reordering ຂອງ store ແລະ load ໃນ ARM64 ທີ່ເຮັດໃຫ້ຫາຍ wake. Worker thread ຈະ catch panic ຂອງ operation ແລະ publish error completion, ເພື່ອກ້າມ ring slot ຖືກຫາຍໄປໂດຍຕະຫຼອດການ.
- `MacDriver` ເຮັດວຽກປະຕິບັດ `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ທີ່ເປັນ default, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ບໍ່ມີ `O_DIRECT`, `direct_supported` ຫຼັງກັບ true, ເວລາ open ຈະໃຊ້ `F_NOCACHE` ເພື່ອປິດ unified buffer cache ຂອງ descriptor ນັ້ນ, ເມື່ອປະຕິເສດ hint ນີ້ ຈະເຮັດໃຫ້ open ວິຖິ; `no_cache` ພຽງ best-effort ປິດ cache. ການ read/write ປົກກະຕິ ຈະໃຊ້ `pread` ແລະ `pwrite` ສົ່ງໃຫ້ worker thread, ຄວາມຍາວທຳລະຄັ້ງບໍ່ເກີນ `i32::MAX`; handle ທີ່ມີ `O_APPEND` ຈະໃຊ້ `write` ແທນ, ເພາະ XNU ຈະ throw away append semantics ໃນ `pwrite`.
- `SyncMode::Data` ແລະ `SyncMode::Barrier` ຂອງ `file_sync` ຈະໃຊ້ `F_BARRIERFSYNC`, `SyncMode::Full` ຈະໃຊ້ `F_FULLFSYNC`; ເມື່ອ volume ບໍ່ support ແປກສັ່ງທີ່ກົງກັນ ຈະ fallback ໄປ `fsync`. `fs_sync_dir` ຈະ open ດອກເຕີດ້ວຍ `O_DIRECTORY` ແລ້ວ run `F_FULLFSYNC`.
- `file_alloc` ໃຊ້ `F_PREALLOCATE` ແລະ `F_PEOFPOSMODE` ເພື່ອ reserve ຈົນກະທັ່ງຈຸດສຸດທ້າຍ, ກ່ອນໃນ ຈະຕ້ອງການ contiguous, ເມື່ອ fail ຈະຕັດ contiguity ອອກ ແລ້ວລອງອີກຄັ້ງ; `file_advise` ໃຊ້ `F_RDAHEAD` ເພື່ອ turn on/off sequential pread, `Advise::DontNeed` ຈະ return ແຕະກ້າ.

### ການ build ຄ້າງກັນ non-macOS

ໃນ target ທີ່ບໍ່ແມ່ນ macOS ຈະບໍ່ compile driver, network ແລະ file modules, ພຽງ export `MacError` ແລະ `From<MacError> for io::Error`, module `platform` ກໍ່ບໍ່ມີ. Upper workspace ຈຶ່ງສາມາດເຮັດ cross-platform compile ແລະ check ໃນ Linux, Windows ແລະ environment ອື່ນໆໄດ້.
