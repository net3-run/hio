# hio_mac

hio runtime uchun macOS orqa qismi, to'g'ridan-to'ri `kqueue` ning `kevent64` interfeysi asosida amalga oshirilgan; bitta yadroli bajarish sikliga topologiya va xizmat sifati boshqaruvi, cross-thread uyg'otish, soket tayyorlik keshi, TCP, UDP, Unix domain soketlari hamda talabga qarab ishga tushiriladigan fayl havuzini taqdim etadi.

macOS da `eventfd` yo'q, soketlar uchun asinxron submit ham amalga oshirilmaydi. `hio_mac` siklni bitta `kqueue` deskriptori orqali boshqaraydi; submit, yig'ish va uyg'otish barcha bitta yo'lga to'plangan; oddiy fayllarni `kqueue` harakatlantira olmaydi, shu sabab ular talabga qarab ishga tushiriladigan fayl havuzi threadlariga topshiriladi.

## Asosiy xususiyatlar

- Bitta deskriptor tashkili: yuborish, to'plash va o'yg'itish bitta `kqueue` ni ulashadi; o'zgarishlar 128 tadan guruhlab yadroga yuboriladi va `EV_ERROR` javob o'qiladi, hodisalar guruhining chegarasi ham 128 ga teng.
- Edge-trigger'd tayyorlik: birinchi qabul qilishda `EVFILT_READ` va `EVFILT_WRITE` (`EV_CLEAR`) vaqtincha saqlanadi, keyingi `submit_wait` davri bilan birga batch submit qilinadi; barqaror holatda yuborish-olishda o'zgarish submit qilinmaydi; soket o'rajaklari shared engine ning `hio_reactor::Sock` dan foydalanadi, to'g'ridan-to'ri `Rc<SockReady>` yadro-keshiga ulanadi, issiq yo'l qulfsiz. Submit muvaffaqiyatli bo'lganda iste'mol qilingan prefiks bo'yicha to'g'ridan-to'ri `set_registered(true)` yoziladi, `udata` decode qilinmaydi va jadval qidirilmaydi; juft filtrlar uchun belgilash xarajati o'zgarish uzunligidan qat'iy nazar o'zgarishsiz qoladi; iste'mol qilingan prefiks `change_head` kursori orqali ilgari suriladi, kuyat ko'chirilmaydi. Prefiks juftlik o'rtasida kesilsa shu juftlik pending holatda qoladi va faqat iste'mol qilingan son qisqartiriladi; soket bo'shatilganda faqat uning o'zgarishlariga qabr belgisi qo'yiladi va mos pending band olib tashlanadi; kuyat keyingi submit paytida bitta marta siqiladi, har bir soket uchun qolgan indekslar qayta tartibga keltirilmaydi.
- Zonala kechiktirilgan bo'shatish: deskriptor qarzlangan sikl yopilganda bo'shatish bandlari tegishli siklga guruhlab navbatga qo'yiladi; har davrda faqat shu siklning guruhlari olinadi, boshqa sikllarning kutyotgan bo'shatish bandlari skanerlashga qo'shilmaydi; yo'qolgan sikllarning guruhlari yadro to'la bo'lishidan oldin shu thread tomonidan bitta joyda bo'shatiladi.
- Asosiy sahifa va tekislik moslashuvi: `getattrlistbulk` ning batch buferi `hio_buf::page_byte()` ga yuqoriga yaxlashtiriladi; volyum ma'lumotlari `statfs` blok o'lchamini hisobot qilmaganda asosiy sahifaga qaytadi; `F_PREALLOCATE` oralig'i `hio_buf::io_align()` (4 KiB dan kichik bo'lmagan asosiy sahifa) bo'yicha tashqariga yaxlashtiriladi, 4 KiB endi Apple Silicon sahifa o'lchami deb o'zlashtirilmaydi.
- Xulsonalar orqali o'yg'itish: `MacWake` ulashilgan uyg'onish belgisi va ro'yxatdan o'tkazilgan `EVFILT_USER` ni ushlab turadi; maqsad tashkili ishlayotganda faqat belgi o'zgartiriladi, maqsad uxlaganda yoki uxlash arafasida `NOTE_TRIGGER` orqali yadroga kiriladi.
- Xizmat sifati joylashtirish: `MacTopo` `hw.perflevel*` dan performance yadro va efficiency yadro'larni tahlil qiladi, joylashtirishda `pthread` xizmat sifati klassini o'rnatadi va Mach kesh affinite hint qo'shadi; hodisa sikli `QOS_CLASS_USER_INTERACTIVE` ni oladi, blocking ish threadlari `background_worker_init` orqali `QOS_CLASS_UTILITY` ni olishi mumkin, yadro rad etganda faqat meros qilingan klass saqlanadi; disk havuzi worker klassi `hio_fsblock` tomonidan mustaqil aniqlanadi.
- Ixtiyoriy disk havuzi: `hio_fsblock::FsPool` birinchi fayl operatsiyasida ishga tushiriladi; ish threadlari `QOS_CLASS_USER_INITIATED` bilan performance yadro'larda yashovchi holatda, sinxron portlashlar uchun cross-cluster uyg'otish kechikishidan saqlaniladi; yadro va ish threadlari ikkita 128 bayt tekislangan SPSC halqalar orqali aloqa tutadi, halqa slotlari bitta kesh chizig'ida cheklangan (`FsOp` ≤ 48 bayt, `SubJob` va `DoneJob` ≤ 64 bayt), bo'sh `OpenPath` va `IovSet` qutilari havuzga qaytarib ishlatiladi.
- Sinkron bekor qilish: `MacFile` va `MacSock` ning `Drop`i chaqiruvchi ustunda standart `file_drop` / `sock_drop` orqali to'g'ridan-to'g'ri deskriptor va tayyorlik ro'yxatini chiqaradi; vazifa ajratilmaydi va aylanish ishlashiga tayanmaydi.
- Perpendikulyar xususiyat turlari: `net`, `tcp`, `udp`, `uds`, `fs` har biri alohida ochiladi, kerak bo'lganda mos asosiy turlar kiritiladi.

