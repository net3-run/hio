[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime-ийн macOS backend, шууд `kqueue`-ийн `kevent64` интерфейсийг үндэслэн хийсэн, нэг цэнсүүлийн гүйцэтгэх давталтад бүтэц болон QoS удирдлага, хувьсагч хоорондын сэрүүлэлт, socket бэлэн байдал кэш, TCP, UDP, Unix домен socket болон шаардлага дагуу эхлүүлэгдэх файлын пулыг бүрдүүлдэг.

macOS-д `eventfd` байхгүй, мөн socket-д асинхрон submit хийх боломжгүй. `hio_mac` нэг `kqueue` descriptor-ээр давталтыг тээдэг; submit, harvest, wakeup бүгд нэг замд төвлөрнө; ерөнхий файлыг `kqueue`-ээр drive хийх боломжгүй тул шаардлага дагуу эхлүүлэгдэх файлын пулын хувьсагчид шилжүүлнэ.

## Үндсэн онцлог

- Ган дескрипторын үйл явдлын зам: оруулалт, цуглуулалт болон ойлолт нэг `kqueue`-ийг хуваалцдаг; өөрчлөлтийг 128-аар хувааж дотоод руу хүргэж `EV_ERROR` хариуг унших, үйл явдлын даалгаврын дээд хязгаар мөн 128.
- Нугалаагаар trigger-лэгдсэн бэлэн байдал: эхний удааг adopt хийх үед `EVFILT_READ` ба `EVFILT_WRITE`-ийг (`EV_CLEAR`) түр хадгалах, дараагийн `submit_wait` давталтаар batch-ээр бүртгүүлэх; тогтвортой I/O-д өөрчлөлтийг илгээхгүй. Бүр socket нь `Rc<SockReady>` нэг цэнсүүлийн кэштэй шууд холбогдсон, халуун зам lock-гүй.
- Хол хэрэгжилтийн ойлолт: `MacWake` хуваагдсан ойлох тамга болон бүртгэгдсэн `EVFILT_USER`-ийг хадгална; зорилтын зам ажиллаж байгаад зөвхөн тамгыг өөрчлөх, зорилт амраад байгаа эсвэл амрахаасаа өмнө нь `NOTE_TRIGGER`-ээр дотоод руу орно.
- Мэдээллийн чанарын байрлал: `MacTopo` нь `hw.perflevel*`-оос гүйцэтгэлийн цөм ба үр ашгийн цөмийг задлаж, байрлуулахад `pthread` мэдээллийн чанарын ангиллыг тохируулж, Mach кэш тусгай зориулалтын заавар нэмнэ.
- Сонгох боломжтой дискен пул: `FsPool` эхний файлын үйлдлийн үед эхлэнэ; ажиллагааны хувьсагч `QOS_CLASS_USER_INITIATED`-ээр performance цэнсүүл дээр resident, синхрон гэнэтийн үйлдлийн үед cross-cluster wakeup хөөрийг зайлсхийх; цэнсүүл ба ажиллагааны хувьсагч 2 ширхэг 128 байт зэргэлдэж нэг producer нэг consumer ring-ээр харилцана, ring slot нэг cache line-д хязгаарлагдана (`FsOp` ≤ 48 байт, `SubJob` ба `DoneJob` ≤ 64 байт), идл `OpenPath` ба `IovSet` box-ийг пул руу буцааж дахин ашиглах.
- Синхрон цэвэрлэгээ: `MacFile` ба `MacSock`-ийн `Drop` нь шууд default `file_drop` / `sock_drop`-ээр дуудах хувьсагчид descriptor ба readiness бүртгэлийг чөлөөлнө, даалгавар тооцохгүй, мөн давталт ажиллаж байхад хамааралгүй.
- Хүрэн онцлогын хөндлөн: `net`, `tcp`, `udp`, `uds`, `fs` тус бүдээ хяналт тавьж, хэрэгцээнд харгалзах анхны элементийг оруулна.

## Онцлогын хяналт

| Тусгалын нэр     | Зэрэг илээгдэх | Шинэ чадварууд                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Түүврийн хоосон тусгал | Ууч       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | Ууч       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、сокын бэлэн байдлын хүснэгт                                |
| `tcp`      | `net`    | `TcpDriver` хэрэгжүүлэлт、`connectx`-ээр холбоо тоогох、вектор илгээх-хүлээн авах、`kevent64_s::data`-ээр заасан удирдагдсан хүлээн авалт                    |
| `udp`      | `net`    | `UdpDriver` хэрэгжүүлэлт、64-ын пакетийн бат илгээх-хүлээн авах、ECN илгээх-хүлээн авах、холбоосын сокийн зорилтыг баталгаажуулах                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS`-ээр олон handle-ийг атом үйлдэлээр дамжуулах）                                    |
| `fs`       | Ууч       | `MacFile`、`FsOp`、`FsPool`、бүрэн асинхрон файл модуль ба `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | Ууч       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/хоолой）ба `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Ууч       | `ShmDriver` ба `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Ууч       | `ProcSpawnDriver`（`posix_spawnp` авлисан жагсаалтаар залгамжлах、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Ууч       | `TtyDriver` ба `MacRawGuard`                                                                         |
| `signal`   | Ууч       | `SignalDriver` ба `MacSignal`（`EVFILT_SIGNAL`）                                                     |

Нэгэн зэрэг `fs` ба `tcp` нээхэд, `MacDriver` нь нэмэлтээр `SendFileDriver`-ийг хэрэгжүүлж, Darwin `sendfile`-ээр файл хуваарийг сокетод шилжүүлнэ.

## Файлын бүтэц

- `src/lib.rs`: модуль байгуулалт, онцлогын хяналт болон crate язгуурын нийтдэд зориулсан экспорт.
- `src/error.rs`: `MacError` болон `io::Error`-руу хөрвүүлэлт.
- `src/topo.rs`: `MacTopo` тополохи задлал ба мэдээллийн чанарын байрлал, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: хуваагдсан ойлох тамга болон `EVFILT_USER` ойлолтын хэрэгжилт `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` болон `kevent64` үйл явдлын зам.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, сокет хаягийн кодлолт ба бэлэн байдлын хүлээлт.
- `src/tcp.rs`: `TcpDriver`, `connectx` холбоо, вектор илгээх-ух, удирдагдсан хүлээж авах болон `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` багийн боловсруулалт болон пакет бүрээр буцах.
- `src/uds.rs`: `UdsDriver`, Unix дом хаягийн кодлолт болон хуучин замыг цуглуулах.
- `src/fs_pool.rs`: `FsPool`, ган үйлдвэрлэгч-хан авагч хавтгай, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` болон `SendFileDriver`.
- `examples/wake_cancel.rs`: хол хэрэгжилтийн ойлолт, туслах цэвэрлэгээ, түр хадгалалтын илгээлт болон идлэлийн цуглуулахын тайлбар.

## Ашиглалт болон интерфейс

Дараах бүрэн ажиллах жишээ нь `examples/wake_cancel.rs`-тай тохирох юм:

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

### Үндсэн драйвер ба хол хэрэгжилтийн ойлолт

- `MacPlatform` нь `Platform`-ийг хэрэгжүүлнэ, `probe_topo` нь `MacTopo` буцаана, `new_driver` нь одоогийн хол хэрэгжилтэд холбогдсон `Rc<MacDriver>` болон хол хэрэгжилт хооронд дамжуулагддаг `MacWake` үүсгэнэ. `MacDriver::new` нь тэнцэн ашиглах боломжтой.
- `MacDriver` нь `IoDriver`-ийг хэрэгжүүлж, `flush_submit`, `submit_wait`, `reclaim_idle` болон `local_wake` хангана. `submit_wait(None)` нь дуусалт, ойлолт эсвэл дохиолтод хүртэл хүлээнэ, `Some(d)` нь хүлээлтийг хязгаарлана; `i32::MAX` секундаас илүү хугацааг шигүү болгоно.
- `MacDriver`-д мөн `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` болон `register_aux_drain` байна. `net` нээхэд `ready_live_cnt`, `ready_seg_cnt` хангана; `fs` нээхэд `fs_pool_started` ба `fs_pool` хангана.
- `AuxDrain::drain` нь эд эргэлтийн боловсруулсан бичвэрийн тоог буцаана. `submit_wait` нь амрахаасаа өмнө болон буцаахаасаа дараа бүрт бүртгэгдсэн эх үүсвэрээ нэгнээр цэвэрлэнэ, иймээс гол хол хэрэгжилт шилжүүлсэн бичвэр цахилгаан тавьхгүйгээр хүлээнэ, бусад хол хэрэгжилт шилжүүлсэн бичвэр ойлолтоор ирнэ.
- `MacWake` нь `RemoteWake`-ийг хэрэгжүүлнэ, `wake`-ийг аль ч хол хэрэгжилтэд дуудаж болно. Тэмдэгт хаагдсаны дараа дуудлага хоосон үйлдэл болно; зорилтын зам ажиллаж байгаад зөвхөн хуваагдсан тамгыг тохируулна, зорилт идлэг байгаад л `EVFILT_USER`-ийг үйл ажиллуулна.

### Тополохи илрүүлэлт ба цаг

- `MacTopo` нь `Topology`-ийг хэрэгжүүлж, `hw.nperflevels` мөн `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`-ийг уншиж, түвшин 0-ийг гүйцэтгэлийн цөм, бусдыг үр ашгийн цөм гэж тэмдэглэнэ; уг эрүү мэдэгдэхгүй үед `hw.logicalcpu`, `hw.ncpu` ба `hw.physicalcpu` руу буцна.
- `pin_current` нь цөмийн төрлөөр `QOS_CLASS_USER_INTERACTIVE` эсвэл `QOS_CLASS_UTILITY` тохируулж, `thread_affinity_policy`-ээр кэш тусгай зориулалтын ялтас бичнэ; `pin_verify` нь тусгай зориулалтын бодлогыг уншиж буцаана, дотоод нь илрүүлэлт дэмжлэггүй үед өөрийн хол хэрэгжилтийн мэдээллийн чанарын заавар хэрэглэнэ.
- `MacClock` нь `Clock`-ийг хэрэгжүүлнэ, `now_ns` ба `mono_now_ns` нь `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`-аас уншина. Энэ цаг commpage-аас өгөгдөг, сонголт дотоодын дуудлага руу орохгүй, үйлдлийн амьдралын хугацаанд тогтмол байхаар хангагдана.
- `platform` модуль зөвхөн macOS-д хөрвүүлэхэд л оршино, `IS_NATIVE` байнга зөв.

### Ерөнхий сокет ба буфер

`net` онцлог нээх шаардлагатай.

- `UnboundSock` нь аль ч замын эзэн биетэй байхгүй дескрипторыг багсааж, `AsRawFd` ба `AsFd`-ийг хэрэгжүүлж, `domain`, `sock_type`-аар протоколын баг болон төрлийг харах боломжтой, гол цөмүүдийн хооронд утгаар шилжих боломжтой.
- `MacSock` нь замаар хүүжлэгдсэн сокет бөгөөд `raw_fd`, `domain`, `sock_type` ба `AsRawFd` хангана. Энэ төрөл хол хэрэгжилт хооронд дамжуулагдахгүй, цэвэрлэгээнд бэлэн байдлын слотыг буцана.
- `MacBufPool` нь `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ба `mapped_byte_cnt` хангана; `MacManagedBuf` нь `len`, `cap`, `is_empty`, `class`, `as_slice` хангаж, `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ба `SetLen`-ийг хэрэгжүүлнэ.
- `MacDriver` нь `NetDriver`-ийг implement хийж, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` болон default `sock_drop`-ийг бүрдүүлдэг. Шинэ descriptor бүгдийг нэгтгэн non-blocking, `FD_CLOEXEC`, `SO_NOSIGPIPE` болгон тохируулдаг, мөн `SockCfg`-ээр address reuse, `TCP_NODELAY`, I/O buffer ба `IPV6_V6ONLY`-г хэрэглэнэ.
- Хаягийн кодлолт нь `sin_len` эсвэл `sin6_len`-д бичигдэнэ; задалтанд эхлээд урт нь хаягийн баг ба хамаатай хувилбарыг бүрэн хамрахаар шалгаж, дараа нь талбайг уншина.

### TCP дамжуулалт ба файл илгээлт

- `tcp` онцлог нээснээр `MacDriver` нь `TcpDriver`-ийг хэрэгжүүлнэ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` болон `tcp_shutdown`.
- `tcp_connect_with` нь эхлээд `connectx`-ийг дуудаж анхны багыг SYN-тэй хамт илгээнэ; дотоод тус дуудлагаг тайгаачихад ерөнхий `connect` ба илгээлт рүү буцна. Асинхрон холбоо дууссанаар `SO_ERROR`-өөр амжилт болон тайлбарыг ялана.
- Вектор илгээх-ух нь `readv` ба `writev` ашигладаг; 16-аас доош `iovec` нь stack-д, илүү үед heap-д шилжээд `IOV_MAX`-ээр хязгаарлагдана. `tcp_send_zc` нь Darwin-д нууцгүй дамжуулалтын замгүй, `tcp_send`-тэй ижил.
- `tcp_recv_managed` нь бэлэн байдлын үйл явдлаас давсан байтын зааврыг уншиж, хэрэгтэй бол `FIONREAD` ба нэг `MSG_PEEK`-ээр дахин шалгаж, заавраар хамгийн жижиг хэмжээний цэгцийн блокыг зээлдэнэ; заавар бүрхэгдэхгүй үед цэгцийн блокыг буцааж дахин амраана.
- Нэгэн зэрэг `fs` ба `tcp` нээхэд, `MacDriver::send_file_fd` ба `SendFileDriver::send_file_raw` нь `sendfile`-ээр файл хуваарийг шилжүүлнэ. Дотоод `EAGAIN` эсвэл дохионы үржлэгт нүүрлэгдэхэд ч нүүрлэгдсэн байтын тоог бичнэ, зам нь зөрүүг нүүрэхэд ашиглах; тэг урттай хүсэлт дуудалтаас өмнө шууд буцна.

### UDP багийн боловсруулалт ба ECN

`udp` онцлог нээх шаардлагатай.

- `MacDriver` нь `UdpDriver`-ийг хэрэгжүүлж, синхрон тохиргоо (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон ган ба багийн илгээх-ух (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) болон блокгүй хурдан зам (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) агуулна.
- Ган багийн дээд хязгаар нь 64 датаграм. `recvmsg_x` ба `sendmsg_x` нь `dlsym(RTLD_DEFAULT, ...)`-ээр анхны ашиглалтад задлаж үйлдлийн талд хадгалах; симбол алга эсвэл `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` буцаахад `recvmsg` ба `sendmsg` руу пакет бүрээр буцна. Debug хувилбалд `HIO_MAC_UDP_NO_MSG_X` тохируулахад буцалтын замыг хүчтэй ашиглах юм.
- `MsghdrX` нь XNU-ийн `struct msghdr_x`-ээр зарлагддаг, хөрвүүлэлтийн үеийн хандалт нь нийтдэд хандалсан `msghdr`-ийн талбай бүрийн зөрүү болон нийт хэмжээ, жигдлэлтийг уг бүтц дээр хавсаргана.
- Хүлээж авах тал `IP_RECVTOS` эсвэл `IPV6_RECVTCLASS`-ээр пакет бүрийн урсгалын ангилалыг уншиж, доод хоёр битийг ECN код-ын цэг болгон авна; `set_tos_ecn` нь `IP_TOS` ба `IPV6_TCLASS`-д тусад нь бичнэ.
- Холбоотой сокетын багийн илгээлт эхлээд `getpeername`-ээр хариу талыг уншиж пакет бүрээр харьцуулна, тохилцохгүй үед `EISCONN` мэдээлнэ, `sendmsg_x` холбооны хурдан замд зорилтын хаягийг хуучирч байхаас сэргийлнэ.
- `set_gro` хүсэлтийг хүлээн зөвшөөрч нэгтгэл хийхгүй, `gso_max_seg` 1 буцаана; `udp_send_gso` хэсэг бүрийг үл хамааралтай датаграм болгон багийн дуудлагад өгнө.

### Unix дом сокет

`uds` онцлог нээх шаардлагатай.

- `MacDriver` нь `UdsDriver`-ийг хэрэгжүүлж, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ба `uds_shutdown` хангана.
- Зам нь хоосон биш файлын системийн зам байх ёстой: анхны бит NUL-ээр эхлэх виртуал нэр тайлбарлагдана, доторх NUL болон зам түүний эцсийн NUL-ыг `sun_path`-д хамрагддаггүй урт мөн хийлэг мэдэгнэ; кодлолтод `sun_len`-д бичигдэж, урт нь хаягийн баг, зам болон эцсийн NUL-ийг хамарна.
- `uds_bind` `EADDRINUSE`-д очиход эхлээд датаграмын шалгагчаар уг зам руу холбоо хийнэ: зөвхөн сокет файлын хэвээр байгаа болон `ECONNREFUSED` буцааж буй хуучин бичвэр нь цэвэрлэгдээд дахин оролдох болно, идэвхтэй сонсогч, ерөнхий файл, каталог ба симболинк хэвээр үлдэнэ.

### Файлын үйлдэл ба диск цэгц

`fs` онцлог нээх шаардлагатай.

- `MacFile` нь `raw_fd`, `AsRawFd` ба `Debug` хангана. Дескриптор нь `Rc<OwnedFd>`-ээр хадглагдана, явсаар үйлдэл өөрийн клон хадгална, future цуцлаж тамгыг хаясанаар ч сүүлийн эзэн нь хаана.
- `FsPool` нь `MacDriver::fs_pool`-ээр хэрэгцээнд эргэн залгаа. `submit` нь `FsFuture` буцаана, `submit_batch` нь оролтын дарааллаар `Vec<FsFuture<R>>` буцаана, гарсан нь бүгд `(FsOutcome, R)` байна; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ба `worker_qos` ажиглалтад ашиглагдана.
- `FsOp` нь `nop`, `callback` болон дуудагч тал дескриптор ба буфер амьд байхаар хангах ёстой буй аюулгүйгүй бүтээхч `read_at`, `write_at` хангана. Future өмнө хаягдсанаар хавтгайн слотын цуцлах тамгаар богино замаар явах, орхигдсон ачаалал слотын хажууд зогсож, гол хол хэрэгжилт цэвэрлэгээ дуусгаснаар чөлөөлөнө.
- Гол болон ажиллагч хол хэрэгжилтүүдийн хооронд хоёр 256 слоттой ган үйлдвэрлэгч-хан авагч хавтгай, хоёр индекс тус бүр нэг 128 байтын кэш мөр эзэлнэ; ажиллагч хол хэрэгжилт амрахаасаа өмнө болон гол хол хэрэгжилт цохихосоо өмнө `SeqCst` барилга хийж, ARM64 дээр хадгалалт ба ачааллын дахин эрэмбэлэлтээс ойлолтыг алдахаас сэргийлнэ. Ажиллагч хол хэрэгжилт үйлдлийн panic-ийг барьж алдаа бүрэн гүйцэд гүйцтгэнэ, хавтгайн слотын түрмүйд алдахаас сэргийлнэ.
- `MacDriver` нь `FsDriver`-ийг implement хийнэ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, мөн `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-д `O_DIRECT` байхгүй, `direct_supported` зөв буцаана, нээхэд `F_NOCACHE`-ээр уг дескрипторын нэгтгэгдсэн буфер кэшийг унтрааж, тус зааварыг тайлбарлавал нээлт хийгдэхгүй; `no_cache` нь зөвхөн зүрх сэтгэлээрээ кэшийг унтраана. Ерөнхий унших-бичих нь `pread` ба `pwrite`-ээр ажиллагч хол хэрэгжилтэд өгөгдөх, ган урт `i32::MAX`-аас хэтрэхгүй; `O_APPEND`-тэй тамганд `write` хэрэглэх, учир нь XNU нь `pwrite`-д нэмэлтийн утгыг хаядаг.
- `file_sync`-ийн `SyncMode::Data` ба `SyncMode::Barrier` нь `F_BARRIERFSYNC`-ээр, `SyncMode::Full` нь `F_FULLFSYNC`-ээр явна; томилгоо хамаатай тулга дэмжлэггүй үед `fsync` рүү буцна. `fs_sync_dir` нь `O_DIRECTORY`-ээр каталогыг нээж `F_FULLFSYNC` хийнэ.
- `file_alloc` нь `F_PREALLOCATE` ба `F_PEOFPOSMODE`-ээр зорилтын сүүлийн хэсэгтүүдэд зай зарлана, эхлээд үеүлжилт шаардаж, бүрхэгдэхгүй үед үеүлжилтгүйгээр дахин оролддог; `file_advise` нь `F_RDAHEAD`-ээр дараалсан урьдчилсан уншлалыг ойлох/унтраах, `Advise::DontNeed` шууд буцна.

### macOS биш гаднын хөрвүүлэлт

macOS бус зорилтын дор драйвер, сүлжээ ба файл модулиуд хөрвүүлэгдэхгүй, зөвхөн `MacError` ба `From<MacError> for io::Error` экспортлогдсоор, `platform` модуль мөн байхгүй. Талуудын workspace нь иймээс Linux, Windows гэх мэт орчинд гаднын хөрвүүлэлт ба шалгалтыг гүйцэтгэх боломжтой.
