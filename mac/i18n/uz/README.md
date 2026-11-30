[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime'ining macOS orqasi, to'g'ridan-to'g'ri `kqueue` ning `kevent64` interfeysi asosida amalga oshirilgan; bitta yadroli ijro aylanishiga topologiya va xizmat sifati boshqaruvi, uchraydagi o'ngirish, socket tayyorligi keshi, TCP, UDP, Unix domen socketlari hamda zaruratga ko'ra ishga tutiladigan fayl hovuzini taqdim etadi.

macOS'da `eventfd` mavjud emas va socketlarga asinxron yuborish imkoni yo'q. `hio_mac` aylanishni bitta `kqueue` deskriptori orqali tashlaydi; yuborish, yig'ish va o'ngirish barchasi bitta yo'lga to'planadi; oddiy fayllar `kqueue` orqali boshqarilmaydigi sababli, ular zaruratga ko'ra ishga tutiladigan fayl hovuzi ustuniga topshiriladi.

## Asosiy xususiyatlar

- Bitta deskriptor tashkili: yuborish, to'plash va o'yg'itish bitta `kqueue` ni ulashadi; o'zgarishlar 128 tadan guruhlab yadroga yuboriladi va `EV_ERROR` javob o'qiladi, hodisalar guruhining chegarasi ham 128 ga teng.
- Chegara asosidagi tayyorlik: birinchi o'zlashtirishda `EVFILT_READ` va `EVFILT_WRITE` (`EV_CLEAR`) vaqtincha saqlanadi, keyingi `submit_wait` davri bilan to'plam ravishda ro'yxatga olinadi; barqaror holatda qabul-yuborishda o'zgarishlar yuborilmaydi; har bir socket `Rc<SockReady>` bitta yadroli keshiga to'g'ridan-to'g'ri ulanadi, issiq yo'lda qulf yo'q.
- Xulsonalar orqali o'yg'itish: `MacWake` ulashilgan uyg'onish belgisi va ro'yxatdan o'tkazilgan `EVFILT_USER` ni ushlab turadi; maqsad tashkili ishlayotganda faqat belgi o'zgartiriladi, maqsad uxlaganda yoki uxlash arafasida `NOTE_TRIGGER` orqali yadroga kiriladi.
- Xizmat sifati joylash: `MacTopo` `hw.perflevel*` orqali samara va quvvat yadrolarni aniqlaydi; joylashda `pthread` xizmat sifat sinfini sozlaydi va Mach kesh munosibati ko'rsatmasini qo'shadi.
- Ixtiyoriy disk hovuzi: `FsPool` birinchi fayl amaliyotida ishga tushadi; ish ustunlari `QOS_CLASS_USER_INITIATED` darajasida unumdor yadroda joylanadi, sinkron portlashlardan kelib chiqadigan clustarlararo o'ngirish kechikishini to'lashdan qochiladi; yadro va ish ustunlari ikkita 128 baytga moslangan yagona ishlab chiqaruvchi-yagona iste'molchi halqasi orqali aloqa qiladi; halqa slotlari yagona kesh qatorida cheklangan (`FsOp` ≤ 48 bayt, `SubJob` va `DoneJob` ≤ 64 bayt), bo'sh `OpenPath` va `IovSet` qutilari hovuzga qaytarilib qayta ishlatiladi.
- Sinkron bekor qilish: `MacFile` va `MacSock` ning `Drop`i chaqiruvchi ustunda standart `file_drop` / `sock_drop` orqali to'g'ridan-to'g'ri deskriptor va tayyorlik ro'yxatini chiqaradi; vazifa ajratilmaydi va aylanish ishlashiga tayanmaydi.
- Perpendikulyar xususiyat turlari: `net`, `tcp`, `udp`, `uds`, `fs` har biri alohida ochiladi, kerak bo'lganda mos asosiy turlar kiritiladi.

## Xususiyatlar boshqaruvi

| Xususiyat nomi | Birga yoqiladi | Yangi imkoniyatlar |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standart boʻsh xususiyat | Yoʻq | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Yoʻq | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soket tayyorlik jadvali |
| `tcp` | `net` | `TcpDriver` implementatsiyasi, `connectx` aloqa oʻrnatish, vektor yuborish/qabul qilish, `kevent64_s::data` koʻrsatmasiga asoslangan boshqariladigan paket olish |
| `udp` | `net` | `UdpDriver` implementatsiyasi, 64 paketchi partiyali yuborish/qabul qilish, ECN yuborish/qabul qilish, ulangan soket manzilini tekshirish |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` orqali koʻp handler atomar berish) |
| `fs` | Yoʻq | `MacFile`, `FsOp`, `FsPool`, toʻliq asinxron fayl toʻlami hamda `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Yoʻq | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/namlan) hamda `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Yoʻq | `ShmDriver` hamda `MacShm` (`shm_open` + `mmap`) |
| `proc` | Yoʻq | `ProcSpawnDriver` (`posix_spawnp` oq roʻyxat merosi, `Suspend`/`Resume`/`Kill`) |
| `tty` | Yoʻq | `TtyDriver` hamda `MacRawGuard` |
| `signal` | Yoʻq | `SignalDriver` hamda `MacSignal` (`EVFILT_SIGNAL`) |

`fs` va `tcp` birga ochildida, `MacDriver` qo'shimcha ravishda `SendFileDriver` ni amalga oshiradi; Darwin `sendfile` orqali fayl oralig'ini soketga yuboradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tuzilmasi, xususiyatlar boshqaruvi va crate ildiz ochiq eksportlari.
- `src/error.rs`: `MacError` va `io::Error` ga o'tkazish.
- `src/topo.rs`: `MacTopo` topologiya aniqlash va xizmat sifati joylash, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ulashilgan uyg'onish belgisi va `EVFILT_USER` o'yg'itish amalga oshiruvi `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` va `kevent64` tashkili.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soket manzil kodlashi va tayyorlik kutish.
- `src/tcp.rs`: `TcpDriver`, `connectx` ulanish, vektorli qabul-qonirish, boshqariladigan qabul va `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` guruh amaliyoti va paketma-paket qaytish.
- `src/uds.rs`: `UdsDriver`, Unix domen manzil kodlashi va eskirgan manzil tiklash.
- `src/fs_pool.rs`: `FsPool`, bitta ishlab chiqaruvchi-bitta iste'molchi halqa, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` va `SendFileDriver`.
- `examples/wake_cancel.rs`: xulsonalar orqali o'yg'itish, yordamchi tozalash, yuborishni kutish va bo'sh joy tiklash namoyishi.