## Xususiyatlar boshqaruvi

| Xususiyat nomi | Birga yoqiladi | Yangi imkoniyatlar |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Default bo'sh xususiyatlar | Yo'q       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Yo'q       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` shared tayyorlik jadvali                    |
| `tcp` | `net` | `TcpDriver` implementatsiyasi, `connectx` aloqa oʻrnatish, vektor yuborish/qabul qilish, `kevent64_s::data` koʻrsatmasiga asoslangan boshqariladigan paket olish |
| `udp` | `net` | `UdpDriver` implementatsiyasi, 64 paketchi partiyali yuborish/qabul qilish, ECN yuborish/qabul qilish, ulangan soket manzilini tekshirish |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` orqali koʻp handler atomar berish) |
| `fs`       | Yo'q       | `MacFile`, `hio_fsblock` ning `FsOp`/`FsPool`, to'liq asinxron fayllar va `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Yoʻq | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/namlan) hamda `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Yoʻq | `ShmDriver` hamda `MacShm` (`shm_open` + `mmap`) |
| `proc` | Yoʻq | `ProcSpawnDriver` (`posix_spawnp` oq roʻyxat merosi, `Suspend`/`Resume`/`Kill`) |
| `tty` | Yoʻq | `TtyDriver` hamda `MacRawGuard` |
| `signal` | Yoʻq | `SignalDriver` hamda `MacSignal` (`EVFILT_SIGNAL`) |

`fs` va `tcp` birga ochildida, `MacDriver` qo'shimcha ravishda `SendFileDriver` ni amalga oshiradi; Darwin `sendfile` orqali fayl oralig'ini soketga yuboradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tuzilmasi, xususiyatlar boshqaruvi va crate ildiz ochiq eksportlari.
- `src/tune.rs`: platformadan mustaqil sof chiqarish: xizmat sifati klasslari xaritasi, kutish timeouti qadam bo'yicha yaxlashtirish, `io_align` oralig'i yaxlashtirish va aniqlash orqali qaytish, Darwin bo'lmagan kompyutarda unit-test qilish mumkin.
- `src/topo.rs`: `MacTopo` topologiya tahlili va xizmat sifati joylashtirish, asosiy sahifa va past quvvat aniqlashi, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ulashilgan uyg'onish belgisi va `EVFILT_USER` o'yg'itish amalga oshiruvi `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` va `kevent64` hodisa sikli, shared tayyorlik holati `ReactorInner`; vaqtinchalik ro'yxat `change_head` kursori va qabr belgilari yordamida har bir soket uchun alohida ko'chirishni yo'qotadi, yordamchi bo'shatish ro'yxati `hio_posix::aux` dan qayta foydalanadi.
- `src/watch.rs`: kataloglar, jarayon tugashi va xom deskriptorlarni kuzatish uchun `WatchDriver` realizatsiyasi; slot jadvali `hio_slab::GenSlab` dan qayta foydalanadi, kuzatish tokenlari yuqori bitlardagi watch belgisini saqlaydi.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` realizatsiyalari, shuningdek `NetDriver` / `NetStdDriver` dan shared engine ga yo'naltirish.
- `src/tcp.rs`: `TcpDriver` yo'naltirish, `connectx` orqali ulanish, `sendfile` va `StreamVecHost` ning `writev` tarqoq yuborish.
- `src/udp.rs`: `UdpDriver` yo'naltirish va `UdpBatchHost` ning `recvmsg_x`/`sendmsg_x` batch qayta ishlash hamda paket-paket qaytish.
- `src/uds.rs`: `UdsDriver` yo'naltirish; Unix domain manzillari, bog'lash va eskirgan yo'llarni qayta ishlash shared engine va `hio_posix::uds` tomonidan taqdim etiladi.
- `src/fs.rs`: shaffof emas `MacFile` o'rajak, `FsBlockHost` bog'lanish, `FsDriver` va `SendFileDriver` yo'naltirish; `file_alloc` disk havuziga topshirishdan oldin oralig'ini `io_align` bo'yicha yaxlashtiradi, disk havuzi va universal fayl operatsiyalari `hio_fsblock` dan, POSIX fayl yordamchilari `hio_posix` dan.
- `src/fs_bulk.rs`: `FsBulkDirDriver` ning `getattrlistbulk` batch skanerlashi va volyum ma'lumotlarini o'qish; batch bufer asosiy sahifa bo'yicha yuqoriga yaxlashtiriladi.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mount jadvalining snapshot va farq birlashtirish (`hio_trait::diff_mount_li` dan qayta foydalaniladi, qolgan va umumiy sig'im o'zgarishlari qayta-mount hisoblanmaydi); o'rajak slotlari `hio_slab::GenSlab` dan qayta ishlatiladi, volyum blok o'lchami topilmaganda `hio_buf::page_byte()` ga qaytadi.
- `examples/wake_cancel.rs`: xulsonalar orqali o'yg'itish, yordamchi tozalash, yuborishni kutish va bo'sh joy tiklash namoyishi.

