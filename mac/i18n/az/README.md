[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio işləmə vaxtı macOS arxa planı, `kqueue`-in `kevent64` interfeysi əsasında birbaşa həyata keçirilmiş; tək nüvəli icra dövrünə topologiya və xidmət keyfiyyəti idarəetməsi, çərnişallar arası oyanma, soket hazırlıq keşi, TCP, UDP, Unix domen soketləri və lazımlıqda başlanan fayl hovuzu təmin edən.

macOS-da `eventfd` yoxdur, soketlər üzərindən asinxron göndəriş başlatmaq da mümkün deyil. `hio_mac` dövrü tək `kqueue` deskriptoru ilə daşıyır; göndəriş, yığma və oyanma hamısı eyni yola toplanır; adi fayllar `kqueue` tərəfindən idarə oluna bilmədiyi üçün lazımlıqda başlanan fayl hovuzu çərnişalına təhvil verilir.

## Əsas xüsusiyyətlər

- Tək deskriptor hadisə dövrü: göndəriş, yığma və oyanma bir `kqueue`-dan ortaq istifadə edir; dəyişikliklər 128-dən bir partiya ilə nüvəyə ötürülür və `EV_ERROR` cavabı oxunur, hadisə partiyası limiti də 128-dir.
- Kənar tetikləməli hazırlıq: ilk qəbul zamanı `EVFILT_READ` və `EVFILT_WRITE` (`EV_CLEAR`) müvəqqəti saxlanılır, növbəti `submit_wait` turunda qrupla qeydiyyat göndərişi edilir, sabit rejimdə oxuma/yazma daha dəyişiklik göndərmir; hər soket birbaşa `Rc<SockReady>` tək nüvə keşinə qoşulur, isti yol kilitəsizdir.
- Xətlərarası oyanma: `MacWake` ortaq ayıq işarəsini və qeydiyyatdan keçmiş `EVFILT_USER`-i saxlayır; hədəf dövr işləyən zaman yalnız işarə dəyişdirilir, hədəf yuxuda və ya yuxuya keçmə ərəfəsində olduqda `NOTE_TRIGGER` ilə nüvəyə daxil edilir.
- Xidmət keyfiyyəti yerləşdirməsi: `MacTopo` `hw.perflevel*` parametri vasitəsilə performans və səmərəli çitləri müəyyənləşdirir, yerləşdirmə zamanı `pthread` xidmət keyfiyyəti sinfini qurur və Mach keş affinite ipucu əlavə edir.
- İstifa edilə bilən disk hovuzu: `FsPool` ilk fayl əməliyyatında başlanılır, işçi çərnişal `QOS_CLASS_USER_INITIATED` səviyyəsi ilə performans nüvəsində yerləşir, sinxron partlayışlarda kütlələr arası oyanma gecikməsini ödəməkdən qaçınılır; nüvə və işçi çərnişal ikisi 128 bayt həlüzümlü tək istehsalçı–tək istehlakçı halqası ilə əlaqə saxlayır, halqa yuvası tək keş sətirinə məhdudlaşdırılır (`FsOp` ≤ 48 bayt, `SubJob` və `DoneJob` ≤ 64 bayt), boş `OpenPath` və `IovSet` qutuları hovuza qaytarılıb yenidən istifadə olunur.
- Sinxron dağıdıcı: `MacFile` və `MacSock`-un `Drop`u birbaşa standart `file_drop` / `sock_drop` vasitəsilə çağıran çərnişalda deskriptoru və hazırlıq qeydiyyatını sərbəst buraxır, tapşırıq təyin etmir, dövrün işləməsindən asılı da deyil.
- Perpendikulyar xüsusiyyət dilimləri: `net`, `tcp`, `udp`, `uds`, `fs` hər biri öz qapısı ilə idarə olunur, tələb üzrə uyğun primitivlər daxil edilir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Birgə aktivləşdirilən | Yeni qabiliyyətlər                                                                                   |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Default boş xüsusiyyət | Yox | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Yox | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soket hazırlıq cədvəli |
| `tcp` | `net` | `TcpDriver` implementasiyası, `connectx` bağlantı qurma, vektor oxuma-yazma, `kevent64_s::data` göstərişinə əsasən idarə olunan paket qəbulu |
| `udp` | `net` | `UdpDriver` implementasiyası, 64 pakət partiyası ilə oxuma-yazma, ECN oxuma-yazma, bağlantılı soket məqsəd ünvanı yoxlaması |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` çoxlu desкрипtorun atomik ötürülməsi) |
| `fs` | Yox | `MacFile`, `FsOp`, `FsPool`, tam asinxron file dəsti və `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Yox | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/boru) və `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Yox | `ShmDriver` və `MacShm` (`shm_open` + `mmap`) |
| `proc` | Yox | `ProcSpawnDriver` (`posix_spawnp` ağ siyahısı irsiyyəti, `Suspend`/`Resume`/`Kill`) |
| `tty` | Yox | `TtyDriver` və `MacRawGuard` |
| `signal` | Yox | `SignalDriver` və `MacSignal` (`EVFILT_SIGNAL`) |

`fs` və `tcp` eyni anda açılanda, `MacDriver` əlavə olaraq `SendFileDriver`-ı reallaşdırır, Darwin `sendfile` vasitəsilə fayl intervalını soketə ötürür.

## Fayl quruluşu

- `src/lib.rs`: modul təşkili, xüsusiyyət qapıları və crate kökündə ictimai ixrac.
- `src/error.rs`: `MacError` və `io::Error`-a çevrilmə.
- `src/topo.rs`: `MacTopo` topologiya təhlili və xidmət keyfiyyəti yerləşdirməsi, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ortaq ayıq işarəsi və `EVFILT_USER` oyanma reallaşması `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` və `kevent64` hadisə dövrü.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soket ünvan kodlanması və hazırlıq gözləyişi.
- `src/tcp.rs`: `TcpDriver`, `connectx` ilə qoşulma, vektor göndəriş/qəbul, idarə olunan qəbul və `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` partiya işləməsi və pakət-pakət geri dönüş.
- `src/uds.rs`: `UdsDriver`, Unix domen ünvan kodlanması və köhnə yol bərpası.
- `src/fs_pool.rs`: `FsPool`, tək-istehsalçı tək-müştəri halqası, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` və `SendFileDriver`.
- `examples/wake_cancel.rs`: xətlərarası oyanma, köməkçi boşaltma, mühafizəli göndəriş və boş halda bərpaya nümunə.