## Ishlatish va interfeys

Quyida to'liq ishlaydigan namunali `examples/wake_cancel.rs` ga mos keladi:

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

### Asosiy haydovchi va xulsonalar orqali o'yg'itish

- `MacPlatform` `Platform` ni amalga oshiradi, `probe_topo` `MacTopo` ni qaytaradi, `new_driver` joriy xulsonaga bog'langan `Rc<MacDriver>` va xulsonalar orasida uzatiladigan `MacWake` ni yaratadi. `MacDriver::new` ekvivalent ravishda ishlaydi.
- `MacDriver` `IoDriver` ni amalga oshiradi va `flush_submit`, `submit_wait`, `reclaim_idle` hamda `local_wake` ni taqdim etadi. `submit_wait(None)` yakunlanish, o'yg'itish yoki signalgacha kutadi; `Some(d)` kutish davomiyagini chegaralaydi. `i32::MAX` sekunddan oshadigan taymer kesib tashlanadi.
- `MacDriver` da shuningdek `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` va `register_aux_drain` mavjud. `net` ochildida `ready_live_cnt`, `ready_seg_cnt`; `fs` ochildida `fs_pool_started` va `fs_pool` taqdim etiladi.
- `AuxDrain::drain` joriy davrda qayta ishlangan tavsif sonini qaytaradi. `submit_wait` uxlashdan oldin va qaytgach ro'yxatdan o'tkazilgan manbalar bir martadan tozalaydi; shuning uchun yadro xulsonasi yuborgan elementlar taymerni kutish shart emas, boshqa xulsonalar yuborgan elementlar o'yg'itish bilan birga keladi.
- `MacWake` `RemoteWake` ni amalga oshiradi, `wake` istalgan xulsonada qo'ng'ila olinadi. Boshqaruv yopilgach qo'ng'irish bo'sh amalga aylanadi; maqsad tashkili ishlayotganda faqat ulashilgan belgi o'zgartiriladi, maqsad bo'sh holatda bo'lganda `EVFILT_USER` ishga tushiriladi.

