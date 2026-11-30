[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

La couche de communication inter-noyaux du temps d'exécution hio, conçue pour les runtime multinoyaux en mémoire partagée et liés aux threads. Elle maintient, pour chaque paire de noyaux, un canal orienté à producteur unique et consommateur unique, ainsi qu'une boîte de réception par noyau vers laquelle des producteurs externes peuvent écrire de manière concurrente, et coordonne le réveil inter-noyaux au moyen d'un flanc de sommeil à trois états.

Deux sous-systèmes sont fournis au-dessus des canaux et boîtes de réception : `SockDispatcher` distribue les sockets non liés reçus du côté écouteur sur les divers noyaux selon la charge ; `SpawnHub` crée une boîte de réception par noyau et la découpe en worker et client, `SpawnClient::spawn_on` achemine un futur `!Send` vers un noyau cible pour exécution. Les deux chemins ne transmettent que la propriété, sans partager l'état de la tâche.

## Caractéristiques principales

- Matrice SPSC orientée à allocation paresseuse : `MeshSpscMatrix::new(core_cnt, ring_cap)` n'alloue que `core_cnt²` en-têtes `CachePad<LazySpscRing<T>>` ; les tableaux de slots ne sont alloués qu'à la première écriture. Les paires orientées sans communication et les diagonales inutilisées n'occupent pas de mémoire de slots. `CachePad` est aligné sur 128 octets sur x86_64 et aarch64, de sorte que des paires orientées adjacentes ne se contestent pas les lignes de cache. La matrice est `!Sync`, `split` extrait un `CoreEndpoint` unique par noyau ; les endpoints sont `Send` mais `!Sync`, garantissant qu'il n'y a qu'un seul thread producteur et un seul thread consommateur par anneau.
- Boîte de réception MPSC intrusive : `MpscInbox<T>` alloue une enveloppe `#[repr(C)]` pour chaque valeur, le nœud de liaison se trouvant au champ zéro, de sorte qu'une mise en file ne nécessite qu'une seule allocation de boîtier et un `swap` sans blocage. La mise en file incrémente d'abord le compteur d'éléments en attente avant de publier le lien, et la reconsultation du flanc de sommeil ne laisse échapper aucun élément en cours de liaison ; le `try_pop` côté consommateur effectue un backoff lorsqu'il rencontre `PopRes::Busy`, sans tourner en rond. Les producteurs écrivent via `MpscPush<'_, T>`, la boîte de réception elle-même reste `!Sync`, et la contrainte de consommateur unique est respectée.
- Réveil par flanc de sommeil à trois états : `CoreWakeGate<R>` coordonne les deux côtés via les états `CORE_RUNNING`, `CORE_SLEEPING` et `CORE_NOTIFIED`. Le producteur publie d'abord le message, exécute `light_barrier`, puis lit l'état ; seul le flanc étroit `CORE_SLEEPING -> CORE_NOTIFIED` déclenche `RemoteWake` pour entrer dans le noyau. Côté consommateur, `prepare_sleep` entre d'abord en état de sommeil, exécute `heavy_barrier`, puis reconsulte la file ; la suspension n'est autorisée que s'il n'y a effectivement aucune tâche en attente ; après retour de la suspension, `finish_sleep` est appelé. `WakeMatrix<R>` conserve pour chaque noyau une porte indépendante alignée sur une ligne de cache, initialisable de façon autonome via `new` ou partageable avec l'état `CoreState` de l'exécuteur via `new_with_state`.
- Exécution distante de futurs `!Send` : les contraintes de `SpawnClient::spawn_on` sont `F: AsyncFnOnce() -> T + Send + 'static` et `T: Send + 'static` ; l'environnement de la closure et la sortie doivent traverser les threads, tandis que le futur construit dans le noyau cible par la closure peut être `!Send` et contenir des `Rc`, `Cell`, `RefCell`. Le noyau cible exécute la closure après que le thread est entré dans `CoreContext`, puis planifie le futur via `try_spawn_local` ; un panic est capturé et converti en `MeshError::TaskPanicked`. Le résultat est renvoyé via `RemoteJoinHandle<T>`, un handle fondé sur un slot atomique mono-valeur, qui peut être attendu dans le noyau d'origine, un troisième noyau ou un exécuteur externe ; abandonner le handle ne désenregistre que l'attente, sans annuler la tâche.
- Dispatch de sockets : `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixe le nombre de noyaux, la capacité des anneaux, la matrice de réveil et la stratégie de sélection ; `split` fournit un `SockCorePort` par noyau, ainsi qu'un `Arc<CoreLoadTable>` et un `Arc<WakeMatrix<R>>` partagés. `CoreLoadTable` contient un `AtomicU32` aligné sur une ligne de cache par noyau ; `SelectPolicy::PowerOfTwo` effectue simplement deux lectures relâchées et sélectionne la cible en temps constant, `RoundRobin` utilise un curseur privé au port, et `LeastLoaded` effectue un balayage linéaire. Chaque dispatch occupe d'abord le slot de charge cible via `OwnedConnGuard::acquire` ; en cas d'anneau plein, d'annulation ou de fermeture, le décompte est automatiquement rétrogradé lors de la destruction de l'enveloppe. Le noyau cible récupère le `AdoptedSock<S>` via `try_recv_from` ou `drain_inbox` ; le compteur de charge reste maintenu pendant la durée de vie du socket, le compteur du noyau est décrémenté d'une unité à la libération du garde, et ramené à zéro si aucune autre connexion ne subsiste.

## Structure des modules

- `src/lib.rs` : déclarations de modules, réexports à la racine de la crate, documentation au niveau de la crate et contraintes de lint globales.
- `src/error.rs` : les branches d'échec de `MeshError` et l'alias `Result<T>`.
- `src/spsc.rs` : `MeshSpscMatrix` et l'endpoint par noyau `CoreEndpoint`.
- `src/mpsc.rs` : `MpscInbox` et le handle producteur `MpscPush`.
- `src/wake.rs` : le flanc à trois états de `CoreWakeGate` et `WakeMatrix`.
- `src/spawn.rs` : `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` et le slot de retour mono-valeur.
- `src/dispatch.rs` : `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` et `SelectPolicy`.
- `examples/spawn_dispatch.rs` : démonstration complète de l'exécution distante de futurs `!Send` et du dispatch de sockets par noyau.

## Exemples d'utilisation

L'exemple complet et exécutable ci-dessous correspond à `examples/spawn_dispatch.rs` :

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

## Contexte de conception

Deux approches courantes existent pour la communication inter-noyaux : partager une file globale, ou créer un canal indépendant pour chaque paire de noyaux. Une file globale impose une synchronisation globale dont la contention s'accentue avec le nombre de noyaux ; un canal indépendant confine la contention à une paire de noyaux donnée, mais la mémoire de slots de `core_cnt²` anneaux peut largement dépasser le volume de communication réel. `hio_mesh` conserve la propriété sans verrouillage des canaux indépendants, tout en reportant l'allocation des slots à la première écriture : le coût fixe se limite à `core_cnt²` en-têtes d'anneau et `core_cnt` portes de réveil, le coût réel croissant avec le nombre de paires orientées actives. Une paire de noyaux inactives n'octroie ni slots ni contention de lignes de cache.

La conception du flanc de sommeil cible l'asymétrie de coût entre les deux côtés. Le producteur n'exécute qu'un `light_barrier` et une lecture d'état par message ; une cible en état de fonctionnement ou déjà notifiée ne déclenche aucun appel système. Côté consommateur, chaque suspension n'exécute qu'un `heavy_barrier`, et la reconsultation de la file après l'entrée en état de sommeil referme la fenêtre de réveil manqué. Seuls les messages qui traversent effectivement `CORE_SLEEPING -> CORE_NOTIFIED` invoquent le réveil côté noyau, de sorte que le chemin de haut débit reste en espace utilisateur et que le chemin d'inactivité seul paie le coût du noyau. Les portes remplissent une ligne de cache indépendante par noyau, et une notification d'un producteur n'invalide pas l'état de sommeil d'un noyau voisin.

Le placement des sockets repose sur une sélection aléatoire à deux : à chaque fois, on lit seulement les compteurs relâchés de deux noyaux et on retient le moins chargé, sans verrou global ni instantané atomique de l'ensemble des noyaux. Les compteurs de `CoreLoadTable` sont chacun indépendants ; le résultat de la sélection n'est qu'un indice de placement, non un point de synchronisation. L'exactitude réelle est garantie par `OwnedConnGuard` : en cas d'anneau plein, d'annulation ou de fermeture, une occupation est rétrogradée exactement une fois lors de la destruction de l'enveloppe. L'état du sélecteur reste local au noyau via le port ; `PowerOfTwo` et `RoundRobin` sont en temps constant, `LeastLoaded` en balayage linéaire.
