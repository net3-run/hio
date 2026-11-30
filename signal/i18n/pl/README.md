[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Biblioteka międzyplatformowego nasłuchiwania sygnałów procesu, ciepłego przeładowania i eleganckiego zamykania w hio.

Różne systemy operacyjne na niskim poziomie udostępniają zewnętrzną, ujednoliconą umowę sygnałową przez `hio_trait::SignalDriver`. Nad tym `hio_signal` maskuje różnice platformowe, oferując trwałe strumienie wielu sygnałów, jednorazowe oczekiwanie asynchroniczne, ujednolicony przepływ sterowania usługi `Control`, bezlockowe międzywątkowe flagi przeładowania i zamykania oraz synchronicznie uzbrojone nasłuchiwanie wywołań zwrotnych.

Przeładowanie i zamknięcie na poziomie umowy to dwa wzajemnie wykluczające się zbiory sygnałów: w Unix `SIGHUP` służy do przeładowania, a w Windows do zamknięcia wykorzystywane jest zdarzenie zamykania konsoli. Dzięki temu daemon nie pomyli zamknięcia okna z ciepłym przeładowaniem ani rozłączenia z zamknięciem.

Wywołanie `watch_with`, `ShutdownFlag::watch` lub `ReloadFlag::watch` synchronicznie rejestruje obsłużcę sygnałów systemu operacyjnego przed zwróceniem. Sygnał nadeszły tuż po zwróceniu zostanie przez backend dodany do kolejki uchwytu i nie zginie w oknie przed pierwszym zaplanowaniem zadania asynchronicznego.

## Kluczowe aspekty projektu

- Zero warunkowego kompilowania platformowego: pakiet nie zawiera `#[cfg]`, całość jest pisana pod `SignalDriver` i `SignalSet`.
- Ciągłe oczekiwanie bez utraty sygnałów: `Signal` przez cały cykl życia stale przetrzymuje zapisane sygnały; zdarzenia nadeszłe między dwoma `recv` zwracane są natychmiast przy kolejnym oczekiwaniu.
- Ujednolicony przepływ sterowania: `Control` przyjmuje sygnały przeładowania i zamknięcia jednorazowym `recv`, interpretując je jako `ControlEvent` według kategorii sygnału; gdy ten sam sygnał należy do obu zbiorów, traktowany jest jako przeładowanie.
- Bezlockowe opytywania międzywątkowe: `ShutdownFlag` używa jednobajtowego stanu atomowego do zapisania, czy nastąpiło zamknięcie i jaki konkretnie `SignalKind`, a `ReloadFlag` wykorzystuje monotonnie rosnącą epokę, by wiele wątków mogło niezależnie utrzymywać kursor do sprawdzania przeładowań.
- Synchroniczne uzbrojenie zapobiega wyścigom: otwarcie nasłuchu backendu następuje przed wypuszczeniem zadania; jeśli bieżący wątek nie działa w wykonawcy `hio_exec`, uchwyt jest natychmiast zwalniany i zwracane `SignalError::NoRuntime`.

## Układ plików

| Plik                | Zawartość                                                                           |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Przegląd na poziomie pakietu i eksport publicznych symboli.                         |
| `src/error.rs`      | Definicja błędu `SignalError` i konwersja do `io::Error`.                          |
| `src/signal.rs`     | Trwały strumień sygnałów `Signal`, jednorazowe oczekiwanie asynchroniczne i ujednolicony przepływ sterowania `Control`. |
| `src/flag.rs`       | Flaga zamknięcia `ShutdownFlag`, epoka przeładowania `ReloadFlag`, strażnik zadania `SignalWatch` i nasłuchiwanie wywołań zwrotnych. |
| `examples/watch.rs` | Demonstracja ujednoliconego przepływu sterowania, opytewania epoki przeładowania i flagi zamknięcia na symulowanym backendzie. |

## Użycie i interfejs

```rust
//! Uruchomienie ujednoliconego przepływu sterowania usługi na deterministycznym symulowanym backendzie: pojedynczy uchwyt [`Control`] do dystrybucji zdarzeń przeładowania i zamknięcia,
//! [`ReloadFlag`] do śledzenia epoki przeładowania między wątkami, [`ShutdownFlag`] do rejestracji sygnału zamknięcia.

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

/// Górna granica czasu oczekiwania wątku opytewania na sygnał przeładowania.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obie flagi to współdzielony stan atomowy; wątki robocze mogą opytewać epokę przeładowania własnym kursorem, a wykonawca nadal trzyma
  // uchwyt nasłuchu; przed startem wątku odczytaj początkową epokę, aby uniknąć pominięcia pierwszego przeładowania przy późniejszym starcie wątku.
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

  // Pojedynczy uchwyt sterowania obsługuje jednocześnie dwa typy sygnałów: po przeładowaniu kontynuacja pracy, po zamknięciu – wyjście.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Rejestracja sygnałów jest synchronicznie ukończona przed pierwszym `await`; sygnał nadeszły tuż po zwróceniu jest przez backend ustawiany w kolejce i nie zginie.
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

  // Wstrzykuj sygnały po kolei i między nimi napędzaj wykonawcę, aby każda dostawa była obserwowana osobno.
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

Demonstracja działa na deterministycznym symulowanym backendzie; wyjście ma postać `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` to epoka zaobserwowana przez wątek opytewania – drugie przeładowanie widać dopiero po dłuższym oczekiwaniu, więc może to być `Some(1)` lub `Some(2)`.

## Interfejs

### Trwały strumień sygnałów

`Signal<D>` oferuje `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` i `close`.

- `open` ściśle sprawdza, że zbiór jest niepusty i że wszystkie sygnały są wspierane przez bieżący backend; w przeciwnym razie zwraca odpowiednio `SignalError::EmptySet` lub `SignalError::Unsupported`.
- `open_supported` oblicza przecięcie żądanego zbioru z możliwościami backendu; gdy przecięcie jest puste, zwraca `SignalError::Unsupported`; `shutdown` odpowiada `SignalSet::TERM`, `shutdown_all` – `SignalSet::SHUTDOWN`, `reload` – `SignalSet::RELOAD`.

### Jednorazowe oczekiwanie asynchroniczne

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` i `reload` uzbrajają uchwyt w trakcie pojedynczego `await` i zwalniają go przy zwróceniu lub anulowaniu. `wait_any` ściśle sprawdza wejściowy zbiór, pozostałe funkcje wygody automatycznie filtrują do podzbioru wspieranego przez bieżącą platformę.

### Ujednolicony przepływ sterowania usługi

`Control<D>` łączy zbiór sygnałów przeładowania i zbiór sygnałów zamknięcia w jednym uchwycie nasłuchu.

- `open` używa domyślnego zestawu: `SignalSet::SHUTDOWN` do zamknięcia, `SignalSet::RELOAD` do przeładowania.
- `with_set` przyjmuje dwa niestandardowe zbiory; gdy suma jest pusta, zwraca `SignalError::EmptySet`, a gdy backend nie wspiera żadnego – `SignalError::Unsupported`.
- `set` zwraca faktycznie uzbrojony zbiór sygnałów.
- `recv` czeka na następne zdarzenie i zwraca `ControlEvent::Reload` lub `ControlEvent::Shutdown(SignalKind)`. Gdy zbiory mają wspólny element, ten sygnał jest traktowany jako `Reload`; dlatego niestandardowe zbiory powinny być rozłączne, w przeciwnym razie sygnał zamknięcia zostanie zdegradowany do przeładowania.
- W danym uchwycie jednocześnie powinien być co najwyżej jeden `recv` w toku; umowa napędu rejestruje co najwyżej jeden waker na uchwyt.
- `close` zwalnia uchwyt nasłuchu.

### Międzywątkowe flagi zamknięcia i przeładowania

`ShutdownFlag` oferuje `new`, `hit`, `kind`, `set`, `set_kind`, `reset` oraz `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` – te ostatnie związane z bieżącym wykonawcą.

`ReloadFlag` to monotonnie rosnący licznik epok, oferujący `new`, `epoch`, `trigger`, `changed`, `watch` i `watch_set`. `changed(&mut seen)` aktualizuje kursor i zwraca `true`, gdy epoka się przesuwa; wiele wątków może trzymać własne kursory i niezależnie obserwować to samo przeładowanie – wiele przeładowań nadeszłych między dwoma opytowaniami łączy się w jedno zaobserwowanie, ale wartość epoki nie jest tracona.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` i `watch_control_with` zwracają `SignalWatch`. `watch_control_with` wywołuje zwrót per `ControlEvent`, co jest równoważne synchronicznemu otwarciu `Control` i przekazywaniu zdarzeń po kolei. `SignalWatch` przy wydestrukcji odłącza zadanie i utrzymuje nasłuch, ale można też wywołać `cancel`, `abort` lub `is_finished`, aby aktywnie zdejmować uzbrojenie lub sprawdzać status.

### Błędy

`SignalError` rozróżnia cztery stany: `Io` transparentnie przenosi błąd z niższej warstwy systemu, `EmptySet` oznacza pusty zbiór sygnałów, `Unsupported` oznacza, że backend nie wspiera żądanych sygnałów, `NoRuntime` oznacza, że bieżący wątek nie znajduje się w kontekście wykonania `hio_exec`; implementuje `From<SignalError> for io::Error`.
