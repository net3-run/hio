# hio_bare

hio-nun sətah metal və unikernel arxa ucu. O, plaka səviyyəli kodun təqdim etdiyi bir `BarePlatHook` bloku ilə əməliyyat sistemi çağırışlarını əvəz edir: monoton saat, `sevl`/`wfe` qısa gözləmə, `wfi` uzun uyku və nüvələrarası fasilələr, eləcə də blok cihazları və şəbəkə kartları üçün iki tamamlanma halqası. Həcm siyahılandırması, montaj müşahidəsi, ortaq yaddaş, tapşırıq təcridi, konsol və siqnal kimi sahə qabiliyyətləri qoşulma sahə xüccətləri vasitəsilə qoşulur; bütün cihazları eyni interfeysə sıxmaq tələb olunmur.

Draqver yalnız `core` və `alloc`-dan asılıdır və `target_os = "none"` üzərində birbaşa kompilasiya oluna bilər. Göndərişlər hələ də dairəvi iş parçasının nəzarətində qalır: işləmə zamanı göndəriş növbəsindən təsvirciləri götürür və cihazı proqramlaşdırır, cihaz tamamlandıqda çəngəlinin tamamlanma halqasına `BareDoneItem` yerləşdirir, çəngəl isə yalnız allocsız, bloklu qüfəsiz fasilə tərəfi əməliyyatlarını yerinə yetirir. Sahə çəngəlləri sahibi nüvədə sinxron işləyir, lövhə səviyyəli qüfəni qısa müddətə saxlaya bilər, amma bloklaya və yuxuya getmək olmaz.

## Əsas xüsusiyyətlər

- İki göndəriş halqası və iki tamamlanma halqası: blok cihaz və şəbəkə istəkləri ayrı növbələşdirilir, lövhə səviyyəli kod növbədən təsvirciləri götürür, fasilə tərəfi slot açarı ilə tamamlanmanı qaytarır.
- Tələb üzrə böyüyən slot cədvəli: draqverin başlanması zamanı slotlar əvvəlcədən ehtiyat olunmur, tutum ilk yazı zamanı səhifə üzrə `sq_cap` limitinə qədər böyüyür, slot ünvanı bütün təsvirci həyat dövrü müddətində sabit qalır.
- Nəsil nömrəsi yenidən istifadədən qorunur: slot sərbəst buraxıldıqda nəsil nömrəsi artırılır, tapşırıq ləğv edildikdə gecikmiş tamamlanma nəsil nömrəsinin uyğun olmaması səbəbindən köhnə tamamlanma kimi sayılır, yenidən istifadə olunan slotda təsbit olunmur.
- Sıfır itki ilə oyatma: yuxudan əvvəl eyni kritik sahədə oyadma nəsil nömrəsi ilə tamamlanma sayını yoxlayır, qısa gözləmə üçün `sevl`/`wfe`, uzun gözləmə üçün `wfi` əlavə nüvələr arası fasilə istifadə olunur.
- Perpendikulyar xüsusiyyətlər: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` hər biri müstəqildir; hamısı standart olaraq bağlıdır, istənilən kombinasiya `aarch64-unknown-none` və `x86_64-unknown-none` üçün kompilasiya olun bilər.
- Qoşula bilən sahə çəngəlləri: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` `BareDriver::set_*_hook` (və ya `with_*_hook`) vasitəsilə qoşulur; çəngəl olmayan zaman uyğun qabiliyyət `Unsupported` qaytarır, `cap()` da həmin qabiliyyəti söndürür.
- Mənəvənə münasibət yoxlaması: montaj dinləməsi və siqnal dinləməsi mənəvənləri sahibi kimlik daşıyır, başqa draqverə verildikdə `InvalidInput` qaytarır, qeyri-münasib slotlara təsadüfən təsir etmir.
- Standart kitabxanadan asılılıq yoxdur: sürücünün daxili xətaları əl ilə yazılmış `Display`-i həyata keçirir və `hio_trait::IoError`-ə çevrilir, cihazın ilkin status kodu qorunur; sahə xüccətləri birbaşa `IoResult` qaytarır, ictimai interfeys daxili xəta enumunu kəşf etmir.

## Fayl quruluşu

