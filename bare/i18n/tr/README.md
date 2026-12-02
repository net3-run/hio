# hio_bare

hio'nun çıplak metal ve unikernel arka ucudur. Kart seviyesi kodun sağladığı bir `BarePlatHook` ile işletim sistemi çağrılarının yerini alır: monoton saat, `sevl`/`wfe` kısa bekleme, `wfi` uzun uyku ve çekirler arası kesmeler, ayrıca iki blok cihazı ve ağ kartı için tamamlama halkaları. Hacim sayımı, bağlama izleme, ortak bellek, görev yalıtımı, konsol ve sinyaller gibi alan yetenekleri takılabilir alan kanca(ları) üzerinden bağlanır; böylece tüm cihazları aynı arayüze sıkıştırmak gerekmez.

Sürücü yalnızca `core` ve `alloc`'a bağımlıdır, `target_os = "none"` üzerinde doğrudan derlenebilir. Gönderim hâlâ döngü iş parçacığının elindedir: çalışma zamanı gönderim kuyruğundan betikleri alır ve cihazı programlar, cihaz tamamlandıktan sonra kancanın tamamlama halkasına `BareDoneItem` doldurur; kancanın kendisi yalnızca atamasız, bloklama kilidi olmayan kesinti tarafı işlemleri yapar. Alan kancaları sahip çekirdekte senkron olarak çalışır, kart seviyesindeki kilidi kısa süre tutabilir, ancak bloklama veya uyku yapmamalıdır.

## Temel Özellikler

- İki gönderim halkası ve iki tamamlama halkası: blok cihaz ve ağ istekleri ayrı kuyruklara alınır, kart seviyesindeki kod kuyruğa göre betikleri alır, kesinti tarafı yuva anahtarına göre tamamlamayı doldurur.
- Gerektiğinde büyüyen yuva tablosu: sürücü başlangıçta yuva ayırmaz; kapasite ilk yazmayla birlikte sayfaya göre `sq_cap` üst sınırına kadar büyür, yuva adresi betiğin tüm yaşam döngüsünde stabil kalır.
- Seri numarası yeniden kullanım koruması: yuva serbest bırakıldığında seri numarası artırılır; görev iptal edilmesinden sonra gelen geç tamamlama, seri numarası uyuşmadığı için eski tamamlama olarak sayılır ve yeniden kullanılan yuvaya isabet etmez.
- Kayıpsız uyandırma: uyandırma nesli ve tamamlanma sayacı tek bir `AtomicU64` içine sıkıştırılır; tek bir CAS ile bildirim sahiplenilip nesil ilerletilir; uyumadan önce aynı kritik bölgede doğrulanır; kısa beklemelerde `sevl`/`wfe`, uzun beklemelerde `wfi` artı çekirdekler arası kesme kullanılır.
- Ortogonal özellikler: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` birbirinden bağımsızdır; tümü varsayılan olarak kapalıdır, istenen herhangi bir kombinasyonla `aarch64-unknown-none` ve `x86_64-unknown-none` hedeflerine derlenebilir.
- Tak-çıkarılabilir alan kancaları: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` kancaları `BareDriver::set_*_hook` ile bağlanır; kanca eksikse ilgili yetenek `Unsupported` döner, `cap()` da bu yeteneği devre dışı bırakır.
- İşaretçi sahiplik doğrulaması: mount izleme ve sinyal izleme işaretçileri sahip kimliği taşır, başka bir sürücüye verilirse `InvalidInput` döner ve ilgisiz yuvalara yanlışlıkla işlem yapılmaz.
- Standart kütüphane bağımlılığı yoktur: sürücü iç hataları elle yazılmış bir `Display` uygulamasıyla gerçekleştirilir ve `hio_trait::IoError`'a dönüştürülür; cihazın orijinal durum kodu korunur. Alan kanca(ları) doğrudan `IoResult` döndürür; herkese açık arayüz iç hata enum'larını dışa vurmaz.

## Özellik geçitleri

