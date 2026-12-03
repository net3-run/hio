# hio_queue

hio çatışma vaxtının qüvəsiz növbələri və proseslərarası ortaq yaddaş komponenti. Məhdud halqa, həcm 1 təhvili, limitsiz segmə növbə, invaziv bağlı siyahı, həmçinin ortaq yaddaş xəritəsi üzərində halqa və səhifəli slab təqdim olunur. Oyatan tərəf üçlü hallı bayraq, topoloji həssas geri çəkilmə, proses daxilində ünvan gözləməsi, eləcə də proseslərarası futex və ünvanda gözləmə sürücüləri təmin edir.

Növbələr yalnız atomik əməliyyatlar və platforma sistəm çağırışlarından istifadə edir, qlobal kilid saxlamır. Proses daxilindəki halqalar, tək slot və segmə növbələr `RawQueue` interfeysinə birləşdirilir, seçici və gözləmə məntiqi konkret növbə növünü fərqləndirməməlidir.

## Effektivlik qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Keş xətti təcridi: `CachePad` hədəf arxitekturanın keş xətti ilə uyğunlaşdırılır (x86_64, aarch64, arm64ec, powerpc64 üçün 128 bayt), istehsalçı və istehlakçı imlecləri fərqli xətlərdə yerləşdirilir, saxta paylaşmanın qarşısı alınır.
- Məhdud halqalar: `SpscRing`, `MpscRing`, `MpmcRing` slot düzülüşü məntiqi həcmə görə düzülür, bilətk hər dairədə istifadə olunmayan kənar mövqeləri atlayır, istehsalçı sürətli yolda istehlakçı imlecini oxumur. `SpscRing` və `LazySpscRing` toplu basma və çıxarma dəstəkləyir, `MpscRing` toplu çıxarma dəstəkləyir; `LazySpscRing` ilk yazmadan əvvəl slot yaddaşı qeydə almır.
- Tək slot təhvili: `OneSpsc` tək slot və atomik vəziyyət sözü istifadə edir, `OneMpsc`, `OneMpmc` çift slot və bilətk istifadə edir; məntiqi həcm sabit olaraq 1-dir, saxlama inline edilir, yığın yaddaşı qeydə alınmır.
- Seğmə növbələr: `SpscSeg`, `MpscSeg`, `MpmcSeg` həcmi limitsizdir. SPSC və MPSC blokları 128 slotdur, MPMC blokları 63 slotdur; oxunmuş bloklar zəhmli anbara keçir, sabit vəziyyətdə allocator təkrar-təkrar çağırılmır. MPMC-nin hər slotu `WRITE`, `READ`, `DESTROY` vəziyyətlərinə malikdir, bütün blok son oxuyan tərəfindən bərpa olunur; istehsalçılar CAS ilə bilətk tələb edir, son istifadə olunan slotun istehsalçısı dəyəri yazmadan əvvəl ardıl bloku quraşdırır, istehlakçı yalnız yayımlanmış slotları götürür, beləliklə yavaş istehsalçı bloku axtararkən artıq bərpa olunmuş blokların üstündən keçmir. Limitsiz MPMC-yə əlavə olaraq istehsalçı streaminə görə bölünmüş `MpmcShardSeg` var: 16 müstəqil `MpmcSeg` külgə hər biri öz tam bərpa protokolunu saxlayır, istehsalçı və istehlakçı artıq eyni bilətk sətirində rəqabət etmir; istehlakçı `used` bitmapinə görə yalnız istifadə olunan kürgləri skan edir. Şərfə külgəri tələbə görə quraşdırılır, hər biri yalnız 1 / 2 zəhmli blok saxlayır, boş kanalın `MpscShardSeg` / `MpmcShardSeg` təxminən 1.2 KB / 0.9 KB (`u64` yük), tək külg `SegFifo` təxminən 2.0 KB / 1.4 KB; istifadə olunmayan külglər mesaj bloku qeydə almır, hər istifadə olunan külg ilk göndərmədə külg qabını və ilk bloku qeydə alır (`u64`-də qab 512 bayt, blok 2072 / 1024 bayt).
- Invaziv MPSC: `IntrusiveMpsc` `MpscNode`-u iş obyektinə daxiletmir, növbəyə yerləşdirmək tək `swap`-dır, növbədən çıxarma `PopRes::Item`, `PopRes::Empty` və ya `PopRes::Busy` qaytarır, `drain_batch` düyünləri toplu emal edir.
- Oyadma bayrağı: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` üç vəziyyəti saxlayır; `mark_notified` məqsəd artıq oyananda birbaşa qaytarır, başqasının oyatması hələ yolda olanda əvvəl tələbin qapanmasını gözləyir, geri çəkildikdə təkrar tələb edir və sistəm çağırşını başlatır, `reset_to_idle` uyku ilə yarışan oyatmanı qaytarır, oyatmanın itirilməsinin qarşısını alır.
- Birləşdirilmiş uyku qapısı: `SleepGate` qapı vəziyyətini, keş xətti doldurulmasını və `light_barrier` / `heavy_barrier` cütünü bir yerdə saxlayır, seçici, çatışma vaxtı nüvəsi və UI dövrü üçün ortaq istifadəyə təqdim edir. Vəziyyətlər `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: tələbdən sonra əvvəlcə `PENDING`-də dayanır, oyatma uğurlu olduqda `SIGNALED`-ə qoyulur, uğursuz olduqda `ARMED`-ə geri dönür, buna görə yolda tələb görən tərəf onun qapanmasını gözləyir, çatdırılmamış oyatmanı bildirmiş kimi qəbul etmir. `AwakeFlag` oyatma uğursuz olduqda `NOTIFIED` bitini geri çəkir, yenidən cəhd əvvəlki işarə ilə bloklanmır.
- Bir dəfəlik təhvil: `oneshot` tək `fetch_or` ilə dəyəri və oyatmanı yayımlayır, qəbuledən tək oxuma ilə götürür; bloklayıcı, assinxron, zaman limiti və ləğv dəstəklənir.
- Geri çəkilmə və dayandırma: `Backoff` və `BackoffCfg` fırlanma və buraxma iki səviyyəli büdcə ilə irəliləyir, dəfəlik qiymətlər arxitektura və mövcud CPU sayına görə seçilir, `set_cfg` qlobal konfiqurasiyanı əvəz edə bilər. `park` modulu proses daxilində `wait`, `wait_timeout`, `wake_one`, `wake_all`, eləcə də asimmetrik barrier cütü ilə `Doorbell` təqdim edir.
- Xam növbə interfeysi: `RawQueue` basma, çıxarma, uzunluq və həcm sorğularını birləşdirir; `RawSelectQueue` `try_select` ilə token alır, `read_token` ilə elementi köçürür, MPMC həyata keçirməsi select mərhələsində slotu tutur.
- Ortaq yaddaş başlığının düzen parmak izi lokal FNV-1a ilə hesablanır, ortaq halqa və slab hash kitabxanası istifadə etmir; `ihash` yalnız Windows adlanmış semaphore gözləmə cədvəli keşi üçün istifadə olunur.
- Proseslərarası gözləmə: `OsSharedPark` [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs)-ın `SharedPark`-ını həyata keçirir, macOS `os_sync_wait_on_address` istifadə edir, Linux `FUTEX_WAIT_BITSET` və monoton son maddət saatı istifadə edir. `ShmParkTable` və `ShmParkCtx` gözləmə sayı cədvəlini ortaq xəritəyə yerləşdirir və xəritə əsas ünvanına görə ofseti hesablayır.
- Ortaq yaddaş halqası və slab: `ShmSpscRing`, `ShmMpscRing` daxili imaləri xəritə əsas ünvanına görə bayt ofseti kimi təsvir edir, fərqli proseslərdə fərqli virtual ünvanlarda əlavə edilə bilər; `ShmPagedSlab` sabit səhifə, bitmap və nəsil seqlock ilə şəkli oxuma təmin edir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı    | Zəncərlə aktivləşdirilən                          | Yeni qabiliyyət                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Aşağıdakı ikisini eyni vaxtda aktivləşdirir                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (yalnız Windows) | Proses daxilində ünvan gözləməsi və qonq (`park`, `Doorbell`, `OsSharedPark`), bir dəfəlik təhvil `Oneshot`, `ShmError`-dan `std::io::Error`-ə çevrilmə, eləcə də CPU sayına görə geri çəkilmə konfiqurasiyasının aşkarlanması; Windows hədəfi üçün adlanmış semaphore gözləmə cədvəli `ihash` istifadə edir |
| `shm`     | `thiserror` əlavə edilir | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` və `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` sabitləri |

`std`-nin söndürülməsi (`--no-default-features`) zamanı bütün paket `#![no_std]` + `alloc` ilə kompilir olunur: proses daxilində halqalar, tək slot növbələri, segmə növbələr, invaziv MPSC, `Backoff`, `AwakeFlag` və `ShmParkTable`/`ShmParkCtx` hələ də işlək olur, geri çəkilmənin buraxma mərhələsi `core::hint::spin_loop()`-a təkis olur, barrierlar saf aparat `fence`-dən keçir; `park`, `Doorbell`, `OsSharedPark` və `std::io::Error` çevrilməsi aradan qaldırılır. Sonra `shm`-in söndürülməsi ortaq yaddaş halqalarını, ortaq yaddaş slab, `ShmError` və `thiserror` asılılığını da aradan qaldırır, bu zaman asılılıq ağacında `std`, `libc` və `windows-sys` yoxdur.

