[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio-ын платформ зээрд процессийн дохиог хянах, дулаан дахин ачаалал болон эмхтэй зогсолтын сан.

Доорх өөр өөр ОС-ууд `hio_trait::SignalDriver` ашиглан гадна талд нэгдсэн дохионы гэрээ өгдөг. Үүний дээр `hio_signal` платформын ялгааг далдлан, тогтвортой олон дохионы урсгал, нэг удаагийн асинхрон хүлээлт, нэгдэн үйлчилгээний удирдлагын урсгал `Control`, хөшүүрэл зээрд хөшиглөлгүй дахин ачаалал ба зогсолтын тэмдэглэгээ, мөн синхрон бусарсан колбэк хяналт өгдөг.

Дулаан дахин ачаалал ба зогсолт нь гэрээний түвшинд хоёр бие биетэйгээ утгатай дохионы олонлог: Unix-д `SIGHUP`-аар дахин ачаалал, Windows-д консолын хаах үйл явдалаар зогсолт. Тиймээр демон процесс хаах цонгыг дулаан дахин ачаалал гэж алдаагаар ойлгохгүй, мөн салгах үйлдлийг зогсолт гэж ойлгохгүй.

`watch_with`, `ShutdownFlag::watch` эсвэл `ReloadFlag::watch` дуудахад буцаж ирэхээс өмнө ОС-ын дохионы боловсруулагчийг синхрон бүртгэнэ. Хариу буцаад шууд ирсэн дохио хэрхээд хэрэгслийн цуваанд оруулах ба асинхрон байдлын анхны зохион байгуулалтас өмнөх завсарлагад алдагдахгүй.

## Дизайны суурь зарчим

- Тэг платформын нөхцөл бүсэл: багт `#[cfg]` байхгүй, `SignalDriver` ба `SignalSet`-д нэгдсэн зарчимд зориулж бичсэн.
- Үргэлжлэх хүлээлтэнд дохио алдагдахгүй: `Signal` нь амьдралын хугацаанд хамгийн дээрх дохиог үргэлжлэн тавьж, хоёр `recv` завсарт ирсэн үйл явдал дараагийн хүлээлгийн үед шууд буцаж ирнэ.
- Нэгдэн удирдлагын урсгал: `Control` нь нэг `recv`-д дахин ачаалал ба зогсолтын дохиог илрүүлж, дохионы ангилалаар `ControlEvent` болгон тайлбарладаг; ижил дохио хоёр олонлогт илрүүлсэн үед дахин ачаалалаар тооцогдоно.
- Хөшүүрэл зээрд хөшиглөлгүй хяналт: `ShutdownFlag` нь нэг хэвтэр атомийн төлөв дээр зогсолт болон тодорхой `SignalKind`-ийг бүртгэдэг, `ReloadFlag` нь нэг чиглэлээр нэмэгдэх үеийн утгыг ашиглан олон хөшүүрэл тус бүрд сүлжээг хянахад хэрэглэдэг.
- Синхрон бусарсан ухуул сэргийлэх: хэрхээд хяналтыг ажлыг үүсгэхээс өмнө нээдэг; хэрэв орчин хөшүүрэлд `hio_exec` гүйцэтгэгч ажиллаж байгаагүй бол хэрэгслийг шууд чөлөөлж `SignalError::NoRuntime` буцаана.

## Файлын бүтэц

| Файл                | Агуулга                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Багийн түвшинд хязгаарлалт ба нийтлэг тэмдэгийн экспорт.                            |
| `src/error.rs`      | `SignalError` алдааны тодорхойлолт ба `io::Error`-д хөрвүүлэлт.                    |
| `src/signal.rs`     | Тогтвортой дохионы урсгал `Signal`, нэг удаагийн асинхрон хүлээлт ба нэгдэн удирдлагын урсгал `Control`. |
| `src/flag.rs`       | Зогсолтын тэмдэглэгээ `ShutdownFlag`, дахин ачааллын үе `ReloadFlag`, ажлын бамбаан `SignalWatch` ба колбэк хяналт. |
| `examples/watch.rs` | Загвар хэрхээд дээр нэгдэн удирдлагын урсгал, дахин ачааллын үеийн хяналт ба зогсолтын тэмдэглэгээ дэлгэрэнгүй. |

## Хэрэглээ ба интэрфейс

```rust
//! Тогтмол загвар хэрхээд дээр нэгдэн үйлчилгээний удирдлагын урсгалыг гүйцэтгэх: нэг [`Control`] хэрэгслээр дахин ачаалал ба зогсолтын үйл явдлыг илрүүлж,
//! [`ReloadFlag`] ашиглан хөшүүрэл зээрд дахин ачааллын үеийг хянах, [`ShutdownFlag`] дээр зогсолтын дохиог бүртгэх.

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

/// Хяналтын хөшүүрэл дахин ачааллын дохиог хүлээх хугацааны дээд хязгаар.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Хоёр тэмдэглэгээ нь хуваасан атомийн төлөв, ажилч хөшүүрэл сүлжээгээр дахин ачааллын үеийг хянах боломжтой, гүйцэтгэгч
  // хяналтын хэрэгсэл; хөшүүрэл эхлүүлэхийн өмнө анхны үеийг унш, хөшүүрэл хойхон эхлэхэд анхны дахин ачааллыг алдахаас сэргийл.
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

  // Нэг удирдлагын хэрэгсэл хоёр төрлийн дохиог зэрэг боловсруулна: дахин ачаалал ирсэн үед үргэлжлүүлж, зогсолт ирсэн үед гарах.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Дозиог илрүүлэхийн өмнө синхрон бүртгэл хийх, буцаж ирсэн удаад ирсэн дохио хэрхээд цуваанд оруулах ба алдагдахгүй.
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

  // Дозиог тус бүр илрүүлж, хоёр илрүүлэлт завсарт гүйцэтгэгчийг хөдөлгөж, тус бүр илрүүлэлт тусдаа ажиглагдахыг ханга.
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

Дэлгэрэнгүй нь тогтмол загвар хэрхээд дээр гүйцэгдэх, гаралгааны хэлбэр нь `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` байна. `polled` нь хяналтын хөшүүрэл илрүүлсэн үе, илүү удаан хүлээхэд хоёр дахин ачааллыг харах тул `Some(1)` эсвэл `Some(2)` байж болно.

## Интэрфейс

### Тогтвортой дохионы урсгал

`Signal<D>` нь `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ба `close` өгнө.

- `open` нь олонлог хоосон биш бөгөөд бүх дохио одоогийн хэрхээд дэмжигдэж байгааг хатуу шалгах, өөрөөр бол `SignalError::EmptySet` эсвэл `SignalError::Unsupported` буцаана.
- `open_supported` нь хүссэн олонлог ба хэрхээд чадварын огтлолыг олох, огтлол хоосон үед `SignalError::Unsupported` буцаана; `shutdown` нь `SignalSet::TERM`, `shutdown_all` нь `SignalSet::SHUTDOWN`, `reload` нь `SignalSet::RELOAD`-тэй тэнцүү.

### Нэг удаагийн асинхрон хүлээлт

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ба `reload` нь нэг `await` хугацаанд хэрэгслийг бусардаг ба буцлах эсвэл цуцлахад чөлөөлнө. `wait_any` нь оролтын олонлогыг хатуу шалгах, бусад амжилтай функцүүд автоматаар одоогийн платформ дэмждэг дорой олонлог болгоно.

### Нэгдэн үйлчилгээний удирдлагын урсгал

`Control<D>` нь нэг дахин ачааллын олонлог ба нэг зогсолтын олонлогыг ижил хяналтын хэрэгслүүдэд нэгтгэнэ.

- `open` нь санамсаргүй зохиол: `SignalSet::SHUTDOWN` зогсолт, `SignalSet::RELOAD` дахин ачаалал.
- `with_set` нь өөрийн олонлогыг хоёрыг хүлээн зөвшөөрнө; нэгдлэгийн нэгдэл хоосон бол `SignalError::EmptySet`, хэрхээд аль ч дэмжихгүй бол `SignalError::Unsupported` буцаана.
- `set` нь бодит бусарсан дохионы олонлогыг буцаана.
- `recv` нь дараагийн үйл явдлыг хүлээх, `ControlEvent::Reload` эсвэл `ControlEvent::Shutdown(SignalKind)` буцаана. Олонлогид огтлол байгаа үед тэр дохиог `Reload`-аар боловсруулах, тиймээ өөрийн олонлогыг огтлолцохгүй байх ёстой, өөрөөр бол зогсолтын дохиог дахин ачаалалд бууруулах болно.
- Ижил хэрэгслийг зэрэг нэг `recv`-д зөвхөн нэг байх ёстой, драйв гэрээ нь хэрэгслээр нэг охиргож байгааг бүртгэдэг.
- `close` нь хяналтын хэрэгслийг чөлөөлнө.

### Хөшүүрэл зээрд зогсолт ба дахин ачааллын тэмдэглэгээ

`ShutdownFlag` нь `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, мөн орчин гүйцэтгэгчтэй холбогдсон `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` өгнө.

`ReloadFlag` нь нэг чиглэлээр нэмэгдэх үеийн тоологч, `new`, `epoch`, `trigger`, `changed`, `watch` ба `watch_set` өгнө. `changed(&mut seen)` нь үе нэмэгдэхэд сүлжээг шинэчлэж `true` буцаана; олон хөшүүрэл тус бүрд сүлжээ барьдаг ба тусдаа дахин ачааллыг ажиглаж, хоёр хяналтын завсарт ирсэн олон дахин ачааллыг нэг ажиглалтанд нэгтгэнэ, гэхдээ үеийн утга алдагдахгүй.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ба `watch_control_with` нь `SignalWatch` буцаана. `watch_control_with` нь `ControlEvent`-д колбэк, синхрон `Control` нээж үйл явдлыг илрүүлэхтэй тэнцүү. `SignalWatch` дараах үед ажил салдаг ба хяналт үйлчлэлтэй байнга, мөн `cancel`, `abort` эсвэл `is_finished` дуудахад идэвхтэй хамгаалалтаа цуцлах ба төлөвийг асуулах боломжтой.

### Алдаа

`SignalError` нь дөрвөн төрлийн төлөвийг ялгах: `Io` нь доорх системийн алдааг тодорхой дамжуулах, `EmptySet` нь хоосон дохионы олонлогийг илрүүлэх, `Unsupported` нь хэрхээд хүссэн дохиог дэмжихгүй байгааг илрүүлэх, `NoRuntime` нь орчин хөшүүрэл `hio_exec` гүйцэтгэх контекстэд ороогүйг илрүүлэх ба `From<SignalError> for io::Error` хэрэгжүүлэх.
