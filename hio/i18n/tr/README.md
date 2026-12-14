# hio

Çekirdek başına tek iş parçacıklı asenkron çalışma zamanı cephesi. Uygulamalar yalnızca bu crate'e bağımlıdır; platform arka ucu derleme sırasında statik olarak seçilir: Linux'ta io_uring veya epoll, macOS'te kqueue, Windows'ta IOCP, çıplak donanımda ise kartın sağladığı tamamlama halkası kullanılır.

Paket adı da kitaplık adı da `hio` şeklindedir. Zamanlama grupları, kanal türü etiketleri ve kTLS dönüşümleri gibi bağlantı sembolleri `#[doc(hidden)]` olarak işaretlenir; `DriverCfg`, `PollMode` gibi arka uç sözleşmeleri artık `hio::r#trait` üzerinden sunulur ve genel API yüzeyinde aşağıdaki modüller esas alınır.

Katmanlar ihtiyaca göre etkinleştirilir: ağ (TCP/UDP/UDS), dosya, DNS, TLS, HTTP istemcisi, sinyal, zamanlayıcı, çekirdekler arası zamanlama ve kanal. Küresel iş hırsızlığı yok, çekirdekler arası paylaşılan durum da yok; her çekirdeğin kendi sürücüsü, tampon havuzu ve görev kuyruğu vardır, çekirdekler arası koordinasyon yalnızca mesaj ve uyandırma üzerinden sağlanır.

## Temel Özellikler

- Tek bağımlılık: Uygulama yalnızca `use hio::...` yazar; arka uç ve alan paketleri özelliklerle statik olarak toplanır, platform seçimi çağrı başına düşmez.
- Çekirdek başına tekil: Bir `Runtime` bir çekirdeği sürer; görevler `Send` gerektirmez; sürücü, tampon havuzu ve kuyrukların hiçbiri işler arası geçmez.
- Statik platform takma adları: `PlatPlatform`, `PlatDriver` ve `PlatTopo` derleme sırasında hedef sisteme bağlanır ve iş mantığı kodu buna göre monomorfize edilir; `PlatWake`, `local_wake` tarafından döndürülen uyandırma tanıtıcısıdır.
- Donanım profili: `RuntimeBuilder` önceden ayarlanmış profiller ve donanım algılamaya göre halka derinliği, bekleme yöntemi ve bloklu havuz sınırını türetir; `Runtime::profile` fiilen geçerli değerleri raporlar.
- Çift mod giriş noktası: `Runtime::block_on` elle sürülür; `#[hio::main]` ve `#[hio::test]` derleme zamanında tek çekirdekli veya simetrik çok çekirdekli giriş noktasını oluşturur.
- Ortogonal özellikler: Ağ, dosya, DNS, TLS, HTTP, sinyal, kanal ve çekirdekler arası ızgara birbirinden bağımsız olarak kapılıdır; etkinleştirilmemiş katmanlar bağımlılık grafiğine girmez.
- Çıplak makine cephesi: `target_os = "none"` altında `#![no_std]` + `alloc` ile derlenir; alan tipleri korunur, konak'a özgü `Runtime` kaldırılır.

## Kullanım ve Arayüz

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Tek çekirdekli çalışma zamanı oluştur; olay döngüsü mevcut işe bağlanır.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Görevler Send gerektirmez; Rc ve RefCell gibi tek işli durumları yakalayabilir.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Tek Çekirdekli Çalışma Zamanı

`Runtime::new` varsayılan yapılandırmayla oluşturur; arka uç, profil veya çekirdek bağlaması belirtmek gerektiğinde `RuntimeBuilder` kullanılır.

- `RuntimeBuilder::new`: Varsayılan `Backend::Auto`, `ProfilePreset::Balanced`; çekirdek bağlamaz.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ve `Iocp`; mevcut platformun desteklemediği bir döngü belirtildiğinde `build` `Unsupported` döner.
- `preset` / `profile`: Profil seçer ya da türetilmiş bir `HardwareProfile` doğrudan uygular.
- `pin_cpu` / `pin_li` / `numa_local`: Tek bir mantıksal çekirdeği, bir çekirdek grubunu veya en yakın NUMA düğümünü bağlar.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: Zaman tekerleği kademesi ve halka geometrisi.
- `build`: `Runtime` oluşturur; çekirdeğin reddettiği sorgulama veya kayıtlar geri çekilir ve `profile` gerçeği raporlar.

