[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Jednowątkowe jądro schedulowania hio. Jeden wątek OS-u jest dedykowany jednemu rdzeniu wykonawczemu – zadania, kolejka gotowości, koło czasowe i pula blokująca należą wyłącznie do tego wątku; ścieżka gorąca schedulowania jest bezryglowa i nie emituje instrukcji atomowych.

Udostępnia warstwie wyższej trzy rzeczy: tworzenie i wzbudzanie zadań, wzbudzanie zadań w terminie, przekazywanie wywołań blokujących do wątków poza-rdzeniowych. Zdarzenia ukończenia są dostarczane przez sterownik strony wywołującej, więc to samo jądro działa zarówno na rzeczywistym sterowniku platformy, jak i na deterministycznym backendzie testowym opartym wyłącznie na pamięci.

## Kluczowe cechy

- Przesunięte zliczanie odwołań: 56-bajtowy nagłówek zadania używa zwykłego zliczenia w wątku właścicielskim; jedynie sklonowany między-rdzeniowo wzbudnik korzysta ze zdalnego zliczenia – lokalne wzbudzenie, klonowanie i zwalnianie to zwykłe odczyty i zapisy.
- Zadania nie trzymają odwołań: zadanie wyprowadzone przez kontekst rdzenia zapisuje tylko ID wątku właścicielskiego i numer kontekstu – tworzenie i zwalnianie wymagają o jedno odwołanie mniej; skrzynka odbiorcza odnajduje je po numerze dopiero przy powrocie biletu.
- Kolejka gotowości bez alokacji: 2 KB stałego pierścienia stale zamieszkałego w cache L1, plus jedno ostatnio wzbudzone gniazdo i inwazyjna lista przepełnienia wzruszająca pola nagłówka zadania – po opadnięciu szczytu kolejka wraca do stałego przydziału.
- Timowanie o stałym czasie: czteropoziomowe koło czasowe z 64-slotowymi bitmapami zajmuje łącznie 4 KB; następny termin obliczany jest jednym obrotem bitmapy i policzeniem zer ogonowych; puste gniazda są w całości pomijane.
- Odzyskiwanie bezczynnej pamięci: hak odzyskiwania o częstotliwości 1 Hz jest przesuwany wraz z pętlą; tabela gniazd, pula buforów lub sterownik mogą dzięki temu zwracać wolną pamięć fizyczną, bez dedykowanego zadania czasowego.
- Leniwe uruchamianie puli blokującej: pierwszy blokujący zadanie tworzy wątek roboczy; po upływie czasu bezczynności wątek sam się wyloguje; rdzenie niezaktywizujące funkcji blokowania nie pozostawiają wątków.
- Uporządkowane zamknięcie: wykonawca najpierw zamyka wzbudnik główny, następnie anuluje aktywne zadania, czyści koła czasowe, scala wątki robocze, a na końcu zwalnia sterownik – spóźnione wzbudzenie uderzy jedynie w już zamknięty sygnał.

## Układ plików

| Plik                    | Zawartość                                                                                                 |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Przegląd pakietu i eksporty interfejsu publicznego.                                                       |
| `src/task.rs`           | Nagłówek zadania, przesunięte zliczanie odwołań, automat stanów i surowy uchwyt zadania.                  |
| `src/waker.rs`          | Dwuszpalty tabelę wzbudzania, pożyczany wzbudnik i między-rdzeniowa skrzynka odbiorcza biletów.           |
| `src/queue.rs`          | Pierścień gotowości, lista przepełnienia, budżet kooperacyjny i kontekst rdzenia.                         |
| `src/timer.rs`          | Koło czasowe, prymitywy snu i przekroczenia czasu, okresowe timowanie i haki odzyskiwania.                |
| `src/blocking.rs`       | Pula wątków blokujących tworzona na żądanie z samowymuszającym się wygaszaniem.                           |
| `src/exec.rs`           | Pętla wykonawcy, zegar systemowy i kolejność zamykania.                                                   |
| `src/join.rs`           | Uchwyt połączenia zadania i rozszerzenia wyniku.                                                          |
| `src/error.rs`          | Przyczyny niepowodzenia zadania.                                                                          |
| `examples/exec_loop.rs` | Pełna demonstracja: wyprowadzanie zadań, ustępowanie, timowanie, blokowanie i czyszczenie przy zamykaniu. |

## Użycie i interfejs

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Pełną demonstrację patrz w `examples/exec_loop.rs`, uruchamianą na deterministycznym backendzie testowym.

## Interfejs

### Wykonawca

`Executor<D, C = SystemClock>` wiąże kontekst rdzenia ze sterownikiem.

- `new`, `with_driver_clock`, `with_clock`: konstrukcja odpowiednio ze systemowym zegarem, własnym zegarem sterownika lub dowolnym zegarem.
- `driver`, `ctx`, `local_wake`, `enter`: odzyskaj sterownik, kontekst rdzenia, uchwyt wzbudzenia pętli lub wejdź do kontekstu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: wyprowadź zadanie, złóż zamknięcie blokujące lub ustaw jego konfigurację przed utworzeniem puli.
- `register_reclaim`, `unregister_reclaim`: rejestracja i odrejestracja haka odzyskiwania o częstotliwości 1 Hz.
- `block_on`: napędza główny future. Każdą rundę rozpoczyna od wyczyszczenia biletów międzyrdzeniowych, przesunięcia koła czasowego i taktu odzyskiwania, a następnie wykonania rundy budżetu kooperacji; szybka ścieżka jednorodzeniowa wchodzi bezpośrednio do następnej rundy, gdy w lokalnej kolejce, oczekujących biletach lub wybudzeniu korzenia jest wciąż praca, i dopiero gdy wszystkie trzy są puste, czeka. Przy braku harmonogramu oraz gdy sterownik `has_dirty_reclaim()` zwraca fałsz, przekazuje się `None` dla nieograniczonego blokowania; w przeciwnym razie oczekuje się w sposób ograniczony do najbliższego terminu. Sprawdzenie pustej lokalnej kolejki odczytuje wyłącznie licznik długości, nie skanuje pierścienia gotowości. Ponowne wejście wewnątrz future napędzanego przez własny sterownik powoduje bezpośredni błąd.
- Implementuje `Clock` i `LocalSpawn`; destruktor w ustalonej kolejności zamyka sygnał, anuluje zadania, scala wątki robocze i zwalnia sterownik.

`SystemClock` przyjmuje `Instant` jako punkt odniesienia; odczyt jest rosnącym licznikiem nanosekund, wykluczającym czas uśpienia systemu.

### Kontekst rdzenia i zadania

`CoreContext` przechowuje kolejkę gotowości, tablicę aktywnych zadań, koła czasowe, między-rdzeniową skrzynkę odbiorczą biletów i pulę blokującą.

- `new`, `with_now_ns`: utworzenie od zera lub z podanym odczytem.
- `enter`: wejście do kontekstu aż do zniszczenia guarda; `spawn` wyprowadza zadanie.
- `drive_budget`, `drive_until_idle`, `drain_remote`: wykonanie rundy budżetu kooperacyjnego, bieg do stanu bezczynności lub przetwarzanie wyłącznie biletów zdalnych.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: przesuwanie i zapytanie o oś czasu.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` to kolejka gotowości bez alokacji, oferująca `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` oraz zapytanie o długość; `drive_budget` zwraca `DriveStat { polled, has_more }`. Stały kształt opisują stałe `L1_RING_CAP`, `LIFO_STREAK_MAX` i `COOP_BUDGET`.

`spawn_local` i `try_spawn_local` wyprowadzają zadanie do aktualnie aktywnego kontekstu; `yield_now` oddaje jedno kolejo i przekazuje reschedule'owanie stronie FIFO. `RawTask` i `LocalWakeHandle` zapewniają schedulowanie, anulowanie, wzbudzenie i połączenie na poziomie zadania; `TaskSched` to umowa schedulera noszona przez zadanie, `TaskHdr` to stały 56-bajtowy nagłówek zadania, a `current_owner_id` zwraca identyfikator właściciela bieżącego wątku.

`JoinHandle<T>` implementuje `Future<Output = io::Result<T>>`, oferując `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` dostarcza na wyniku `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, umożliwiając odrębne traktowanie anulacji i paniki.

### Timowanie

`TimerWheel` to czteropoziomowe koło czasowe z bitmapą; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` pokrywają zamontowanie, odwołanie, przesuwanie i zapytanie; `TOTAL_SLOT`, `WHEEL_SPAN` i `NS_PER_TICK` opisują jego stały podział.

`sleep` i `sleep_until` zwracają `Sleep` z osadzonym `TimerNode`, bez alokacji pamięci; `timeout` i `timeout_at` zwracają `Timeout<F>`, przy przekroczeniu czasu zgłaszając `Elapsed`; `interval` zwraca `Interval`, a `tick` przesuwa o okres, pomijając zaległe tiki. `Deadline` akceptuje `Instant` lub odczyt nanosekund.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` zarządzają hakami odzyskiwania o częstotliwości 1 Hz wchodzącymi do kontekstu, o okresie `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportuje liczbę wyzwolonych węzłów i wykonanych haków podczas jednego przemieszczenia.

### Pula blokująca

`BlockingPool` tworzy pierwszy wątek roboczy dopiero przy pierwszym `spawn`; wątek bezczynny dłużej niż `idle_timeout` sam się wyloguje.

- `new`, `with_wake`: utworzenie bez lub ze źródłem wzbudzenia pętli.
- `spawn`: składa zamknięcie i zwraca `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: obserwacja liczników lub zamknięcie puli.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: domyślne maksimum `DEFAULT_MAX_THREAD`, domyślna bezczynność `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, oferując `is_finished`, `cancel` i `abort`; odrzucenie uchytu anuluje zadanie.
- `spawn_blocking` i `try_spawn_blocking`: złożenie zamknięcia do aktualnie aktywnego kontekstu.

### Wzbudzenie między-rdzeniowe i błędy

`WakeDrainQueue` to skrzynka odbiorcza biletów po stronie wątku właścicielskiego; `set_remote_wake` instaluje źródło wzbudzenia pętli; `WakeReturn` to uchwyt producenta przekazywany wątkowi zdalnemu; `WakerRef` to pożyczany wzbudnik niezwiększający zliczenia.

Skrzynka odbiorcza każdego kontekstu rdzenia jest zarejestrowana w szlakowanym rejestrze pod kątem wątku właścicielskiego i numeru kontekstu; uchwyt producenta pobiera się po numerze dopiero przy powrocie biletu zadania. Odrejestracja następuje przy zamknięciu skrzynki; spóźnione bilety są zwalniane lokalnie przez nadawcę.

`ExecError` rozróżnia anulowanie zadania, panikę zadania, brak wykonawcy i zamknięty wykonawca, a jednocześnie może zostać przekonwertowany na `std::io::Error`.
