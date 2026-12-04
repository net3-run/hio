# hio_mesh

Livello di comunicazione inter-core per il runtime hio, destinato a runtime multicore a memoria condivisa con thread vincolati. Per ogni coppia di core mantiene un canale uniproduttore-uniconsumatore orientato, per ogni core una cassetta di ricezione in cui un produttore esterno può scrivere in modo concorrente, e utilizza l'orlo del sonno per coordinare il risveglio inter-core.

Sopra canali e cassette di ricezione offre tre sottosistemi: `SockDispatcher` distribuisce i socket non assegnati ricevuti dal lato listener ai vari core in base al carico; `SpawnHub` crea cassette di ricezione per core e le suddivide in worker e client, `SpawnClient::spawn_on` invia un future `!Send` al core specificato per l'esecuzione; `Sharded<T>` mantiene un'istanza di servizio `!Send` per ogni core su un thread dedicato e fornisce un punto d'ingresso per la chiamata inter-core. Tutti questi percorsi trasferiscono solo la proprietà, senza condividere lo stato dei task.

## Caratteristiche principali

- Matrice SPSC orientata a allocazione pigra: `MeshSpscMatrix::new(core_cnt, ring_cap)` alloca solo `core_cnt²` testate `CachePad<LazySpscRing<T>>`, gli array di slot vengono allocati alla prima scrittura. Coppie orientate che non comunicano e diagonali non utilizzate non occupano memoria di slot. `CachePad` è allineato a 128 byte su x86_64 e aarch64, coppie orientate adiacenti non contendono sulla stessa cache line. La matrice è `!Sync`, `split` estrae un `CoreEndpoint` univoco per core; gli endpoint sono `Send` ma `!Sync`, garantendo un solo thread producer e un solo thread consumer per ogni ring.
- Cassetta di ricezione MPSC a segmenti senza boxing: `MpscInbox<T>` memorizza i valori direttamente tramite `hio_queue::MpscSeg<T>`, senza allocare prima del primo inserimento in coda; il traffico stabile riusa blocchi da 64 slot e mantiene due blocchi di riserva, eliminando il boxing per ciascun messaggio. L'inserimento in coda esegue prima `pending_cnt.fetch_add(1, Release)` poi scrive il valore; il ri-esame dell'orlo del sonno non perderà elementi in fase di pubblicazione; `try_pop` esegue `fetch_sub(1, AcqRel)` dopo l'estrazione, in caso di elementi già riservati ma non ancora pubblicati esegue un backoff invece di un busy-wait, e `trim_spare` restituisce i blocchi di riserva. Il produttore scrive tramite `MpscPush<'_, T>`, la cassetta di ricezione resta `!Sync` e il vincolo di consumatore singolo è soddisfatto.
- Risveglio per orlo del sonno: `CoreWakeGate<R>` coordina i due lati con quattro stati: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; la macchina a stati riusa `hio_queue::SleepGate`, chiudendo lo stesso orlo di Dekker con l'esecutore e gli altri componenti hio. Il produttore pubblica prima il messaggio, esegue `light_barrier` e poi legge lo stato; solo l'orlo stretto `CORE_SLEEPING -> CORE_PENDING` invoca `RemoteWake` per entrare nel kernel, e il backend imposta `CORE_NOTIFIED` solo dopo averlo accettato. Un produttore che incontra `CORE_PENDING` attende che il claim si risolta, non trattando un claim non consegnato come già notificato; in caso di fallimento del risveglio l'orlo viene ripristinato a `CORE_SLEEPING` e il prossimo produttore (o il retry del chiamante) reinizierà il risveglio. Il consumatore `prepare_sleep` entra prima nello stato di sonno (questa operazione include un flush dei buffer di scrittura a livello di processo), poi riesamina la coda; solo in assenza effettiva di lavoro è consentito il park; dopo il ritorno dal park si chiama `finish_sleep`. `WakeMatrix<R>` mantiene una gate allineata a riga di cache indipendente per ogni core, costruibile in modo autonomo con `new` o condivisa con l'esecutore tramite `new_with_state` sullo stesso `CoreState`.
- Esecuzione remota di future `!Send`: il vincolo di `SpawnClient::spawn_on` è `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`; l'ambiente della closure e l'output devono attraversare i thread, mentre il future costruito all'interno della closure sul core di destinazione può essere `!Send`, potendo detenere `Rc`, `Cell`, `RefCell`. Il core di destinazione esegue la closure dopo che il thread è entrato in `CoreContext` e schedula il future con `try_spawn_local`; i panic sono intercettati e convertiti in `MeshError::TaskPanicked`. Il risultato viene restituito tramite `RemoteJoinHandle<T>`, un handle basato sul canale univalue senza lock `hio_queue::Oneshot`: il core di destinazione pubblica il risultato senza lock ed è possibile attendere sul core originale, su un terzo core o in un esecutore esterno; abbandonare l'handle annulla solo l'attesa, non il task.
- Container sharded simmetrico: `Sharded<T>` costruisce un'istanza di servizio `!Send` per ogni core su un thread dedicato; `invoke_on` / `invoke_on_all` / `map_reduce` effettuano chiamate inter-core e aggregano i risultati; `stop` svuota prima i task e poi smonta progressivamente. `invoke_on` emette un solo risveglio: dopo l'inserimento in coda del task, il waker radice della shard segna contemporaneamente il target Future e risveglia il loop; il loop della shard e il segnale di stop condividono la stessa slot di risveglio senza lock; quando si sostituisce il vecchio waker, il vecchio box viene appeso alla linked list di retire e rilasciato solo alla distruzione della slot. `start_with_arg` accetta parametri per core; `start_with_enter` installa un enter guard che vive insieme al thread worker fino al suo termine, dopo che il driver è stato creato, coprendo `init` e tutte le chiamate; `start_with_enter_tick` fa sì che l'esecutore sharded riutilizzi il tick del timer del runtime del chiamante.
- Distribuzione socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fissa il numero di core, la capacità dell'anello, la matrice di risveglio e la policy di selezione; `split` restituisce un `SockCorePort` per core, una `Arc<CoreLoadTable>` condivisa e una `Arc<WakeMatrix<R>>`. `CoreLoadTable` mantiene un `AtomicU32` allineato a riga di cache per core; `SelectPolicy::PowerOfTwo` esegue solo due letture rilassate e seleziona il target in tempo costante, `RoundRobin` usa un cursore privato al port, `LeastLoaded` esegue una scansione lineare; la fonte casuale è `fastrand::Rng` con seed fornito dal chiamante. A ogni distribuzione `OwnedConnGuard::acquire` occupa prima la slot di carico del target; in caso di anello pieno, cancellazione o chiusura il rollback avviene automaticamente alla distruzione della envelope. Il core di destinazione ottiene `AdoptedSock<S>` tramite `try_recv_from` o `drain_inbox`; per la durata del socket il conteggio di carico resta invariato, al rilascio della guard il conteggio del core viene decrementato di uno e torna a zero quando non ci sono altre connessioni.

## Layout dei file

- `src/lib.rs`: dichiarazioni dei moduli, re-export alla radice crate, documentazione a livello crate e vincoli lint globali.
- `src/error.rs`: rami di fallimento di `MeshError` e alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e handle del producer `MpscPush`.
- `src/wake.rs`: orlo a quattro stati di `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` e `RemoteJoinHandle` basato su `hio_queue::Oneshot`.
- `src/sharded.rs`: container sharded simmetrico `Sharded<T>`, avvio a due fasi e ciclo di vita dell'enter guard.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dimostrazione completa di esecuzione remota di future `!Send` e distribuzione socket per core.

## Utilizzo e interfaccia

Il seguente esempio completo ed eseguibile corrisponde a `examples/spawn_dispatch.rs`:

```rust
//! Esegue future `!Send` sui core di lavoro e distribuisce i socket tra i core della mesh.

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