`Runtime` şunları sağlar:

- `block_on`: Mevcut işte bir future'ü sürer; giriş sırasında etkin sürücü bağlamını kurar.
- `spawn` / `spawn_in`: `!Send` görevlerini geçerli çekirdeğin zamanlama grubuna kuyruklar ve beklenebilen bir `JoinHandle` döndürür; zamanlama grupları ile pay ayarlama öğeleri `hio::rt::tuning` üzerinden alınır.
- `spawn_blocking`: Bloklayıcı kapatma fonksiyonlarını bu çekirdeğin gecikmeli başlatmalı işçi havuzuna devreder.
- `set_group_share` / `group_share`: Zamanlama grubunun adil payını ayarlar.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Bu çekirdeğin sürücüsünü, yeteneklerini, profilini ve uyandırma sapasını okur.
- `current_driver` / `try_current_driver`: Çalışma zamanı içinde mevcut çekirdek sürücüsünü geri alır.

### Sinyaller ve Ctrl+C

`hio::signal` sinyal akışını, tek seferlik bekleme, yeniden yükleme ve kapatma mandallarını, ayrıca mevcut çalışma zamanına örtük olarak bağlanan Ctrl+C giriş noktasını açığa çıkarır. `ShutdownFlag`, Ctrl+C'yi (`watch_ctrl_c_shutdown` ayrıca Unix `SIGTERM`'i de içerir) çekirdekler arası paylaşılan bir mandala kaydeder; bekleme yeteneği olmayan çerçeve döngüleri yalnızca çerçeveler arasında `hit` sorgulaması yapması yeterlidir.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Çalışma zamanı dışında çağrıldığında hata döndürür, artık false olarak daraltılmaz.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Terminali geri yükler, özet yazar ve ardından çıkar.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: mandal oluşturur, sorgular, sinyal türünü okur, manuel olarak ayarlar ve sıfırlar.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: mevcut çalışma zamanında sırasıyla Ctrl+C ve kapatma sinyallerini dinler, bildirimi mevcut mandala kaydeder ve arka uç `SignalWatch` döndürür; çalışma zamanı dışında çağrıldığında hata döndürür.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ilk bildirimde bir kez geri çağırma çalıştırır, görev yine mevcut çalışma zamanına ait kalır.

`SignalWatch` çöpe atıldığında yalnızca tutucu serbest bırakılır, dinleme görevi çalışma zamanıyla birlikte yaşamaya devam eder; iptal edilmesi gerektiğinde `abort` çağrılır.

### Sabit arabellekler

`hio::fs`, arka ucun hâlihazırda uyguladığı kayıtlı arabellek okuma/yazma işlemlerini sunar; çağıranın `io_uring` türlerini adlandırması gerekmez:

- `fixed_buf`: Geçerli sürücünün sabit kayıtlı arabellekleri destekleyip desteklemediğini belirtir; `epoll`, `kqueue` ve IOCP `false` döndürür, çıplak donanımda ise bu arayüz grubu sağlanmaz.
- `register_buf_li` / `unregister_buf_li`: Bitişik bir bellek bölgesini sabit arabellek olarak kaydeder; kayıtlı olduğu süre boyunca bu bellek serbest bırakılamaz veya yeniden tahsis edilemez.