## İstifadə və interfeys

Aşağıdakı tam işləmə nümunəsi `examples/wake_cancel.rs`-ə uyğundur:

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

### Əsas sürücü və xətlərarası oyanma

- `MacPlatform` `Platform`-i reallaşdırır, `probe_topo` `MacTopo` qaytarır, `new_driver` cari xəttə bağlanmış `Rc<MacDriver>` və xətlərarası ötürülə bilən `MacWake` yaradır. `MacDriver::new` eyni funksiyaya malikdir.
- `MacDriver` `IoDriver`-i reallaşdırır, `flush_submit`, `submit_wait`, `reclaim_idle` və `local_wake` təqdim edir. `submit_wait(None)` tamamlandığını, oyanmanı və ya siqnalı gözləyir; `Some(d)` gözləmə müddətini məhdudlaşdırır; `i32::MAX` saniyədən artıq timeout kəsilir.
- `MacDriver` əlavə olaraq `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` və `register_aux_drain` təqdim edir. `net` açılanda `ready_live_cnt`, `ready_seg_cnt`; `fs` açılanda `fs_pool_started` və `fs_pool` mövcuddur.
- `AuxDrain::drain` cari turda emal olunan qısa sayını qaytarır. `submit_wait` yuxuya keçməzdən əvvəl və qayıtdıqdan sonra qeydiyyatdan keçmiş mənbələri bir dəfədən boşaldır, buna görə nüvə xəttinin daxil etdiyi qıslar taymeri gözləmək məcburiyyətində deyil, digər xətlərin daxil etdiyi qıslar isə oyanma ilə birlikdə çatır.
- `MacWake` `RemoteWake`-i reallaşdırır, `wake` istənilən xəttədən çağırıla bilər. Əl qapandıqdan sonra çağırış boş əməliyyata çevrilir; hədəf dövr işləyərkən yalnız ortaq işarə qurulur, hədəf boş halda olduqda `EVFILT_USER` təyin olunur.

