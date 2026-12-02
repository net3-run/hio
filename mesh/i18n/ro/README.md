# hio_mesh

Stratul de comunicație inter-nucleară al runtime-ului hio, destinat runtime-urilor multi-nucleu cu memorie partajată și thread-binding. Menține un canal unidirecțional SPSC pentru fiecare pereche de nuclee, un inbox pe care producătorii externi pot scrie concurent pentru fiecare nucleu, și coordonează trezirea inter-nucleară prin muchia de somn.

Peste canalele și inbox-urile oferă trei subsisteme: `SockDispatcher` distribuie socket-urile neîncărcate primite de partea de ascultare pe nuclee în funcție de încărcare; `SpawnHub` creează inbox-uri pe nucleu și le desparte în worker și client, `SpawnClient::spawn_on` trimite un future `!Send` pe nucleul indicat pentru execuție; `Sharded<T>` ține o instanță `!Send` de servicii dedicate pe firul exclusiv al fiecărui nucleu și oferă un punct de intrare pentru apeluri inter-nucleare. Aceste căi transmit doar proprietatea, nu partajează starea sarcinilor.

## Caracteristici principale

- Matrice direcționată SPSC cu alocare la cerere: `MeshSpscMatrix::new(core_cnt, ring_cap)` alocă doar `core_cnt²` capete `CachePad<LazySpscRing<T>>`, iar matricea de sloturi este alocată abia la prima scriere. Perechile direcționate fără comunicație și diagonala neluată nu consumă memorie de sloturi. `CachePad` este aliniat la 128 de octeți pe x86_64 și aarch64, astfel încât perechile direcționate adiacente nu se contesează pe linii de cachet. Matricea este `!Sync`; `split` extrage un unic `CoreEndpoint` per nucleu; capetele sunt `Send`, dar `!Sync`, garantând că fiecare inel are un singur fir producător și un singur fir consumator.
- Inbox MPSC segmentat, fără box: `MpscInbox<T>` stochează valorile direct în `hio_queue::MpscSeg<T>`, nu aloca până la prima enșare, traficul stabil reutilizează blocuri de 64 de sloturi și păstrează două blocuri de rezervă, nu mai împachetează fiecare mesaj într-un box. La enșare se execută mai întâi `pending_cnt.fetch_add(1, Release)`, apoi se scrie valoarea; re-verificarea muchiei de somn nu omite elementele în curs de publicare. După extragerea cu `try_pop` se execută `fetch_sub(1, AcqRel)`; la întâlnirea unui element rezervat dar nepublicat, se aplică backoff în loc de a se roti în gol; `trim_spare` poate elibera blocurile de rezervă. Producătorii scriu prin `MpscPush<'_, T>`; inbox-ul rămâne `!Sync`, iar constrângerea de consumator unic este menținută.
- Trezire pe muchie de somn: `CoreWakeGate<R>` coordonează ambele părți prin cele patru stări `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mașina de stări reutilizează `hio_queue::SleepGate` și închide aceeași muchie Dekker cu executorul și alte componente hio. Producătorul publică mai întâi mesajul, apoi citește starea după executarea `light_barrier`; doar muchia îngustă `CORE_SLEEPING -> CORE_PENDING` invocă `RemoteWake` pentru a intra în nucleu, iar `CORE_NOTIFIED` se setează abia după acceptarea de către backend. Producătorul care se lovește de `CORE_PENDING` așteaptă ca această recunoaștere să fie finalizată, nu consideră o recunoaștere neservită ca deja notificată; la eșecul trezirii, muchia este readusă la `CORE_SLEEPING` și următorul producător (sau retry-ul apelantului) reinițiază trezirea. Consumatorul `prepare_sleep` intră mai întâi în starea de somn (această operațiune include implicit un flush al bufferelor de scriere pentru întregul proces), apoi re-verifică coada; suspendarea este permisă doar când nu există efectiv lucru. După întoarcerea din suspendare se apelează `finish_sleep`. `WakeMatrix<R>` păstrează pentru fiecare nucleu o poartă independentă aliniată pe linie de cachet; poate fi creată independent prin `new` sau poate partaja `CoreState` al executorului prin `new_with_state`.
- Execuție remote a future-ului `!Send`: constrângerile `SpawnClient::spawn_on` sunt `F: AsyncFnOnce() -> T + Send + 'static` și `T: Send + 'static`; mediul closure-ului și ieșirea trebuie să traverseze fire, dar future-ul construit de closure în nucleul țintă poate fi `!Send` și poate deține `Rc`, `Cell`, `RefCell`. Nucleul țintă execută closure-ul după ce firul intră în `CoreContext` și programază future-ul prin `try_spawn_local`; panic-ul este capturat și transformat în `MeshError::TaskPanicked`. Rezultatul este returnat prin `RemoteJoinHandle<T>`, handle bazat pe canalul fără lock monovalent `hio_queue::Oneshot`; nucleul țintă publică rezultatul fără lock, iar așteptarea poate fi făcută pe nucleul original, pe un nucleu terț sau într-un executor extern. Abandonarea handle-ului doar dezleagă așteptarea, nu anulează sarcina.
- Container fragmentat simetric: `Sharded<T>` construiește pe firul exclusiv al fiecărui nucleu o instanță `!Send` de servicii; `invoke_on` / `invoke_on_all` / `map_reduce` apelează inter-nuclear și agregă rezultatele; `stop` golește mai întâi sarcinile, apoi le eliberează pe rând. `invoke_on` emite o singură trezire: după ce sarcina intră în coadă, trezitorul rădăcină propriu al fragmentului marchează simultan Future-ul țintă și trezește bucla. Bucla fragmentului și semnalul de oprire partajează același slot de trezire fără lock; la înlocuirea trezitorului vechi, vechea boxă este agățată doar pe lista de retragere, iar eliberarea se face abia la distrugerea slotului. `start_with_arg` primește parametri pe nucleu; `start_with_enter` instalează, după stabilirea driverului, un gard de intrare care supraviețuiește firului de lucru până la ieșire, acoperind `init` și toate apelurile; `start_with_enter_tick` face ca executorul fragmentat să folosească ticul de timer din runtime-ul apelantului.
- Distribuție de socket-uri: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixează numărul de nuclee, capacitatea inelului, matricea de trezire și strategia de selecție; `split` furnizează un `SockCorePort` per nucleu, un `Arc<CoreLoadTable>` și un `Arc<WakeMatrix<R>>` partajate. `CoreLoadTable` conține un `AtomicU32` aliniat pe linie de cachet pentru fiecare nucleu; `SelectPolicy::PowerOfTwo` efectuează doar două citiri relaxate și alege ținta în timp constant; `RoundRobin` folosește un cursor privat al portului; `LeastLoaded` scanează liniar. Sursa aleatorie este `fastrand::Rng`, iar semința este furnizată de apelant. La fiecare distribuție, `OwnedConnGuard::acquire` ocupă întâi slotul de încărcare țintă; la inel plin, anulare sau închidere, rollback-ul se face automat la distrugerea plicului. Nucleul țintă primește `AdoptedSock<S>` prin `try_recv_from` sau `drain_inbox`; pe toată durata vieții socket-ului, contorul de încărcare este menținut; la eliberarea guard-ului, contorul pentru acel nucleu este decrementat și devine zero dacă nu mai există alte conexiuni.

## Dispoziție fișiere

- `src/lib.rs`: declarații de module, reexport la rădăcina crate, documentație la nivel de crate și constrângeri lint globale.
- `src/error.rs`: ramurile de eșec ale lui `MeshError` și aliasul `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` și capătul per nucleu `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` și mânerul de producător `MpscPush`.
- `src/wake.rs`: muchia cu patru stări a `CoreWakeGate` și `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` și `RemoteJoinHandle` bazat pe `hio_queue::Oneshot`.
- `src/sharded.rs`: container fragmentat simetric `Sharded<T>`, pornire în două faze și ciclu de viață al gardului de intrare.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` și `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrație completă a executării la distanță a future-urilor `!Send` și a distribuirii socket-urilor pe nuclee.

## Utilizare și interfață

Următorul exemplu complet, executabil, corespunde fișierului `examples/spawn_dispatch.rs`:

```rust
//! Rulează un future `!Send` pe nucleul de lucru și distribuie socket-uri între nucleele mesh.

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

