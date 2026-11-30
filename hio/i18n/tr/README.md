# hio

Çekirdek başına iş bazlı asenkron çalışma zamanı cephesi. Uygulama yalnızca bu tek crate'e bağımlıdır; platform arka ucu derleme zamanında statik olarak seçilir: Linux'ta io_uring veya epoll, macOS'ta kqueue, Windows'ta IOCP, çıplak makinede kartın sağladığı tamamlama halkası.

Katmanlar ihtiyaca göre etkinleştirilir: ağ (TCP/UDP/UDS), dosya, DNS, TLS, HTTP istemcisi, sinyal, zamanlayıcı, çekirdekler arası zamanlama ve kanal. Küresel iş hırsızlığı yok, çekirdekler arası paylaşılan durum da yok; her çekirdeğin kendi sürücüsü, tampon havuzu ve görev kuyruğu vardır, çekirdekler arası koordinasyon yalnızca mesaj ve uyandırma üzerinden sağlanır.

## Temel Özellikler

- Tek bağımlılık: Uygulama yalnızca `use hio::...` yazar; arka uç ve alan paketleri özelliklerle statik olarak toplanır, platform seçimi çağrı başına düşmez.
- Çekirdek başına tekil: Bir `Runtime` bir çekirdeği sürer; görevler `Send` gerektirmez; sürücü, tampon havuzu ve kuyrukların hiçbiri işler arası geçmez.
- Statik platform takma adları: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` derleme zamanında hedef sisteme bağlanır; iş kodu buna göre monomorfize edilir.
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
- `spawn` / `spawn_in`: `!Send` görevleri bu çekirdeğin zamanlama grubuna ekler; beklenilebilir bir `JoinHandle` döner.
- `spawn_blocking`: Bloklayıcı kapatma fonksiyonlarını bu çekirdeğin gecikmeli başlatmalı işçi havuzuna devreder.
- `set_group_share` / `group_share`: Zamanlama grubunun adil payını ayarlar.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Bu çekirdeğin sürücüsünü, yeteneklerini, profilini ve uyandırma sapasını okur.
- `current_driver` / `try_current_driver`: Çalışma zamanı içinde mevcut çekirdek sürücüsünü geri alır.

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

### Donanım Profilleri

`ProfilePreset` içinde `Balanced`, `Latency`, `Throughput` ve `LowMemory` bulunur. `Runtime::profile`, sürücünün fiilen kabul ettiği halka derinliği, `poll_mode`, `napi`, `page_byte` vb. değerleri döndürür; çekirdek tarafından reddedilen istekler geri çekme değerleriyle ortaya çıkar, istenen değer gerçekmiş gibi yazılmaz.

### Modül Yeniden Dışa Aktarma

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ve `hio::tty`, ilgili crate türlerini özelliklere göre dışa açar. `hio::time` `sleep`, `timeout` ve `interval` sağlar; `hio::topo` topoloji keşfi, kullanılabilir çekirdek listesi ve çekirdek bağlaması sağlar.

## Özellik Kapıları

| Özellik    | Beraber Açan                   | Ek Yeterlilik                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Varsayılan | `macro`                         | `Runtime`, platform takma adları ve makro girişleri |
| `macro`    | Yok                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Yok                             | `hio::sync` tek çekirdekli eşzamanlı ilkelere        |
| `mesh`     | Yok                             | `hio::mesh` çekirdekler arası zamanlama              |
| `chan`     | `hio_chan/rt`                   | `hio::chan` bloklayıcı ve eşzamanlı olmayan kanallar  |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | Arka uç `net`                   | `hio::net` soket altyapısı                           |
| `tcp`      | `net`                           | `hio::tcp` TCP akışı ve dinleme                      |
| `udp`      | `net`                           | `hio::udp` veriagram ve toplu gönderim/alma          |
| `uds`      | `net`                           | `hio::uds` Unix alan soketi                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` çözümleyici                               |
| `fs`       | Arka uç `fs`                    | `hio::fs` eşzamanlı olmayan dosya                    |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS akışı                                 |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP istemcisi                            |
| `req-json` | `req`                           | JSON istek gövdesi                                   |
| `signal`   | `hio_signal`                    | `hio::signal` sinyal akışı                           |
| `shm`      | `chan`                          | `hio::shm` ortak bellek                              |
| `watch`    | Arka uç `watch`                 | `hio::watch` dizin ve bağlama dinleme                |
| `proc`     | Arka uç `proc`                  | `hio::proc` alt süreç                                |
| `tty`      | Arka uç `tty`                   | `hio::tty` uç birimi bilgisi                         |
| `ext`      | `fs`, `net` genişletmeleri      | Genişletilmiş dosya ve soket seçenekleri              |
| `pass`     | `uds`                           | Unix alan betimleyici aktarımı                       |
| `bare`     | `hio_bare`                      | Yalın donanım arka ucu                               |
| `full`     | Tümü                            | Tam kurulum                                          |

`target_os = "none"` yalnızca `bare`, `net`, `fs` ve `watch` dilimlerine izin verir: konak'a özgü `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ve `mock` çıplak makinede kullanılamaz; etkinleştirilmeye çalışıldığında `compile_error!` ile açık bir teşhis verilir.
