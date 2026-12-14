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

### Siqnallar və Ctrl+C

`hio::signal` siqnal axınını, birdəfəlik gözləməni, yenidən yükləməni və bağlama qəfləsini, eləcə də cari icra zamanına gizli bağlanmış Ctrl+C girişini təqdim edir. `ShutdownFlag` Ctrl+C-ni (`watch_ctrl_c_shutdown` Unix-də `SIGTERM`-i də əhatə edir) nüvələr arası paylaşılabilən qəfləsə qeyd edir; gözlənməyən çərçivə dövrü yalnız çərçivələr arasında `hit`-i sorğulamaqla kifayətlənir.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // İcra zamanı xaricində çağırıldıqda səhv qaytarılır, artıq false-a çevrilmir.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Terminalı bərpa et, xülasəni çap et və sonra çıxış et.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: qəflə yaratmaq, sorğu aparmaq, siqnal növünü oxumaq, əl ilə qurmaq və sıfırlamaq.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: cari icra zamanında müvafiq olaraq Ctrl+C və bağlanma siqnallarını dinləyir, çatdırılmanı mövcud qəfləsə qeyd edir və arxa plan `SignalWatch`-unu qaytarır; icra zamanı xaricində çağırılma səhv qaytarır.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ilk çatdırılanda bir dəfə geri çağırma icra olunur, vəzifə isə yenə də cari icra zamanına məxsus qalır.

`SignalWatch` atıldıqda yalnız tutucu ləğv edilir, dinləmə vəzifəsi isə icra zamanı ilə birlikdə qalır; ləğv etmək üçün onun `abort` metodunu çağırın.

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

### HTTP serveri

`srv` xüsusiyyəti aktivləşdirildikdə, `hio::srv` `hio_srv`-i cari platforma sürücüsünə sabitləyir və cari icra zamanını gizli şəkildə alan `Server::bind` ilə `with_ctrl_c` metodlarını təqdim edir:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Dinləmə ünvanı icra zamanı nüvəsinə bağlanır, Ctrl+C qəfləsi də onunla birlikdə quraşdırılır.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: cari icra zamanı nüvəsinə, açıq şəbəkə nüvəsinə və ya artıq dinlənən soketə bağlanmaq.
- `with_ctrl_c`: yalnız `serve` tərəfindən bir dəfə aktivləşdirilən Ctrl+C / `SIGTERM` dinləməsini quraşdırır; `ShutdownFlag::new()` ötürülməsinə bərabərdir.
- `as_inner` / `into_inner`: sürücü parametrləri açıq şəkildə göstərilən `hio_srv::Server`-i geri almaq.
- `with_tls` və `serve_h3` müvafiq olaraq `srv-tls` və `srv-h3` xüsusiyyətləri tərəfindən təqdim olunur.

### Aparat profili

`ProfilePreset`-də `Balanced`, `Latency`, `Throughput` və `LowMemory` var. `Runtime::profile` sürücünün faktik qəbul etdiyi halqa dərinliyini, `poll_mode`, `napi`, `page_byte` və s. qaytarır; kernel tərəfindən rədd olunan istəklər geri çəkilmə qiyməti ilə ortaya çıxır, istənilən qiymət fakt kimi qeyd edilmir.