## Fail düzülüşü

Yalnız xaricdən yol ilə istinad olunan tədbirlər `pub mod` saxlayır (`backoff`, `barrier`, `park`, `spin_stats`); digər modullar xətti, ictimai elementlər crate kökündən düz ixrac olunur.

- `src/lib.rs`: modul elanları, xüsusiyyət qapıları və ictimai ixrac.
- `src/raw.rs`: `RawQueue` və `RawSelectQueue` trait.
- `src/pad.rs`: keş xətti uyğunlaşdırma qabı `CachePad`.
- `src/lap.rs`: məhdud halqanın bilətk hesablaması və slot xəritəsi.
- `src/spsc_ring.rs`: məhdud SPSC halqa və tənbəl qeydiyyat dəyişəni.
- `src/mpsc_ring.rs`: məhdud MPSC halqa.
- `src/mpmc_ring.rs`: məhdud MPMC halqa.
- `src/one.rs`: həcm 1 SPSC, MPSC, MPMC növbələri.
- `src/seg_spsc.rs`: limitsiz SPSC segmə növbə.
- `src/seg_mpsc.rs`: limitsiz MPSC segmə növbə, tək bilətk zənciri, istehsalçılar arasında qlobal FIFO.
- `src/seg_shard.rs`: MPSC və MPMC bölünmüş növbələr üçün ortaq külg mexanizmi: stream külg keşi, 16 slotlu tənbəl quraşdırma cədvəli, ilk quraşdırma yarışı, zəhmli blok bərpası, bitmap skanı və imha (`std` xüsusiyyəti).
- `src/seg_mpsc_shard.rs`: limitsiz MPSC-nin istehsalçı streaminə görə bölünmüş dəyişəni, 16 müstəqil `MpscSeg` külg, eyni stream daxilində FIFO, streamlər arasında nizamı olmayan (`std` xüsusiyyəti).
- `src/seg_mpmc.rs`: limitsiz MPMC segmə növbə, tək bilətk zənciri, istehsalçılar arasında qlobal FIFO.
- `src/seg_mpmc_shard.rs`: limitsiz MPMC-nin istehsalçı streaminə görə bölünmüş dəyişəni, 16 müstəqil `MpmcSeg` külg, istehlakçı bütün kürgləri skan edir; eyni stream daxilində FIFO, streamlər arasında nizamı olmayan (`std` xüsusiyyəti).
- `src/intrusive.rs`: invaziv MPSC növbə və düyünlər.
- `src/awake.rs`: üçlü hallı oyadma bayrağı.
- `src/sleep_gate.rs`: uyku qapısı `SleepGate`, yolda tələb vəziyyəti `PENDING` daxil.
- `src/oneshot.rs`: bir dəfəlik tək dəyər təhvili `OneshotTx`, `OneshotRx` və `oneshot` (`std` xüsusiyyəti).
- `src/backoff.rs`: fırlanma və buraxma geri çəkilməsi.
- `src/park.rs`: proses daxilində ünvan gözləməsi, oyatma və qonq (`std` xüsusiyyəti).
- `src/barrier.rs`: oyatma sərhədində yaddaş barrieri. `light_barrier` / `heavy_barrier` asimmetrik cüt təşkil edir (Linux-da sürətləndirilmiş `membarrier` qeydiyyatı zamanı istilik yolunda sıfır aparat maneəsi, Windows-da `compiler_fence` + soyuq yol `FlushProcessWriteBuffers`), `sc_fence` simmetrik SC protokolunun tək sərt maneəsidir, `light_barrier_free` lokal asimmetrik protokolun yüngül yarısının aparat maneəsindən azad olub-olmadığını bildirir (çağırıcı buna əsasən iki protokol arasından tərəf seçir).
- `src/park_shared.rs`: proseslərarası `SharedPark` sürücüsü (`std` xüsusiyyəti) və `std`-sız ortaq gözləmə cədvəli.
- `src/shm_ring.rs`: ortaq yaddaş SPSC və MPSC halqaları (`shm` xüsusiyyəti).
- `src/shm_slab.rs`: ortaq yaddaş səhifəli slab (`shm` xüsusiyyəti).
- `src/error.rs`: `ShmError` (`shm` xüsusiyyəti).

