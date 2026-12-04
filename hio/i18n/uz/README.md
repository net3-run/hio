# hio

Har bir yadro uchun bitta oqimli asinxron ish vaqti fasadasi. Ilova faqat shu bitta kratga bog'lanadi, platforma backendlari kompilyatsiya vaqtida statik tanlanadi: Linux uchun io_uring yoki epoll, macOS uchun kqueue, Windows uchun IOCP, yalang'och uskuna uchun plata taqdim etgan tugatish xalqasi.

Ilova nomi ham, kutubxona nomi ham `hio`. Rejalashtirish guruhi, kanal turi belgilari va kTLS o'zgartirishlari kabi ulanish belgilari `#[doc(hidden)]un` deb belgilangan; `DriverCfg`, `PollMode` kabi backend shartnomalari `hio::r#trait` orqali ochib beriladi, ommaviy yuz quyidagi modullar bilan belgilanadi.

Har qatlam zaruratga ko'ra yoqiladi: tarmoq (TCP/UDP/UDS), fayllar, DNS, TLS, HTTP mijoz, signal, taymerlar, yadrolararo jadval va kanallar. Global ish o'g'irlash (work stealing) ham, yadrolararo umumiy holat ham yo'q; har bir yadro o'z haydovchisiga, bufer pog'onasiga va vazifa navbatiga ega, yadrolararo faqat xabarlar va uyg'otish orqali hamkorlik qilinadi.

## Asosiy xususiyatlar

- Yagona bogʻliqlik: ilova faqat `use hio::...` yozadi, backend va soha paketlari xususiyatlar orqali statik yigʻiladi, platforma tanlovi har bir qoʻngʻiroqqa tushmaydi.
- Yadro bo'yicha ekskluziv: bir `Runtime` bir yadroni boshqaradi, vazifalar uchun `Send` talab qilinmaydi, haydovchi, bufer pog'onasi va navbatlar xatlararo o'tmaydi.
- Statik platforma taxalluslari: `PlatPlatform`, `PlatDriver` va `PlatTopo` maqsadli tizimga kompilyatsiya vaqtida bog'lanadi, biznes kod bu asosda monomorfizatsiya qilinadi; `PlatWake` — `local_wake` qaytargan uyg'otish dastasi.
- Qurilma parametrlari: `RuntimeBuilder` oldindan belgilanganlar va qurilmalarni aniqlash asosida halqa chuqurligini, kutish usulini va bloklanadigan pog'ona chegarasini hisoblaydi, `Runtime::profile` haqiqatda amal qilayotgan qiymatlarni hisobot qiladi.
- Ikki rejimli kirish nuqtasi: `Runtime::block_on` qoʻlda boshqariladi, `#[hio::main]` va `#[hio::test]` kompilyatsiya davrida yadroli yoki simmetrik koʻp yadroli kirish nuqtasini yigʻadi.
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
- `spawn` / `spawn_in`: `!Send` vazifalarini joriy yadroning rejalashtirish guruhiga navbatga qo'yadi va kutish mumkin bo'lgan `JoinHandle` qaytaradi; rejalashtirish guruhi va ulush sozlagichlari `hio::rt::tuning` dan olinadi.
- `spawn_blocking`: bloklanadigan tuta (closure) ni shu yadroning kechiktirilgan ish xati pog'onasiga topshiradi.
- `set_group_share` / `group_share`: jadval guruhining adolat ulushini sozlash.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: shu yadroning haydovchisi, imkoniyatlari, parametri va uyg'otish iborasini o'qish.
- `current_driver` / `try_current_driver`: runtime ichida joriy yadro haydovchisini olish.

### Qat'iy (fiksirlangan) bufer

`hio::fs` backendi tomonidan allaqachon amalga oshirilgan ro'yxatdan o'tkazilgan bufer o'qish-yozishlarini ochib beradi, chaqiruvchi tomonga `io_uring` turlarini nomlash shart emas:

- `fixed_buf`: joriy drayver buferni ro'yxatdan o'tkazish uchun qat'iy (fiksirlangan)mi yoki yo'qmi; `epoll`, `kqueue` va IOCP uchun `false` qaytaradi, yalang'och uskuna bu fasad guruhini taqdim etmaydi.
- `register_buf_li` / `unregister_buf_li`: uzluksiz xotira bo'lagini qat'iy bufer sifatida ro'yxatdan o'tkazadi; ro'yxatdan o'tkazish davomida bu xotira bo'lagi bo'shatilmasligi yoki qayta taqsimlanmasligi kerak.