## Ishlatish va interfeys

Quyida to'liq ishlaydigan namunali `examples/wake_cancel.rs` ga mos keladi:

```rust
//! Bitta macOS hodisa siklidagi cross-thread uyg'otish, yordamchi bo'shatish va vaqtinchalik submit.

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

  /// Demo uchun yuboruvchi ishlay olishi mumkin bo'lgan vaqt.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Yuboruvchi ikkita uyg'otish orasidagi oraliq.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demoni tugatish uchun qisqa kutish chegarasi.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Ishuvchi har bir uyg'otishda yuboradigan bandlar soni.
  const ITEM_CNT: usize = 3;

  /// Sikl har bir kutish oldin va keyin bo'shatadigan yordamchi manbalar.
  struct DrainHook {
    /// Ishuvchi yuborgan lekin sikl hali bo'shatmagan bandlar soni.
    pending: Arc<AtomicUsize>,
    /// Shu hook sikl hayot davri ichida bo'shatgan bandlar soni.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demoni ishga tushirish.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS thread ID ni qat'iy belgilay olmaydi, joylashtirishda tanlangan yadro uchun xizmat sifati klassi so'raladi,
    // shuningdek Mach kesh affinite hint qo'shiladi.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Sikl faqat zaif referensni saqlaydi, manba o'z hayot davrini o'zi boshqaradi.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Odatiy OS threadlari siklni saqlamaydi, shuning uchun faqat uyg'otish hisoblangichini oshiradi,
    // va yordamchi bo'shatish uchun ish yuboradi.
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
    // Sikl idle ga qaytishidan oldin kelgan uyg'otish faqat keyingi davrni yadro hodisalarsiz
    // blocking emas skanerlashga aylantiradi, shuning uchun yuboruvchi haqiqiy uyg'otish hodisasi yig'ilguncha uzluksiz uyg'otadi.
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

    // Asosiy build faol yadro o'zgarishlari saqlamaydi, shuning uchun flush hech narsa topshirmaydi.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Chekli kutish to'la bo'lmasa ham taymer muddati tugagach qaytadi.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle tiklash portlashdan qolgan buferlarni bo'shatadi.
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

- `MacPlatform` `Platform` ni amalga oshiradi, `probe_topo` `MacTopo` ni qaytaradi, `new_driver` joriy threadga bog'langan `Rc<MacDriver>` va cross-thread uzatiladigan `MacWake` ni yaratadi, hamda joriy threadni `QOS_CLASS_USER_INTERACTIVE` ga o'tkazishga harakat qiladi. `MacDriver::new` ekvivalent ishlatish mumkin; `new_with_tick` kutish qadamini to'g'ridan-to'ri qabul qiladi.
- `MacDriver` `IoDriver` ni amalga oshiradi va `flush_submit`, `submit_wait`, `reclaim_idle` hamda `local_wake` ni taqdim etadi. `submit_wait(None)` to'la bo'lish, uyg'otish yoki signal kutilishigacha kutadi, `Some(d)` kutish davrini cheklaydi; qadam o'rnatilgandan so'ng nol bo'lmagan kutish shu qadamgacha yuqoriga yaxlashtiriladi, qadam o'rnatilmagan yoki nol kutish asl davrda qoladi, `i32::MAX` soniyadan oshgan timeout kesib tashlanadi.
- `MacDriver` da shuningdek `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` va `register_aux_drain` mavjud. `net` yoqilgach `ready_live_cnt` va `ready_seg_cnt` taqdim etiladi; `fs` yoqilgach `fs_pool_started` va `fs_pool` taqdim etiladi.
- `AuxDrain::drain` joriy davrda qayta ishlangan tavsif sonini qaytaradi. `submit_wait` uxlashdan oldin va qaytgach ro'yxatdan o'tkazilgan manbalar bir martadan tozalaydi; shuning uchun yadro xulsonasi yuborgan elementlar taymerni kutish shart emas, boshqa xulsonalar yuborgan elementlar o'yg'itish bilan birga keladi.
- `MacWake` `RemoteWake` ni amalga oshiradi, `wake` istalgan xulsonada qo'ng'ila olinadi. Boshqaruv yopilgach qo'ng'irish bo'sh amalga aylanadi; maqsad tashkili ishlayotganda faqat ulashilgan belgi o'zgartiriladi, maqsad bo'sh holatda bo'lganda `EVFILT_USER` ishga tushiriladi.

### Topologiya aniqlash va soat

- `MacTopo` `Topology` ni amalga oshiradi, `hw.nperflevels` hamda `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ni o'qiydi; noul darajani samara yadro, qolganlarini quvvat yadro deb belgilaydi. Shu daraxt bo'lmasa `hw.logicalcpu`, `hw.ncpu` va `hw.physicalcpu` ga qaytadi.
- `pin_current` yadro turiga qarab `QOS_CLASS_USER_INTERACTIVE` yoki `QOS_CLASS_UTILITY` ni sozlaydi va `thread_affinity_policy` orqali kesh munosibati etiketini yozadi; `pin_verify` munosibat siyosatini qayta o'qiydi, yadro so'rovni qo'llab-quvvatlamasa joriy xulsonaning xizmat sifat ko'rsatmasidan foydalanadi.
- `probe_page_byte` avval `hw.pagesize` ni o'qishga harakat qiladi, muvaffaqiyatsizlikda `hio_buf::page_byte()` ga, keyin 4 KiB ga qaytadi; `probe_low_power` faqat `HIO_LOW_POWER` ni o'qiydi, topilmasa yoki `0` bo'lsa `false` qaytadi, aniqlash muvaffaqiyatsizligi tufayli befarq polling ni yoqib qo'ymaslik kafolatlanadi.
- `profile_env` asosiy sahifa, past quvvat va presetlarni `ProfileEnv` ga birlashtiradi; macOS da NUMA va cgroup mavjud emas, bu ikkalasi o'chiq holatda qoladi.
- `background_worker_init` to'g'ridan-to'ri `hio_exec::BlockingCfg::with_worker_init` ga uzatilishi mumkin; `MacDriver` yaratilganda shu bir primitive yordamida joriy thread interaktiv klassta o'rnatiladi. Ikkalari ham joriy threadni `pthread_set_qos_class_np` bilan sozlaydi, muvaffaqiyatsizlikda faqat meros qilingan klass saqlanadi.
- `MacClock` `Clock` ni amalga oshiradi; `now_ns` va `mono_now_ns` ikkalasi ham `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ni o'qiydi. Bu soat commpage orqali taqdim etiladi, namunani olish tizim qo'ng'irog'iga kirilmaydi va jarayon umri davomida monoton qoladi.
- `platform` moduli faqat macOS qurilmasida mavjud; `IS_NATIVE` doim rost.

### Qurilma moslashuvchiligi bosqichlari

- Sahifa o'lchami `hw.pagesize` ga asoslanadi, `io_align` `max(4 KiB, page_byte)` ni oladi; Apple Silicon ning 16 KiB sahifasi shu sabab to'g'ridan-to'ri I/O buferlari va oldindan ajratilgan oralig'lar birga cheklanadi.
- Hodisa sikli default holatda chaqiruvchining aniq kutishini saqlab qoladi; `new_with_tick` orqali nol bo'lmagan qadam berilganda chekli timeout shu qadamgacha yuqoriga yaxlashtiriladi, nol timeout hamma holatda bitta blocking emas skanerlashni bajaradi.
- P/E yadro `hw.perflevel*` orqali aniqlanadi, topilmasa barchasi performance yadroga qaytadi; hodisa sikli interaktiv klasstni oladi, blocking threadlar utility klasst o'rnatishi mumkin, sozlash ish jarayonida xavfsiz muvaffaqiyatsizlikka uchraydi, allaqachon yadroga bog'langan threadlar o'z yadro klassini saqlab qoladi.
- Past quvvat ishga tushiruvchi tomonidan `HIO_LOW_POWER` orqali e'lon qilinadi (bo'sh emas va `0` bo'lmasa yoqiladi); belgilangach runtime `Interrupt` ni majburiy qiladi va NAPI ni o'chiradi, macOS orqa qismi batareya holatini o'zi baholamaydi.

### Umumiy soketlar va buferlar

`net` xususiyatini ochish kerak.

- `UnboundSock` hali biror tashkila tegishli bo'lmagan deskriptorni qoplash; `AsRawFd` va `AsFd` ni amalga oshiradi, `domain`, `sock_type` orqali protokol oilasi va turini ko'rish mumkin, yadrolar orasida qiymat bo'yicha ko'chiriladi.
- `MacSock` tashkila tomonidan qabul qilingan soket; `raw_fd`, `domain`, `sock_type` va `AsRawFd` ni taqdim etadi. Bu tip xulsonalar orasiga o'tkazilmaydi; qirqilganda tayyor slot qaytariladi.
- `MacBufPool` va `MacManagedBuf` mos ravishda `hio_buf::ManagedBufPool` va `ManagedBuf` ning tur aliaslari bo'lib, boshqa orqa qismlar bilan bir xil realizatsiyani umumiylashtiradi. Havuz `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` va `mapped_byte_cnt` ni taqdim etadi; bufer `len`, `cap`, `is_empty`, `class`, `as_slice` ni taqdim etadi, shuningdek `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` va `SetLen` ni amalga oshiradi.
- `MacDriver` `NetDriver` ni amalga oshiradi: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` va standart `sock_drop`. Yangi deskriptorlar barcha bloklanmas, `FD_CLOEXEC` va `SO_NOSIGPIPE` ga o'rnatiladi; `SockCfg` asosida manzil takrorlash, `TCP_NODELAY`, qabul-yuborish buferlari va `IPV6_V6ONLY` qo'llanadi.
- Manzil kodlash `sin_len` yoki `sin6_len` ga yoziladi; dekodlashda avval uzunlik manzil oilasi va mos variantni qamrab olishiga yetarli ekanligi tekshiriladi, so'ngra maydonlar o'qiladi.

