[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Библиотека для hio: межпроцессное прослушивание сигналов, горячая перезагрузка и корректное завершение в кроссплатформенной среде.

Различные операционные системы на нижнем уровне предоставляют единый контракт сигналов через `hio_trait::SignalDriver`. На этом фундаменте `hio_signal` абстрагирует платформенные различия, предоставляя персистентный многоканальный потоковый сигнал, одноразовое асинхронное ожидание, единый управляющий поток службы `Control`, межпоточные бесблокировочные флаги перезагрузки и остановки, а также синхронно активируемое callback-прослушивание.

На уровне контракта перезагрузка и остановка — это два взаимоисключающих набора сигналов: в Unix для перезагрузки используется `SIGHUP`, в Windows — событие закрытия консоли для остановки. Благодаря этому демон не ошибочно интерпретирует закрытие окна как горячую перезагрузку и не путает сигнал разрыва со стоп-командой.

Вызов `watch_with`, `ShutdownFlag::watch` или `ReloadFlag::watch` синхронно завершает регистрацию обработчика сигналов ОС до возврата. Если сигнал поступает сразу после возврата, backend выставляет его в очередь дескриптора, и он не теряется в промежутке до первого планирования асинхронной задачи.

## Ключевые архитектурные решения

- Нулевая платформенная условная компиляция: внутри пакета нет `#[cfg]`, код написан единообразно для `SignalDriver` и `SignalSet`.
- Непрерывное ожидание без потери сигналов: `Signal` на протяжении всего жизненного цикла фиксирует подписанные сигналы; события, поступившие между двумя вызовами `recv`, немедленно возвращаются при следующем ожидании.
- Единый управляющий поток: `Control` одним вызовом `recv` принимает сигналы перезагрузки и остановки, разбирая их в `ControlEvent` по категории; если сигнал попадает в оба набора одновременно, он обрабатывается как перезагрузка.
- Межпоточная бесблокировочная выборка: `ShutdownFlag` использует однобайтовое атомарное состояние для фиксации факта остановки и конкретного `SignalKind`, а `ReloadFlag` — монотонно возрастающее поколение, позволяющее нескольким потокам независимо поддерживать курсоры проверки перезагрузки.
- Синхронная активация для предотвращения гонок: открытие backend-прослушивания выполняется до порождения задачи; если в текущем потоке не запущен исполнитель `hio_exec`, дескриптор немедленно освобождается и возвращается `SignalError::NoRuntime`.

## Структура файлов

| Файл                | Содержание                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Общее описание пакета и экспорт публичных символов.                                 |
| `src/error.rs`      | Определение ошибки `SignalError` и преобразование в `io::Error`.                    |
| `src/signal.rs`     | Персистентный потоковый сигнал `Signal`, одноразовое асинхронное ожидание и единый управляющий поток `Control`. |
| `src/flag.rs`       | Флаг остановки `ShutdownFlag`, поколение перезагрузки `ReloadFlag`, охранник задачи `SignalWatch` и callback-прослушивание. |
| `examples/watch.rs` | Демонстрация работы единого управляющего потока, выборки поколения перезагрузки и флага остановки на имитационном backend. |

## Использование и интерфейс

```rust
//! Запуск единого управляющего потока службы на детерминированном имитационном backend: распределение событий перезагрузки и остановки через единственный дескриптор [`Control`],
//! отслеживание поколения перезагрузки между потоками с помощью [`ReloadFlag`] и фиксация сигнала остановки через [`ShutdownFlag`].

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

/// Максимальное время ожидания сигнала перезагрузки в потоке выборки.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Оба флага представляют собой общий атомарный статус; рабочие потоки могут опрашивать поколение перезагрузки через независимые курсоры, при этом исполнитель продолжает удерживать
  // дескриптор прослушивания; перед запуском потока сначала считывается начальный поколенческий номер, чтобы избежать пропуска первой перезагрузки при позднем запуске потока.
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

  // Одиночный управляющий дескриптор одновременно обрабатывает два типа сигналов: при получении перезагрузки — продолжение работы, при получении остановки — выход.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Регистрация сигналов синхронно завершается до первого await; сигналы, поступившие сразу после возврата, выставляются backend в очередь и не теряются.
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

  // Поочерёдное внедрение сигналов с приведением исполнителя в движение между двумя внедрениями, чтобы каждое поступление фиксировалось отдельно.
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

Демонстрация выполняется на детерминированном имитационном backend, вывод имеет вид `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` — поколение, зафиксированное потоком выборки; при более длительном ожидании будет видна вторая перезагрузка, поэтому значение может быть `Some(1)` или `Some(2)`.

## Интерфейс

### Персистентный потоковый сигнал

`Signal<D>` предоставляет `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` и `close`.

- `open` строго проверяет, что набор не пуст и все сигналы поддерживаются текущим backend; в противном случае возвращаются `SignalError::EmptySet` или `SignalError::Unsupported` соответственно.
- `open_supported` находит пересечение запрошенного набора с возможностями backend; при пустом пересечении возвращается `SignalError::Unsupported`. `shutdown` соответствует `SignalSet::TERM`, `shutdown_all` — `SignalSet::SHUTDOWN`, `reload` — `SignalSet::RELOAD`.

### Одноразовое асинхронное ожидание

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` и `reload` активируют дескриптор на время одного `await` и освобождают его при возврате или отмене. `wait_any` строго проверяет входной набор; остальные утилитарные функции автоматически отфильтровывают его до поддерживаемого текущей платформой подмножества.

### Единый управляющий поток службы

`Control<D>` объединяет набор перезагрузки и набор остановки в один и тот же дескриптор прослушивания.

- `open` использует комбинацию по умолчанию: `SignalSet::SHUTDOWN` для остановки, `SignalSet::RELOAD` для перезагрузки.
- `with_set` принимает два пользовательских набора; при пустом объединении возвращается `SignalError::EmptySet`, при полном неподдерживании со стороны backend — `SignalError::Unsupported`.
- `set` возвращает фактический активированный набор сигналов.
- `recv` ожидает следующее событие и возвращает `ControlEvent::Reload` или `ControlEvent::Shutdown(SignalKind)`. При пересечении наборов сигнал обрабатывается как `Reload`, поэтому пользовательские наборы следует держать непересекающимися, иначе сигнал остановки будет принижён до перезагрузки.
- Для одного дескриптора одновременно допускается только один висящий `recv`; контракт драйвера регистрирует один будильщик на дескриптор.
- `close` освобождает дескриптор прослушивания.

### Межпоточные флаги остановки и перезагрузки

`ShutdownFlag` предоставляет `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, а также привязанные к текущему исполнителю `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` — монотонный поколенческий счётчик, предоставляющий `new`, `epoch`, `trigger`, `changed`, `watch` и `watch_set`. `changed(&mut seen)` обновляет курсор при продвижении поколения и возвращает `true`; несколько потоков, каждый со своим курсором, независимо фиксируют одну и ту же перезагрузку, при этом множественные перезагрузки, поступившие между двумя опросами, сводятся к одному наблюдению, но поколенческое значение не теряется.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` и `watch_control_with` возвращают `SignalWatch`. `watch_control_with` вызывает callback по `ControlEvent`, что эквивалентно синхронному открытию `Control` с последующей поштучной пересылкой событий. При уничтожении `SignalWatch` задача отсоединяется, но прослушивание остаётся активным; также можно вызвать `cancel`, `abort` или `is_finished` для активного снятия защиты и опроса состояния.

### Ошибки

`SignalError` различает четыре состояния: `Io` прозрачно пересылает системные ошибки нижнего уровня, `EmptySet` означает пустой набор сигналов, `Unsupported` — неподдерживаемые backend сигналы, `NoRuntime` — текущий поток не находится в контексте исполнения `hio_exec`. Реализовано `From<SignalError> for io::Error`.
