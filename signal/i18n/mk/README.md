[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Библиотека на hio за меѓуплатформено претресување на процесни сигнали, тепло вчитување и прингратено завршување.

Различните оперативни системи на ниско ниво понудуваат унифициран сигнален договор преку `hio_trait::SignalDriver`. На тој аска, `hio_signal` ги маскира платформените разлики и понудува перзистентен многусигнален тек, еднократни асинхрони чекања, унифициран сервисен контролен тек `Control`, меѓуниткови безбраничани знаци за вчитување и завршување, како и синхронски активирани повик-слушачи.

Вчитување и завршување, на ниво на договор, се двајте взаемно исклучени сигнални множества: Unix користи `SIGHUP` за вчитување, а Windows настан за затворање на конзолата за завршување. Демон-процесите затоа немаат да го протолкуваат затворањето на прозорецот како тепло вчитување, ниту ќе го протолкуваат висиокакот како завршување.

Повикот на `watch_with`, `ShutdownFlag::watch` или `ReloadFlag::watch` синхронски го завршува регистерирањето на OS сигнален обработувач пред враќање. Ако сигналот пристигне веднаш по враќањето, бекендот го става во редот на handle-от и не се губи во прозорецот пред првото распоредување на асинхронска задача.

## Клучни дизајнски елементи

- Нула платформи условна компилација: пакетот не содржи `#[cfg]`; пишувано е унифицирано кон `SignalDriver` и `SignalSet`.
- Континуирани чекања без губење на сигнали: `Signal` низ целиот животен век континуирано ги лашира абонираните сигнали; настаните што пристигнуваат меѓу двајте `recv` веднаш се враќаат на следното чекање.
- Унифициран контролен тек: `Control` со еден `recv` истовремено ги прима сигналите за вчитување и за завршување, ги разложува во `ControlEvent` според категоријата на сигналот; кога ист сигналот паѓа во двете множества, се третира како вчитување.
- Меѓунитково безбранично претресување: `ShutdownFlag` користи еднобајтна атомска состојба за да забележи дали завршува и конкретниот `SignalKind`; `ReloadFlag` користи монотоно растечка епоха за повеќе нитки да одржуваат сопствени курсори за проверка на вчитувања.
- Синхронско активирање за спречување на трка: отворањето на бекенд слушач е пред извршување на задачи; ако тековната нитка не работи `hio_exec` извршувач, handle-от веднаш се ослободува и се враќа `SignalError::NoRuntime`.

## Распоред на датотеки

| Датотека                | Содржина                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакетен преглед и извоз на јавни симболи.                                                            |
| `src/error.rs`      | Дефиниција на `SignalError` грешка и конверзија кон `io::Error`.                                         |
| `src/signal.rs`     | Перзистентен сигнален тек `Signal`, еднократен асинхрон чек и унифициран контролен тек `Control`.                         |
| `src/flag.rs`       | Знак за завршување `ShutdownFlag`, епоха за вчитување `ReloadFlag`, чувар на задача `SignalWatch` и повик-слушачи. |
| `examples/watch.rs` | Демонстрација на унифициран контролен тек, претресување на епоха за вчитување и знак за завршување на симулиран бекенд.                          |

## Користење и интерфејс

```rust
//! Извршување на унифициран сервисен контролен тек на детерминистички симулиран бекенд: со еден [`Control`] handle се дисперзираат настаните за вчитување и за завршување,
//! со [`ReloadFlag`] се следи епохата за вчитување меѓу нитки, а со [`ShutdownFlag`] се забележуваат сигналите за завршување.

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

/// Горна временска граница за претресувањето на нитката да чека сигнал за вчитување.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Двојцата знаци се заедничка атомска состојба; работната нитка може со независен курсор да претресува епоха за вчитување, извршувачот продолжува да го држи
  // слушачкиот handle; пред стартување на нитката прво се чита почетната епоха за да се избегне пропуск на првото вчитување при доцно стартување.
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

  // Еден контролен handle истовремено обработува две категории сигнали: при вчитување продолжува да работи, при завршување излегува.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Регистрацијата на сигнали е синхронски завршена пред првиот await; сигналот што пристигнува веднаш по враќањето се подредува од бекендот и не се губи.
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

  // Сигналите се ињектираат поединечно, а извршувачот се води меѓу двете ињекции, осигнувајќи дека секоја доставба се набљудува поединечно.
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

Демонстрацијата се извршува на детерминистички симулиран бекенд, со излез во облик на `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` е епохата што ја набљудува нитката за претресување; при поголема чекање се гледа второто вчитување, па може да биде `Some(1)` или `Some(2)`.

## Интерфејс

### Перзистентен сигнален тек

`Signal<D>` нуди `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` и `close`.

- `open` строго проверува дека множеството не е празно и дека сите сигнали се поддржани од тековниот бекенд; иначе се враќа `SignalError::EmptySet` или `SignalError::Unsupported`.
- `open_supported` го пресечува бараното множество со можностите на бекендот; кога пресекот е празен се враќа `SignalError::Unsupported`. `shutdown` одговара на `SignalSet::TERM`, `shutdown_all` на `SignalSet::SHUTDOWN`, а `reload` на `SignalSet::RELOAD`.

### Еднократен асинхрон чек

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` и `reload` го активираат handle-от за време на еден `await` и го ослободуваат при враќање или отказување. `wait_any` строго проверува внесено множество, а останатите појасни функции автоматски го филтрираат во потмножество поддржано од тековната платформа.

### Унифициран сервисен контролен тек

`Control<D>` ги спојува множеството за вчитување и множеството за завршување во иста слушачка handle.

- `open` користи комбинисано по дефолт: `SignalSet::SHUTDOWN` за завршување, `SignalSet::RELOAD` за вчитување.
- `with_set` прифаќа два сопствени множества; кога унијата е празна се враќа `SignalError::EmptySet`, кога бекендот не поддржува ниту еден се враќа `SignalError::Unsupported`.
- `set` враќа ефикасно активираниот сигнален множества.
- `recv` чека на наредниот настан и враќа `ControlEvent::Reload` или `ControlEvent::Shutdown(SignalKind)`. Кога множествата имаат пресек, тој сигнал се третира како `Reload`; Затоа сопствените множества треба да останат дисјунктни, инаку сигналот за завршување ќе се деградира во вчитување.
- За ист handle истовремено треба да има само еден `recv` во тек; водечкиот договор регистрира само еден будилник по handle.
- `close` го ослободува слушачкиот handle.

### Меѓуниткови знаци за завршување и вчитување

`ShutdownFlag` нуди `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, како и врзани за тековниот извршувач `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` е монотон бројач на епохи и нуди `new`, `epoch`, `trigger`, `changed`, `watch` и `watch_set`. `changed(&mut seen)` ја ажурира курсорот и враќа `true` кога епохата напредува; повеќе нитки, држејќи сопствени курсори, независно ја набљудуваат истата епоха на вчитување; повеќе вчитувања што пристигнуваат меѓу две претресувања се спојуваат во една набљудување, но вредноста на епохата не се губи.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` и `watch_control_with` враќаат `SignalWatch`. `watch_control_with` повикува повик-повик според `ControlEvent`, еквивалентно со синхронско отворање на `Control` и потоа пренасокување настан по настан. `SignalWatch` при деструкција ја одвојува задачата и го задржува слушачкиот handle активен; може да се повикуваат `cancel`, `abort` или `is_finished` за активно повлекување и проверка на состојба.

### Грешки

`SignalError` разликува четири видови состојби: `Io` транспарентно пренасокува грешки од основниот систем, `EmptySet` означува празно сигнално множество, `Unsupported` означува дека бекендот не го поддржува бараниот сигнал, `NoRuntime` означува дека тековната нитка не влегла во извршувачки контекст на `hio_exec`, и имплементира `From<SignalError> for io::Error`.
