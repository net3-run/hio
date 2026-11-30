[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Warstwa komunikacji międzyjądrowej w runtime hio, przeznaczona dla współdzielonej pamięci wielordzeniowej oraz runtime'ów z przypięciem wątków. Dla każdej pary rdzeni utrzymuje skierowany kanał jednego producenta i jednego konsumenta, dla każdego rdzenia utrzymuje skrzynkę przychodzącą, do której zewnętrzni producenci mogą pisać równolegle, a do koordynacji budzenia międzyjądrowego wykorzystuje trójstanową krawędź snu.

Nad kanałami i skrzynkami przychodzącymi dostarcza dwa podsystemy: `SockDispatcher` rozdziela nienawiązane gniazda otrzymane po stronie nasłuchowej na poszczególne rdzenie według obciążenia; `SpawnHub` tworzy skrzynki przychodzące per rdzeń i dzieli je na pracownika i klienta, `SpawnClient::spawn_on` przekazuje przyszłość `!Send` do wykonania na wyznaczonym rdzeniu. Obie ścieżki transferują wyłącznie własność, nie współdzieląc stanu zadań.

## Główne cechy

- Opóźniona alokacja skierowanej macierzy SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` przydziela wyłącznie `core_cnt²` nagłówków `CachePad<LazySpscRing<T>>`, tablicę slotów alokuje dopiero przy pierwszym zapisie. Pary kierunkowe, które nie komunikują się, oraz nieużywana przekątna nie zajmują pamięci slotów. `CachePad` jest wyrównany do 128 bajtów na x86_64 i aarch64; sąsiednie pary kierunkowe nie konkurują o linie cache. Macierz jest `!Sync`, `split` wyciąga unikalny `CoreEndpoint` per rdzeń; punkt końcowy jest `Send`, ale `!Sync`, co gwarantuje, że każdy pierścień ma dokładnie jednego wątek-producenta i jednego wątek-konsumenta.
- Intruzywna skrzynka przychodząca MPSC: `MpscInbox<T>` przydziela każdej wartości kopertę `#[repr(C)]`, węzeł łańcuchowy znajduje się w polu zero, dlatego jedno wpisanie wymaga jedynie jednej alokacji pudełkowanej i jednej bezblokowej operacji `swap`. Wpisywanie najpierw zwiększa licznik oczekujących, a następnie publikuje łącze; ponowna kontrola krawędzi snu nie pomija elementów w trakcie łączenia. Po stronie konsumenta `try_pop` stosuje wycofywanie przy `PopRes::Busy`, nie kręcąc na pusto. Producent zapisuje przez `MpscPush<'_, T>`, sama skrzynka pozostaje `!Sync`, zachowując ograniczenie jednego konsumenta.
- Trójstanowe budzenie przez krawędź snu: `CoreWakeGate<R>` koordynuje obie strony za pomocą trzech stanów: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Producent najpierw publikuje komunikat, wykonuje `light_barrier`, a następnie odczytuje stan; dopiero wąska krawędź `CORE_SLEEPING -> CORE_NOTIFIED` powoduje wywołanie `RemoteWake` wchodzące do jądra. Konsument `prepare_sleep` najpierw wchodzi w stan snu, wykonuje `heavy_barrier`, a potem ponownie sprawdza kolejkę – zawieszenie jest dozwolone tylko, gdy rzeczywiście brak pracy; po powrocie z zawieszenia wywołuje `finish_sleep`. `WakeMatrix<R>` przechowuje dla każdego rdzenia osobną wyrównaną do linii cache bramkę; stan można zbudować niezależnie przez `new` lub współdzielić `CoreState` wykonawcy przez `new_with_state`.
- Zdalne wykonanie przyszłości `!Send`: ograniczenia `SpawnClient::spawn_on` to `F: AsyncFnOnce() -> T + Send + 'static` oraz `T: Send + 'static` – otoczenie domknięcia i wynik muszą przekraczać granice wątków, lecz przyszłość konstruowana wewnątrz docelowego rdzenia może być `!Send` i zawierać `Rc`, `Cell`, `RefCell`. Docelowy rdzeń wykonuje domknięcie po wejściu wątku do `CoreContext`, a przyszłość jest harmonizowana przez `try_spawn_local`; panic jest przechwycony i przekonwertowany na `MeshError::TaskPanicked`. Wynik zwracany jest przez `RemoteJoinHandle<T>`, uchwyt oparty na atomowym slocie jednokrotnym, na który można czekać na pierwotnym rdzeniu, na trzecim rdzeniu lub w zewnętrznym wykonawcy; porzucenie uchwytu jedynie znosi oczekiwanie, nie anuluje zadania.
- Dystrybucja gniazd: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ustala liczbę rdzeni, pojemność pierścienia, macierz budzenia i strategię wyboru; `split` zwraca po jednym `SockCorePort` per rdzeń, współdzielone `Arc<CoreLoadTable>` i `Arc<WakeMatrix<R>>`. `CoreLoadTable` utrzymuje dla każdego rdzenia wyrównany do linii cache `AtomicU32`; `SelectPolicy::PowerOfTwo` wykonuje jedynie dwie luźne odczyty i wybiera cel w czasie stałym, `RoundRobin` używa kursora prywatnego dla portu, `LeastLoaded` skanuje liniowo. Przy każdej dystrybucji `OwnedConnGuard::acquire` najpierw zajmuje slocie docelowego obciążenia; w przypadku pełnego pierścienia, odwołania lub zamknięcia zajęcie jest automatycznie cofane wraz z destrukcją koperty. Docelowy rdzeń uzyskuje `AdoptedSock<S>` przez `try_recv_from` lub `drain_inbox`; licznik obciążenia pozostaje na stałym poziomie przez czas życia gniazda, po zwolnieniu guarda licznik tego rdzenia jest zmniejszany o jeden, a gdy nie ma innych połączeń – zerowany.

## Struktura modułów

- `src/lib.rs`: deklaracje modułów, ponowne eksporty z korzenia crate, dokumentacja na poziomie crate oraz globalne ograniczenia lint.
- `src/error.rs`: poszczególne odnośniki błędów `MeshError` oraz alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` oraz punkt końcowy per rdzeń `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` oraz uchwyt producenta `MpscPush`.
- `src/wake.rs`: trójstanowa krawędź `CoreWakeGate` oraz `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` oraz jednowartościowy slot zwrotny.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` oraz `SelectPolicy`.
- `examples/spawn_dispatch.rs`: pełny pokaz zdalnego wykonania przyszłości `!Send` oraz dystrybucji gniazd per rdzeń.

## Przykład użycia

Poniższy kompletny, działający przykład odpowiada plikowi `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

Komunikacja międzyjądrowa ma dwa powszechne podejścia: współdzielenie jednej globalnej kolejki lub budowanie osobnego kanału dla każdej pary rdzeni. Globalna kolejka wymaga synchronizacji globalnej – im więcej rdzeni, tym większy konflikt; osobny kanał ogranicza konflikt do jednej pary rdzeni, lecz pamięć slotów dla `core_cnt²` pierścieni może znacząco przekraczać faktyczny wolumen komunikacji. `hio_mesh` zachowuje bezblokową naturę osobnych kanałów, jednocześnie opóźniając alokację slotów do pierwszego zapisu: koszt stały to jedynie `core_cnt²` nagłówków pierścieni i `core_cnt` bramek budzenia, koszt rzeczywisty rośnie wraz z aktywnymi parami kierunkowymi. Bezczynna para rdzeni ani nie przydziela slotów, ani nie wywołuje konfliktu linii cache.

Projekt krawędzi snu uwzględnia asymetrię kosztów obu stron. Producent wykonuje tylko jedno `light_barrier` i jedno odczytanie stanu na każdy komunikat – rdzeń w stanie działającym lub już powiadomiony nie inicjuje wywołania systemowego; konsument przy każdym zawieszeniu wykonuje jedno `heavy_barrier`, a ponowna kontrola kolejki po wejściu w stan snu zamyka okno utraty powiadomienia. Dopiero komunikat faktycznie przekraczający `CORE_SLEEPING -> CORE_NOTIFIED` wywołuje budzenie backendowe, dzięki czemu ścieżka wysokiej przepustowości pozostaje w trybie użytkownika, a tylko ścieżka bezczynności ponosi koszt wejścia do jądra. Bramki są wypełniane niezależnie per rdzeń liniami cache; powiadomienie od jednego producenta nie unieważnia stanu snu sąsiedniego rdzenia.

Umieszczanie gniazd korzysta ze stochastycznego wyboru kwadratowego: przy każdej operacji odczytywane są jedynie luźne liczniki dwóch rdzeni i wybierany jest lżejszy; nie jest potrzebna blokada globalna, ani atomowy snapshot wszystkich rdzeni. Liczniki w `CoreLoadTable` są od siebie niezależne; wynik wyboru jest jedynie podpowiedzią o umieszczeniu, a nie punktem synchronizacji. Poprawność gwarantuje `OwnedConnGuard` – pełny pierścień, odwołanie i zamknięcie precyzyjnie cofają jedno zajęcie przy destrukcji koperty. Stan selektora pozostaje na lokalnym rdzeniu wraz z portem; `PowerOfTwo` i `RoundRobin` działają w czasie stałym, `LeastLoaded` skanuje liniowo.