/// Riceve un core di lavoro derivato da remoto.
const SPAWN_CORE: usize = 0;

/// Numero di socket da passare al dispatcher.
const CONN_CNT: usize = 16;

/// Numero di core coperti dal dispatcher.
const CORE_CNT: usize = 3;

/// Capacità dell'anello: ogni socket distribuito può essere accolto, senza rollback per coda piena.
const RING_CAP: usize = CONN_CNT;

/// Budget di job e task gestiti dal thread worker a ogni round.
const BUDGET: usize = 32;

/// Socket lineare simulato: non è `Copy`, quindi viene mosso alla distribuzione come un descrittore reale.
struct MockUnboundSock {
  /// Identificatore univoco al posto del file descriptor.
  fd_id: usize,
}

/// Indirizzo del peer deterministico derivato dall'identificatore del socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle di risveglio supportato da un canale illimitato.
///
/// Un risveglio emesso tra il ri-esame del sonno e il park resta in coda, quindi
/// il thread worker non bloccherà su una notifica già avvenuta.
#[derive(Clone)]
struct ParkWake {
  /// Risveglia il thread worker in park.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea il ricevitore detenuto dal thread worker e l'handle corrispondente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un handle per un core che non va mai in park.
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

/// Waker per task locali che sblocca il park del thread in attesa.
struct ThreadWake {
  /// Thread bloccato in `block_on`.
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

/// Guida `fut` sul thread chiamante fino al completamento.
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

/// Svuota i job derivati e i task locali di un singolo core finché `stop` non è impostato.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` esegue prima i job in coda, poi sotto la barriera completa della sleep gate
    // riesamina la cassetta di ricezione e le code locali, e solo poi consente il park.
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

/// Esegue un future `!Send` su `SPAWN_CORE` e attende il risultato.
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
    // Due variabili locali `Rc<Cell>` rendono questo future `!Send`; entrambe vengono
    // create e usate solo sul core worker, mai sul thread chiamante.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Rilascia il thread worker in park affinché il suo loop osservi il flag di stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuisce socket simulati con selezione casuale a due passi e verifica il rilascio del carico.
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

