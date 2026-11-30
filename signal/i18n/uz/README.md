[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio — platformalararo jarayon signal kuzatuv, issiq qayta yuklash va muloyim to'xtatish kutubxonasi.

Pastidagi turli operatsion tizimlar `hio_trait::SignalDriver` orqali birlik signal shartnomasini taqdim etadi. Uning ustida `hio_signal` platforma farqlarini yashirib, doimiy ko'p signal oqimi, bir martalik async kutish, birlik xizmat nazorati `Control`, oralash xonalarda qulfisiz qayta yuklash va to'xtatish bayroqlari hamda sinxron qurollangan callback kuzatuvini taqdim etadi.

Qayta yuklash va to'xtatish shartnoma darajasida ikki o'zaro zid signal to'plami hisoblanadi: Unix'da `SIGHUP` qayta yuklash uchun, Windows'da konsol yopish hodisasi to'xtatish uchun ishlatiladi. Shu tufayli daemon yopish oynasini issiq qayta yuklash deb xato tushunmasligi va uzilishni to'xtatish deb xato tushunmasligi kafolatlanadi.

`watch_with`, `ShutdownFlag::watch` yoki `ReloadFlag::watch` chaqirilganda operatsion tizim signal protsessorini ro'yxatdan olish qaytarilishidan oldin sinxron tarzda bajariladi. Signal qaytarilgandan keyin darhol kelib tushsa, uni backend handle navbatiga joylaydi va async vazifa birinchi marta jadvalga tushishidan oldingi oyna davrida yo'qolishiga yo'l bermaydi.

## Dizayn nuqtalari

- Nol platforma sharoitli kompilyatsiya: paktda `#[cfg]` yo'q, hamma narsa `SignalDriver` va `SignalSet` ga qaratib yozilgan.
- Uzluksiz kutishda signal yo'qolmaydi: `Signal` o'z umr davomida abunona signalni doimiy ushlab turadi, ikkita `recv` orasida kelib tushgan hodisalar keyingi kutishda darhol qaytariladi.
- Birlik nazorat oqimi: `Control` bitta `recv` orqali qayta yuklash va to'xtatish signalini bir vaqtda qabul qilib, signal turiga ko'ra `ControlEvent` ga tushiradi; bir xil signal ikkala to'plamga ham tushsa, qayta yuklash sifatida ishlanadi.
- Oralash xonalarda qulfisiz so'rov: `ShutdownFlag` bitta baytli atom holat orqali to'xtatilganligi va aniq `SignalKind` ni yozib boradi, `ReloadFlag` esa monoton o'suvchi avlod orqali bir nechta xonaga har bir o'z kursori bilan qayta yuklashni mustaqil tekshirish imkonini beradi.
- Sinxron qurollash yarishning oldini oladi: backend kuzatuvini ochish vazifa tug'ilishidan oldin bajariladi; agar joriy xonada `hio_exec` ijrochisi ishlayotirmagan bo'lsa, handle darhol chetlashtiriladi va `SignalError::NoRuntime` qaytariladi.

## Fayllar tuzilishi

| Fayl                | Mazmun                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paket darajasidagi umumiy tavsif va ochiq simvollarni eksport qilish.              |
| `src/error.rs`      | `SignalError` xatoliklar ta'rifi va `io::Error` ga o'tkazish.                     |
| `src/signal.rs`     | Doimiy signal oqimi `Signal`, bir martalik async kutish va birlik nazorat oqimi `Control`. |
| `src/flag.rs`       | To'xtatish bayrogi `ShutdownFlag`, qayta yuklash avlozi `ReloadFlag`, vazifa garsi `SignalWatch` va callback kuzatuvi. |
| `examples/watch.rs` | Simulyatsion backendda birlik nazorat oqimi, qayta yuklash avlozi so'rovi va to'xtatish bayrog'i demo. |

## Foydalanish va interfeys

```rust
//! Aniq simulyatsion backendda birlik xizmat nazorat oqimini ishga tushirish: bitta [`Control`] handle orqali qayta yuklash va to'xtatish hodisalarini taqsimlash,
//! [`ReloadFlag`] oralash xonalarda qayta yuklash avlozini kuzatish, [`ShutdownFlag`] orqali to'xtatish signalini yozish.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// So'rov xonasining qayta yuklash signalini kutish uchun vaqt o'tish chegarasi.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ikkala bayrok ham umuman olinadigan atom holat hisoblanadi; ish xonalari mustaqil kursor orqali qayta yuklash avlozini so'rashlari mumkin, ijrochi esa
  // kuzatish handle ni saqlab boradi; xonani ishga tushirishdan oldin boshlang'ich avlodni o'qish kerak, bu xona kech ishga tushganda birinchi qayta yuklashni o'tkazib yubormasligi uchun.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Bitta nazorat handle ikki turdagi signalni bir vaqtda ishlaydi: qayta yuklash kelganda ishlashni davom ettirish, to'xtatish kelganda chiqish.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal ro'yxatdan olish birinchi await dan oldin sinxron tarzda bajariladi; qaytarilgandan keyin darhol kelgan signalni backend navbatga qo'yadi va yo'qolishiga yo'l bermaydi.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Signalni birma-bir kiritish va ikkita kirish orasida ijrochini harakatga keltirish, har bir yetkazib berish alohida kuzatilib turishini ta'minlash.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demo aniq simulyatsion backendda ishlaydi, chiqariladigan matn ko'rinishi `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` — so'rov xonasida kuzatilgan avlod; ikkinchi qayta yuklashni ko'rish uchun uzoqroq kutish kerak, shuning uchun qiymat `Some(1)` yoki `Some(2)` bo'lishi mumkin.

## Interfeys

### Doimiy signal oqimi

`Signal<D>` quyidagilarni taqdim etadi: `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` va `close`.

- `open` to'plamning bo'sh emasligini va barcha signalning joriy backend tomonidan qo'llab-quvvatlanishini qat'iy tekshiradi, aks holda mos ravishda `SignalError::EmptySet` yoki `SignalError::Unsupported` qaytaradi.
- `open_supported` so'ralgan to'plam va backend imkoniyatlarining kesishmasini hisoblaydi; kesishma bo'sh bo'lsa `SignalError::Unsupported` qaytariladi; `shutdown` — `SignalSet::TERM` ga, `shutdown_all` — `SignalSet::SHUTDOWN` ga, `reload` — `SignalSet::RELOAD` ga mos keladi.

### Bir martalik async kutish

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` va `reload` bitta `await` davomida handle ni qurollaydi va qaytarish yoki bekor qilishda chetlashtiradi. `wait_any` kiritilgan to'plamni qat'iy tekshiradi, qolgan qulay funksiyalar esa joriy platforma tomonidan qo'llab-quvvatlanadigan qism to'plamini avtomatik saralaydi.

### Birlik xizmat nazorat oqimi

`Control<D>` bitta qayta yuklash to'plami va bitta to'xtatish to'plamini bir xil kuzatish handle ga birlashtiradi.

- `open` defolt kombinatsiyasidan foydalanadi: to'xtatish uchun `SignalSet::SHUTDOWN`, qayta yuklash uchun `SignalSet::RELOAD`.
- `with_set` o'zlashtirilgan ikki to'plamni qabul qiladi; birlashma bo'sh bo'lsa `SignalError::EmptySet`, backend bittasini ham qo'llab-quvvatlamasa `SignalError::Unsupported` qaytariladi.
- `set` haqiqatan qurollangan signal to'plamini qaytaradi.
- `recv` keyingi hodisani kutadi va `ControlEvent::Reload` yoki `ControlEvent::Shutdown(SignalKind)` ni qaytaradi. To'plamlar kesishganda shu signal `Reload` sifatida ishlanadi, shuning uchun o'zlashtirilgan to'plamlar kesishtirilmagani maqul, aks holda to'xtatish signali qayta yuklashga pastlashtiriladi.
- Bitta handle da bir vaqtda faqat bitta `recv` bo'lishi kerak, harakat shartnomasi har bir handle uchun faqat bitta uyg'otuvchini ro'yxatga oladi.
- `close` kuzatish handle ni chetlashtiradi.

### Oralash xonalarda to'xtatish va qayta yuklash bayroqlari

`ShutdownFlag` quyidagilarni taqdim etadi: `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, hamda joriy ijrochiga bog'langan `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` monoton avlod hisoblagichi bo'lib, `new`, `epoch`, `trigger`, `changed`, `watch` va `watch_set` ni taqdim etadi. `changed(&mut seen)` avlod sur'atlanganda kursori yangilanadi va `true` qaytaradi; bir nechta xona har biri o'z kursoriga ega bo'lib bitta qayta yuklashni mustaqil kuzatishlari mumkin, ikki so'rov orasida kelib tushgan bir nechta qayta yuklash bitta kuzatuvga birlashtiriladi, ammo avlod qiymati yo'qolmaydi.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` va `watch_control_with` `SignalWatch` qaytaradi. `watch_control_with` `ControlEvent` asosida callback qo'ydan qaytadi, bu sinxron ravishda `Control` ni ochish va har bir hodisani ketma-ket uzatishga tengdir. `SignalWatch` yo'q qilinganda vazifa ajratiladi va kuzatuv saqlanib qoladi; shuningdek `cancel`, `abort` yoki `is_finished` orqali faol ravishda himoyani olib tashlash va holatni so'rov qilish mumkin.

### Xatoliklar

`SignalError` to'rt xil holatni farqlaydi: `Io` pastki qatlamdagi tizim xatoliklarini shaffof uzatadi, `EmptySet` bo'sh signal to'plamini bildiradi, `Unsupported` backend so'ralgan signalni qo'llab-quvvatlamasligini bildiradi, `NoRuntime` joriy xonaning `hio_exec` ijro kontekstiga kirishmaganini bildiradi va `From<SignalError> for io::Error` ni amalga oshiradi.