### Topologiya aniqlash va soat

- `MacTopo` `Topology` ni amalga oshiradi, `hw.nperflevels` hamda `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ni o'qiydi; noul darajani samara yadro, qolganlarini quvvat yadro deb belgilaydi. Shu daraxt bo'lmasa `hw.logicalcpu`, `hw.ncpu` va `hw.physicalcpu` ga qaytadi.
- `pin_current` yadro turiga qarab `QOS_CLASS_USER_INTERACTIVE` yoki `QOS_CLASS_UTILITY` ni sozlaydi va `thread_affinity_policy` orqali kesh munosibati etiketini yozadi; `pin_verify` munosibat siyosatini qayta o'qiydi, yadro so'rovni qo'llab-quvvatlamasa joriy xulsonaning xizmat sifat ko'rsatmasidan foydalanadi.
- `MacClock` `Clock` ni amalga oshiradi; `now_ns` va `mono_now_ns` ikkalasi ham `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ni o'qiydi. Bu soat commpage orqali taqdim etiladi, namunani olish tizim qo'ng'irog'iga kirilmaydi va jarayon umri davomida monoton qoladi.
- `platform` moduli faqat macOS qurilmasida mavjud; `IS_NATIVE` doim rost.

### Umumiy soketlar va buferlar

`net` xususiyatini ochish kerak.

- `UnboundSock` hali biror tashkila tegishli bo'lmagan deskriptorni qoplash; `AsRawFd` va `AsFd` ni amalga oshiradi, `domain`, `sock_type` orqali protokol oilasi va turini ko'rish mumkin, yadrolar orasida qiymat bo'yicha ko'chiriladi.
- `MacSock` tashkila tomonidan qabul qilingan soket; `raw_fd`, `domain`, `sock_type` va `AsRawFd` ni taqdim etadi. Bu tip xulsonalar orasiga o'tkazilmaydi; qirqilganda tayyor slot qaytariladi.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` va `mapped_byte_cnt` ni taqdim etadi; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ni taqdim etadi va `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` hamda `SetLen` ni amalga oshiradi.
- `MacDriver` `NetDriver` ni amalga oshiradi: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` va standart `sock_drop`. Yangi deskriptorlar barcha bloklanmas, `FD_CLOEXEC` va `SO_NOSIGPIPE` ga o'rnatiladi; `SockCfg` asosida manzil takrorlash, `TCP_NODELAY`, qabul-yuborish buferlari va `IPV6_V6ONLY` qo'llanadi.
- Manzil kodlash `sin_len` yoki `sin6_len` ga yoziladi; dekodlashda avval uzunlik manzil oilasi va mos variantni qamrab olishiga yetarli ekanligi tekshiriladi, so'ngra maydonlar o'qiladi.

### TCP uzatish va fayl yuborish

- `tcp` xususiyati ochildida, `MacDriver` `TcpDriver` ni amalga oshiradi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`.
- `tcp_connect_with` avvalo `connectx` ni qo'ng'iradi va birinchi paketni SYN bilan yuboradi; yadro bu qo'ng'iroqni rad etganda oddiy `connect` va yuborishga qaytadi. Asinxron ulanish yakunlanganda muvaffaqiyat va rad etish `SO_ERROR` orqali farqlanadi.
- Vektorli qabul-qonirish `readv` va `writev` dan foydalanadi; 16 tagacha `iovec` stakda joylashtiriladi, oshsa yupqaga ko'chiriladi va `IOV_MAX` chegarasiga bo'ysunadi. `tcp_send_zc` Darwin da nol nusxa yo'li yo'q, `tcp_send` bilan bir xil.
- `tcp_recv_managed` tayyor hodisa ko'rsatmasidagi baytlar sonini o'qiydi; kerak bo'lsa `FIONREAD` va bitta `MSG_PEEK` bilan qayta tekshiradi, so'ngra ko'rsatma bo'yicha minimal o'lchamdagi havuz blokidan foydalanadi. Ko'rsatma bekor bo'lsa havuz bloki qaytariladi va qayta uxlatiladi.
- `fs` va `tcp` birga ochildida, `MacDriver::send_file_fd` va `SendFileDriver::send_file_raw` `sendfile` orqali fayl oralig'ini ko'chiradi. Yadro `EAGAIN` yoki signal uzilishida allaqachron yuborilgan baytlar sonini yozib chiqadi; tashkila shunga ko'ra siljishni o'zgartiradi. Nol uzunlikdagi so'rov qo'ng'iroqdan oldin to'g'ridan-to'ri qaytariladi.

