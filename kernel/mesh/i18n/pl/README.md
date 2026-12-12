# hio_mesh

Warstwa komunikacji międzyrdzeniowej w runtime hio, przeznaczona dla wielu rdzeni współdzielącej pamięci i runtime'ów z przypisaniem wątków do rdzeni. Dla każdej pary rdzeni utrzymuje skierowany kanał jedno-producentowy, jedno-konsumentowy, dla każdego rdzenia – skrzynkę przychodzącą, do której zewnętrzni producenci mogą pisać równolegle, a koordynację przebudzenia międzyrdzeniowego zapewnia krawędź snu.

W oparciu o kanały i skrzynki oferuje trzy podsystemy: `SockDispatcher` rozdziela nieprzypisane gniazda otrzymane po stronie nasłuchu na poszczególne rdzenie według obciążenia; `SpawnHub` tworzy skrzynki per rdzeń i rozdziela je na worker i client, `SpawnClient::spawn_on` kieruje future `!Send` do wyznaczonego rdzenia; `Sharded<T>` utrzymuje po jednej instancji usługi `!Send` w dedykowanym wątku każdego rdzenia i zapewnia interfejs wywołań międzyrdzeniowych. Wszystkie te ścieżki przekazują wyłącznie własność – nie dzielą stanu zadań.

## Główne cechy

