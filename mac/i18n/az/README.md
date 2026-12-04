# hio_mac

hio runtime-ının macOS backendi, `kqueue`-in `kevent64` interfeysinə birbaşa əsaslanır, tək-core icra dövrünə topoloniya və xidmət keyfiyyəti (QoS) idarəetməsi, cross-thread wake-up, soket hazırlıq kəşfi, TCP, UDP, Unix domen soketləri və ehtiyacda başlanan fayl havuzu təmin edir.

macOS-da `eventfd` yoxdur və soketlərə asinxron submit başlatmaq mümkün deyil. `hio_mac` dövrü bir `kqueue` deskriptoru ilə daşıyır; submit, toğrama və wake-up hamısı eyni yola yığılır; adi fayllar `kqueue` ilə idarə oluna bilməz, ehtiyacda başlanan fayl havuzu işçilərinə ötürülür.

## Əsas xüsusiyyətlər

- Tək deskriptor hadisə dövrü: göndəriş, yığma və oyanma bir `kqueue`-dan ortaq istifadə edir; dəyişikliklər 128-dən bir partiya ilə nüvəyə ötürülür və `EV_ERROR` cavabı oxunur, hadisə partiyası limiti də 128-dir.
- Kənar-aktivləşdirmə hazırlığı: ilk qəbulda `EVFILT_READ` və `EVFILT_WRITE` (`EV_CLEAR`) saxlanılır, növbəti `submit_wait` turunda paketlərlə qeydiyyat verilir, sabit rejimdə göndəriş/qəbul artıq dəyişiklik təqdim etmir; soket sarğısı mühəndisin `hio_reactor::Sock`-ini paylaşır, birbaşa `Rc<SockReady>` tək-core kəşfinə qoşulur, isti yol kilsəsizdir. Uğurlu submit-dən sonra sərf edilmiş öndəyə görə birbaşa `set_registered(true)` yazılır, artıq `udata` dekodlaşdırılmır və ya cədvəl axtarılmır, cüt filtrlərinin tag xərji dəyişiklik uzunluğu ilə əlaqəli deyil; sərf edilmiş öndəy `change_head` kursoru ilə irəliləyir, artıq quyuxu köçürülmür. Öndəy cütün ortasında kəsildikdə həmin cüt gözləmədə qalır və yalnız sərf edilmiş say çıxılır; soket azad olunan zaman yalnız onun dəyişikliyinin qəbri işarələnir və müvafiq gözləmədəki mövqe silinir, quyuxu növbəti submit-də bir dəfə sıxılır, artıq hər soket üçün qalan indekslər yenidən düzəlmir.
- Bölünmüş təxirə salınmış azad: deskriptor borj götürülmüş dövrün bağlanması zamanı azad elementlər mənsub olduqları dövrə görə qruplaşdırılıb növbəyə qoyulur; hər tur yalnız öz dövrünün qrupunu götürür, başqa dövlərin gözləyən azad elementləri skaninqdə iştirak etmir, yox olan dövlərin qrupu nüvə tamamlandan əvvəl bu işçi tərəfindən birmahalı azad edilir.
- Əsas səhifə və uyğunlaşma adaptivdir: `getattrlistbulk`-in partiya buferi `hio_buf::page_byte()` ilə yuxarı yuvarlaqlanır, həcm məlumatı `statfs` blok ölçüsünü bildirmədikdə əsas səhifəyə qaytarılır; `F_PREALLOCATE` intervalı `hio_buf::io_align()` (4 KiB-dan aşağı olmayan əsas səhifə) ilə xaricə yuvarlaqlanır, 4 KiB artıq Apple Silicon-in səhifə ölçüsü kimi qəbul olunmur.
- Xətlərarası oyanma: `MacWake` ortaq ayıq işarəsini və qeydiyyatdan keçmiş `EVFILT_USER`-i saxlayır; hədəf dövr işləyən zaman yalnız işarə dəyişdirilir, hədəf yuxuda və ya yuxuya keçmə ərəfəsində olduqda `NOTE_TRIGGER` ilə nüvəyə daxil edilir.
- Xidmət keyfiyyəti yerləşdirmə: `MacTopo` performans və səmərəlik nüvələrini `hw.perflevel*`-dən təhlil edir, yerləşdirmə zamanı `pthread` xidmət keyfiyyəti sinfini təyin edir və Mach kəşf yaxınlaşma göstəricisi əlavə edir; hadisə dövrü `QOS_CLASS_USER_INTERACTIVE` götürür, bloklayan işçi işçilər `background_worker_init` vasitəsilə `QOS_CLASS_UTILITY` ala bilər, nüvə rədd etdikdə yalnız irsən alınmış sinif saxlanılır; disk havuzunun worker sinfi `hio_fsblock` tərəfindən öz-özünə aşkarlanır.
- İxtiyari disk havuzu: `hio_fsblock::FsPool` ilk fayl əməliyyatında başlayır, işçi thread `QOS_CLASS_USER_INITIATED` ilə performans nüvəsində qərarlaşır, sinxron partlayışın cross-cluster wake-up gecikməsi ödənən xərclərini önlayır; nüvə və işçi thread iki 128 bayt uyğunlaşmış tək-istehsalçı tək-tərkibçi halqası ilə kommunikasiya edir, halqa slotları tək kəşf sətiri ilə məhdudlaşdırılır (`FsOp` ≤ 48 bayt, `SubJob` və `DoneJob` ≤ 64 bayt), boş `OpenPath` və `IovSet` qutuları havuza qaytarılaraq yenidən istifadə olunur.
- Sinxron dağıdıcı: `MacFile` və `MacSock`-un `Drop`u birbaşa standart `file_drop` / `sock_drop` vasitəsilə çağıran çərnişalda deskriptoru və hazırlıq qeydiyyatını sərbəst buraxır, tapşırıq təyin etmir, dövrün işləməsindən asılı da deyil.
- Perpendikulyar xüsusiyyət dilimləri: `net`, `tcp`, `udp`, `uds`, `fs` hər biri öz qapısı ilə idarə olunur, tələb üzrə uyğun primitivlər daxil edilir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Birgə aktivləşdirilən | Yeni qabiliyyətlər                                                                                   |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Təkrarlanan boş xüsusiyyət | Yox       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Yox       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` paylaşılan hazırlıq cədvəli                    |
| `tcp` | `net` | `TcpDriver` implementasiyası, `connectx` bağlantı qurma, vektor oxuma-yazma, `kevent64_s::data` göstərişinə əsasən idarə olunan paket qəbulu |
| `udp` | `net` | `UdpDriver` implementasiyası, 64 pakət partiyası ilə oxuma-yazma, ECN oxuma-yazma, bağlantılı soket məqsəd ünvanı yoxlaması |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` çoxlu desкрипtorun atomik ötürülməsi) |
| `fs`       | Yox       | `MacFile`, `hio_fsblock`-in `FsOp`/`FsPool`, tam asinxron fayl və `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Yox | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/boru) və `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Yox | `ShmDriver` və `MacShm` (`shm_open` + `mmap`) |
| `proc` | Yox | `ProcSpawnDriver` (`posix_spawnp` ağ siyahısı irsiyyəti, `Suspend`/`Resume`/`Kill`) |
| `tty` | Yox | `TtyDriver` və `MacRawGuard` |
| `signal` | Yox | `SignalDriver` və `MacSignal` (`EVFILT_SIGNAL`) |