## İstifadə və interfeys

Proses daxilindəki halqalar, tək slot və segmə növbələr hamısı `hio_queue::RawQueue` həyata keçirir. Trait-i import etdikdən sonra `try_push` və `try_pop` istifadə olunur. `LazySpscRing` yalnız `RawQueue` həyata keçirir; digər məhdud halqalar, tək slot növbələri və segmə növbələr həm `RawSelectQueue`-nü həyata keçirir, seçicinin iki mərhələli oxuması üçün.

### Məhdud halqalar

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` məntiqi həcmi `cap` olan növbə yaradır.

`SpscRing` və `LazySpscRing` `push_batch` və `pop_batch` təqdim edir, `MpscRing` `pop_batch` təqdim edir. `LazySpscRing` ilk yazmadan əvvəl slot massivini qeydə almır, `is_allocated` bu vəziyyəti bildirir.

`MpscRing` və `MpmcRing` `Release` slot damgası ilə elementi yayımlayır və asimmetrik barrier cütü ilə birləşdirir (istehsalçı yüngül barrier, dayanmış tərəf ağır barrier), seçicinin boş növbə aşkarlaması ilə cüt; `MpscRing`-in istehlakçı tərəfi yalnız öz keş sözünü yazır, CAS etmir.

### Tək slot təhvili və segmə növbələr

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` həcmi qəbul etmir, məntiqi həcm sabit 1-dir, vəziyyət və slot strukturda inline saxlanılır.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` limitsiz növbə yaradır. `push` uğursuzluq qaytarmır; `trim_spare` zəhmli anbardakı blokları azad edir və sayı qaytarır. Üç növ növbənin zəhmli blok sayı uyğun olaraq 1, 8, 4-dür.

### Invaziv növbələr

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node təkiddir və ünvanı növbədən çıxarılana qədər keçərlidir
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` yığın üzərində bir stub düyün qeydə alır. `push` tək `swap` ilə düyünü bağlayır; `try_pop` istehsalçı bağlamanı tamamlamayıb zaman `PopRes::Busy` qaytarır, `drain_batch(limit, on_item)` `Busy` üçün fırlanır və tək istehlakçı məhdudiyyəti altında toplu çıxarandan sonra sayı qaytarır.