| Fayl                     | Məzmun                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modül exportları və ictimai interfeys.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` və portativ `BareNullHook`.           |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` və slot cədvəli.        |
| `src/future.rs`          | Tamamlanmanı gözləyən əməliyyat tapşırığı: vəziyyət, sabit uzunluqlu nəticə, oxuma buferi və yazma buferi.                 |
| `src/error.rs`           | Daxili xəta təsnifatı və tamamlanma vəziyyətinin dekodu.                                         |
| `src/event_queue.rs`     | Montaj, qovluq və konsol üçün ortaq hadisə növbəsi.                                   |
| `src/op.rs`              | Təsvirci əməl kodları, seçim bitləri və tamamlanma bayraqları.                                   |
| `src/fs.rs`              | `FsDriver` həyata keçirməsi və `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` həyata keçirməsi: toplu qovluq və yığır məlumatları.                           |
| `src/net.rs`             | `NetDriver` həyata keçirməsi, `BareSock`, `BareUnboundSock` və `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` həyata keçirməsi, `BareDirWatch` və qovluq hadisə növbəsi.                  |
| `src/mount.rs`           | `MountWatchDriver` həyata keçirməsi, `BareMountWatch` və istilik qoşma hadisə növbəsi.         |
| `src/shm.rs`             | `ShmDriver` həyata keçirməsi və `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` həyata keçirməsi və çıqqıq vəziyyəti sorğusu.                               |
| `src/tty.rs`             | `TtyDriver` həyata keçirməsi, `BareRawGuard` və konsol hadisə növbəsi.                  |
| `src/signal.rs`          | `SignalDriver` həyata keçirməsi, `BareSignal` və fasilə bit xəritəsi çatdırılması.                   |
| `tests/bare_sim.rs`      | Dəqiqləşdirilmiş simulasiya: tamamlanma daxiletməsi, nüvələr arası fasilələr, vaxt limiti və ləğv.                         |
| `tests/bare_ext_sim.rs`  | Sahə çəngəl simulyasiyası: yığır siyahılaması, montaj, ortaq səhifələr, tapşırıqlar, konsol və siqnallar.             |

## İstifadə və interfeys

Lövhə səviyyəli kod əvvəlcə çəngəli həyata keçirir, sonra draqveri dairəvi iş parçasına verir:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Lövhə çəngəli skeleti: hər metod uyğun aparatı oxuyur və idarə edir.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lövhə sayğacını oxu
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev tetiklə
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Oyadma nəsil nömrəsini yenidən yoxla, sonra wfi və ya hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Nüvələr arası fasiləni tetiklə
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gözləyən blok tamamlanmalarını out_li-ya köçür
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gözləyən şəbəkə tamamlanmalarını out_li-ya köçür
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Dairəvi iş parçası əvvəlcə müvəqqəti təsvirciləri buraxır, onlarla cihazı proqramlaşdırır, sonra tamamlanmanı və ya nüvələr arası oyadmanı gözləyir.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] ilə blok cihazı proqramlaşdır.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` qəbul edir, lövhə səviyyəli kod eyni çəngəlinin fasilə daxiletməsi üçün əlini saxlaya bilər, dairəvi iş parçası isə `Rc<BareDriver>`-i saxlamaya davam edir.

### Draqver

- `new` / `new_on`: `DriverCfg` əsasında draqver və oyadma əlini yaradır, mənfi prosessor standart olaraq sıfırdır.
- `with_shared_hook`: Ortak çəngəllə draqver yaradır, lövhə tərəfinin fasilə giriş nöqtəsini saxlaması üçün rahatlıq təmin edir.
- `now_ns`: Lövhə monoton saatını oxuyur, eyni zamanda `Clock`-u ödəyir.
- `flush_submit`: Müvəqqəti təsvirciləri götürülə bilən göndəriş növbəsinə köçürür; `submit_all` falsifdirsə, hər dəfə maksimum 32 ədəd köçürür.
- `drain_blk_submit_li` / `drain_net_submit_li`: Cihaz kateqoriyasına görə təsvirciləri çıxarır, yazılmış ədədi qaytarır.
- `submit_wait`: Əvvəlcə göndəriş, sonra iki tamamlanma halqasını boşaldır; tamamlanma olmadıqda vaxt limiti üzrə qısa gözləməyə və ya `wfi`-yə keçir, nüvələr arası fasilə ilə oyadıldıqda sıfır qaytarır.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: Getirmə slotları, köhnə tamamlanmalar, yığılmış tamamlanmalar, müvəqqəti təsvircilər və gözləyən təsvircilərin sayları.
- `local_wake`: Bu dairəyə aid `BareWake` qaytarır.

### Platforma və topologiya

- `BarePlatform<H>` `Platform` həyata keçirir: `probe_topo` tək nüvəli `BareTopo` qaytarır, `new_driver` `H::default()` ilə çəngəl qurur; işləmə zamanı parametrlər tələb edən lövhələr birbaşa `BareDriver::new_on` istifadə edir.
- `BareTopo::with_core_cnt` izomorfa performans nüvələri qurur, `with_cpu_li` lövhənin öz prosessor cədvəlini qəbul edir; `pin_current` cari nüvəni qeydə alır, `pin_verify` qeydi yoxlayır.
- `BareWake` `RemoteWake` həyata keçirir: `wake` oyadma nəsil nömrəsini artırır və nüvələr arası fasiləni tetikləyir, `wake_from_core` mənbə nüvəsi sahibi nüvədirsə `sev`-dən istifadə edir.

### Fayl sistemi

`fs` aktiv olduqda `FsDriver` həyata keçirilir, əl tipi `BareFile`-dir, `Cap::direct_io` doğrudur.

- Açalma, oxuma, yazma, sinxronlaşdırma, uzunluq tənzimləmə, öncədən ayırma, giriş məsləhəti və bağlama hamısı blok göndəriş növbəsindən keçir, buferlər və yollar tamamlanmadan əvvəl tapşırığın əlindədir.
- `file_stat` və `fs_stat` cihazın qaytarıb yazdığı `FileStat`-ı slot nəticə buferindən kopyalayır; nəticə buferi sabit 128 baytdır.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` və `fs_sync_dir` yalnız vəziyyəti qaytarır.
- `fs_read_dir` `Unsupported` qaytarır: qovluq qeydləri dəyişən uzunluqlu fayl adları daşıyır, sabit uzunluqlu təsvirci ABI bunu ifadə edə bilmir, lövhənin öz qeyd formatı lazımdır.