### Topologiya aşkarlanması və saat

- `MacTopo` `Topology`-i reallaşdırır, `hw.nperflevels` və `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` parametrlərini oxuyur; səviyyə sıfırı performans çiti kimi, digərləri səmərəli çit kimi işarələnir; bu ağac tapılmadıqda `hw.logicalcpu`, `hw.ncpu` və `hw.physicalcpu`-a geri dönülür.
- `pin_current` çit növünə görə `QOS_CLASS_USER_INTERACTIVE` və ya `QOS_CLASS_UTILITY` qurur və `thread_affinity_policy` ilə keş affinite etiketini yazır; `pin_verify` affinite siyasətini geri oxuyur, nüvə sorğunu dəstəkləmədiyi halda bu xəttin xidmət keyfiyyəti ipucusuna keçilir.
- `MacClock` `Clock`-u reallaşdırır, `now_ns` və `mono_now_ns` hər ikisi `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` oxuyur. Bu saat commpage tərəfindən təmin olunur, nümunə alma sistemi çağırışına düşmür və prosesin həyat dövrü ərzində monotona qalır.
- `platform` modulu yalnız macOS quruluşunda mövcuddur, `IS_NATIVE` həmişə doğrudur.

### Ümumi soketlər və buferlər

`net` xüsusiyyətinin açıq olması tələb olunur.

- `UnboundSock` hələ heç bir dövrə mənsub olmayan deskriptoru qapsayır, `AsRawFd` və `AsFd`-ni reallaşdırır; `domain`, `sock_type` vasitəsilə protokol ailəsi və növü baxıla bilər, çitlər arası qiymət üzrə köçürülə bilər.
- `MacSock` artıq dövr tərəfindən qəbul edilmiş soketdir, `raw_fd`, `domain`, `sock_type` və `AsRawFd` təqdim edir. Bu növ xətlərarası ötürülə bilməz, ləğv zamanı hazırlıq yerini qaytarır.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` və `mapped_byte_cnt` təqdim edir; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` təqdim edir və `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` və `SetLen`-i reallaşdırır.
- `MacDriver` `NetDriver`i həyata keçirir və `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` və standart `sock_drop` təmin edir. Yeni deskriptorlar birmənalı qeyri-blokləyici, `FD_CLOEXEC` və `SO_NOSIGPIPE` qəbul edilir, `SockCfg`-ə əsasla ünvan təkrar istifadəsi, `TCP_NODELAY`, oxuma/yazma buferləri və `IPV6_V6ONLY` tətbiq olunur.
- Ünvan kodlanması `sin_len` və ya `sin6_len`-a yazılır; dekodlama zamanı əvvəlcə uzunluğun ünvan ailəsini və uyğun variantı qapata biləcəyindən əmin olunur, sonra sahələr oxunur.

### TCP ötürməsi və fayl göndərişi