### Oyadma, geri çəkilmə və dayandırma

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Göndərən: məqsəd artıq oyananda true qaytarır, sistəm çağırışı tələb olunmur; yolda oyatma qapanmayıb zaman öz başlat
let already_awake = flag.mark_notified();
// Məqsəd dövrü: IDLE yayımla, onunla yarışan oyatma varmı-qayıt
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag`-in `new` `AWAKE` vəziyyətini qaytarır; `set_awake` gözləyən bildirişləri təmizləyir, `reset_to_idle` uyku öncəsi `IDLE` yayımlayır. `mark_notified` oyatmanı qeyd edir və bu dəfə sistəm çağırşının tələb olunub-olunmadığını bildirir: məqsəd ayıq olduqda doğrudur; yalnız `NOTIFIED` biti olduğunda başqa göndərən tərəfin çağırışı hələ yoldadır, əvvəl məhdud fırlanma buraxma ilə qapanmasını gözlə, məqsəd `AWAKE`-ə çevrildikdə çatdırılmış sayılır, tələb geri çəkildikdə təkrar tələb et və yalan qaytar, çağıran tərəf sistəm çağırşını başlasın.

`BackoffCfg::new(spin_limit, yield_limit)` büdcəni müəyyən edir; `Backoff::new` cari qlobal konfiqurasiyadan istifadə edir, `with_cfg` açıq konfiqurasiyadan istifadə edir, `with_profile` `HardwareProfile`-dan törədilən fırlanma və buraxma dərinliyini qəbul edir, `for_selector_wait` seçicinin bloklayıcı gözləməsi üçün. `spin`, `snooze`, `yield_now` ardıcıllığı irəliləyir, `is_done` büdcənin bitdiyini bildirir, `reset` yenidən başlayır. `set_cfg` proses səviyyəli konfiqurasiyanı əvəz edir, `active_cfg` fəaliyyətə keçən konfiqurasiyanı qaytarır.

`hio_queue::park` modulu `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` üzərində işləyir. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` və `park_until` təqdim edir.