`fs` və `tcp` eyni anda açılanda, `MacDriver` əlavə olaraq `SendFileDriver`-ı reallaşdırır, Darwin `sendfile` vasitəsilə fayl intervalını soketə ötürür.

## Fayl quruluşu

- `src/lib.rs`: modul təşkili, xüsusiyyət qapıları və crate kökündə ictimai ixrac.
- `src/tune.rs`: platformadan asılı olmayan saf çıxarış: xidmət keyfiyyəti sinfi əsaslanma, gözləmə timeout-u şkala ilə yuvarlaqlama, `io_align` intervalı yuvarlaqlama və aşkarlama qaytarması, non-Darwin host-da vahid test oluna bilər.
- `src/topo.rs`: `MacTopo` topoloniya təhlili və xidmət keyfiyyəti yerləşdirmə, əsas səhifə və aşağı güc aşkarlanması, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ortaq ayıq işarəsi və `EVFILT_USER` oyanma reallaşması `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` və `kevent64` hadisə dövrü, paylaşılan hazırlıq durumu `ReactorInner`; saxlanma siyahısı `change_head` kursoru və qəbir işarələri ilə hər soket üçün köçürməni aradan qaldırır, köməkçi boşaltma qeydiyyatı `hio_posix::aux`-dan istifadə edir.
- `src/watch.rs`: kataloq, proses sonlanma və yalız deskriptor qəzetlərinin `WatchDriver` reallaşması; slot cədvəli `hio_slab::GenSlab`-dan istifadə edir, qəzet tokeni yuxarı bitlərdə qəzet işarəsini saxlayır.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` reallaşması, həmçinin `NetDriver` / `NetStdDriver`-dən paylaşılan mühəndisə təhvil.
- `src/tcp.rs`: `TcpDriver` təhvil, `connectx` qoşma, `sendfile` və `StreamVecHost`-un `writev` dağılmış göndərmə.
- `src/udp.rs`: `UdpDriver` təhvil və `UdpBatchHost`-un `recvmsg_x`/`sendmsg_x` partiya işləməsi və paket-paket qaytarma.
- `src/uds.rs`: `UdsDriver` təhvil; Unix domen ünvan, bağlanma və köhnə yol toplayması paylaşılan mühəndis və `hio_posix::uds` tərəfindən təmin olunur.
- `src/fs.rs`: şeffaf olmayan `MacFile` sarğısı, `FsBlockHost` bağlaması, `FsDriver` və `SendFileDriver` təhvil; `file_alloc` disk havuzuna ötürülməzdən əvvəl intervalı `io_align` ilə yuvarlaqlayır, disk havuzu və ümumi fayl əməliyyatları `hio_fsblock`-dən, POSIX fayl köməkçiləri `hio_posix`-dən gəlir.
- `src/fs_bulk.rs`: `FsBulkDirDriver`-in `getattrlistbulk` partiya skaninq və həcm məlumatı oxuma; partiya buferi əsas səhifəyə görə yuxarı yuvarlaqlanır.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` qoşma cədvəli snapshot və fərq birləşdirmə (`hio_trait::diff_mount_li`-dən istifadə edilir, qalan və ümumi tutum dəyişməsi yenidən qoşma hesablanmır); sarğı slotları `hio_slab::GenSlab`-dan istifadə edir, həcm blok ölçüsü yoxdursa `hio_buf::page_byte()`-ə qaytarılır.
- `examples/wake_cancel.rs`: xətlərarası oyanma, köməkçi boşaltma, mühafizəli göndəriş və boş halda bərpaya nümunə.

