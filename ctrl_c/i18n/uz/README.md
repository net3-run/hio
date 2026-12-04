# hio_ctrl_c

Terminal interfeysi, o'yin sikli yoki renderlash dastlari odatda kadr o'rtasida `.await` qila olmaydi; jarayon `Ctrl+C` olganda chiqish yarim yo'lda to'xtatiladi va terminal holatini tiklashga vaqt yetmaydi.

`hio_ctrl_c` [hio](https://crates.io/crates/hio) runtime uchun bir marta ishlaydigan signal kuzatuvchi o'rnatadi; `Ctrl+C` (va Unix'da `SIGTERM`) yadrolar orasida baham hisoblanadigan qulfsiz latch'da yoziladi, biznes kodi har kadr so'ngida faol ravishda pollovlash kifoya.

Signalni ushlash faqat yakunlash vaqtini kechiktiradi, chiqish so'rovini yutmaydi: signal aniqlangandan so'ng terminalni tiklash, progress saqlash yoki to'g'ridan-to'g'ri chiqishni chaqiruvchi tomon hal qiladi.

## Foydalanish

Demo kod [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) da joylashgan.

Ishga tushirish buyrug'i: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C ni kutib natijani xabar qilish
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` hio runtime ichida ishlatilishi shart; `false` qaytsa, hozirgi runtime yo'qligini bildiradi va operatsion tizim standart xulqati o'zgarmay qoladi.

### Kadr siklida pollovlash

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Bir kadr chizish, so'ngra uzilish kelib tushganini tekshirish
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` faqat bitta acquire o'qish amali bajaradi, ajratib olish yoki qulflash yo'q; issiq yo'l har kadrda chaqirilishi mumkin.

### Yadrolar orasida xabarlash

`flag()` pastki darajadagi `hio::signal::ShutdownFlag` ni qaytaradi; klonlash narxi — bitta referens hisob, boshqa ijro yadroga yoki bloklanadigan oqimga pollovlash uchun uzatish mumkin.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag ni chiqishni sezishi kerak bo'lgan boshqa yadroga berish
  while !flag.hit() {
    // ...
  }
}
```

### Chiqishdan oldin bir marta tozalash

`watch_with` signal birinchi marta kelganda closure chaqiradi; terminalni tiklash, diskka yozish yoki statistika chop etish uchun mos; takroriy signal yana ishlamasligi kerak.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminalni tiklash, progress saqlash
  }));
  // Asosiy sikl
}
```

Unix `SIGTERM` ni ham bir vaqtda kuzatish kerak bo'lsa, `watch_shutdown` yoki `watch_shutdown_with` dan foydalaning.

## Interfeys

### CtrlC

Klonlash mumkin bo'lgan latch va kuzatuv kiritish nuqtasi.

- `CtrlC::new()`: bo'sh latch yaratadi, signal handler o'rnatmaydi.
- `watch()`: joriy hio runtime'da `Ctrl+C` kuzatuvini o'rnatadi, muvaffaqiyat bilan o'rnatilganini qaytaradi.
- `watch_shutdown()`: qo'shimcha ravishda Unix `SIGTERM` ni kuzatadi, Windows'da faqat `Ctrl+C` ni kuzatadi.
- `hit()`: latch signal yoki qo'lda so'rov bilan qo'yilgan bo'lishini tekshiradi.
- `set()`: qo'lda qo'yish; test, o'zlashtirilgan tugma yoki boshqa chiqish manbalarini oldinga yuborish uchun ishlatiladi.
- `flag()`: pastki darajadagi `ShutdownFlag` ni klonlaydi, boshqa yadrolar pollovlashi uchun.

`watch` / `watch_shutdown` har bir chaqiruvda mustaqil kuzatuv vazifasini o'rnatadi; vazifa joriy runtime ga tegishli bo'lib, runtime hayot sikli davomida saqlanadi.

### watch_with va watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Joriy runtime'da kuzatuvni o'rnatadi va signal birinchi marta kelganda `on_signal` ni bir marta bajaradi. Closure signal vazifasida ishlaydi, bloklanmasligi kerak; asinxron tozalash kerak bo'lsa, kanal orqali biznes vazifasini uyghotish lozim.

`false` qaytsa, hozirgi hio runtime yo'qligini bildiradi, kuzatuv o'rnatilmagan.

## hio::signal bilan munosabat

Latch to'g'ridan-to'g'ri `hio::signal::ShutdownFlag` dan foydalanadi, ikkinchi kanal yoki qulf to'plami yo'q:

- `CtrlC` faqat `ShutdownFlag` ning ingichka qoplamasi bo'lib, `watch` da joriy runtime haydovchini topishdan mas'ul.
- Signal backend, takrorlanishdan saqlash va yadrolar orasida uyghotish `hio::signal` tomonidan ta'minlanadi; bu crate hech qanday global holat ro'yxatidan o'tkazmaydi.
- Unix va Windows qo'llab-quvvatlanadi; boshqa maqsadlar kompilyatsiya vaqtida xato beradi.