- Opóźniona alokacja skierowanej macierzy SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` przydziela wyłącznie `core_cnt²` nagłówków `CachePad<LazySpscRing<T>>`, tablicę slotów alokuje dopiero przy pierwszym zapisie. Pary kierunkowe, które nie komunikują się, oraz nieużywana przekątna nie zajmują pamięci slotów. `CachePad` jest wyrównany do 128 bajtów na x86_64 i aarch64; sąsiednie pary kierunkowe nie konkurują o linie cache. Macierz jest `!Sync`, `split` wyciąga unikalny `CoreEndpoint` per rdzeń; punkt końcowy jest `Send`, ale `!Sync`, co gwarantuje, że każdy pierścień ma dokładnie jednego wątek-producenta i jednego wątek-konsumenta.
- Segmentowana skrzynka MPSC bez pudłowania: `MpscInbox<T>` przechowuje wartości bezpośrednio w `hio_queue::MpscSeg<T>`, nie alokując przed pierwszym wpłaceniem; stabilny strumień jest wielokrotnie używany w blokach 64 slotów z dwoma zapasowymi blokami – nie ma już pudłowania każdej wiadomości. Wpłacanie: najpierw `pending_cnt.fetch_add(1, Release)`, potem zapis wartości – ponowne sprawdzenie krawędzi snu nie pominie elementu w trakcie publikacji; `try_pop` po pobraniu wykonuje `fetch_sub(1, AcqRel)`, przy napotkaniu elementu z zajętym miejscem, lecz jeszcze nieopublikowanego, stosuje wycofanie zamiast pętli bezczynności, `trim_spare` zwraca bloki zapasowe. Producent zapisuje przez `MpscPush<'_, T>`; sama skrzynka pozostaje `!Sync`, co utrzymuje jednoosobową restrycję konsumenta.
- Krawędź snu dla przebudzenia: `CoreWakeGate<R>` koordynuje obie strony za pomocą czterech stanów: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; automat stanów ponownie wykorzystuje `hio_queue::SleepGate` i domyka wspólną krawędź Dekkera wraz z wykonawcą oraz innymi komponentami hio. Producent najpierw publikuje wiadomość, po wykonaniu `light_barrier` odczytuje stan; tylko wąska krawędź `CORE_SLEEPING -> CORE_PENDING` wywołuje `RemoteWake` wchodzące do jądra, a `CORE_NOTIFIED` ustawia się dopiero po akceptacji przez backend. Producent, który napotka `CORE_PENDING`, czeka, aż przyznanie się zakończy – nie potraktuje niezrealizowanego przyznania jako powiadomienia; przy niepowodzeniu przebudzenia krawędź wraca do `CORE_SLEEPING`, następny producent (albo ponowna próba strony wywołującej) ponowi przebudzenie. Konsument w `prepare_sleep` najpierw wchodzi w stan snu (ta operacja sama w sobie odświeża bufor zapisu całego procesu), a następnie ponownie sprawdza kolejkę – zwieszenie dozwolone jest tylko wtedy, gdy faktycznie nie ma pracy; po powrocie z uwieszenia wywołuje `finish_sleep`. `WakeMatrix<R>` utrzymuje dla każdego rdzenia niezależną, wyrównaną do wiersza bufora bramę; można ją utworzyć samodzielnie przez `new` albo współdzielić `CoreState` wykonawcy przez `new_with_state`.
- Zdalne wykonywanie future `!Send`: ograniczenia `SpawnClient::spawn_on` to `F: AsyncFnOnce() -> T + Send + 'static` oraz `T: Send + 'static` – środowisko domknięcia i wynik muszą być przenoszone między wątkami, ale future konstruowany wewnątrz domknięcia na docelowym rdzeniu może być `!Send` i trzymać `Rc`, `Cell`, `RefCell`. Docelowy rdzeń wykonuje domknięcie po wejściu wątku do `CoreContext` i zaplanuje future za pomocą `try_spawn_local`; panic jest łapany i konwertowany do `MeshError::TaskPanicked`. Wynik wraca przez `RemoteJoinHandle<T>` – uchwyt oparty na bezlutowym kanale jednowartościowym `hio_queue::Oneshot`; docelowy rdzeń publikuje wynik bez blokady, oczekiwanie możliwe jest na rdzeniu źródłowym, trzecim rdzeniu lub w zewnętrznym wykonawcy; porzucenie uchwytu tylko znosi oczekiwanie, nie anuluje zadania.
- Symetryczny kontener segmentowany: `Sharded<T>` tworzy dla każdego rdzenia jedną instancję usługi `!Send` w dedykowanym wątku; `invoke_on` / `invoke_on_all` / `map_reduce` wykonują wywołania międzyrdzeniowe i agregują wyniki, `stop` najpierw wyczerpuje zadania, a potem po kolei odzyskuje je. `invoke_on` wysyła przebudzenie tylko raz: po wpisaniu zadania do kolejki własny korzeniowy wybudziciel segmentu jednocześnie oznacza docelowe Future i budzi pętlę; pętla segmentu i sygnał stopu współdzielą ten sam bezlutowy slot przebudzenia – przy zamianie starego wybudziciela stary obiekt zostaje tylko dołączony do listy wycofanych i zwalniany dopiero przy destrukcji slotu. `start_with_arg` przyjmuje argument per rdzeń, `start_with_enter` po zainicjowaniu sterownika instaluje strażnika wejścia żyjącego wraz z wątkiem roboczym do jego wycofania, pokrywając `init` i wszystkie wywołania; `start_with_enter_tick` powoduje, że wykonawca segmentu dziedziczy tik timera z runtime'u strony wywołującej.
- Rozdział gniazd: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` utrwala liczbę rdzeni, pojemność pierścienia, macierz przebudzeń i strategię wyboru; `split` zwraca po jednym `SockCorePort` na rdzeń oraz współdzielone `Arc<CoreLoadTable>` i `Arc<WakeMatrix<R>>`. `CoreLoadTable` utrzymuje na każdy rdzeń jedną wyrównaną do wiersza bufora wartość `AtomicU32`; `SelectPolicy::PowerOfTwo` wykonuje tylko dwa luźne odczyty i w czasie stałym wybiera docelowy rdzeń, `RoundRobin` używa prywatnego kursora portu, `LeastLoaded` wykonuje skan liniowy; źródłem losowym jest `fastrand::Rng`, ziarno podaje strona wywołująca. Przy każdym rozdziale `OwnedConnGuard::acquire` najpierw zajmuje slot obciążenia celu; w razie zapełnienia pierścienia, anulacji lub zamknięcia jest automatycznie cofane przy destrukcji koperty. Docelowy rdzeń pobiera `AdoptedSock<S>` przez `try_recv_from` lub `drain_inbox`; w okresie życia gniazda licznik obciążenia pozostaje ustawiony, a po zwolnieniu strażnika licznik danego rdzenia maleje o jeden – przy braku innych połączeń spada do zera.

## Rozkład plików

- `src/lib.rs`: deklaracje modułów, ponowne eksporty z korzenia crate, dokumentacja na poziomie crate oraz globalne ograniczenia lint.
- `src/error.rs`: poszczególne odnośniki błędów `MeshError` oraz alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` oraz punkt końcowy per rdzeń `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` oraz uchwyt producenta `MpscPush`.
- `src/wake.rs`: krawędź czterostanowa `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` oraz `RemoteJoinHandle` oparty na `hio_queue::Oneshot`.
- `src/sharded.rs`: symetryczny kontener segmentowany `Sharded<T>`, dwufazowe uruchamianie i cykl życia strażnika wejścia.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` oraz `SelectPolicy`.
- `examples/spawn_dispatch.rs`: pełny pokaz zdalnego wykonania przyszłości `!Send` oraz dystrybucji gniazd per rdzeń.

## Użycie i interfejsy

Poniższy kompletny, działający przykład odpowiada plikowi `examples/spawn_dispatch.rs`:

```rust
//! Wykonanie future `!Send` na rdzeniu roboczym oraz rozdział gniazd między rdzeniami mesh.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Rdzeń roboczy przyjęty zdalnie.
const SPAWN_CORE: usize = 0;