## İstifadə və interfeys

Aşağıdakı tam işləmə nümunəsi `examples/wake_cancel.rs`-ə uyğundur:

```rust
//! Tək macOS hadisə dövründə cross-thread wake-up, köməkçi boşaltma və saxlanma submit.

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

  /// Göndərən tərəfin icazəli işləmə müddətini nümayiş etdirir.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Göndərən tərəfin iki wake-up arasındakı interval.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Nümayişi bitirmək üçün qısa gözləmə limiti.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// İstehsalçının hər wake-up-da itələdiyi element sayı.
  const ITEM_CNT: usize = 3;

  /// Dövrün hər gözləmədən əvvəl və sonra boşaltdığı köməkçi mənbələr.
  struct DrainHook {
    /// İstehsalçı tərəfindən itələnmiş, lakin dövr tərəfindən hələ azad edilməmiş element sayı.
    pending: Arc<AtomicUsize>,
    /// Bu qapının dövrün ömrü ərzində azad etdiyi element sayı.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Nümayişi icra et.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS işçi işçi id-sini sabitləyə bilməz, yerləşdirmə zamanı seçilmiş nüvənin xidmət keyfiyyəti sinfini istəyir,
    // və onun yanında Mach kəşf yaxınlaşma göstəricisi əlavə edir.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Dövr yalnız zəif referans saxlayır, mənbə öz ömrünü öz idarə edir.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Adi OS işçiləri dövr saxlamır, buna görə yalnız wake-up sayını artırır,
    // və köməkçi boşaltma üçün iş itələyir.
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
    // Dövr boşğa qayıtmazdan əvvəl çatmış wake-up, növbəti turu nüvə hadisəsi olmayan
    // bloklamayan skaninqə çevirir, buna görə göndərən tərəf real wake-up hadisəsi toplanana qədər davam edir.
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

    // Əsas quruluş heç bir nüvə dəyişikliyini saxlamır, buna görə flush heç nə təqdim etmir.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Müəyyən gözləmə tamamlanmasa belə, sayğac bitdikdə qaytarır.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Boş qaytarma partlayışdan qalan buferləri azad edir.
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

### Əsas sürücü və xətlərarası oyanma

- `MacPlatform` `Platform` interfeysini reallaşdırır, `probe_topo` `MacTopo` qaytarır, `new_driver` cari işçi işçiyə bağlanmış `Rc<MacDriver>` və cross-thread ötürülə bilən `MacWake` yaradır və cəhd göstərərək cari işçi işçini `QOS_CLASS_USER_INTERACTIVE`-ya qoyur. `MacDriver::new` ekvivalent olaraq işləyir; `new_with_tick` gözləmə şkalasını birbaşa qəbul edir.
- `MacDriver` `IoDriver` interfeysini reallaşdırır, `flush_submit`, `submit_wait`, `reclaim_idle` və `local_wake` təqdim edir. `submit_wait(None)` tamamlanma, wake-up və ya siqnal gözləyir, `Some(d)` gözləmə müddətini məhdudlaşdırır; şkala qoyulduqda qeyri-sıfır gözləmə həmin şkalaya yuxarı yuvarlaqlanır, şkala qoyulmayıb və ya sıfır gözləmə orijinal müddəti saxlayır, `i32::MAX` saniyədən artıq timeout kəsilir.
- `MacDriver` əlavə `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` və `register_aux_drain` təqdim edir. `net` açılanda `ready_live_cnt`, `ready_seg_cnt` təqdim edilir; `fs` açılanda `fs_pool_started` və `fs_pool` təqdim edilir.
- `AuxDrain::drain` cari turda emal olunan qısa sayını qaytarır. `submit_wait` yuxuya keçməzdən əvvəl və qayıtdıqdan sonra qeydiyyatdan keçmiş mənbələri bir dəfədən boşaldır, buna görə nüvə xəttinin daxil etdiyi qıslar taymeri gözləmək məcburiyyətində deyil, digər xətlərin daxil etdiyi qıslar isə oyanma ilə birlikdə çatır.
- `MacWake` `RemoteWake`-i reallaşdırır, `wake` istənilən xəttədən çağırıla bilər. Əl qapandıqdan sonra çağırış boş əməliyyata çevrilir; hədəf dövr işləyərkən yalnız ortaq işarə qurulur, hədəf boş halda olduqda `EVFILT_USER` təyin olunur.

### Topologiya aşkarlanması və saat

- `MacTopo` `Topology`-i reallaşdırır, `hw.nperflevels` və `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` parametrlərini oxuyur; səviyyə sıfırı performans çiti kimi, digərləri səmərəli çit kimi işarələnir; bu ağac tapılmadıqda `hw.logicalcpu`, `hw.ncpu` və `hw.physicalcpu`-a geri dönülür.
- `pin_current` çit növünə görə `QOS_CLASS_USER_INTERACTIVE` və ya `QOS_CLASS_UTILITY` qurur və `thread_affinity_policy` ilə keş affinite etiketini yazır; `pin_verify` affinite siyasətini geri oxuyur, nüvə sorğunu dəstəkləmədiyi halda bu xəttin xidmət keyfiyyəti ipucusuna keçilir.
- `probe_page_byte` əsasən `hw.pagesize` oxuyur, uğursuz olduqda `hio_buf::page_byte()`-ə qaytarır, daha sonra 4 KiB-ə qaytarır; `probe_low_power` yalnız `HIO_LOW_POWER` oxuyur, yoxdur və ya `0`-dır `false`-dir, aşkarlama uğursuzluğundan dolayı boş dövrəmə xərcləri məcburi açılmaz.
- `profile_env` əsas səhifə, aşağı güc və ön təyinatları `ProfileEnv`-ə birləşdirir; macOS-da NUMA və cgroup yoxdur, hər ikisi bağlanmış qalır.
- `background_worker_init` birbaşa `hio_exec::BlockingCfg::with_worker_init`-ə ötürülə bilər; `MacDriver` yaradılışda eyni primitivlə cari işçi işçini interaktiv sinfa qoyur. Hər ikisi `pthread_set_qos_class_np` ilə cari işçi işçini təyin edir, uğursuz olduqda yalnız irsən alınmış sinif saxlanılır.
- `MacClock` `Clock`-u reallaşdırır, `now_ns` və `mono_now_ns` hər ikisi `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` oxuyur. Bu saat commpage tərəfindən təmin olunur, nümunə alma sistemi çağırışına düşmür və prosesin həyat dövrü ərzində monotona qalır.
- `platform` modulu yalnız macOS quruluşunda mövcuddur, `IS_NATIVE` həmişə doğrudur.

### Aşkarlanan avtomatik rejim

- Səhifə ölçüsü `hw.pagesize`-ə əsaslanır, `io_align` `max(4 KiB, page_byte)` götürür; Apple Silicon-in 16 KiB səhifəsi buna görə həm birbaşa I/O buferini, həm də öncədən ayrılma intervalını məhdudlaşdırır.
- Hadisə dövrü çağıranın dəqiq gözləməsini saxlayır; `new_with_tick` ilə qeyri-sıfır şkala verildikdə müəyyən timeout həmin şkalaya yuxarı yuvarlaqlanır, sıfır timeout yalnız bir bloklamayan skaninq edir.
- P/E nüvələri `hw.perflevel*` ilə müəyyənləşdirilir, yoxdursa hamısı performans nüvəsinə qaytarılır; hadisə dövrü interaktiv sinf götürür, bloklayan işçilər alətlər sinfini qoya bilər, təyin işləmə zamanı təhlükəsiz şəkildə uğursuz ola bilər, artıq nüvəyə bağlanmış işçilər öz nüvə sinfini saxlayır.
- Aşağı güc başlatıcı tərəfindən `HIO_LOW_POWER` ilə bəyənlənir (boş deyil və `0` deyilse açıq hesab olunur); qurulduqda runtime `Interrupt`-i məcbur edir və NAPI-yi bağlayır, macOS backend batareya statusunu özü təxmin etmir.

### Ümumi soketlər və buferlər

`net` xüsusiyyətinin açıq olması tələb olunur.

- `UnboundSock` hələ heç bir dövrə mənsub olmayan deskriptoru qapsayır, `AsRawFd` və `AsFd`-ni reallaşdırır; `domain`, `sock_type` vasitəsilə protokol ailəsi və növü baxıla bilər, çitlər arası qiymət üzrə köçürülə bilər.
- `MacSock` artıq dövr tərəfindən qəbul edilmiş soketdir, `raw_fd`, `domain`, `sock_type` və `AsRawFd` təqdim edir. Bu növ xətlərarası ötürülə bilməz, ləğv zamanı hazırlıq yerini qaytarır.
- `MacBufPool` və `MacManagedBuf` müvafiq olaraq `hio_buf::ManagedBufPool` və `ManagedBuf` tipi aliaqlarıdır, digər backendlərlə eyni reallaşmanı paylaşırlar. Havuz `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` və `mapped_byte_cnt` təqdim edir; bufer `len`, `cap`, `is_empty`, `class`, `as_slice` təqdim edir və `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` və `SetLen` interfeyslərini reallaşdırır.
- `MacDriver` `NetDriver`i həyata keçirir və `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` və standart `sock_drop` təmin edir. Yeni deskriptorlar birmənalı qeyri-blokləyici, `FD_CLOEXEC` və `SO_NOSIGPIPE` qəbul edilir, `SockCfg`-ə əsasla ünvan təkrar istifadəsi, `TCP_NODELAY`, oxuma/yazma buferləri və `IPV6_V6ONLY` tətbiq olunur.
- Ünvan kodlanması `sin_len` və ya `sin6_len`-a yazılır; dekodlama zamanı əvvəlcə uzunluğun ünvan ailəsini və uyğun variantı qapata biləcəyindən əmin olunur, sonra sahələr oxunur.

### TCP ötürməsi və fayl göndərişi

- `tcp` xüsusiyyəti açılanda, `MacDriver` `TcpDriver`-i reallaşdırır: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp_connect_with` əvvəlcə `connectx` çağırır və ilk paketi SYN-ə birləşdirib göndərir; nüvə bu çağırışı rədd etdikdə adi `connect` + göndərişə geri dönülür. Qeyri-sinxron qoşulma tamamlandıqda `SO_ERROR` ilə uğur və rədd ayrılır.
- Vektor göndəriş/qəbul `readv` və `writev` istifadə edir; 16-dan az `iovec` yığın üzə qoyulur, artdıqda staka köçürülür və `IOV_MAX` ilə məhdudlaşır. `tcp_send_zc`-ın Darwin-də sıfır-kopiyalama yolu yoxdur, `tcp_send` ilə eynidir.
- `tcp_recv_managed` hazırlıq hadisəsinin daşıdığı bayt göstərişini oxuyur, zəruri olduqda `FIONREAD` və bir `MSG_PEEK` ilə təsdiqləyir, sonra göstərişə görə minimal ölçülü havuz blokunu ixtira edir; göstəriş boş düşəndə havuz bloqu qaytarılır və yenidən yuxuya keçilir.
- Həm `fs` həm də `tcp` açılanda `MacDriver::send_file_fd` və `SendFileDriver::send_file_raw` fayl intervalını köçürmək üçün `sendfile` istifadə edir. Nüvə `EAGAIN` və ya siqnal qırılmasında belə irəliləmiş bayt sayını yazır, dövr buna görə offseti irəliləyir; sıfır uzunluq tələbi çağırışdan əvvəl birbaşa qaytarır, axın olmayan soketlər `InvalidInput` verir.