### Modulların yenidən xaric edilməsi

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` və `hio::tty` xüsusiyyətlərə uyğun olaraq müvafiq crate növlərini üzə çıxarır. `hio::rt` `Runtime`, `CoreCtx`, `run_each` və statik platforma təxəllüslərini (o cümlədən `PlatWake`) təmin edir; onun `tuning` altmodulu planlaşdırma qruplarını, preemptivliyi və nüvə vəziyyətinin optimallaşdırılmasını üzə çıxarır. `hio::r#trait` `DriverCfg`, `PollMode` və `SetupTier` kimi arxa plan müqavilələrini təmin edir. `hio::time` `sleep`, `timeout`, `interval`, `TimerSlot` və divar saatı oxumasını təmin edir; `hio::slab` invaziv siyahıları, `WakerSlot`, `WeakHookList` və gecikdirilmiş növbələri yenidən ixrac edir; `hio::buf` `ManagedBuf` və havuzlaşdırılmış kopyalama primitivlərini yenidən ixrac edir; `hio::sync` `watch` yayım kanalını ehtiva edir; `hio::topo` topologiyanın aşkarlanmasını, mövcud nüvələrin siyahısını və nüvələrə bağlanmanı təmin edir. `hio::tcp` əlavə olaraq `listen`, `listen_reused`, `connect` və `connect_host` funksiyalarını təmin edir; `hio::idle` `idle` xüsusiyyəti altında `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` və `idle_set_on` funksiyalarını təmin edir; `hio::dns` `tcp` xüsusiyyəti altında `connect_happy` və `connect_happy_with` funksiyalarını yenidən ixrac edir; `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` və `ktls_compiled` növlərini yenidən ixrac edir; `hio::cert` `cert` xüsusiyyəti altında `hio_cert` və `hio_cert_trait` modullarını birləşdirərək yenidən ixrac edir; `hio::signal` əlavə olaraq `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` və `watch_ctrl_c*` funksiyalarını təmin edir. Nüvə konteksti giriş vasitəçiləri və oyanma sonrası qoşqular birbaşa crate kökündən əldə edilir: `current_driver`, `current_net_core`, `current_resolver` (və onun `try_` formaları) eləcə də `register_wake_hook` / `unregister_wake_hook`.

## Xüsusiyyət qapıları

| Xüsusiyyət    | Birgə açılır                    | Əlavə qabiliyyət                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standart    | `macro`, `epoll`, `uring`       | `Runtime`, platforma təxəllüsləri, makro girişləri və standart hadisə dövrü            |
| `macro`    | Yox                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Yox                              | `hio::sync` tək nüvəli sinxronizasiya primitivləri    |
| `mesh`     | Yox                              | `hio::mesh` nüvələr arası planlaşdırma                |
| `chan`     | `hio_chan/rt`                   | `hio::chan` bloklaşan və asinxron kanallar           |
| `net`      | Backend `net`                   | `hio::net` soket infrastrukturu                        |
| `tcp`      | `net`                           | `hio::tcp` TCP axın və dinləmə                         |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` yüksək sıxlıqlı boş TCP toplu dinləməsi (normal iş yolunda sıfır əlavə xərc) |
| `udp`      | `net`                           | `hio::udp` dataqram və topçu göndərmə/qəbəl           |
| `uds`      | `net`                           | `hio::uds` Unix domen soketləri                        |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` parser                                      |
| `fs`       | Backend `fs`                    | `hio::fs` asinxron fayllar                             |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` istifadəçi səviyyəli TLS axını                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` modulunun tək nüvəli dinamik sertifikat keşləmə və yükləmə müqaviləsi               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | əl sıxışmasından sonra seçməli nüvə TLS boşaltması                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP müştəri                               |
| `req-json` | `req`                           | JSON istək bədəni                                    |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP serveri                              |
| `srv-mw`   | `srv`                          | `hio::srv` ümumi HTTP vasitəçiləri                          |
| `srv-tls`  | `srv`、`tls`                   | Server tərəfinin TLS əl sıxışması                                      |
| `srv-h2`   | `srv`                           | HTTP/2 serveri                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 serveri                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI əsasında dinamik sertifikat ayıran TLS serveri                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` sinyal axını                                 |
| `shm`      | `hio_queue`                     | `hio::shm` paylaşılan yaddaş                                  |
| `watch`    | Backend `watch`                 | `hio::watch` qovşaq və montaj dinləməsi             |
| `proc`     | Backend `proc`                  | `hio::proc` alt proseslər                            |
| `tty`      | Backend `tty`                   | `hio::tty` terminal məlumatları                       |
| `ext`      | `hio_fs`                       | `hio_fs::ext` fayl sistemi genişləndirmələri üçün əlverişli funksiyalar                    |
| `bare`     | `hio_bare`                      | Bare-metal backend                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` modullarını ehtiva edir, `mock` və `bare` modullarını ehtiva etmir |

`target_os = "none"` platformasında `bare`、`net`、`fs`、`watch`、`proc`、`tty` və `shm` dilimləri kompilyasiya edilə bilər; hosta xas `Runtime` eləcə də `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` kimi host təbəqəsi komponentləri mövcud deyil və aktivləşdirildikdə kompilyasiya oluna bilmir (`unresolved import` və ya `std` çatışmazlığı).