- `tcp` xüsusiyyəti açılanda, `MacDriver` `TcpDriver`-i reallaşdırır: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp_connect_with` əvvəlcə `connectx` çağırır və ilk paketi SYN-ə birləşdirib göndərir; nüvə bu çağırışı rədd etdikdə adi `connect` + göndərişə geri dönülür. Qeyri-sinxron qoşulma tamamlandıqda `SO_ERROR` ilə uğur və rədd ayrılır.
- Vektor göndəriş/qəbul `readv` və `writev` istifadə edir; 16-dan az `iovec` yığın üzə qoyulur, artdıqda staka köçürülür və `IOV_MAX` ilə məhdudlaşır. `tcp_send_zc`-ın Darwin-də sıfır-kopiyalama yolu yoxdur, `tcp_send` ilə eynidir.
- `tcp_recv_managed` hazırlıq hadisəsinin daşıdığı bayt göstərişini oxuyur, zəruri olduqda `FIONREAD` və bir `MSG_PEEK` ilə təsdiqləyir, sonra göstərişə görə minimal ölçülü havuz blokunu ixtira edir; göstəriş boş düşəndə havuz bloqu qaytarılır və yenidən yuxuya keçilir.
- `fs` və `tcp` eyni anda açılanda, `MacDriver::send_file_fd` və `SendFileDriver::send_file_raw` `sendfile` vasitəsilə fayl intervalını daşınır. Nüvə `EAGAIN` və ya siqnal fasiləsi olduqda artıq irəli sürülən bayt sayını da yazır, dövr buna görə ofseti irəli sürür; sıfır uzunluqda tələb çağırışdan əvvəl birbaşa qaytarılır.

### UDP partiya işləməsi və ECN

`udp` xüsusiyyətinin açıq olması tələb olunur.

- `MacDriver` `UdpDriver`-i reallaşdırır; sinxron konfiqurasiya (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), qeyri-sinxron tək pakət və partiya göndəriş/qəbulu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) və qeyri-bloklama sürət yolu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) daxildir.
- Tək partiya limiti 64 datagramdır. `recvmsg_x` və `sendmsg_x` ilk istifadə zamanı `dlsym(RTLD_DEFAULT, ...)` vasitəsilə təhlil olunur və proses üzrə keşləyir; simvol tapılmadıqda və ya `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` qaytarıldıqda pakət-pakət `recvmsg` və `sendmsg`-yə geri dönülür. Test quruluşunda `HIO_MAC_UDP_NO_MSG_X` qurulsa, geri dönüş yolu məcbur edilir.
- `MsghdrX` XNU-nun `struct msghdr_x` elanına uyğun qurulur; kompilyasiya dövrü assertləri ictimai `msghdr`-ın hər sahəsinin ofsetini və ümumi ölçü ilə hizalanmasını bu struktura sərt əlaqələndirir.
- Qəbuledici tərəf `IP_RECVTOS` və ya `IPV6_RECVTCLASS` vasitəsilə hər pakətin axın sinfini oxuyur, aşağı iki bit ECN kod nöqtəsi kimi götürülür; `set_tos_ecn` ayrı-ayrı `IP_TOS` və `IPV6_TCLASS`-a yazır.
- Qoşulmuş soket üçün partiya göndəriş əvvəlcə `getpeername` ilə tərəfdaşı oxuyur və pakət-pakət müqayisə edir; uyğunluq olmadıqda `EISCONN` bildirilir ki, `sendmsg_x` qoşulma sürət yolunda məqsəd ünvanını səssizcəə ignor etməsin.
- `set_gro` tələbi qəbul edir, birləşdirməni icra etmir; `gso_max_seg` 1 qaytarır; `udp_send_gso` hər segmenti müstəqil datagram kimi partiya çağırışa ötürür.

### Unix domen soketləri

`uds` xüsusiyyətinin açıq olması tələb olunur.

- `MacDriver` `UdsDriver`-i reallaşdırır, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown` təqdim edir.
- Yol boş olmayan fayl sistemi yolu olmalıdır: ilk baytı NUL olan abstrakt adlar rədd olunur, daxili NUL və yol (son NUL daxil) `sun_path` uzunluğuna sığmazsada da xəta verilir; kodlama zamanı `sun_len` yazılır, uzunluq ünvan ailəsini, yolu və son NUL-u qapatmalıdır.
- `uds_bind` `EADDRINUSE` ilə üzləşdikdə əvvəlcə datagram probası ilə həmin yola qoşulur: yalnız hələ də soket faylı olan və `ECONNREFUSED` qaytaran köhnə qıslar silinib yenidən cəh olunur; aktiv dinləyici, adi fayl, qovluq və simvolik linklər olduğu kimi qalır.