| Özellik adı | Birlikte açılan | Eklenen yetenek |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Varsayılan boş | Yok | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` ve `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Yok | `ShmDriver`, `BareShmRegion`, `BareShmHook` ve hizalama sabitleri |
| `proc` | Yok | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` yalnızca geri dönüştürülebilir yuva tablosuna ihtiyaç duyan dilimlerde devreye alınır; `shm` ve `proc` tamamen alan kancaları tarafından karşılanır ve bu bağımlılığı içeri çekmez.

## Dosya Düzeni

| Dosya                    | İçerik                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modül dışa aktarımı ve halka arayüz.                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` ve taşınabilir `BareNullHook`.        |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, tanımlayıcı kuyrukları ve isteğe bağlı olarak büyüyen yuva tablosu. |
| `src/future.rs`          | Tamamlanma bekleme görevleri: durum, sabit uzunluklu sonuç, okuma tamponu ve yazma tamponu. |
| `src/error.rs`           | Dahili hata sınıflandırması ve tamamlama durumunun çözümü.          |
| `src/event_queue.rs`     | Mount, dizin ve konsol için ortak olay kuyruğu.                     |
| `src/op.rs`              | Betik işlem kodları, seçenek bitleri ve tamamlama bayrakları.       |
| `src/fs.rs`              | `FsDriver` uygulaması ve `BareFile`.                                |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` uygulaması: toplu dizin ve hacim bilgisi.        |
| `src/net.rs`             | `NetDriver` uygulaması, `BareSock`, `BareUnboundSock` ve `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` uygulaması, `BareDirWatch` ve dizin olay kuyruğu.    |
| `src/mount.rs`           | `MountWatchDriver` uygulaması, `BareMountWatch` ve sıcak tak-çıkar olay kuyruğu. |
| `src/shm.rs`             | `ShmDriver` uygulaması ve `BareShmRegion`.                          |
| `src/proc.rs`            | `ProcSpawnDriver` uygulaması ve çıkış durumu sorgulaması.          |
| `src/tty.rs`             | `TtyDriver` uygulaması, `BareRawGuard` ve konsol olay kuyruğu.     |
| `src/signal.rs`          | `SignalDriver` uygulaması, `BareSignal` ve kesinti bit deseni teslimi. |
| `tests/bare_sim.rs`      | Deterministik simülasyon: tamamlama enjeksiyonu, çekirler arası kesinti, zaman aşımı ve iptal. |
| `tests/bare_ext_sim.rs`  | Alan kancası simülasyonu: hacim envanteri, mount, paylaşılan sayfa, görev, konsol ve sinyal. |

## Kullanım ve Arayüz

Kart seviyesindeki kod önce kancayı uygular, ardından sürücüyü döngü iş parçacığına teslim eder:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Kart seviyesi kanca iskeleti: her yöntem karşılık gelen donanımı okur veya sürer.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Kart seviyesi zaman sayacı oku
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev tetikle
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Uyandırma seri numarasını yeniden doğrula, ardından wfi veya hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Çekirler arası kesinti tetikle
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Bekleyen blok tamamlamalarını out_li'ye taşı
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Bekleyen ağ tamamlamalarını out_li'ye taşı
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Döngü iş parçacığı önce bekleyen betikleri dışa aktarır, onlarla cihazı programlar, ardından tamamlama ya da çekirler arası uyandırma bekler.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] ile blok cihazı programla.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook`, `Arc<dyn BarePlatHook>` kabul eder; kart seviyesindeki kod aynı kancanın işaretçisini kesinti enjeksiyonu için tutabilir, döngü iş parçacığı ise `Rc<BareDriver>`'ı elinde tutmaya devam eder.

### Sürücü

- `new` / `new_on`: `DriverCfg`'ye göre sürücü ve uyandırma işaretçisi oluşturur; mantıksal işlemci sayısı varsayılan olarak sıfırdır.
- `with_shared_hook`: Paylaşılan kanca ile sürücü oluşturur, kart seviyesinde kesinti giriş noktasını tutmayı kolaylaştırır.
- `now_ns`: Kart seviyesindeki monoton saati okur, aynı zamanda `Clock`'u karşılar.
- `flush_submit`: Bekleyen betikleri alımlanabilir gönderim kuyruğuna taşır; `submit_all` sahte olduğunda her seferinde en fazla 32 adet taşınır.
- `drain_blk_submit_li` / `drain_net_submit_li`: Cihaz kategorisine göre betikleri çıkarır, yazılan adedi döner.
- `submit_wait`: Önce gönderir, ardından iki tamamlama halkasını boşaltır; tamamlama yoksa zaman aşımına göre kısa bekleme ya da `wfi`'ye geçer, çekirler arası kesintiyle uyandırılırsa sıfır döner.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: uçuştaki yuvaların, bayat tamamlanmaların, iptalden sonra tamamlanma tarafından serbest bırakılan yetimlerin, geçici tanımlayıcıların ve alınmayı bekleyen tanımlayıcıların sayıları.
- `local_wake`: Bu döngüye işaret eden `BareWake` döner.
- `BareQueue` blok aygıtı ve ağ gönderim kuyruklarını ayırt eder; `slot_leak_cnt` sürücü yıkılırken hâlâ iade edilmemiş yuvaları bildirir ve kart düzeyi testlerin sızıntıyı denetlemesini sağlar.