### UDP guruh amaliyoti va ECN

`udp` xususiyatini ochish kerak.

- `MacDriver` `UdpDriver` ni amalga oshiradi; sinxron sozlamalar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron yagona paket va guruh qabul-qonirish (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) hamda bloklanmagan tez yo'laklar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) kiritiladi.
- Bitta guruhda 64 datagram chegarasi. `recvmsg_x` va `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` orqali birinchi ishlatilishda aniqlanadi va jarayon uchun keshda saqlanadi; belgi topilmasa yoki `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` qaytsa, paketma-paket `recvmsg` va `sendmsg` ga qaytadi. Sozlash qurilmasida `HIO_MAC_UDP_NO_MSG_X` o'rnatilganda qaytish yo'li majburlanadi.
- `MsghdrX` XNU ning `struct msghdr_x` asosida e'lon qilinadi; kompilyatsiya davridagi da'volash ochiq `msghdr` ning har bir maydon siljishini hamda butun o'lcham va moslanishini shu tuzilma ustiga mahkamlaydi.
- Qabul qiluvchi `IP_RECVTOS` yoki `IPV6_RECVTCLASS` orqali har bir paket oqim turini o'qiydi, pastki ikkita bitni ECN kod nuqtasi sifatida oladi; `set_tos_ecn` `IP_TOS` va `IPV6_TCLASS` ni alohida yozadi.
- Ulangan soket uchun guruh yuborishda avval `getpeername` orqali qo'shiqni o'qib har bir paket bilan solishtiriladi; mos kelmasa `EISCONN` xabar beriladi, `sendmsg_x` ulanish tez yo'lidagi manzilni jim bo'lib e'tiborsiz qo'yib yuborishidan oldinadi.
- `set_gro` so'rovni qabul qiladi, ammo birlashtirishni amalga oshirmaydi; `gso_max_seg` 1 ni qaytaradi. `udp_send_gso` har bir bo'lakni mustaqil datagram sifatida guruh qo'ng'irosiga yuboradi.

### Unix domen soketlari

`uds` xususiyatini ochish kerak.

- `MacDriver` `UdsDriver` ni amalga oshiradi va `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` hamda `uds_shutdown` ni taqdim etadi.
- Manzil bo'sh bo'lmagan fayl tizimi manzili bo'lishi kerak: birinchi bayti NUL bo'lgan abstract nomlar rad etiladi; ichki NUL va manzil bilan so'nggi NUL `sun_path` uzunligiga sig'masa, xato beriladi. Kodlashda `sun_len` yoziladi, uzunlik manzil oilasini, manzilni va so'nggi NUL ni qamrab oladi.
- `uds_bind` `EADDRINUSE` uchraganda avval datagram probka orqali shu manzilga ulanadi: faqat hali ham soket fayli bo'lib `ECONNREFUSED` qaytaruvchi eski tavsif o'chiriladi va qayta sinash qilinadi; faol tinglovchi, oddiy fayl, katalog va simvolik havolalar o'z holicha qoladi.

### Fayl amaliyotlari va disk havuzi

`fs` xususiyatini ochish kerak.

