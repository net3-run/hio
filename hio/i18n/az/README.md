# hio

Nüvə başına tək-şəbəkəli asinxron işləmə zamanı fasadı. Tətbiq yalnız bu bir crate-ə bağlıdır; platforma backend-i kompilasiya mərhələsində statik seçilir: Linux üçün io_uring və ya epoll, macOS üçün kqueue, Windows üçün IOCP, çıplak maşın üçün lövhənin təmin etdiyi tamamlandırma halqası.

Paket adı və kitabxana adı hər ikisi `hio`-dur. Planlaşdırma qrupları, kanal növü etiketləri və kTLS çevirmələri kimi qoşulma simvolları `#[doc(hidden)]` işarəsi ilə vurulur; `DriverCfg`, `PollMode` kimi backend kontraktları indi `hio::r#trait` tərəfindən açıqlanır, ictimai API aşağıdakı modullara əsaslanır.

Hər qat tələbə görə aktivləşdirilir: şəbəkə (TCP/UDP/UDS), fayllar, DNS, TLS, HTTP müştərisi, siqnallar, zamanlayıcılar, çəkirəklərarası tənzimləmə və kanallar. Qlobal iş oğurlaması yoxdur, çəkirəklərarası paylaşılan vəziyyət yoxdur; hər çekirəyin öz sürücüsü, bufer havuzu və tapşırıq növbəsi var; çekirəklərarası əməkdaşlıq yalnız mesaj və oyanma vasitəsilə həyata keçirilir.

## Əsas xüsusiyyətlər

- Tək asılılıq: tətbiq yalnız `use hio::...` yazır, backend və domen paketləri xüsusiyyətlərlə statik şəkildə quraşdırılır, platform seçimi hər çağırmaya endirilmir.
- Çekirəyə məxsus: bir `Runtime` bir çekirəyi idarə edir; tapşırıqlar `Send` tələb etmir, sürücü, bufer havuzu və növbə xət arası keçmir.
- Statik platforma mübadilləri: `PlatPlatform`, `PlatDriver` və `PlatTopo` kompilasiya mərhələsində hədəf sistemə bağlanır, biznes kod buna görə monomorfizasiya olunur; `PlatWake` `local_wake`-in qaytardığı oyatma tutacağıdır.
- Aparat profili: `RuntimeBuilder` əvvəlcədən təyin edilmiş qiymətlərə və aparat kəşfinə əsasən halqa dərinliyini, gözləmə üsulunu və bloklayıcı havuzunun sərhədini təyin edir; `Runtime::profile` faktik tətbiq olunan qiymətləri qeyd edir.
- İki modlu giriş: `Runtime::block_on` əl ilə idarə olunur, `#[hio::main]` və `#[hio::test]` kompilasiya mərhələsində tək nüvəli və ya simmetrik çoxnüvəli giriş qurur.
- Ortogonal xüsusiyyətlər: şəbəkə, fayllar, DNS, TLS, HTTP, siqnallar, kanallar və çekirəklərarası şəbəkə (mesh) müstəqil qapı altındadır; deaktiv qatlar asılılıq qrafikasına daxil edilmir.
- Bare-metal fasadı: `target_os = "none"` altında `#![no_std]` + `alloc` ilə kompilyasiya olunur; sahə (domain) tipləri qorunur, yalnız ev sahibinə (host) məxsus olan `Runtime` çıxarılır.

## İstifadə və interfeys

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Tək çekirəkli icra zamanı quraşdır; hadisə dövrü cari xətdə bağlıdır.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tapşırıqlar üçün Send tələb olunmur; Rc və RefCell kimi tək-xətləli vəziyyətləri ələ almaq olar.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Tək çekirəkli icra zamanı

`Runtime::new` default konfiqurasiya ilə qurulur; backend, profil və ya CPU bəndləməsini təyin etmək üçün `RuntimeBuilder` istifadə olunur.