### Platform ve Topoloji

- `BarePlatform<H>`, `Platform`'u uygular: `probe_topo` tek çekirdekli `BareTopo` döner, `new_driver` kancayı `H::default()` ile oluşturur; çalışma zamanı parametresi gerektiren kartlar doğrudan `BareDriver::new_on` kullanır.
- `BareTopo::new` (`Default` ile birlikte) tek çekirdekli homojen performans topolojisi kurar, `with_cpu_li` kartın kendi işlemci tablosunu kabul eder; `pin_current` geçerli çekirdeği kaydeder, `pin_verify` kaydı doğrular.
- `BareWake`, `RemoteWake`'i uygular: `wake` uyandırma seri numarasını artırır ve çekirler arası kesinti tetikler, `wake_from_core` kaynak çekirdek sahip çekirdekse `sev` kullanır.

### Dosya Sistemi

`fs` etkinleştirildiğinde `FsDriver` uygulanır; işaretçi türü `BareFile`, `Cap::direct_io` doğrudur.

- Açma, okuma, yazma, senkronizasyon, uzunluk ayarlama, önceden ayırma, erişim önerisi ve kapatma blok gönderim kuyruğundan geçer; tamamlanana kadar tamponlar ve yollar görev tarafından tutulur.
- `file_stat` ve `fs_stat`, cihazın yazdığı `FileStat`'ı yuva sonuç tamponundan kopyalar; sonuç tamponu sabit 128 bayt.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ve `fs_sync_dir` yalnızca durumu doldurur.
- `fs_read_dir` `Unsupported` döner: dizin kayıtları değişken uzunluklu dosya adları taşır, sabit uzunluklu betik ABI bunu ifade edemez; kart kendi kayıt biçimini kullanmalıdır.

### Ağ

`net` etkinleştirildiğinde `NetDriver` uygulanır.

- `sock_open`, soket numarası atar ve ağ gönderim kuyruğuna kontrol betiği teslim eder; seçenek bitleri `op` modülünde tanımlıdır. `sock_adopt`, bağlanmamış işaretçiyi döngüye ait `BareSock`'e dönüştürür.
- `buf_pool_new`, `BareBufPool` döner; blok sayısı ve blok başına bayt sayısını kaydeder; blok sayısı ya da blok başına bayt sayısı sıfırsa reddedilir. `ManagedBuf`, `Vec<u8>`'tür.
- `sock_close`, ağ tamamlama halkasından geçer; tamamlanınca işaretçi iade edilir.

### İzleme

`watch` etkinleştirildiğinde `WatchDriver` uygulanır.

- `dir_watch_open`, yolu ve filtre bitlerini saklar, boş filtreyi reddeder; kart, döngü iş parçacığında dizin değişikliğine erişince `inject_dir_event` çağırır, sürücü olayı latch'ler ve ilgili görevi uyandırır.
- İzleme işaretçisi çöpe alındığında kendi olayları ve bekleyenleri temizlenir; açık bir `dir_watch_close` çağrısı olmasa bile arta kalmaz.
- `dir_watch_next`, bu izlemenin tüm olaylarını tek seferde alır; görev iptal edildiğinde yalnızca bekleyenler temizlenir, olay kalmaz.
- `dir_watch_close` idempottur; kapatıldıktan sonraki olaylar atılır, sonraki bekleme `Closed` döner.
- `proc_wait_exit` ve `raw_fd_wait` ağ tamamlanma halkasını kullanır ve sırasıyla çıkış durumunu ve hazır bayrağını çözer; ham tanımlayıcı izleme tutamacı `BareRawHandle`'dır. `proc` aynı anda etkinleştirilmiş ve kanca takılmışsa, `proc_wait_exit` önce `BareProcHook::wait_exit`'e sorar; kanca `Unsupported` döndürürse tamamlanma halkasına geri döner.

### Alan Kancaları