### UDP partiya işləməsi və ECN

`udp` xüsusiyyətinin açıq olması tələb olunur.

- `MacDriver` `UdpDriver`-i reallaşdırır; sinxron konfiqurasiya (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), qeyri-sinxron tək pakət və partiya göndəriş/qəbulu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) və qeyri-bloklama sürət yolu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) daxildir.
- Tək partiya limiti 64 datagramdır. `recvmsg_x` və `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` vasitəsilə ilk istifadədə həll olunur və proses boyunca kəşf edilir; simvol yoxdursa və ya `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` qaytarırsa, paket-paket `recvmsg` və `sendmsg`-ə qaytarır. Təsvir quruluşunda `HIO_MAC_UDP_NO_MSG_X` qurulması qaytarma yolunu məcbur edir, dəyişən proses boyunca bir dəfə oxunur.
- `udp_send_connected` və `try_send_connected` qoşulmuş soketlərdə məqsəd ünvanını atır, XNU-nun açıq ünvanı `EISCONN` ilə rədd etməsini önlayır.
- `MsghdrX` XNU-nun `struct msghdr_x` elanına uyğun qurulur; kompilyasiya dövrü assertləri ictimai `msghdr`-ın hər sahəsinin ofsetini və ümumi ölçü ilə hizalanmasını bu struktura sərt əlaqələndirir.
- Qəbuledici tərəf `IP_RECVTOS` və ya `IPV6_RECVTCLASS` vasitəsilə hər pakətin axın sinfini oxuyur, aşağı iki bit ECN kod nöqtəsi kimi götürülür; `set_tos_ecn` ayrı-ayrı `IP_TOS` və `IPV6_TCLASS`-a yazır.
- Qoşulmuş soket üçün partiya göndəriş əvvəlcə `getpeername` ilə tərəfdaşı oxuyur və pakət-pakət müqayisə edir; uyğunluq olmadıqda `EISCONN` bildirilir ki, `sendmsg_x` qoşulma sürət yolunda məqsəd ünvanını səssizcəə ignor etməsin.
- `set_gro` tələbi qəbul edir, birləşdirməni icra etmir; `gso_max_seg` 1 qaytarır; `udp_send_gso` hər segmenti müstəqil datagram kimi partiya çağırışa ötürür.

