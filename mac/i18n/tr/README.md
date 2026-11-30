[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

`hio` çalışma zamanının macOS arka ucu, doğrudan `kqueue`'in `kevent64` arayüzü üzerine kurulmuştur; tek çekirdekli yürütme döngüsüne topoloji ve hizmet kalitesi yönetimi, işler arası uyandırma, soket hazır durum önbelleği, TCP, UDP, Unix alan soketleri ve gerektiğinde başlatılan dosya havuzunu sağlar.

macOS'ta `eventfd` bulunmamaktadır ve soketlere asenkron gönderim yapılamaz. `hio_mac` döngüyü tek bir `kqueue` tanımlayıcısı üzerinden taşır; gönderim, hasat ve uyandırma tek bir yola toplanır; sıradan dosyalar `kqueue` ile sürülemediğinden gerektiğinde başlatılan dosya havuzu işlerine devredilir.

## Temel Özellikler

- Tek betikleyicili olay döngüsü: gönderim, hasat ve uyanma tek bir `kqueue` paylaşır; değişiklikler 128'erli partiler halinde çekirdeğe iletilir ve `EV_ERROR` yanıtı okunur, olay parti sınırı da 128'dir.
- Kenar tetikli hazır durum: İlk benimsenmede `EVFILT_READ` ve `EVFILT_WRITE` (`EV_CLEAR`) önbelleğe alınır, bir sonraki `submit_wait` turunda toplu halde kayıt gönderilir; kararlı durumda iletme-alma değişiklik gönderimi yapılmaz; her soket doğrudan `Rc<SockReady>` tek çekirdek önbelleğine bağlanır, kritik yol kilit içermez.
- İş parçacıkları arası uyanma: `MacWake`, paylaşılan uyanık bayrağını ve kayıtlı `EVFILT_USER`'ı tutar; hedef döngü çalışırken yalnızca bayrak değiştirilir, hedef uyku durumundayken veya uykuya geçerken yalnızca o zaman `NOTE_TRIGGER` ile çekirdeğe girilir.
- Kalite hizmet yerleşimi: `MacTopo`, `hw.perflevel*` alanlarından performans ve verimlilik çekirdeklerini ayrıştırır; yerleştirme sırasında `pthread` kalite hizmet sınıfını belirler ve Mach önbellek yakınlık ipucunu ekler.
- İsteğe bağlı disk havuzu: `FsPool` ilk dosya işleminde başlatılır; işçi işler `QOS_CLASS_USER_INITIATED` ile performans çekirdeklerinde kalır, senkron patlamalarda küme arası uyandırma gecikmesinin maliyetini ödemekten kaçınır; çekirdek ile işçi işler iki 128 bayt hizalı tek üretici tek tüketici halkası üzerinden iletişim kurar, halka slotları tek önbellek satırında sınırlıdır (`FsOp` ≤ 48 bayt, `SubJob` ve `DoneJob` ≤ 64 bayt), boşta bekleyen `OpenPath` ve `IovSet` kutuları havuza geri verilerek yeniden kullanılır.
- Senkron yıkım: `MacFile` ve `MacSock`'un `Drop`'u, varsayılan `file_drop` / `sock_drop` üzerinden çağrılan işte tanımlayıcıları ve hazır durum kayıtlarını doğrudan serbest bırakır; görev atamamaz, döngünün çalışmasına da bağımlılık duymaz.
- Dik açı özellik dilimleri: `net`, `tcp`, `udp`, `uds`, `fs` her biri bağımsız olarak etkinleştirilir, ilgili ilkeliler ihtiyaç halinde devreye alınır.

## Özellik Etkinleştirme

| Özellik Adı | Birlikte Etkinleştirilen | Yeni Yetenekler |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Varsayılan boş özellik | Yok | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | Yok | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、soket hazır tablosu |
| `tcp` | `net` | `TcpDriver` implementasyonu、`connectx` bağlantı kurma、vektörlü gönderme/alma、`kevent64_s::data` ile gösterilen yönetilen paket alma |
| `udp` | `net` | `UdpDriver` implementasyonu、64 paketlik toplu gönderme/alma、ECN gönderme/alma、bağlı soket hedef doğrulaması |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` çoklu tutamaç atomik iletimi） |
| `fs` | Yok | `MacFile`、`FsOp`、`FsPool`、tam asenkron dosya desteği ve `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch` | Yok | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/boru）ve `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Yok | `ShmDriver` ve `MacShm`（`shm_open` + `mmap`） |
| `proc` | Yok | `ProcSpawnDriver`（`posix_spawnp` beyaz liste mirası、`Suspend`/`Resume`/`Kill`） |
| `tty` | Yok | `TtyDriver` ve `MacRawGuard` |
| `signal` | Yok | `SignalDriver` ve `MacSignal`（`EVFILT_SIGNAL`） |

`fs` ve `tcp` birlikte etkinleştirildiğinde, `MacDriver` ek olarak `SendFileDriver` uygular ve Darwin `sendfile` üzerinden dosya aralıklarını sokete aktarır.

## Dosya Yapısı

- `src/lib.rs`: Modül organizasyonu, özellik etkinleştirme ve crate kökünde kamuya açık dışa aktarma.
- `src/error.rs`: `MacError` ve `io::Error`'a dönüşüm.
- `src/topo.rs`: `MacTopo` topoloji ayrıştırma ve kalite hizmet yerleşimi, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Paylaşılan uyanık bayrağı ve `EVFILT_USER` uyanma uygulaması `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ve `kevent64` olay döngüsü.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soket adres kodlama ve hazırlık bekleme.
- `src/tcp.rs`: `TcpDriver`, `connectx` bağlantı kurma, vektörlü alım-veriş, yönetilen paket alma ve `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` toplu işleme ve paket bazlı geri dönüş.
- `src/uds.rs`: `UdsDriver`, Unix alan adres kodlama ve eski yol geri dönüşü.
- `src/fs_pool.rs`: `FsPool`, tek üretici tek tüketici halkası, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ve `SendFileDriver`.
- `examples/wake_cancel.rs`: İş parçacıkları arası uyanma, yardımcı boşaltma, geçici gönderim ve atıl geri toplama gösterimi.

## Kullanım ve Arayüz

Aşağıdaki tam çalıştırılabilir örnek `examples/wake_cancel.rs` dosyasına karşılık gelir:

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

### Temel Sürücü ve İş Parçacıkları Arası Uyanma

- `MacPlatform`, `Platform`'u uygular; `probe_topo`, `MacTopo` döndürür; `new_driver`, mevcut iş parçacığına bağlı `Rc<MacDriver>` ve iş parçacıkları arasında aktarılabilir `MacWake` oluşturur. `MacDriver::new` eşdeğer olarak kullanılabilir.
- `MacDriver`, `IoDriver`'ı uygular; `flush_submit`, `submit_wait`, `reclaim_idle` ve `local_wake` sağlar. `submit_wait(None)` tamamlanma, uyanma veya sinyal bekler; `Some(d)` bekleme süresini sınırlar; `i32::MAX` saniyeyi aşan zaman aşımı kırpılır.
- `MacDriver` ayrıca `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ve `register_aux_drain` sunar. `net` etkinleştirildiğinde `ready_live_cnt` ve `ready_seg_cnt` sağlanır; `fs` etkinleştirildiğinde `fs_pool_started` ve `fs_pool` sağlanır.
- `AuxDrain::drain`, bu turda işlenen girdi sayısını döndürür. `submit_wait`, uyku öncesi ve dönüş sonrası kayıtlı kaynakları birer kez boşaltır; bu sayede çekirdek iş parçacığının gönderdiği girdiler zamanlayıcı beklemez, diğer iş parçacıklarının gönderdiği girdiler uyanma ile birlikte ulaşır.
- `MacWake`, `RemoteWake`'u uygular; `wake`, herhangi bir iş parçacığında çağrılabilir. İşaretçi kapatıldıktan sonra çağrı no-op'a dönüşür; hedef döngü çalışırken yalnızca paylaşılan bayrak ayarlanır, hedef atıl durumdayken `EVFILT_USER` tetiklenir.

### Topoloji Keşfi ve Saat

- `MacTopo`, `Topology`'yi uygular; `hw.nperflevels` ile `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` okunur, seviye sıfır çekirdekleri performans çekirdeği, kalanları verimlilik çekirdeği olarak işaretlenir; bu ağaç yoksa `hw.logicalcpu`, `hw.ncpu` ve `hw.physicalcpu` değerlerine geri dönülür.
- `pin_current`, çekirdek tipine göre `QOS_CLASS_USER_INTERACTIVE` veya `QOS_CLASS_UTILITY` ayarlar ve `thread_affinity_policy` ile önbellek yakınlık etiketini yazar; `pin_verify`, yakınlık politikasını geri okur, çekirdek sorgulamayı desteklemiyorsa kendi iş parçacığının kalite hizmet ipucunu kullanır.
- `MacClock`, `Clock`'u uygular; `now_ns` ve `mono_now_ns` ikisi de `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` okur. Bu saat commpage tarafından sağlanır, örneklem alma sistem çağrısına girmez ve süreç yaşam döngüsü boyunca monoton kalır.
- `platform` modülü yalnızca macOS derlemelerinde bulunur; `IS_NATIVE` her zaman doğrudur.

### Genel Soketler ve Tamponlar

`net` özelliğinin etkinleştirilmesi gerekir.

- `UnboundSock`, henüz bir döngüye atanmamış betikleyicileri kapsar; `AsRawFd` ve `AsFd` uygular, `domain` ve `sock_type` ile protokol ailesi ve türü görüntülenebilir ve çekirdekler arasında değer bazında taşınır.
- `MacSock`, döngü tarafından sahiplenilmiş bir sokettir; `raw_fd`, `domain`, `sock_type` ve `AsRawFd` sağlar. Bu tür iş parçacıkları arasında aktarılamaz; bozulurken hazırlık yuvası iade edilir.
- `MacBufPool`: `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ve `mapped_byte_cnt` sağlar; `MacManagedBuf`: `len`, `cap`, `is_empty`, `class`, `as_slice` sağlar ve `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ile `SetLen` uygular.
- `MacDriver` `NetDriver`'ı uygular; `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ve varsayılan `sock_drop` sağlar. Yeni tanımlayıcılar birleşik olarak blok dışı, `FD_CLOEXEC` ve `SO_NOSIGPIPE` olarak ayarlanır; `SockCfg`'ye göre adres yeniden kullanımı, `TCP_NODELAY`, iletme-alma tamponları ve `IPV6_V6ONLY` uygulanır.
- Adres kodlamada `sin_len` veya `sin6_len` yazılır; kod çözmede önce uzunluğun adres ailesini ve ilgili varyantı kapsaması için yeterli olup olmadığı doğrulanır, sonra alanlar okunur.

### TCP Aktarımı ve Dosya Gönderimi

- `tcp` özelliği etkinleştirildiğinde, `MacDriver` `TcpDriver`'ı uygular: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown`.
- `tcp_connect_with`, önce `connectx` çağırır ve ilk paketi SYN ile birlikte gönderir; çekirdek bu çağrıyı reddederse sıradan `connect` + gönderime geri dönülür. Asenkron bağlantı tamamlanınca `SO_ERROR` ile başarı ve ret ayrıştırılır.
- Vektörlü alım-veriş `readv` ve `writev` kullanır; 16'dan az `iovec` yığında, aşanlar yığana taşınır ve `IOV_MAX` sınırıyla kısıtlanır. `tcp_send_zc` Darwin'de sıfır kopya yoluna sahip değildir, `tcp_send` ile aynıdır.
- `tcp_recv_managed`, hazırlık olayının taşıdığı bayt ipucunu okur, gerekirse `FIONREAD` ve tek bir `MSG_PEEK` ile doğrular, ardından ipucuna göre en küçük boyutlu havuz bloğunu ödünç alır; ipucu tutmazsa havuz bloğu iade edilir ve yeniden uyku başlar.
- `fs` ve `tcp` birlikte etkinleştirildiğinde, `MacDriver::send_file_fd` ve `SendFileDriver::send_file_raw` dosya aralıklarını taşımak için `sendfile` kullanır. Çekirdek `EAGAIN` veya sinyal kesilmesinde bile ilerletilen bayt sayısını yazar; döngü buna göre ofseti ilerletir; sıfır uzunluklu istek, çağrıdan önce doğrudan döner.

### UDP Toplu İşleme ve ECN

`udp` özelliğinin etkinleştirilmesi gerekir.

- `MacDriver`, `UdpDriver`'ı uygular; eşzamanlı yapılandırma (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asenkron tek paket ve toplu alım-veriş (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ve bloklayan olmayan hızlı yol (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) içerir.
- Tek parti sınırı 64 datagramdır. `recvmsg_x` ve `sendmsg_x`, `dlsym(RTLD_DEFAULT, ...)` ile ilk kullanımda ayrıştırılır ve süreç bazında önbelleğe alınır; simge eksikse veya `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` dönerse paket bazlı olarak `recvmsg` ve `sendmsg`'ya geri dönülür. Hata ayıklama derlemesinde `HIO_MAC_UDP_NO_MSG_X` ayarlanarak geri dönüş yolu zorlanabilir.
- `MsghdrX`, XNU'nun `struct msghdr_x`'ine göre beyan edilir; derleme zamanı ileri sürmeleri, halka açık `msghdr`'ın her alanının ofsetini ve tüm yapının boyutunu ile hizalamasını bu yapıya sabitler.
- Alıcı taraf, `IP_RECVTOS` veya `IPV6_RECVTCLASS` ile pakete özgü trafik sınıfını okur ve alt iki biti ECN kod noktası olarak alır; `set_tos_ecn` sırasıyla `IP_TOS` ve `IPV6_TCLASS`'a yazar.
- Bağlı soketlerdeki toplu gönderimde önce `getpeername` ile karşı taraf okunur ve paket bazlı karşılaştırılır; eşleşmezse `EISCONN` raporlanır, böylece `sendmsg_x`'ın bağlı hızlı yolda hedef adresi sessizce görmezden gelmesi önlenir.
- `set_gro` isteği kabul eder ama birleştirme yapmaz; `gso_max_seg` 1 döndürür; `udp_send_gso`, her segmenti bağımsız datagram olarak toplu çağrıya iletir.

### Unix Alan Soketleri

`uds` özelliğinin etkinleştirilmesi gerekir.

- `MacDriver`, `UdsDriver`'ı uygular; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown` sağlar.
- Yol, boş olmayan bir dosya sistemi yolu olmalıdır: ilk baytı NUL olan soyut adlar reddedilir; iç NUL ile yol ve sondaki NUL'u `sun_path` uzunluğuna sığdıramama da hata verir; kodlamada `sun_len` yazılır, uzunluk adres ailesini, yolu ve sondaki NUL'u kapsar.
- `uds_bind`, `EADDRINUSE` karşılaştığında önce datagram sondasıyla bu yola bağlanır: yalnızca hâlâ soket dosyası olan ve `ECONNREFUSED` dönen eski girdiler silinir ve yeniden denenir; aktif dinleyiciler, sıradan dosyalar, dizinler ve simgesel bağlantılar olduğu gibi kalır.

### Dosya İşlemleri ve Disk Havuzu

`fs` özelliğinin etkinleştirilmesi gerekir.

- `MacFile`, `raw_fd`, `AsRawFd` ve `Debug` sağlar. Betikleyici `Rc<OwnedFd>` olarak saklanır; yolda olan işlemler kendi klonlarını tutar, future iptal edilip işaretçi atılsa bile son sahip tarafından kapatılır.
- `FsPool`, `MacDriver::fs_pool` tarafından ihtiyaç halinde başlatılır. `submit`, `FsFuture` döndürür; `submit_batch`, girdi sırasına göre sıralanmış `Vec<FsFuture<R>>` döndürür, çıktıları `(FsOutcome, R)`'dır; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ve `worker_qos` gözlem için kullanılır.
- `FsOp`, `nop` ve `callback` ile betikleyicinin ve tamponun canlılığını çağrıcının garantilemesini gerektiren güvensiz kurucular `read_at` ve `write_at` sağlar. Future erken atılırsa halka yuvası iptal bayrağına göre kısa devre yapılır; terk edilen yük yuva yanında konaklar, çekirdek iş parçacığı tamamlanma olaylarını boşaltırken serbest bırakır.
- Çekirdek ile iş iş parçacıkları arasında iki adet 256 yuvalı tek üretici tek tüketici halkası vardır; iki indeks, her biri 128 baytlık bir önbellek satırını işgal eder. İş iş parçacıkları uykuya girmeden önce ve çekirdek iş parçacığı zili çalmadan önce `SeqCst` bariyeri çalıştırılır, böylece ARM64'te saklama-yükleme yeniden sıralamasından kaynaklanan uyanma kaybı önlenir. İş iş parçacıkları işlem paniklerini yakalar ve hata tamamlamasını yayınlar, böylece halka yuvası kalıcı olarak kaybolmaz.
- `MacDriver` `FsDriver`'ı uygular: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop`; ayrıca `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin'de `O_DIRECT` yoktur; `direct_supported` doğru döndürür, açılışta `F_NOCACHE` ile betikleyicinin birleşik tampon önbelleği kapatılır, bu ipucunun reddedilmesi açmayı başarısız yapar; `no_cache` yalnızca en iyi çabayla önbelleği kapatır. Sıradan okuma-yazma sırasıyla `pread` ve `pwrite` ile iş iş parçacıklarına devredilir, tek seferde uzunluk `i32::MAX`'i aşmaz; `O_APPEND`'li işaretçiler için `write` kullanılır, çünkü XNU `pwrite` üzerinde ekleme semantiğini atar.
- `file_sync`'da `SyncMode::Data` ve `SyncMode::Barrier` `F_BARRIERFSYNC` kullanır, `SyncMode::Full` `F_FULLFSYNC` kullanır; destek hacmi ilgili komutu desteklemiyorsa `fsync`'e geri dönülür. `fs_sync_dir`, dizini `O_DIRECTORY` ile açıp `F_FULLFSYNC` çalıştırır.
- `file_alloc`, `F_PREALLOCATE` ve `F_PEOFPOSMODE` ile hedef sonuna kadar ayırtır; önce süreklilik ister, başarısız olursa sürekliliği bırakıp yeniden dener. `file_advise`, `F_RDAHEAD` ile ardışık ön okumayı açar; `Advise::DontNeed` doğrudan döner.

### macOS Dışı Çapraz Derleme

macOS dışı hedeflerde sürücü, ağ ve dosya modülleri derlenmez; yalnızca `MacError` ve `From<MacError> for io::Error` dışa aktarılır, `platform` modülü de bulunmaz. Üst katman çalışma alanı bu sayede Linux, Windows vb. ortamlarda platformlar arası derleme ve denetim yapabilir.