/// Nucleu de lucru primit de la distanță.
const SPAWN_CORE: usize = 0;

/// Numărul de socket-uri înmâinate distribuitorului.
const CONN_CNT: usize = 16;

/// Numărul de nuclee acoperite de distribuitor.
const CORE_CNT: usize = 3;

/// Capacitate inel: fiecare socket distribuit se poate încadra, fără rollback la coadă plină.
const RING_CAP: usize = CONN_CNT;

/// Buget de joburi și sarcini procesate de firul de lucru pe tură.
const BUDGET: usize = 32;

/// Socket linear simulat: non-`Copy`, deci se mută la distribuție ca un descriptor real.
struct MockUnboundSock {
  /// Identificator unic în loc de descriptor de fișier.
  fd_id: usize,
}

/// Adresa corespondentului deterministă, derivată din identificatorul socket-ului.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle de trezire susținut de un canal fără limită.
///
/// O trezire emisă între re-verificarea somnului și suspendare rămâne în coadă, deci
/// firul de lucru nu se blochează pe o notificare deja emisă.
#[derive(Clone)]
struct ParkWake {
  /// Trezește firul de lucru suspendat.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creează primitiva de primire deținută de firul de lucru și handle-ul corespunzător.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creează un handle pentru un nucleu care nu se suspendă niciodată.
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

/// Trezitor local pentru sarcina care eliberează firul așteptare din suspendare.
struct ThreadWake {
  /// Fir blocat în `block_on`.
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

/// Aduce `fut` la complet pe firul apelant.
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

/// Golește joburile derivate și sarcinile locale pentru un nucleu unic, până când `stop` este setat.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` execută mai întâi joburile din coadă, apoi sub bariera globală a poartei de somn
    // re-verifică inbox-ul și coada locală, abia apoi permite suspendarea.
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

/// Rulează un future `!Send` pe `SPAWN_CORE` și așteaptă rezultatul.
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
    // Două variabile locale `Rc<Cell>` fac acest future `!Send`; ambele sunt
    // create și utilizate exclusiv pe nucleul de lucru, niciodată pe firul apelant.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Eliberează firul de lucru suspendat, ca bucla să observe fanionul de oprire.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribue socket-uri simulate prin selecție aleatorie de ordinul doi și verifică eliberarea încărcării.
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