### Şəbəkə

`net` aktiv olduqda `NetDriver` həyata keçirilir.

- `sock_open` cütləşmiş soket nömrəsini bölüşdürür və şəbəkə göndəriş növbəsinə idarə təsvircisini çatdırır, seçim bitləri `op` modulunda göstərilir; `sock_adopt` əl bağlanmamış əli dairəyə aid `BareSock`-a çevirir.
- `buf_pool_new` `BareBufPool` qaytarır, parça sayını və parça başına bayt sayını qeydə alır; parça sayı və ya parça başına bayt sayı sıfırdırsa rədd edilir. `ManagedBuf` `Vec<u8>`-dir.
- `sock_close` şəbəkə tamamlanma halqasından keçir, tamamlanıb əl qaytarılır.

### Dinləmə

`watch` aktiv olduqda `WatchDriver` həyata keçirilir.

- `dir_watch_open` yolu və filtr bitlərini saxlayır, boş filtr rədd edir; lövhə dairəvi iş parçasında qovluq dəyişikliklərini alandan sonra `inject_dir_event` çağırır, draqver hadisələri qeydə alır və uyğun tapşırığı oyadır.
- Dinləmə əli məhv olanda öz hadisələrini və gözləyənlerini silir, açıq `dir_watch_close` edilməsinə baxmayaraq qalıq qalmır.
- `dir_watch_next` həmin dinləmənin bütün hadisələrini tək dəfə götürür; tapşırıq ləğv olunduqda yalnız gözləyənlər silinir, hadisələr qalmır.
- `dir_watch_close` idempotentdir, bağlandıqdan sonra hadisələr atılır, sonrakı gözləmələr `Closed` qaytarır.
- `proc_wait_exit` və `raw_fd_wait` şəbəkə tamamlanma halqasından keçir, uyğun olaraq çıqqıq vəziyyətini və hazırlıq bayrağını dekodlaşdırır; əgər eyni anda `proc` aktivdir və çəngəl qoşulubsa, `proc_wait_exit` əvvəlcə `BareProcHook::wait_exit` soruşur, çəngəl `Unsupported` qaytarırsa tamamlanma halqasına düşür.

### Sahə çəngəlləri