- `RuntimeBuilder::new`: default `Backend::Auto`, `ProfilePreset::Balanced`, CPU bəndləməsi yox.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` və `Iocp`; cari platformanın dəstəkləmədiyi dövr təyin edildikdə `build` `Unsupported` qaytarır.
- `preset` / `profile`: profil seçmək və ya əvvəlcədən təyin edilmiş `HardwareProfile`-ı birbaşa quraşdırmaq.
- `pin_cpu` / `pin_li` / `numa_local`: tək məntiqi çekirəyi, bir qrup çekirəyi və ya yaxın NUMA düyünü bəndləmək.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: zaman təhləsi qadağı və halqa həndəsəsi.
- `build`: `Runtime` yaratmaq; kernel tərəfindən rədd olunan sorğu və ya qeydiyyat geri çəkilir və `profile` tərəfindən dəqiq qeyd olunur.

`Runtime` aşağıdakıları təklif edir:

- `block_on`: cari xətdə bir gələcəkləni (future) idarə etmək; daxil olma zamanı aktiv sürücü kontekstini quraşdırmaq.
- `spawn` / `spawn_in`: `!Send` tapşırıqlarını bu nüvənin planlaşdırma qrupuna sıraya qoyur, gözlənə bilən `JoinHandle` qaytarır; planlaşdırma qrupları və pay tənzimləmə komponentləri `hio::rt::tuning`-dən götürülür.
- `spawn_blocking`: bloklayan bağlanmış funksiyanı (closure) bu çekirəyin tənbehlə işə salınan işçi xətlər havuzuna vermək.
- `set_group_share` / `group_share`: tənzimləmə qrupunun ədalətli hissəsini tənzimləmək.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: bu çekirəyin sürücüsünü, qabiliyyətlərini, profilini və oyanma mənbəyini oxumaq.
- `current_driver` / `try_current_driver`: icra zamanının daxilində cari çekirəyin sürücüsünü əldə etmək.

### Sabit bufer

`hio::fs` backend tərəfindən artıq reallaşdırılmış qeydiyyat buferlərinin oxuma-yazma əməliyyatlarını açıqlayır; çağıran tərəf `io_uring` tiplərini adlandırmaq məcburiyyətində deyil:

- `fixed_buf`: cari sürücüdə sabit qeydiyyat buferləri varmı; `epoll`, `kqueue` və IOCP `false` qaytarır, çıplak maşın bu fasad qrupunu təmin etmir.
- `register_buf_li` / `unregister_buf_li`: kətan yaddaş blokunu sabit bufer kimi qeydiyyatdan keçirir; qeydiyyat müddətində bu yaddaş azad edilə və ya yenidən təyin oluna bilməz.

Qeydiyyatdan sonra adi `read_at` / `write_at`, buferin tamamilə bir qeydiyyat yuvası daxilinə düşdüyü halda, avtomatik olaraq `READ_FIXED` / `WRITE_FIXED`-ə keçir; yuvanın xaricində qalan buferlər adi marşrutla davam edir. Sabit ötürmələr hələ də buferin mülkiyyətini daşıyır; gələcəklər (futures) ləğv olunduqda sürücü buferi tamamlanana qədər saxlayır, buna görə əlavə xam imlec interfeysi tələb olunmur. Qeydiyyatın uğursuz olmasının ümumi səbəbi kernelin kilidlənmiş-yaddaş limitidir; bu zaman `fixed_buf` hələ də `true` qalır, çağıran tərəf qeydiyyatı davam etdirmək qərarını `register_buf_li`-in qaytarılan dəyərinə əsas verməlidir. `unregister_buf_li` `unsafe`-dir: qeydiyyatın ləğv edilməsi üçün bütün sabit ötürmələrin bitməsi gözlənməlidir.

### Çox çekirəkli və makro girişi

`run_each`: hər çekirəyə bəndli `Runtime` yaratmaq, eyni bağlanmış funksiyada simmetrik icra etmək, nəhayət çekirək növbəsinə görə nəticələri toplayaraq.

```rust
use hio_trait::Placement;

// 4 çekirək öz indeksini qaytarır.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` və `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) tərəfindən `macro` xüsusiyyəti altında yenidən ixrac olunur. Standart `mode = "master"`; `mode = "each"` olduqda hər nüvə bir nüsxəni işlədir və 0 nömrəli nüvənin qiymətini qaytarır.