### Fayl əməliyyatları və disk havuzu

`fs` xüsusiyyətinin açıq olması tələb olunur.

- `MacFile` `raw_fd`, `AsRawFd` və `Debug` təqdim edir. Deskriptor `Rc<OwnedFd>` kimi saxlanılır, getməkdə olan əməliyyatlar öz klonlarını daşıyırlar; future ləğv olunduqdan və əl atıldıqdan sonra son sahibi tərəfindən bağlanır.
- `FsPool` `MacDriver::fs_pool` tərəfindən tələb üzrə başlanır. `submit` `FsFuture` qaytarır, `submit_batch` giriş ardıcıllığına uyğun düzülən `Vec<FsFuture<R>>` qaytarır, çıxışları `(FsOutcome, R)`-dir; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` və `worker_qos` müşahidə üçün xidmət edir.
- `FsOp` `nop`, `callback` və çağırıcıdan deskriptor və buferin canlılığını təmin etməsini tələb edən təhlükəsiz olmayan konstruktorlar `read_at`, `write_at` təqdim edir. Future əvvəlcədən atılanda halqa yerinin ləğv işarəsi ilə qısqırılır, tərk edilən yük yerdə qalır, nüvə xətti hadisələri boşaltma zamanı sərbəst buraxır.
- Nüvə və işçi xətlər arasında iki 256 yerdə tək-istehsalçı tək-müştəri halqası var, hər indeks 128 bayt keş sətirini tutur; işçi xətt yuxuya keçməzdən əvvəl və nüvə xətt zili döydəməzdən əvvəl `SeqCst` baryeri icra olunur, ARM64-da yaddaş və oxuma yenidən təşkilatlandırmasından oyanmanın itkisini qarşılamaq üçün. İşçi xətt əməliyyat panic-ini tutub xəta tamamını yayır, halqa yerinin daimi itkinin qarşısını alır.
- `MacDriver` `FsDriver`ı həyata keçirir: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, eləcə də `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-də `O_DIRECT` yoxdur, `direct_supported` doğru qaytarır; açma zamanı `F_NOCACHE` ilə həmin deskriptorun birləşmiş bufer keşini bağlayır, bu göstərişi rədd etmək açmanı uğursuz edər; `no_cache` yalnız keşi bağlamağa çalışır. Adi oxuma/yazma `pread` və `pwrite` ilə işçi xəttə tapşırılır, tək çağırış uzunluğu `i32::MAX`-ı keçməz; `O_APPEND`-li əl `write`-ə keçir, çünki XNU `pwrite`-də əlavəlama semantikasını atır.
- `file_sync`-in `SyncMode::Data` və `SyncMode::Barrier` modları `F_BARRIERFSYNC` istifadə edir, `SyncMode::Full` `F_FULLFSYNC` istifadə edir; məzmun uyğun əmri dəstəkləmədiyi zaman `fsync`-ə geri dönülür. `fs_sync_dir` qovluğu `O_DIRECTORY` ilə açıb `F_FULLFSYNC` icra edir.
- `file_alloc` `F_PREALLOCATE` və `F_PEOFPOSMODE` vasitəsilə hədəf sonuna qədər ehtiyat saxlayır, əvvəlcə kəsilməzlik tələb olunur, uğursuz olduqda kəsilməzlik ləğv olunub yenidən cəh olunur; `file_advise` `F_RDAHEAD` ilə ardıcıl ön-oxumayı açır, `Advise::DontNeed` birbaşa qaytarır.

### macOS-dan başqa kross-quruluş

macOS-dan başqa hədəflərdə sürücü, şəbəkə və fayl modulları kompilyasiya olunmur; yalnız `MacError` və `From<MacError> for io::Error` ixrac olunur, `platform` modulu da mövcud deyil. Üst çalışma məkanı beləliklə Linux, Windows və s. mühitlərdə platformalararası kompilyasiya və yoxlama apara bilər.