/// Liczba gniazd przekazanych rozdzielnikowi.
const CONN_CNT: usize = 16;

/// Liczba rdzeni objętych rozdzielnikiem.
const CORE_CNT: usize = 3;

/// Pojemność pierścienia: pomieści każde rozłożone gniazdo – brak cofnięć z powodu pełnej kolejki.
const RING_CAP: usize = CONN_CNT;

/// Budżet zadań i operacji na rundę dla wątku roboczego.
const BUDGET: usize = 32;

/// Symulowane gniazdo liniowe: nie jest `Copy`, więc przy rozdziale jest przenoszone jak prawdziwy deskryptor.
struct MockUnboundSock {
  /// Jedyny identyfikator zastępujący deskryptor pliku.
  fd_id: usize,
}

/// Deterministyczny adres strony zdanej wyprowadzony z identyfikatora gniazda.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Uchwyt przebudzenia podparty bezgranicznym kanałem.
///
/// Przebudzenie wysłane między ponownym sprawdzeniem snu a uwieszeniem pozostaje w kolejce, więc
/// wątek roboczy nie zablokuje się na już zaistniałym powiadomieniu.
#[derive(Clone)]
struct ParkWake {
  /// Przebudzenie uwieszonego wątku roboczego.
  tx: Sender<()>,
}