Alan kancaları sürücü içinde `&'static dyn` biçiminde saklanır ve `set_*_hook` ile takılır. Takılmamış kancalar ilgili çağrının `Unsupported` döndürmesine yol açar; `IoDriver::cap()` ilgili biti temizler; `CAP` sabiti hâlâ derleme zamanı özelliklerini yansıtır. `BareNullHook` platform kancalarının tamamen boş uygulamasıdır ve testlerde ve henüz donanıma bağlanmamış kart düzeyi başlatmalarda kullanılır.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ve `volume_info`, `FsBulkDirDriver`'ı destekler; `mount_list` mount izleme için başlangıç anlık görüntüsü sağlar. Dizin kayıtları kart seviyesi salt okunur hacim katmanınca doğrudan üretilir, blok betiği üzerinden gitmez.
- `MountWatchDriver` (`watch`): `mount_watch_open` ilk açılımda kanca ile anlık görüntü tohumlar; kart sıcak tak-çıkarmayı `inject_mount_event` ile bildirir, sürücü anlık görüntüyü günceller ve bekleyen görevi uyandırır. Tek bir izlemenin 8'den fazla olayı birikirse tek bir `Overflow`'a katlanır, çağıran `mount_list`'i yeniden okumalıdır. İşaretçi sahip kimliği taşır, başka sürücüye verilirse `InvalidInput` döner.
- `BareShmHook` (`shm`): `shm_alloc` ayrılmış fiziksel sayfa havuzundan doğrudan eşlenmiş taban adresini ve fiziksel tutamacı döndürür; sürücü hizalamayı ve uzunluğu doğrular, `BareShmRegion` yıkılırken `shm_free` aracılığıyla kotayı iade eder. Varsayılan hizalama 4 KiB'tir (`BARE_SHM_ALIGN`), `shm_create_aligned` 16 KiB'e kadar destekler (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` aktarılmış bölgeyi `shm_adopt` aracılığıyla devralır, varsayılan olarak `Unsupported` döndürür.
- `BareProcHook` (`proc`): `spawn`, pid ve standart akış boru işaretçileri döner, `signal` `ProcSignal` teslim eder, `wait_exit` `ProcExitStatus` bildirir; `proc_wait_status` çıkış durumu sorgulamasını açığa çıkarır.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` döndürür, `set_raw` geçişten önceki ham durumu döndürür; `BareRawGuard` yıkılırken bu durumu tam olarak geri yükler ve güvenle iç içe geçebilir. Kart, `inject_tty_event` ile tuş basımlarını, durdurma tuşunu veya pencere boyutu değişikliklerini bildirir; `tty_next_event` bekleyen görevleri uyandırır; tek olay üst sınırı `BARE_TTY_EVENT_MAX`'tir, olay türleri `BareTtyEvent` / `BareTtyEventKind`'tir.
- `BareSignalHook` (`signal`): Kesinti işleyicisi yalnızca atomik bit desenindeki ilgili biti ayarlar, `take_pending` döngü çekirdeğinde boşaltır; sürücü her sinyali onu isteyen izlemeye latch'ler ve görevi uyandırır, tekrarlayan sinyaller birleştirilir. `inject_signal`/`inject_signal_set` döngü iş parçacığının doğrudan teslim etmesi için kullanılır. İzleme işaretçileri de sahip doğrulaması yapar, dış işaretçi `InvalidInput` döner.

## Betik ABI

`BareSubmitItem`, `#[repr(C)]` 12 alanlı betiktir (`_pad` açık dolgu alanı dahil), `slot_key` sıfırsa yalnızca kontrol yapılır, tamamlama geri toplanmaz. `op` modülü stabil işlem kodlarını tanımlar:

- Dosya işlemleri 1–16, ağ işlemleri 32 ve 33, izleme işlemleri 48 ve 49.
- `flag`, açma seçeneklerini, senkronizasyon seviyesini, erişim önerisini veya hazır yönünü taşır; `handle` dosya, soket, izleme veya süreç işaretçisidir; `off` ile `arg0`, `arg1` ofset ve ek skalerleri taşır; `addr` ile `len` girdiyi, `out_addr` ile `out_len` sabit uzunluklu çıktını tanımlar.

`BareDoneItem`, `#[repr(C)]` 16 baytlık kayıttır: `slot_key` yuvaya geri işaret eder, `res` bayt sayısı, işaretçi ya da negatif durumdur, `flag` hazır veya çıkış bayrağıdır. Negatif durumlar `IoError`'a eşlenir, özgün kod korunur.