Sahə çəngəlləri hamısı `&'static dyn` formasında draqver daxilinə saxlanılır, `set_*_hook` ilə qoşulur, `with_*_hook` zəncərlə draqverin özü qaytarılır. Qoşulmamış çəngəl uyğun çağırışın `Unsupported` qaytarmasına səbəb olur, `IoDriver::cap()` uyğun biti söndürür; `CAP` sabili kompilasiya zamanı xüsusiyyətləri hələ də əks etdirir.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` və `volume_info` `FsBulkDirDriver`-i dəstəkləyir; `mount_list` montaj dinləməsi üçün ilkin surət təmin edir. Qovluq qeydləri lövhə səviyyəli oxunmamış yığır təbəqəsindən birbaşa hasil olunur, blok təsvircisindən keçmir.
- `MountWatchDriver` (`watch`): `mount_watch_open` ilk açalma zamanı çəngəllə surəti toxumlayır; lövhə `inject_mount_event` ilə istilik qoşmanı report edir, draqver surəti yeniləyir və gözləyən tapşırığı oyadır. Tək dinləmənin 8-dən çox gecikməsi tək `Overflow`-a qovuşdurulur, çağırışçı `mount_list`-i yenidən oxumalıdır. Əl sahibi kimlik daşıyır, başqa draqverə verildikdə `InvalidInput` qaytarır.
- `BareShmHook` (`shm`): `shm_alloc` ehtiyat edilən fiziki səhifə hovuzundan birbaşa əlaqə əsas ünvanı və fiziki əli qaytarır; draqver düzlüklüklü və uzunluğu yoxlayır, `BareShmRegion` məhv olanda `shm_free` vasitəsilə kotu qaytarır. Standart düzlüklük 4 KiB, `shm_create_aligned` 16 KiB-ə qədər dəstəklənir; `shm_from_raw` `shm_adopt` vasitəsilə köçürülmüş sahəni qəbul edir, standart olaraq `Unsupported` qaytarır.
- `BareProcHook` (`proc`): `spawn` pid və standart axın boru əllərini qaytarır, `signal` `ProcSignal` çatdırır, `wait_exit` `ProcExitStatus` report edir; `proc_wait_status` çıqqıq vəziyyəti sorğusunu açıqlayır.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` qaytarır, `set_raw` keçid əvvəlki ilkin vəziyyəti qaytarır; `BareRawGuard` məhv olanda həmin vəziyyəti dəqiqləşdirməklə bərpa edir, təhlükəsiz qoşulma mümkündür. Lövhə `inject_tty_event` ilə düymə basılması, abort düyməsi və ya pəncərə ölçüsü dəyişikliyi report edir, `tty_next_event` gözləyən tapşırığı oyadır.
- `BareSignalHook` (`signal`): Fasilə emalçısı yalnız atom bit xəritəsini qoyur, `take_pending` dairə nüvəsində boşaldır; draqver hər siqnalı onu istəyən dinləməyə qeydə alır və tapşırığı oyadır, təkrar siqnallar birləşdirilir. `inject_signal`/`inject_signal_set` dairəvi iş parçasının birbaşa çatdırması üçün təmin olunur. Dinləmə əlləri eyni sahib kimliyini yoxlayır, xarici əllər `InvalidInput` qaytarır.

## Təsvirci ABI

`BareSubmitItem` `#[repr(C)]` 12 sahəli təsvircidir (`_pad` açıq doldurma sahəsi daxil), `slot_key` sıfır olduqda yalnız idarə edir, tamamlanma qaytarılmır. `op` modulu sabit əməl kodlarını göstərir:

- Fayl əməlləri 1-dən 16-yə qədər, şəbəkə əməlləri 32 və 33, dinləmə əməlləri 48 və 49.
- `flag` açalma seçimlərini, sinxronlaşdırma səviyyəsini, giriş məsləhətini və ya hazırlıq istiqamətini daşıyır; `handle` fayl, soket, dinləmə və ya proses əlidir; `off` və `arg0`, `arg1` ofsetlərə və əlavə skalyarlara sahibdir; `addr` və `len` girişi təsvir edir, `out_addr` və `out_len` sabit uzunluqlu çıxışı təsvir edir.

`BareDoneItem` `#[repr(C)]` 16 baytlı qeyddir: `slot_key` slotu qaytarır, `res` bayt sayı, əl və ya mənfi vəziyyətdir, `flag` hazırlıq və ya çıqqıq bayrağıdır. Mənfi vəziyyət `IoError`-ə əks olunur, ilkin kod saxlanılır.

## Asılılıqlar və vəziyyət

Yeganə asılılıqlar [hio_trait](https://crates.io/crates/hio_trait) və [hio_slab](https://crates.io/crates/hio_slab)-dır; ikisinin də standart xüsusiyyətləri söndürülür.

Tamamlanma slot cədvəli `hio_slab::PagedSlab` və `InFlightSlot`-dan təkrar istifadə edir; siqnal slotları `SignalTable`-dan; montaj, konsol və qovluq hadisə növbələri `GenSlab` və `VecDeque`-dən. Nəsl təsdiqi və oyandırma əvəzləməsi belə yalnız ortaq qatda bir dəfə həyata keçirilir; `no_std` və `alloc` məhdudiyyətləri dəyişməz qalır.
