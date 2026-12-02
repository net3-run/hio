# hio_linux_sys

hio işləmə vaxtı üçün Linux-ə xasus sistem primitivləri təməli, `io_uring` tamamlanma tipi və `epoll` hazırlıq tipi arx planları tərəfindən ortaq istifadə olunur: topologiya axtarışı, monoton saat, kernel TLS, kataloqun toplu skanlanması, proses törəməsi, anonim ortaq yaddaş, siqnal mexanizmi, həmçinin `inotify` və `pidfd`-ə əsaslanan fayl və proses monitorinqi.

İki Linux arx planının tamamlanma mexanizmi fərqlidir, lakin alt təhər sistem çağırışları demək olar ki, eynidir. Bu primitivlər bir yerdə mərkəmləşdirilir; arx plan yalnız hadisə dövrü və müqavilə bağlamasını saxlayır, kernel fərqləri `cfg` və xüsusiyyət qaplaması ilə ifadə olunur.

## Əsas xüsusiyyətlər

- Topologiya bir dəfədə oxunur: `probe_cpu_li` yalnız kernelin qeyd etdiyi əlaqə maskasını və sysfs xüsusiyyətlərini oxuyur, konteyner cpuset və `taskset` məhdudiyyətləri təbii şəkildə tətbiq olunur; böyük-kiçik nüvələr, NUMA düyünləri və SMT eyni nüvə qrupları birlikdə təhlil edilir, `LinuxTopo` və `LinuxClock` birbaşa `Topology` və `Clock`-u həyata keçirir.
- Nüvəyə bağlama və saatın ayrılığı: `pin_current` əlaqə maskasını və yaddaş siyasətini qurur, `confine_current` axını CPU qrupuna məhdudlaşdırır və proqramlaşdırma elastikliyini saxlayır, `pin_verify` cari axının yalnız hədəf CPU-ya bağlandığını yoxlayır, `mono_now_ns` `CLOCK_MONOTONIC` nanosaniyələrini oxuyur.
- Kernel TLS-in kernel ABI-nə birbaşa xərəklənməsi: `TlsCryptoInfo` və üç növ qeyd açar quruluşu `linux/tls.h`-ə bəyə-bəyə düzülür, ölçü, hizalanma və öteleme derli zamanı iddia ilə yoxlanılır, açar baytları ləğv zamanı volatile yazmaqla sıfırlanır. `probe_kernel_tls` proses daxilində bir dəfə axtarış nəticəsini keşdə saxlayır; açarın quraşdırılması uğurlu olduqda `TLS_TX_ZEROCOPY_RO` (5.19+) və `TLS_RX_EXPECT_NO_PAD` (6.0+) qüvvəyə salınmağa çalışılır, köhnə kernelin rəddi quraşdırmaya təsir etmir.
- Proses səviyyəli siqnal mexanizmi: `sigaction` prosessoru yalnız qüfləsüz nəsil sayğacını artırır və qeydə alınan oyanma deskriptoruna yazır; `LinuxSignalState` nəsilə görə çatdırılmanı gözləmə bitinə qırır, `0 -> 1` quraşdırma və `1 -> 0` bərpası bir proses müharicəsini ortaq paylaşırlar.
- Tək keçid kataloq skanı: `read_dir_bulk` bir kataloq deskriptoru üzərində `getdents64` dövrü qurur, hər qeyd eyni deskriptorda `statx` ilə meta məlumatı tamamlayır, köhnə kernel `fstatat`-a keçir; `volume_info` `statfs` və `FS_IOC_GETFLAGS` ilə məkanı və böyük-kiçik hərif qatlanmasını müəyyən edir.
- Yarışmasız proses törəməsi: yol axtarışı, mühit birləşdirməsi, parametrlərin kodlanması, irs düşən deskriptorların yoxlanışı və standart axın qoşulması `fork`-dan əvvəl tamamlanır; uşaq proses yalnız asinxron siqnal təhlükəsiz sistem çağırışlarından keçir, `execve` uğursuzluğu close-on-exec xəta borusu ilə geri ötürülür və uşaq proses yığılır.
- Möhürlənmiş anonim ortaq yaddaş: `shm_create` `memfd_create` ilə ayrılır və `F_SEAL_SHRINK` ilə möhürlənir, `/dev/shm` ad konfliktindən və çöküntü qalıqlarından yayınır; `shm_from_raw` mülkiyyəti ələ almaqdan əvvəl deskriptorun etibarliliyini yoxlayır.
- Tək deskriptor monitorinqi: `LinuxDirWatch` yalnız bir qeyri-bloklama `inotify` deskriptoru və bir kernel izləmə identifikatoru saxlayır, hadisə adları xam baytlar üzrə təhlil olunur; `open_pidfd` və `reap_pidfd` uşaq prosesin çıxışını `pidfd` ilə gözləyir, köhnə kernel `waitpid`-ə keçir.

## Xüsusiyyət qaplaması