  // Nucleul 0 acționează ca acceptor: fiecare socket este ales prin
  // strategia aleatorie de ordinul doi și este mutat prin inelul unidirecțional al nucleului țintă.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Fiecare port golește socketurile destinate nucleului propriu.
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

  // Abandonarea socket-urilor adoptate eliberează toți gardurile și pune tabela de încărcare la zero.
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

## Context de proiectare

Există două abordări comune pentru comunicația inter-nucleară: partajarea unei cozi globale sau stabilirea de canale independente pentru fiecare pereche de nuclee. Coada globală necesită sincronizare globală, iar contingereza crește cu numărul de nuclee; canalele independente limitează contingereza la o singură pereche de nuclee, dar memoria de sloturi pentru `core_cnt²` inele poate depăși cu mult volumul real de comunicație. `hio_mesh` păstrează proprietatea fără lock a canalelor independente, amânând în același timp alocarea sloturilor până la prima scriere: costul fix este doar `core_cnt²` capete de inel și `core_cnt` porți de trezire, iar costul real crește odată cu perechile direcționale active. Perechile de nuclee inerte nu aloca sloturi și nu generează contingere de linii de cachet.

Designul muchiei de somn ține cont de asimetria costurilor pe cele două părți. Producătorul execută o singură `light_barrier` și o singură citire de stare pe fiecare mesaj; o țintă în `CORE_RUNNING` sau `CORE_NOTIFIED` nu declanșează apeluri de sistem. Consumatorul execută o singură `heavy_barrier` la fiecare suspendare și închide fereastra de trezire pierdută prin re-verificarea cozii după intrarea în starea de somn. Doar producătorul care recunoaște din `CORE_SLEEPING` în `CORE_PENDING` invocă trezirea backend-ului, iar `CORE_NOTIFIED` se publică abia după acceptarea de backend; la eșec, se revine la `CORE_SLEEPING` și notificările producătorilor ulterioari reinițiază această trezire. Producătorul care se lovește de o recunoaștere în curs `CORE_PENDING` așteaptă finalizarea acesteia înainte de a decide, astfel încât nu apare o muchie în care «deja recunoscut, dar niciodată livrat» este tratat ca notificat. Porțile sunt umplute independent pe linie de cachet per nucleu; notificarea unui producător nu invalidatează starea de somn a nucleelor vecine.

Plasarea socket-urilor folosește o selecție aleatoare secundară: la fiecare încercare se citesc doar numărătoarele relaxate ale a două nuclee și se alege cea mai puțin încărcată, fără blocaj global și fără snapshot atomic al tuturor nucleelelor. Numărătoarele din `CoreLoadTable` sunt independente; rezultatul selecției este doar un indiciu de plasare, nu un punct de sincronizare. Corectitudinea reală este garantată de `OwnedConnGuard`, care anulează exact o rezervare la distrugerea plicului la inel plin, anulare sau închidere. Starea selectorului rămâne pe nucleul portului; `PowerOfTwo` și `RoundRobin` sunt în timp constant, iar `LeastLoaded` este o scanare liniară.