### Unix domen soketləri

`uds` xüsusiyyətinin açıq olması tələb olunur.

- `MacDriver` `UdsDriver`-i reallaşdırır, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown` təqdim edir.
- Yol boş olmayan fayl sistemi yolu olmalıdır: ilk baytı NUL olan abstrakt adlar rədd olunur, daxili NUL və yol (son NUL daxil) `sun_path` uzunluğuna sığmazsada da xəta verilir; kodlama zamanı `sun_len` yazılır, uzunluq ünvan ailəsini, yolu və son NUL-u qapatmalıdır.
- `uds_bind` `EADDRINUSE` ilə üzləşdikdə əvvəlcə datagram probası ilə həmin yola qoşulur: yalnız hələ də soket faylı olan və `ECONNREFUSED` qaytaran köhnə qıslar silinib yenidən cəh olunur; aktiv dinləyici, adi fayl, qovluq və simvolik linklər olduğu kimi qalır.

### Qəzet sarğısının təxirə salınmış azadı

- Kataloq qəzetləri və qoşma qəzetlərinin sarğısı dövr durumu borj götürülmüş zaman azad olunduqda slot və deskriptor işci-yerli təxirə salınmış növbəyə ötürülür, növbəti `submit_wait` bağlayır; deskriptor `EV_DELETE` tamamlanana qədər açıq qalır, eyni deskript simvolu ilə yeni qəzetin silinməsini önlayır.
- Soket azad növbəsi boş olduqda zəif referans endirmə və sahib müqayisəsi atlanır, boş turlar bu xərcləri ödəmir.

### Fayl əməliyyatları və disk havuzu

`fs` xüsusiyyətinin açıq olması tələb olunur.

- `MacFile` `raw_fd`, `AsRawFd` və `Debug` təqdim edir. Deskriptor `Rc<OwnedFd>` kimi saxlanılır, getməkdə olan əməliyyatlar öz klonlarını daşıyırlar; future ləğv olunduqdan və əl atıldıqdan sonra son sahibi tərəfindən bağlanır.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` tərəfindən ehtiyacda başlanır. `submit` `FsFuture` qaytarır, `submit_batch` giriş ardıcıllığı ilə düzülmüş `Vec<FsFuture<R>>` qaytarır, nəticələri `(FsOutcome, R)` formadadır; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` və `worker_qos` müşahidə üçün istifadə olunur.
- `FsOp` `nop`, `callback` və çağırıcıdan deskriptor və buferin canlılığını təmin etməsini tələb edən təhlükəsiz olmayan konstruktorlar `read_at`, `write_at` təqdim edir. Future əvvəlcədən atılanda halqa yerinin ləğv işarəsi ilə qısqırılır, tərk edilən yük yerdə qalır, nüvə xətti hadisələri boşaltma zamanı sərbəst buraxır.
- Nüvə və işçi xətlər arasında iki 256 yerdə tək-istehsalçı tək-müştəri halqası var, hər indeks 128 bayt keş sətirini tutur; işçi xətt yuxuya keçməzdən əvvəl və nüvə xətt zili döydəməzdən əvvəl `SeqCst` baryeri icra olunur, ARM64-da yaddaş və oxuma yenidən təşkilatlandırmasından oyanmanın itkisini qarşılamaq üçün. İşçi xətt əməliyyat panic-ini tutub xəta tamamını yayır, halqa yerinin daimi itkinin qarşısını alır.
- `MacDriver` `FsDriver` interfeysini reallaşdırır: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, təkrarlanan `file_drop`, həmçinin `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-də `O_DIRECT` yoxdur, `Cap::direct_io` həqiqətdir, açılanda `F_NOCACHE` ilə həmin deskriptorun birləşmiş buffer kəşfi bağlanır, bu təklifin rədd edilməsi açılmaya uğursuzluq gətirir; `no_cache` yalnız cəhd göstərərək kəşfi bağlayır. Adi oxuma/yazma müvafiq olaraq `pread` və `pwrite` ilə işci işçiyə ötürülür, tək dəfə uzunluğu `i32::MAX`-dan artıq olmaz; `O_APPEND`-li sarğılar `write` istifadə edir, çünki XNU `pwrite`-də əlavə semanticsini atır.
- `file_sync`-in `SyncMode::Data` və `SyncMode::Barrier` modları `F_BARRIERFSYNC` istifadə edir, `SyncMode::Full` `F_FULLFSYNC` istifadə edir; məzmun uyğun əmri dəstəkləmədiyi zaman `fsync`-ə geri dönülür. `fs_sync_dir` qovluğu `O_DIRECTORY` ilə açıb `F_FULLFSYNC` icra edir.
- `file_alloc` əvvəlcə `[off, off + len)` intervalını `io_align` ilə xaricə yuvarlaqlayır, sonra `F_PREALLOCATE` və `F_PEOFPOSMODE` ilə hədəf sonuna qədər ehtiyat yer ayrır, əvvəl ardıcülliyi tələb edir, uğursuz olduqda ardıcüllüyü götürərək yenidən cəhd edir; yuvarlaqlama `i64::MAX`-ı keçirsə orijinal interval saxlanaraq diapazon yoxlamasına tərk edilir, artıq həddi keçən tələblər qeyri-dəqiq giriş qaytarır, geriyə sarılma baş vermir.
- `F_NOCACHE` ilə açılmış deskriptorlar birləşmiş kəşfdən keçmir, oxuma/yazma buferləri və fayl intervalı `io_align` sərhədlərinə düşməlidir; bufer tərəfi `hio_buf::AlignedBuf` tərəfindən təmin edilir, `file_advise` isə `F_RDAHEAD` ilə ardıcıl öncə-oxuma aç/bağlayır, `Advise::DontNeed` birbaşa qaytarır.

### macOS-dan başqa kross-quruluş

macOS hədəfi olmayan build-də drivər, şəbəkə və fayl modulları kompilir olunmur, `platform` modulu da mövcud deyil, crate yalnız boş kök modulu saxlayır. Üst iş sahəsi buna görə Linux, Windows və s. mühitlərdə cross-platform kompilasiya yoxlanışını tamamlaya bilir.