impl ParkWake {
  /// Utworzenie odbiornika trzymanego przez wątek roboczy oraz odpowiadającego mu uchwytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Utworzenie uchwytu dla rdzenia, który nigdy się nie wiesza.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Wybudziciel zadań lokalnych – zwalnia wątki oczekujące z uwieszenia.
struct ThreadWake {
  /// Wątek zablokowany w `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Napędzanie `fut` do zakończenia na wątku wywołującym.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Wyczerpywanie zadań pochodnych i lokalnych na jednym rdzeniu, dopóki nie ustawiono `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` najpierw wykonuje oczekujące zadania, a następnie – pod pełną barierą bramy snu –
    // ponownie sprawdza skrzynkę i lokalną kolejkę, dopiero potem dozwala się uwiesić.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Wykonanie future `!Send` na `SPAWN_CORE` i oczekiwanie na wynik.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // Dwie zmienne lokalne `Rc<Cell>` czynią ten future `!Send`; obie są tworzone i używane
    // wyłącznie na rdzeniu roboczym – nigdy na wątku wywołującym.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Zwolnienie uwieszonego wątku roboczego, by jego pętla mogła zobaczyć flagę stopu.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Rozłożenie symulowanych gniazd strategią podwójnego losowania i sprawdzenie zwolnienia obciążenia.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Rdzeń 0 pełni rolę akceptora: każde gniazdo jest wybierane strategią
  // podwójnego losowania i przenoszone przez skierowany pierścień docelowego rdzenia.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Każdy port wyczerpuje gniazda przeznaczone dla własnego rdzenia.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Porzucenie przyjętych gniazd zwalnia wszystkie strażniki i zeruje tabelę obciążenia.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Tło projektowe

Komunikacja międzyrdzeniowa ma dwa popularne podejścia: współdzielenie jednej globalnej kolejki albo budowanie odrębnych kanałów dla każdej pary rdzeni. Kolejka globalna wymaga synchronizacji globalnej – im więcej rdzeni, tym silniejsza rywalizacja; kanały niezależne ograniczają rywalizację do pary rdzeni, ale pamięć slotów dla `core_cnt²` pierścieni może znacznie przekraczać faktyczny wolumen komunikacji. `hio_mesh` zachowuje bezlutowość kanałów niezależnych, jednocześnie przesuwając alokację slotów na pierwszy zapis: koszt stały to jedynie `core_cnt²` głów pierścieni i `core_cnt` bram przebudzenia, a koszt rzeczywisty rośnie wraz z liczbą aktywnych par skierowanych. Nieaktywna para rdzeni nie alokuje slotów i nie generuje rywalizacji wierszy bufora.

Projekt krawędzi snu uwzględnia asymetrię kosztów po obu stronach. Producent przy każdej wiadomości wykonuje tylko jedno `light_barrier` i jedno odczytanie stanu – rdzeń w stanie `CORE_RUNNING` lub `CORE_NOTIFIED` nie wywołuje żadnego systemowego wywołania; konsument przy każdym uwieszeniu wykonuje tylko jedno `heavy_barrier`, a ponowne sprawdzenie kolejki po wejściu w stan snu domyka okno utraconego przebudzenia. Tylko producent, który przyznał przejście z `CORE_SLEEPING` do `CORE_PENDING`, wywołuje przebudzenie backendu, a `CORE_NOTIFIED` jest publikowane dopiero po jego akceptacji; w razie niepowodzenia krawędź wraca do `CORE_SLEEPING`, a kolejne powiadomienie producenta ponowi próbę przebudzenia. Producent, który napotka w-transit `CORE_PENDING`, poczeka na zakończenie przyznania, zanim podejmie decyzję – tym samym nie może wystąpić sytuacja, w której przyznanie, nigdy nie dostarczone, zostałoby potraktowane jako powiadomienie. Bramy są wypełniane osobno na każdy rdzeń i wyrównywane do wiersza bufora, więc powiadomienie od jednego producenta nie unieważnia stanu snu sąsiedniego rdzenia.

Umieszczanie gniazd korzysta ze stochastycznego wyboru kwadratowego: przy każdej operacji odczytywane są jedynie luźne liczniki dwóch rdzeni i wybierany jest lżejszy; nie jest potrzebna blokada globalna, ani atomowy snapshot wszystkich rdzeni. Liczniki w `CoreLoadTable` są od siebie niezależne; wynik wyboru jest jedynie podpowiedzią o umieszczeniu, a nie punktem synchronizacji. Poprawność gwarantuje `OwnedConnGuard` – pełny pierścień, odwołanie i zamknięcie precyzyjnie cofają jedno zajęcie przy destrukcji koperty. Stan selektora pozostaje na lokalnym rdzeniu wraz z portem; `PowerOfTwo` i `RoundRobin` działają w czasie stałym, `LeastLoaded` skanuje liniowo.