| Xüsusiyyət adı | Birgə açılır     | Yeni qabiliyyət                                                                                |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default boş xüsusiyyət | Yox            | `LinuxSysError`, `topo` modulu (topologiya, nüvəyə bağlama, monoton saat)                      |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                 |
| `ktls`    | Yox             | Boş xüsusiyyət; `SOL_TLS`, `TCP_ULP`, `TLS_*` sabitləri, qeyd açar strukturları və `install_ktls_key` Linux-da həmişə derləndirilir |
| `proc`    | Yox             | `proc_spawn`, `proc_kill`                                                                        |
| `shm`     | Yox             | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                  |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` və yenidən ixrac olunan `POSIX_SUPPORTED`                       |
| `watch`   | Yox             | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Qeyri-Linux hədəfləri yalnız xəta modulu və `LinuxSysError` derləyir, qalan bütün modullar `cfg` ilə istisna olunur, crate normal şəkildə qurula bilər, bütün workspace dilim yoxlaması üçün rahatdır.

## Fayl düzülüşü

- `src/lib.rs`: modul təşkili və xüsusiyyət qaplaması.
- `src/error.rs`: `LinuxSysError` və `IoError`-ə çevrilmə.
- `src/topo.rs`: əlaqə maskası, sysfs böyük-kiçik nüvə və NUMA təhlili, nüvəyə bağlama, `parse_cpu_list`, cari CPU, `LinuxTopo`, `LinuxClock` və `mono_now_ns`.
- `src/eventfd.rs`: İki Linux arx planının ortaq istifadə etdiyi oyanma sayğacının yaradılması və boşaldılması.
- `src/volume.rs`: həcm bloku həndəsəsi və böyük-kiçik hərif qatlanması axtarışı, toplu kataloq skanlaması və montaj snapşotu üçün ortaq.
- `src/ktls.rs`: kernel TLS sabitləri, qeyd açar strukturları, `probe_kernel_tls` və `install_ktls_key` (Linux-da həmişə derləndirilir, `ktls` xüsusiyyəti asılılıq qrafının perpendikulyarlığını qorumaq üçün boş saxlanılır).
- `src/signal.rs`: `sigaction` prosessoru, oyanma deskriptoru yuvaları, proses səviyyəli reyestr və siqnal əməliyyatları (`signal` xüsusiyyəti).
- `src/fs_bulk.rs`: `getdents64` toplu skanlaması və `statx` meta məlumatı (`fs` xüsusiyyəti).
- `src/proc.rs`: yarışmasız `fork`/`execve` törəməsi, deskriptor ağ siyahısı və siqnal çatdırılması (`proc` xüsusiyyəti).
- `src/shm.rs`: `memfd` möhürlənmiş ortaq yaddaşın ayrılması, idxalı və xəritələnməsi (`shm` xüsusiyyəti).
- `src/watch.rs`: `inotify` kataloq izləməsi, `pidfd` proses çıxışının gözlənilməsi və xam deskriptor sorğu maskası (`watch` xüsusiyyəti); `drive_dir_watch`, `wait_proc_exit` və `wait_raw_fd` iki Linux backend-inin yalnız qalan gözləmə axını fərqlərini birləşdirir.
- `src/mount.rs`: `/proc/self/mountinfo` snapşotu, sıralanmış diferensial və montaj monitorinqi (`watch` xüsusiyyəti).

## İstifadə və interfeys

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Yalnız kernelin əlaqə maskasının icazə verdiyi loqik nüvələri qaytarır, konteyner cpuset və taskset təbii şəkildə tətbiq olunur.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Cari axını bağlayır və geri oxuma yoxlaması aparır.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosaniyəli saat, başlanğıc nöqtəsi ixtiyari, yalnız eyni saatın oxunuşları ilə müqayisə oluna bilər.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologiya və saat

`probe_cpu_li` icazə verilən loqik nüvələri qaytarır; `LinuxTopo` və `LinuxClock` müvafiq olaraq `Topology` və `Clock`-u həyata keçirir. `pin_current` axını bağlayır, `confine_current` axını nüvə qrupuna məhdudlaşdırır və proqramlaşdırma elastikliyini saxlayır, `pin_verify` geri oxuma yoxlaması aparır.

### Kernel TLS

`TlsCryptoInfo` və göndərmə/qəbuledən qeyd açarları `linux/tls.h` düzülüşünə uyğun yerləşdirilir, `probe_kernel_tls` bir dəfə axtarış nəticəsini keşdə saxlayır, `install_ktls_key` soket üzərində açarı quraşdırır.

### Kataloq və proses monitorinqi

`LinuxDirWatch::open` `inotify` monitorinqini yaradır, `drain_event_li` hadisələri xam baytlar üzrə təhlil edir; `open_pidfd` və `reap_pidfd` uşaq prosesin çıxışını gözləyir, köhnə kernel `waitpid`-ə keçir.

### Ortaq yaddaş

`shm_create` `memfd_create` ilə ayrılır və `F_SEAL_SHRINK` ilə möhürlənir, `shm_from_raw` deskriptoru ələ almaqdan əvvəl etibarliliyini yoxlayır.