Kayıttan sonra, sıradan `read_at` / `write_at` çağrıları, arabelleğin tamamı kayıtlı yuvalardan birinin içine denk geldiğinde otomatik olarak `READ_FIXED` / `WRITE_FIXED` kullanmaya geçer; yuvaların dışında kalan arabellekler normal yolu izlemeye devam eder. Sabit aktarımlar arabellek sahipliğini yine de beraberinde taşır; future iptal edildiğinde sürücü arabelleği tamamlanana kadar tutar, bu nedenle ek bir ham işaretçi arayüzüne gerek yoktur. Kaydın başarısız olmasının yaygın nedeni çekirdeğin kilitli bellek kotasıdır; bu durumda `fixed_buf` hâlâ `true` olur ve çağıran, kayda devam edip etmeyeceğine `register_buf_li` dönüş değerine göre karar vermelidir. `unregister_buf_li` `unsafe` bir işlevdir: kaydı kaldırmadan önce tüm sabit aktarımların tamamlanması beklenmelidir.

### Çok Çekirdek ve Makro Girişleri

`run_each` her çekirdeğe bağlı bir `Runtime` oluşturur, aynı kapatma fonksiyonunu simetrik olarak çalıştırır ve sonuçları çekirdek sırasına göre toplar.

```rust
use hio_trait::Placement;

// 4 çekirdek de kendi dizinini döndürür.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ve `#[hio::test]`, [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) tarafından `macro` özelliği altında yeniden dışa aktarılır. Varsayılan `mode = "master"`; `mode = "each"` olduğunda her çekirdek kendi kopyasını çalıştırır ve 0 numaralı çekirdeğin değerini döndürür.

```rust
use std::io;

// Derleme zamanında tek çekirdekli giriş oluştur.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP Sunucusu

`srv` özelliği etkinleştirildiğinde, `hio::srv` `hio_srv`'yi mevcut platform sürücüsüne sabitler ve mevcut çalışma zamanını örtük olarak alan `Server::bind` ile `with_ctrl_c` yöntemlerini sunar:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Dinleme adresi çalışma zamanı çekirdeğine bağlanır, Ctrl+C mandalı da buna göre kurulur.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: mevcut çalışma zamanı çekirdeğine, açık bir ağ çekirdeğine veya zaten dinlenen bir sokete bağlanır.
- `with_ctrl_c`: yalnızca `serve` tarafından bir kez etkinleştirilen Ctrl+C / `SIGTERM` izlemesini kurar; `ShutdownFlag::new()` aktarmakla eşdeğerdir.
- `as_inner` / `into_inner`: sürücü parametreleri açık olan `hio_srv::Server`'i geri alır.
- `with_tls` ve `serve_h3` sırasıyla `srv-tls` ve `srv-h3` özellikleri tarafından eklenir.

### Donanım Profilleri

`ProfilePreset` içinde `Balanced`, `Latency`, `Throughput` ve `LowMemory` bulunur. `Runtime::profile`, sürücünün fiilen kabul ettiği halka derinliği, `poll_mode`, `napi`, `page_byte` vb. değerleri döndürür; çekirdek tarafından reddedilen istekler geri çekme değerleriyle ortaya çıkar, istenen değer gerçekmiş gibi yazılmaz.

### Modül Yeniden Dışa Aktarma

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ve `hio::tty` modülleri, özelliklerine göre ilgili crate türlerini dışa aktarır. `hio::rt` modülü `Runtime`, `CoreCtx`, `run_each` ve statik platform takma adlarını (aralarında `PlatWake` de bulunur) sağlar; `tuning` alt modülü zamanlama grupları, öneme alma ve çekirdek durumu ayarlamalarını dışa aktarır. `hio::r#trait` modülü `DriverCfg`, `PollMode` ve `SetupTier` gibi arka uç sözleşmelerini sunar. `hio::time` modülü `sleep`, `timeout`, `interval`, `TimerSlot` ve duvar saati okumalarını sağlar; `hio::slab` modülü istilacı bağlı listeleri, `WakerSlot`, `WeakHookList` ve ertelenmiş kuyrukları yeniden dışa aktarır; `hio::buf` modülü `ManagedBuf` ile havuzlama kopyalama ilkel işlemlerini yeniden dışa aktarır; `hio::sync` modülü `watch` yayın kanalını içerir; `hio::topo` modülü topoloji keşfi, kullanılabilir çekirdek listesi ve çekirdek bağlamayı sunar. `hio::tcp` modülü ayrıca `listen`, `listen_reused`, `connect` ve `connect_host` işlevlerini sağlar; `hio::idle` modülü, `idle` özelliği altında `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ve `idle_set_on` işlevlerini sunar; `hio::dns` modülü, `tcp` özelliği altında `connect_happy` ve `connect_happy_with` işlevlerini yeniden dışa aktarır; `hio::tls` modülü `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ve `ktls_compiled` işlevlerini yeniden dışa aktarır; `hio::cert` modülü, `cert` özelliği altında `hio_cert` ve `hio_cert_trait` işlevlerini toplayarak yeniden dışa aktarır; `hio::signal` modülü ayrıca `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ve `watch_ctrl_c*` işlevlerini sağlar. İş parçacığı bağlam erişimcileri ve uyanma sonrası kancalar, crate kökünden tek tip olarak alınır: `current_driver`, `current_net_core`, `current_resolver` (ve `try_` biçimleri) ile `register_wake_hook` / `unregister_wake_hook`.