### Xam növbə interfeysi

`RawQueue` `Item` və `IS_BOUNDED`-ı təyin edir və aşağıdakı metodları təqdim edir:

- `unsafe try_push_ptr`: imaldan bir elementi köçürür, uğur olduqda mülkiyyət növbəyə keçir.
- `try_push`, `try_push_one`: dəyər üzrə basma, uğursuz olduqda orijinal dəyəri qaytarır. `try_push_one` yalnız bir dəfə yoxlayır: dolu halqa dərhal uğursuz olur, bloklayıcı göndərən tərəfin dolu halqa icazəli fırlanması icra olunmur, assinxron göndərmə və `try_send` üçün təkrar cəhd büdcəsini öz idarə etməsi üçün.
- `try_pop`, `try_pop_final`, `try_pop_cached`: elementi çıxarır; son ikisi gözləmə və seçmə yollarının yenidən yoxlanmasına xidmət edir.
- `len`, `cap`, `is_empty`, `is_full`: uzunluq və həcm sorğusu, limitsiz növbənin `cap` `None` qaytarır.

`RawSelectQueue` `Token` və `CLAIM_ON_SELECT` əlavə edir və təqdim edir:

- `try_select`: növbəki oxuna bilən elementi seçməyə cəhd edir və token qaytarır; `CLAIM_ON_SELECT` doğrudur zaman eyni vaxtda slotu tutur.
- `unsafe read_token`: token üzrə elementi çıxarır.
- `unsafe drop_token`: oxunmamış slot tutan tokeni atır; `CLAIM_ON_SELECT` doğrudur zaman çağırılmalıdır.