### TCP uzatish va fayl yuborish

- `tcp` xususiyati ochildida, `MacDriver` `TcpDriver` ni amalga oshiradi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`.
- `tcp_connect_with` avvalo `connectx` ni qo'ng'iradi va birinchi paketni SYN bilan yuboradi; yadro bu qo'ng'iroqni rad etganda oddiy `connect` va yuborishga qaytadi. Asinxron ulanish yakunlanganda muvaffaqiyat va rad etish `SO_ERROR` orqali farqlanadi.
- Vektorli qabul-qonirish `readv` va `writev` dan foydalanadi; 16 tagacha `iovec` stakda joylashtiriladi, oshsa yupqaga ko'chiriladi va `IOV_MAX` chegarasiga bo'ysunadi. `tcp_send_zc` Darwin da nol nusxa yo'li yo'q, `tcp_send` bilan bir xil.
- `tcp_recv_managed` tayyor hodisa ko'rsatmasidagi baytlar sonini o'qiydi; kerak bo'lsa `FIONREAD` va bitta `MSG_PEEK` bilan qayta tekshiradi, so'ngra ko'rsatma bo'yicha minimal o'lchamdagi havuz blokidan foydalanadi. Ko'rsatma bekor bo'lsa havuz bloki qaytariladi va qayta uxlatiladi.
- `fs` va `tcp` bir vaqtda yoqilganda `MacDriver::send_file_fd` va `SendFileDriver::send_file_raw` `sendfile` orqali fayl oralig'ini ko'chiradi. Yadro `EAGAIN` yoki signal uzilishida ham allaqachon siljigan baytlar sonini yozib chiqaradi, sikl shu asosda offsetni siljitadi; nol uzunlikdagi so'rov chaqirishdan oldin to'g'ridan-to'ri qaytadi, oqimli bo'lmagan soket `InvalidInput` qaytaradi.

### UDP guruh amaliyoti va ECN

`udp` xususiyatini ochish kerak.

- `MacDriver` `UdpDriver` ni amalga oshiradi; sinxron sozlamalar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron yagona paket va guruh qabul-qonirish (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) hamda bloklanmagan tez yo'laklar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) kiritiladi.
- Bitta batch cheklovi 64 ta datagram. `recvmsg_x` va `sendmsg_x` birinchi foydalanishda `dlsym(RTLD_DEFAULT, ...)` orqali yechiladi va jarayon bo'yicha keshga qo'yiladi; belgi topilmasa yoki `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` qaytsa paket-paket `recvmsg` va `sendmsg` ga qaytadi. Debug build uchun `HIO_MAC_UDP_NO_MSG_X` o'rlash yo'lini majburiy qiladi, o'zgaruvchi jarayon bo'yicha bir marta o'qiladi.
- `udp_send_connected` va `try_send_connected` ulangan soketda manzilda manzilni tushirib yuboradi, XNU ning aniq manzilni `EISCONN` bilan rad etishidan saqlanadi.
- `MsghdrX` XNU ning `struct msghdr_x` asosida e'lon qilinadi; kompilyatsiya davridagi da'volash ochiq `msghdr` ning har bir maydon siljishini hamda butun o'lcham va moslanishini shu tuzilma ustiga mahkamlaydi.
- Qabul qiluvchi `IP_RECVTOS` yoki `IPV6_RECVTCLASS` orqali har bir paket oqim turini o'qiydi, pastki ikkita bitni ECN kod nuqtasi sifatida oladi; `set_tos_ecn` `IP_TOS` va `IPV6_TCLASS` ni alohida yozadi.
- Ulangan soket uchun guruh yuborishda avval `getpeername` orqali qo'shiqni o'qib har bir paket bilan solishtiriladi; mos kelmasa `EISCONN` xabar beriladi, `sendmsg_x` ulanish tez yo'lidagi manzilni jim bo'lib e'tiborsiz qo'yib yuborishidan oldinadi.
- `set_gro` so'rovni qabul qiladi, ammo birlashtirishni amalga oshirmaydi; `gso_max_seg` 1 ni qaytaradi. `udp_send_gso` har bir bo'lakni mustaqil datagram sifatida guruh qo'ng'irosiga yuboradi.

### Unix domen soketlari

`uds` xususiyatini ochish kerak.

- `MacDriver` `UdsDriver` ni amalga oshiradi va `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` hamda `uds_shutdown` ni taqdim etadi.
- Manzil bo'sh bo'lmagan fayl tizimi manzili bo'lishi kerak: birinchi bayti NUL bo'lgan abstract nomlar rad etiladi; ichki NUL va manzil bilan so'nggi NUL `sun_path` uzunligiga sig'masa, xato beriladi. Kodlashda `sun_len` yoziladi, uzunlik manzil oilasini, manzilni va so'nggi NUL ni qamrab oladi.
- `uds_bind` `EADDRINUSE` uchraganda avval datagram probka orqali shu manzilga ulanadi: faqat hali ham soket fayli bo'lib `ECONNREFUSED` qaytaruvchi eski tavsif o'chiriladi va qayta sinash qilinadi; faol tinglovchi, oddiy fayl, katalog va simvolik havolalar o'z holicha qoladi.

### Kuzatish o'rajaklarining kechiktirilgan bo'shatilishi

- Katalog kuzatuvchi va mount kuzatuvchisi o'rajaklari sikl holati qarzlanayotganda qirqilganda slot va deskriptor thread-local kechiktirilgan navbatga topshiriladi, keyingi `submit_wait` davrunda yopiladi; deskriptor `EV_DELETE` to'la bo'lishigacha ochiq qoladi, bir xil deskript belgisi bilan qayta ishlatilayotgan yangi kuzatuvni o'chirib tashlashdan saqlanadi.
- Soket bo'shatish navbati bo'sh bo'lganda zaif referens pasaytirish va egalik solishtirish o'tkazib yuboriladi, idle davrda shu qism xarajati yo'qoladi.

### Fayl amaliyotlari va disk havuzi

`fs` xususiyatini ochish kerak.

- `MacFile` `raw_fd`, `AsRawFd` va `Debug` ni taqdim etadi. Deskriptor `Rc<OwnedFd>` da saqlanadi; yo'lakamali amaliyotlar o'z nusxasini ushlab turadi. Future bekor qilinib belgi tashlangandan so'ng ham oxirgi ushlovchi yopadi.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` orqali talabga qarab ishga tushiriladi. `submit` `FsFuture` qaytaradi, `submit_batch` kiritma tartibida joylashgan `Vec<FsFuture<R>>` qaytaradi, ularning chiqimlari barcha `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` va `worker_qos` kuzatuv uchun ishlatiladi.
- `FsOp` `nop`, `callback` hamda chaqiruvchidan deskriptor va buferlarning tirikligini kafolatlashni talab qiladigan xavfsiz konstruktorlar `read_at`, `write_at` ni taqdim etadi. Future oldindan tashlanganda halqa sloti bekor belgisi bo'yicha qisqartiriladi; tashlab ketilgan yuklama slot yonida to'xratiladi va yadro xulsonasi tozalash hodisalarini yakunlaganda qo'lyuboriladi.
- Yadro va ish xulsonalari o'rtasida ikkita 256 slotli bitta ishlab chiqaruvchi-bitta iste'molchi halqa bor; ikkala indeks ham bitta 128 baytli kesh qatorini egallaydi. Ish xulsonasi uxlashdan oldin va yadro xulsonasi qo'ng'iroq chalg'ishdan oldin `SeqCst` boshpana bajariydi, ARM64 da saqlash va o'qish qayta tartiblanishi o'yg'itishni yo'qotishidan saqlaydi. Ish xulsonasi operatsiya panic ni ushlab xato yakunlanishini e'lon qiladi, halqa sloti doimiy yo'qolishidan oldinadi.
- `MacDriver` `FsDriver` ni amalga oshiradi: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, hamda `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin da `O_DIRECT` yo'q, `Cap::direct_io` haqiqiy, ochishda `F_NOCACHE` orqali shu deskriptorning unified buffer keshi o'chiriladi, shu hint ni rad etish ochish muvaffaqiyatsizligiga olib keladi; `no_cache` faqat imkoni bo'larcha keshni o'chiradi. Odatiy o'qish-yozish mos ravishda `pread` va `pwrite` orqali ish threadlariga topshiriladi, bitta marta uzunligi `i32::MAX` dan oshmaydi; `O_APPEND` li o'rajaklar `write` ga o'tkaziladi, chunki XNU `pwrite` da append ma'nosini tashlab yuboradi.
- `file_sync` ning `SyncMode::Data` va `SyncMode::Barrier` `F_BARRIERFSYNC` dan o'tadi; `SyncMode::Full` `F_FULLFSYNC` dan. Volume mos buyurumni qo'llab-quvvatlamasa `fsync` ga qaytadi. `fs_sync_dir` katalogni `O_DIRECTORY` bilan ochib `F_FULLFSYNC` ni bajaradi.
- `file_alloc` avval `[off, off + len)` oralig'ini `io_align` bo'yicha tashqariga yaxlashtiradi, keyin `F_PREALLOCATE` va `F_PEOFPOSMODE` yordamida maqsad oxirigacha rezerva qiladi, avval uzluksizlik talab qilinadi, muvaffaqiyatsizlikda uzluksizlik olib tashlanib yana urinishiladi; yaxlashtirish `i64::MAX` dan oshsa asl oralig'i saqlanib chegarani tekshirishga topshiriladi, allaqachon chegaradan tashqaridagi so'rovlar noto'g'ri kiritma qaytaradi, overflow bo'lmasligi kafolatlanadi.
- `F_NOCACHE` orqali ochilgan deskriptor unified kesh orqali o'tmaydi, o'qish-yozish buferlari va fayl oralig'larini `io_align` chegaraga joylashtirish kerak; bufer tomon `hio_buf::AlignedBuf` tomonidan kafolatlanadi, `file_advise` esa `F_RDAHEAD` orqali ketma-ket oldindan o'qishni yoqadi, `Advise::DontNeed` to'g'ridan-to'ri qaytadi.

### macOS bo'lmagan xossat qurilma

macOS bo'lmagan maqsadlarda driver, tarmoq va fayl modullari kompilyatsiya qilinmaydi, `platform` modul ham mavjud emas, crate faqat bo'sh ildiz modulni saqlaydi. Yuqori darajadagi workspace shu tufayli Linux, Windows va boshqa muhitlarda cross-platform kompilyatsiya va tekshiruvni to'liq amalga oshirishi mumkin.