## Özellik Kapıları

| Özellik    | Beraber Açan                   | Ek Yeterlilik                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Varsayılan       | `macro`, `epoll`, `uring`       | `Runtime`, platform takma adları, makro giriş noktaları ve varsayılan olay döngüsü            |
| `macro`    | Yok                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Yok                             | `hio::sync` tek çekirdekli eşzamanlı ilkelere        |
| `mesh`     | Yok                             | `hio::mesh` çekirdekler arası zamanlama              |
| `chan`     | `hio_chan/rt`                   | `hio::chan` bloklayıcı ve eşzamanlı olmayan kanallar  |
| `net`      | Arka uç `net`                   | `hio::net` soket altyapısı                           |
| `tcp`      | `net`                           | `hio::tcp` TCP akışı ve dinleme                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` yüksek yoğunluklu boşta TCP toplu dinlemesi (normal sıcak yolda sıfır ek yük) |
| `udp`      | `net`                           | `hio::udp` veriagram ve toplu gönderim/alma          |
| `uds`      | `net`                           | `hio::uds` Unix alan soketi                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` çözümleyici                               |
| `fs`       | Arka uç `fs`                    | `hio::fs` eşzamanlı olmayan dosya                    |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` kullanıcı modu TLS akışları                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` modülünün tek çekirdekli dinamik sertifika önbelleği ve yükleme sözleşmesi               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | El sıkışma sonrası isteğe bağlı çekirdek TLS offload'u                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP istemcisi                            |
| `req-json` | `req`                           | JSON istek gövdesi                                   |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP sunucusu                              |
| `srv-mw`   | `srv`                          | `hio::srv` genel amaçlı HTTP ara katmanı                          |
| `srv-tls`  | `srv`、`tls`                   | Sunucu taraflı TLS el sıkışması                                      |
| `srv-h2`   | `srv`                           | HTTP/2 sunucu                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 sunucu                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI'ye göre dinamik olarak sertifika çözümleyen TLS sunucusu                      |
| `signal`   | `hio_signal`、arka uç `signal`     | `hio::signal` sinyal akışı                                 |
| `shm`      | `hio_queue`                     | `hio::shm` paylaşımlı bellek                                  |
| `watch`    | Arka uç `watch`                 | `hio::watch` dizin ve bağlama dinleme                |
| `proc`     | Arka uç `proc`                  | `hio::proc` alt süreç                                |
| `tty`      | Arka uç `tty`                   | `hio::tty` uç birimi bilgisi                         |
| `ext`      | `hio_fs`                       | `hio_fs::ext` dosya sistemi uzantı pratik fonksiyonları                    |
| `bare`     | `hio_bare`                      | Yalın donanım arka ucu                               |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` modüllerini içerir, `mock` ve `bare` modüllerini içermez |

`target_os = "none"` üzerinde `bare`, `net`, `fs`, `watch`, `proc`, `tty` ve `shm` dilimleri derlenebilir; ana makineye özel `Runtime` ile `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` gibi ana makine katmanı bileşenleri kullanılamaz, etkinleştirildiğinde derleme başarısız olur (`unresolved import` veya `std` eksikliği).