  // Il core 0 fa da accettatore: ogni socket viene scelto da una selezione casuale a due passi
  // e mosso tramite l'anello orientato del core di destinazione.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ogni port svuota i socket destinati al proprio core.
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

  // Abbandonare i socket accettati rilascia tutte le guard e riporta la tabella di carico a zero.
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

## Contesto di progettazione

La comunicazione inter-core ha due approcci comuni: condividere una coda globale oppure creare canali indipendenti per ciascuna coppia di core. La coda globale richiede sincronizzazione globale, con contenzione crescente all'aumentare dei core; i canali indipendenti limitano la contenzione a una coppia, ma la memoria degli slot per `core_cnt²` anelli può superare di gran lunga il volume di comunicazione effettivo. `hio_mesh` mantiene la proprietà senza lock dei canali indipendenti, rimandando l'allocazione degli slot alla prima scrittura: il costo fisso è solo di `core_cnt²` testine di anello e `core_cnt` gate di risveglio, mentre il costo effettivo cresce con le coppie attive. Le coppie di core inattive non allocano slot né generano contenzione di riga di cache.

Il design dell'orlo del sonno risponde all'asimmetria di costi tra i due lati. Il produttore esegue una sola `light_barrier` e una sola lettura di stato per messaggio; un target in `CORE_RUNNING` o `CORE_NOTIFIED` non genera chiamate di sistema. Il consumatore esegue una sola `heavy_barrier` per park e usa il ri-esame della coda dopo l'ingresso nello stato di sonno per chiudere la finestra di wake-up perso. Solo il produttore che claima da `CORE_SLEEPING` a `CORE_PENDING` invoca il risveglio del backend, che pubblica `CORE_NOTIFIED` solo dopo averlo accettato; in caso di fallimento si ripristina `CORE_SLEEPING` e le notifiche dei produttori successivi reiniziano il risveglio. Un produttore che incontra un claim `CORE_PENDING` in corso attende la sua risoluzione prima di decidere, evitando così un orlo in cui un claim già fatto ma mai consegnato viene trattato come notificato. Le gate occupano righe di cache indipendenti per core: una notifica di un produttore non invalida lo stato di sonno dei core adiacenti.

La collocazione socket usa una selezione casuale di secondo ordine: a ogni lettura si leggono solo i contatori relaxed di due core e si sceglie quello meno carico, senza lock globali né snapshot atomico di tutti i core. I contatori di `CoreLoadTable` sono indipendenti, il risultato della selezione è solo un hint di placement non un punto di sincronizzazione; la correttezza reale è garantita da `OwnedConnGuard`, ring pieno, cancellazione e chiusura vengono rollback con precisione alla distruttione della busta. Lo stato del selettore resta sul core locale insieme al port, `PowerOfTwo` e `RoundRobin` sono a tempo costante, `LeastLoaded` è una scansione lineare.