`MpmcRing`, `OneMpmc` və `MpmcSeg` üçün `CLAIM_ON_SELECT` doğrudur, digər həyata keçirmələr üçün yalandır.

`CachePad<T>` dəyəri keş xətti ilə uyğunlaşdırır, `CachePad::new` konstrukt edir, `into_inner` daxili dəyəri çıxarır.

### Proseslərarası gözləmə

`OsSharedPark` `hio_trait::SharedPark`-ın `wait_u32`, `wake_one` və `wake_all`-ını həyata keçirir. macOS `dlsym` ilə `os_sync_wait_on_address` həll edir, Linux `FUTEX_WAIT_BITSET` və monoton son maddət saatı istifadə edir, Miri proses daxilində cədvəl istifadə edir; digər sistemlər `Unsupported` qaytarır.

`ShmParkTable<BUCKET>` ortaq region başlığında gözləmə sayı cədvəlidir, `magic`, `region_hash` və `wait_cnt_li` daxildir, `init_in_place(region_hash)` təşkil edir. Hər baldızın sözü fırlanma epoxunu yuxarı 16 bitdə, cari epoxanın gözləmə sayını aşağı 16 bitdə saxlayır, `waiter_epoch` və `waiter_count` ayrı-ayrılıqda iki yarımı oxuyur, `pack_waiter(epoch, cnt)` bu düzəlişə görə pakirləyir. Windows proseslərarası gözləməsi `epoch & 15` ilə 16 adlanmış semaphore fırladılır, eyni baldızda fərqli ünvanlar bir-birinin oyatmasını oğurlamır.

`ShmParkCtx { table, base_addr }` gözləmə cədvəlini cari prosesin xəritə əsas ünvanına bağlayır, `rel_offset` atomik ünvanı xəritə daxilində ofsetə çevirir.

### Ortaq yaddaş halqaları və səhifəli strukturlar

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

`ShmSpscRing` və `ShmMpscRing`-in ortaq region əsas ünvanı ən azı 128 baytla uyğunlaşır, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` uyğun olaraq ofset 0, 128, 256-da yerləşir. İki halqa və `ShmPagedSlab`-ın element tipi `Copy` tələb edir.

Konstruksiya və əlavə:

- `required_byte_len(cap)` dəqiq bayt sayını qaytarır.
- `init_in_slice` yazıla bilən dilimində təşkil edir.
- `unsafe init_raw` xam xəritə imalında təşkil edir.
- `unsafe attach_raw` və `unsafe attach_shm` təşkil olunmuş xəritədə əlavə edir; `attach_shm` `hio_trait::ShmRegion` qəbul edir.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` təqdim edir. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` təqdim edir.

SPSC halqa istehsalçı və istehlakçı vəziyyətini təcrid edir, hər iş prosesinin PID-si üçün bir halqa uyğundur. MPSC halqa istehsalçıların bir-birinə etibar etməsini fərz edir: istehsalçı `tail`-ı tələb etdikdən sonra, `slot.turn` yayımlamadan əvvəl partladıqda, istehlakçı bu tamamlanmamış slotda dayanır.

`ShmPagedSlab` sabit öncədən xəritələnmiş regionda slot qeydə alır, `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` və `for_each_live` təqdim edir.

Slot vəziyyəti `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` ilə işarələnir, nəsil `GEN_MAX`-a çatdıqda daimi pensiyaya çıxır. `ShmHandle` səhifə nömrəsi, slot nömrəsi və nəsil paketləyir, `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` və `from_u64` təqdim edir.

`ShmError` `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` və `SlabFull` daxildir. `ShmSlabHdr` və `ShmSlabSlot` ixrac olunan slab başlığı və slot strukturlarıdır.

## Effektivlik qiymətləndirməsi ətraflı

${ ./bench/detail.md }
