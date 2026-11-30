# hio

Har yadro uchun bir xat (thread) asosidagi asinxron runtime fasadi. Ilova faqat shu bitta cratega bog'lanadi, platforma backendi kompilyatsiya davrida statik tanlanadi: Linux uchun io_uring yoki epoll, macOS uchun kqueue, Windows uchun IOCP, xom qurilma (bare-metal) uchun tizim taxtasida berilgan yakuniy sikl (completion ring).

Har qatlam zaruratga ko'ra yoqiladi: tarmoq (TCP/UDP/UDS), fayllar, DNS, TLS, HTTP mijoz, signal, taymerlar, yadrolararo jadval va kanallar. Global ish o'g'irlash (work stealing) ham, yadrolararo umumiy holat ham yo'q; har bir yadro o'z haydovchisiga, bufer pog'onasiga va vazifa navbatiga ega, yadrolararo faqat xabarlar va uyg'otish orqali hamkorlik qilinadi.

## Asosiy xususiyatlar

- Yagona bog'lanish: ilova faqat `use hio::...` yozadi, backend va soha paketlari xususiyatlar orqali statik yig'iladi, platforma tanlovi har bir chaqiruvga tushmaydi.
- Yadro bo'yicha ekskluziv: bir `Runtime` bir yadroni boshqaradi, vazifalar uchun `Send` talab qilinmaydi, haydovchi, bufer pog'onasi va navbatlar xatlararo o'tmaydi.
- Statik platforma aliaslari: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` kompilyatsiya davrida maqsad tizimiga bog'lanadi, biznes kod shunga asosan monomorfizatsiya qilinadi.
- Qurilma parametrlari: `RuntimeBuilder` oldindan belgilanganlar va qurilmalarni aniqlash asosida halqa chuqurligini, kutish usulini va bloklanadigan pog'ona chegarasini hisoblaydi, `Runtime::profile` haqiqatda amal qilayotgan qiymatlarni hisobot qiladi.
- Ikki rejim kirish nuqtasi: `Runtime::block_on` qo'lda boshqarish, `#[hio::main]` va `#[hio::test]` kompilyatsiya davrida yagona yadro yoki simmetrik ko'p yadro kirish nuqtasini yig'ishni ta'minlaydi.
- Ortogonal xususiyatlar: tarmoq, fayllar, DNS, TLS, HTTP, signal, kanallar, yadrolararo to'r — har biri alohida eshik kontrollanadi, yoqilmagan qatamlar bog'lanish grafigiga tushmaydi.
- Xom qurilma fasadi: `target_os = "none"` da `#![no_std]` + `alloc` bilan kompilyatsiya qilinadi, soha tiplari saqlanib qoladi, faqat gast uchun mo'ljallangan `Runtime` olib tashlanadi.

## Ishlatish va interfeys

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Yagona yadro runtime'i quriladi, hodisalar sikli joriy xatga bog'lanadi.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Vazifalar uchun Send shart emas, Rc va RefCell kabi yagona xat holatlarini qamrab olish mumkin.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Yagona yadro runtime'i

`Runtime::new` standart sozlamalar bilan quriladi; backend, parametrlar yoki yadroga bog'lashni ko'rsatish kerak bo'lsa `RuntimeBuilder` ishlatiladi.

- `RuntimeBuilder::new`: standart `Backend::Auto`, `ProfilePreset::Balanced`, yadroga bog'lanmaydi.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` va `Iocp`; joriy platforma qo'llab-quvvatlamaydigan sikl ko'rsatilganda `build` `Unsupported` qaytaradi.
- `preset` / `profile`: parametrlarni tanlash yoki oldindan hisoblangan `HardwareProfile` ni to'g'ridan-to'g'ri o'rnatish.
- `pin_cpu` / `pin_li` / `numa_local`: yagona mantiqiy yadro, yadrolar to'plami yoki yaqin NUMA tuginini bog'lash.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: vaqt halqasi shkalasi va halqa geometriyasi.
- `build`: `Runtime` ni yaratadi; yadro tomon rad etilgan so'rov yoki ro'yxatdan o'tish orqaga tortiladi va `profile` orqali to'g'ri hisobot qilinadi.

`Runtime` quyidagilarni taqdim etadi:

- `block_on`: joriy xatda kelajak (future) ni boshqaradi, kirish paytida faol haydovchi kontekstini o'rnatadi.
- `spawn` / `spawn_in`: `!Send` vazifalarni shu yadroning jadval guruhiga joylashtiradi, kutiladigan `JoinHandle` qaytaradi.
- `spawn_blocking`: bloklanadigan tuta (closure) ni shu yadroning kechiktirilgan ish xati pog'onasiga topshiradi.
- `set_group_share` / `group_share`: jadval guruhining adolat ulushini sozlash.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: shu yadroning haydovchisi, imkoniyatlari, parametri va uyg'otish iborasini o'qish.
- `current_driver` / `try_current_driver`: runtime ichida joriy yadro haydovchisini olish.

### Ko'p yadro va makro kirish nuqtalari

`run_each` har bir yadro uchun bog'langan `Runtime` ni quradi, bir xil tuta (closure) ni simmetrik ishga tushiradi, oxirida yadro tartibida natijalarni yig'adi.

```rust
use hio_trait::Placement;

// 4 ta yadro har biri o'z indeksini qaytaradi.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` va `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) tomonidan `macro` xususiyatida qayta eksport qilinadi. Standart `mode = "master"`; `mode = "each"` da har bir yadro bir nusxa ishga tushiradi, 0-sonli yadroning qiymati qaytariladi.

```rust
use std::io;

// Kompilyatsiya davrida yagona yadro kirish nuqtasi yig'iladi.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Qurilma parametrlari

`ProfilePreset` da `Balanced`, `Latency`, `Throughput` va `LowMemory` bor. `Runtime::profile` haydovchi tomonidan haqiqatda qabul qilingan halqa chuqurligini, `poll_mode`, `napi`, `page_byte` larni qaytaradi; yadro tomon rad etilgan so'rovlar ortiqcha qiymatlar ko'rinishida aks etadi, so'ralgan qiymat fakt sifatida yozilmaydi.

### Modullarni qayta eksport qilish

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` va `hio::tty` xususiyatlar asosida mos crate tiplarini ochadi. `hio::time` `sleep`, `timeout` va `interval` ni taqdim etadi; `hio::topo` topologiya aniqlash, mavjud yadrolar ro'yxati va yadroga bog'lashni taqdim etadi.

## Xususiyatlar eshiklashi

| Xususiyat    | Birga yoqiladigan               | Yangi imkoniyat                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standart     | `macro`                         | `Runtime`, platforma aliaslari va makro kirish nuqtasi |
| `macro`      | Yo'q                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`       | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`       | Yo'q                            | `hio::sync` yagona yadro sinxronizatsiya primirillari |
| `mesh`       | Yo'q                            | `hio::mesh` yadrolararo jadval                        |
| `chan`       | `hio_chan/rt`                   | `hio::chan` bloklanadigan va asinxron kanallar        |
| `bytes`      | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`        | Backend `net`                   | `hio::net` soket asosi                                |
| `tcp`        | `net`                           | `hio::tcp` TCP oqimi va tinglash                      |
| `udp`        | `net`                           | `hio::udp` datagramma va to'plam qabul/yuborish       |
| `uds`        | `net`                           | `hio::uds` Unix domen soketlari                        |
| `dns`        | `net`, `udp`, `sync`            | `hio::dns` tahlilchi                                   |
| `fs`         | Backend `fs`                    | `hio::fs` asinxron fayllar                             |
| `tls`        | `hio_tls/ktls`                  | `hio::tls` TLS oqimi                                   |
| `req`        | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP mijoz                                  |
| `req-json`   | `req`                           | JSON so'rov tanasi                                     |
| `signal`     | `hio_signal`                    | `hio::signal` signal oqimi                             |
| `shm`        | `chan`                          | `hio::shm` umumiy xotira                               |
| `watch`      | Backend `watch`                 | `hio::watch` katalog va montaj kuzatuv                |
| `proc`       | Backend `proc`                  | `hio::proc` farzand jarayon                           |
| `tty`        | Backend `tty`                   | `hio::tty` terminal ma'lumotlari                       |
| `ext`        | `fs`, `net` kengaytirmalar     | Kengaytirilgan fayl va soket sozlamalari              |
| `pass`       | `uds`                           | Unix domen deskriptorlarni uzatish                    |
| `bare`       | `hio_bare`                      | Xom qurilma backend                                    |
| `full`       | Barchasi                        | To'liq yig'ilish                                       |

`target_os = "none"` faqat `bare`, `net`, `fs` va `watch` bo'limlarini ruxsat etadi: gast uchun maxsus `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` va `mock` xom qurilmada ishlay olmaydi, yoqilishda `compile_error!` aniq diagnostika beradi.