Ro'yxatdan o'tkazilgandan so'ng, oddiy `read_at` / `write_at` buferi to'liq ro'yxatdan o'tkazish uyasiga tushsa, avtomatik ravishda `READ_FIXED` / `WRITE_FIXED` ga o'zgartiriladi; tashqarida qolgan buferlar oddiy yo'ldan davom etadi. Qat'iy (fiksirlangan) uzatishlar bufer egaligini saqlab qoladi, kelajak (future) bekor qilinsa, drayver buferni tugagunga qadar saqlaydi, shuning uchun qo'shimcha yalang'och ko'rsatkich interfeysi kerak emas. Ro'yxatdan o'tkazish muvaffaqiyatsizligining keng tarqalgan sababi yadroning locked-memory limitidir; bu holda `fixed_buf` hali ham `true` bo'ladi, chaqiruvchi tomon `register_buf_li` qaytgan qiymatga qarab ro'yxatdan o'tkazishni davom ettirishni hal qilishi kerak. `unregister_buf_li` — `unsafe`: ro'yxatdan o'chirish faqat barcha qat'iy uzatishlar tugagandan keyin amalga oshirilishi kerak.

### Ko'p yadro va makro kirish nuqtalari

`run_each` har bir yadro uchun bog'langan `Runtime` ni quradi, bir xil tuta (closure) ni simmetrik ishga tushiradi, oxirida yadro tartibida natijalarni yig'adi.

```rust
use hio_trait::Placement;

// 4 ta yadro har biri o'z indeksini qaytaradi.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` va `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) tomonidan `macro` xususiyati ostida qayta eksport qilinadi. Standart `mode = "master"`; `mode = "each"` boʻlganda har bir yadro bir nusxada ishlaydi va 0-yaning qiymatini qaytaradi.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` va `hio::tty` xususiyatga qarab mos crate turlarini ochib beradi. `hio::rt` `Runtime`, `CoreCtx`, `run_each` va statik platforma aliaslarini taqdim etadi; uning `tuning` qism moduli jadval guruhlari, preemptsiya va yadro holati sozlashini ochib beradi. `hio::r#trait` `DriverCfg`, `PollMode` va `SetupTier` kabi orqa qism shartlarini taqdim etadi. `hio::time` `sleep`, `timeout` va `interval` ni taqdim etadi. `hio::topo` topologiya aniqlash, ishlaydigan yadrolar ro'yxati va yadroga bog'lashni taqdim etadi. `hio::tcp` qo'shimcha ravishda `listen`, `listen_reused`, `connect` va `connect_host` ni taqdim etadi. `hio::idle` `idle-poll` xususiyati ostida `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` va `idle_set_on` ni taqdim etadi. `hio::dns` `tcp` xususiyati ostida `connect_happy` va `connect_happy_with` ni qayta eksport qiladi. `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` va `ktls_compiled` ni qayta eksport qiladi.

## Xususiyatlar eshiklashi

| Xususiyat    | Birga yoqiladigan               | Yangi imkoniyat                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standart     | `macro`                         | `Runtime`, platforma aliaslari va makro kirish nuqtasi |
| `macro`    | Yoʻq                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Yoʻq                           | `hio::sync` yadroli sinxronizatsiya primitivlari     |
| `mesh`     | Yoʻq                           | `hio::mesh` yadrolararo jadvalash                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` bloklovchi va asinxron kanallar         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` socket asosi                              |
| `tcp`      | `net`                           | `hio::tcp` TCP oqimi va tinglash                    |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` yuqori zichlikdagi bo'sh TCP to'plam dinitsulashi (odatli issik yo'l xarajatsiz) |
| `udp`      | `net`                           | `hio::udp` datagram va toʻplamli yuborish/olish     |
| `uds`      | `net`                           | `hio::uds` Unix sohasi socketlari                   |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` parser                                    |
| `fs`       | backend `fs`                    | `hio::fs` asinxron fayllar                          |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS oqimi                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP mijoz                                |
| `req-json`   | `req`                           | JSON so'rov tanasi                                     |
| `signal`   | `hio_signal`, orqa qism `signal`     | `hio::signal` signal oqimi                                 |
| `shm`      | `chan`                          | `hio::shm` umumiy xotira                             |
| `watch`    | backend `watch`                 | `hio::watch` katalog va mount kuzatuv                |
| `proc`     | backend `proc`                  | `hio::proc` farzand jarayon                          |
| `tty`      | backend `tty`                   | `hio::tty` terminal maʼlumotlari                     |
| `ext`        | `fs`, `net` kengaytirmalar     | Kengaytirilgan fayl va soket sozlamalari              |
| `pass`       | `uds`                           | Unix domen deskriptorlarni uzatish                    |
| `bare`     | `hio_bare`                      | bare-metal backend                                    |
| `full`       | Barchasi                        | To'liq yig'ilish                                       |

`target_os = "none"` faqat `bare`, `net`, `fs` va `watch` bo'limlarini ruxsat etadi: gast uchun maxsus `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` va `mock` xom qurilmada ishlay olmaydi, yoqilishda `compile_error!` aniq diagnostika beradi.