- `MacFile` `raw_fd`, `AsRawFd` va `Debug` ni taqdim etadi. Deskriptor `Rc<OwnedFd>` da saqlanadi; yo'lakamali amaliyotlar o'z nusxasini ushlab turadi. Future bekor qilinib belgi tashlangandan so'ng ham oxirgi ushlovchi yopadi.
- `FsPool` `MacDriver::fs_pool` orqali kerak bo'lganda ishga tushiriladi. `submit` `FsFuture` ni qaytaradi; `submit_batch` kirish tartibida joylashtirilgan `Vec<FsFuture<R>>` ni qaytaradi, ularning chiqishlari `(FsOutcome, R)` shaklida; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` va `worker_qos` kuzatish uchun ishlatiladi.
- `FsOp` `nop`, `callback` hamda chaqiruvchidan deskriptor va buferlarning tirikligini kafolatlashni talab qiladigan xavfsiz konstruktorlar `read_at`, `write_at` ni taqdim etadi. Future oldindan tashlanganda halqa sloti bekor belgisi bo'yicha qisqartiriladi; tashlab ketilgan yuklama slot yonida to'xratiladi va yadro xulsonasi tozalash hodisalarini yakunlaganda qo'lyuboriladi.
- Yadro va ish xulsonalari o'rtasida ikkita 256 slotli bitta ishlab chiqaruvchi-bitta iste'molchi halqa bor; ikkala indeks ham bitta 128 baytli kesh qatorini egallaydi. Ish xulsonasi uxlashdan oldin va yadro xulsonasi qo'ng'iroq chalg'ishdan oldin `SeqCst` boshpana bajariydi, ARM64 da saqlash va o'qish qayta tartiblanishi o'yg'itishni yo'qotishidan saqlaydi. Ish xulsonasi operatsiya panic ni ushlab xato yakunlanishini e'lon qiladi, halqa sloti doimiy yo'qolishidan oldinadi.
- `MacDriver` `FsDriver` ni amalga oshiradi: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, hamda `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin da `O_DIRECT` yo'q; `direct_supported` rost qaytaradi. Ochilganda `F_NOCACHE` orqali shu deskriptorning unified bufer keshi o'chiriladi, shu ko'rsatmani rad etish ochishni xatoga aylantiradi; `no_cache` faqat ehtiyotkorlik bilan keshni o'chiradi. Oddiy o'qish-yozish `pread` va `pwrite` orqali ish xulsonasiga havola qilinadi; yagona uzunlik `i32::MAX` dan oshmasligi kerak. `O_APPEND` belgili belgilar uchun `write` ishlatiladi, chunki XNU `pwrite` da qo'shish semantikasini yo'qotadi.
- `file_sync` ning `SyncMode::Data` va `SyncMode::Barrier` `F_BARRIERFSYNC` dan o'tadi; `SyncMode::Full` `F_FULLFSYNC` dan. Volume mos buyurumni qo'llab-quvvatlamasa `fsync` ga qaytadi. `fs_sync_dir` katalogni `O_DIRECTORY` bilan ochib `F_FULLFSYNC` ni bajaradi.
- `file_alloc` `F_PREALLOCATE` va `F_PEOFPOSMODE` orqali maqsad so'ngigacha joy ajratadi; avval uzluksizlik talab qilinadi, xato bo'lsa uzluksizlik olib tashlanib qayta urinish qilinadi. `file_advise` `F_RDAHEAD` orqali ketma-ket oldindan o'qishni yoqib-o'chiradi; `Advise::DontNeed` to'g'ridan-to'ri qaytariladi.

### macOS bo'lmagan xossat qurilma

macOS bo'lmagan maqsadlarda haydovchi, tarmoq va fayl modullari kompilyatsiya qilinmaydi; faqat `MacError` va `From<MacError> for io::Error` eksport qilinadi, `platform` moduli ham mavjud emas. Yuqori darajadagi ish joyi shunday ravishda Linux, Windows va boshqa muhitlarda platformalararo kompilyatsiya va tekshiruvni yakunlashi mumkin.