```rust
use std::io;

// Kompilyasiya zamanı tək çekirəkli girişi quraşdırmaq.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Aparat profili

`ProfilePreset`-də `Balanced`, `Latency`, `Throughput` və `LowMemory` var. `Runtime::profile` sürücünün faktik qəbul etdiyi halqa dərinliyini, `poll_mode`, `napi`, `page_byte` və s. qaytarır; kernel tərəfindən rədd olunan istəklər geri çəkilmə qiyməti ilə ortaya çıxır, istənilən qiymət fakt kimi qeyd edilmir.

### Modulların yenidən xaric edilməsi

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` və `hio::tty` xüsusiyyətə uyğun olaraq müvafiq crate növlərini açıqlayır. `hio::rt` `Runtime`, `CoreCtx`, `run_each` və statik platforma aliaslarını təqdim edir; onun `tuning` alt-modulu planlaşdırma qrupları, prioritetlənmə və nüvə vəziyyəti parametrləşdirməsini açıqlayır. `hio::r#trait` `DriverCfg`, `PollMode` və `SetupTier` kimi backend müqavilələrini təqdim edir. `hio::time` `sleep`, `timeout` və `interval` təqdim edir; `hio::topo` topologiya aşkarlaması, əlçatan nüvə siyahısı və nüvəyə bağlamayı təqdim edir. `hio::tcp` əlavə olaraq `listen`, `listen_reused`, `connect` və `connect_host` təqdim edir; `hio::idle` `idle-poll` xüsusiyyəti altında `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` və `idle_set_on` təqdim edir; `hio::dns` `tcp` xüsusiyyəti altında `connect_happy` və `connect_happy_with`-i yenidən ixrac edir; `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` və `ktls_compiled`-i yenidən ixrac edir.

## Xüsusiyyət qapıları

| Xüsusiyyət    | Birgə açılır                    | Əlavə qabiliyyət                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, platforma təxəllüsləri və makro girişi   |
| `macro`    | Yox                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Yox                              | `hio::sync` tək nüvəli sinxronizasiya primitivləri    |
| `mesh`     | Yox                              | `hio::mesh` nüvələr arası planlaşdırma                |
| `chan`     | `hio_chan/rt`                   | `hio::chan` bloklaşan və asinxron kanallar           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | `hio::net` soket infrastrukturu                        |
| `tcp`      | `net`                           | `hio::tcp` TCP axın və dinləmə                         |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` yüksək sıxlıqlı boş TCP toplu dinləmə (sıfır normal isti yol xərcləri) |
| `udp`      | `net`                           | `hio::udp` dataqram və topçu göndərmə/qəbəl           |
| `uds`      | `net`                           | `hio::uds` Unix domen soketləri                        |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` parser                                      |
| `fs`       | Backend `fs`                    | `hio::fs` asinxron fayllar                             |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS axını                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP müştəri                               |
| `req-json` | `req`                           | JSON istək bədəni                                    |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` sinyal axını                                 |
| `shm`      | `chan`                          | `hio::shm` ortaq yaddaş                              |
| `watch`    | Backend `watch`                 | `hio::watch` qovşaq və montaj dinləməsi             |
| `proc`     | Backend `proc`                  | `hio::proc` alt proseslər                            |
| `tty`      | Backend `tty`                   | `hio::tty` terminal məlumatları                       |
| `ext`      | `fs`, `net` əməliyyatları       | Əlavə fayl və soket seçimləri                       |
| `pass`     | `uds`                           | Unix domen deskriptor ötürməsi                      |
| `bare`     | `hio_bare`                      | Bare-metal backend                                    |
| `full`     | Bütövlükdə                      | Tam quraşdırma                                      |

`target_os = "none"` yalnız `bare`, `net`, `fs` və `watch` kəsiklərinə icazə verir: ev sahibinə (host) məxsus olan `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` və `mock` bare-metal-da istifadəyə verilən deyil; aktivləşdirildikdə `compile_error!` dəqiq diaqnoz verir.
