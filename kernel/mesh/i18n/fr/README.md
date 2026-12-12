# hio_mesh

Couche de communication inter-noyaux du runtime hio, destinée aux runtimes multi-noyaux à mémoire partagée et liés aux threads. Elle entretient pour chaque paire de noyaux un canal orienté à producteur unique et consommateur unique, une boîte aux lettres par noyau que des producteurs externes peuvent écrire de manière concurrente, et utilise des flancs de sommeil pour coordonner les réveils inter-noyaux.

Trois sous-systèmes sont fournis au-dessus des canaux et boîtes aux lettres : `SockDispatcher` répartit les sockets non liés reçus par le côté écouteur entre les noyaux selon la charge ; `SpawnHub` crée une boîte aux lettres par noyau et la scinde en worker et client, `SpawnClient::spawn_on` transmet un future `!Send` à un noyau donné pour exécution ; `Sharded<T>` maintient pour chaque noyau une instance de service `!Send` sur un thread dédié et fournit des points d'entrée d'appel inter-noyaux. Tous ces chemins ne transfèrent que la propriété et ne partagent aucun état de tâche.

## Caractéristiques principales

- Matrice SPSC orientée à allocation paresseuse : `MeshSpscMatrix::new(core_cnt, ring_cap)` n'alloue que `core_cnt²` en-têtes `CachePad<LazySpscRing<T>>` ; les tableaux de slots ne sont alloués qu'à la première écriture. Les paires orientées sans communication et les diagonales inutilisées n'occupent pas de mémoire de slots. `CachePad` est aligné sur 128 octets sur x86_64 et aarch64, de sorte que des paires orientées adjacentes ne se contestent pas les lignes de cache. La matrice est `!Sync`, `split` extrait un `CoreEndpoint` unique par noyau ; les endpoints sont `Send` mais `!Sync`, garantissant qu'il n'y a qu'un seul thread producteur et un seul thread consommateur par anneau.
- Boîte aux lettres MPSC segmentée sans encapsulation : `MpscInbox<T>` stocke directement les valeurs dans `hio_queue::MpscSeg<T>`, sans allocation avant le premier enfilement. Le flux stable réutilise des blocs de 64 slots et conserve deux blocs de secours, éliminant l'encapsulation par message. L'enfilement effectue d'abord `pending_cnt.fetch_add(1, Release)` avant d'écrire la valeur ; la re-vérification au flanc de sommeil ne manquera pas les éléments en cours de publication. `try_pop` effectue `fetch_sub(1, AcqRel)` après la sortie ; à la rencontre d'un élément réservé mais non publié, il recule au lieu de tourner à vide, et `trim_spare` peut restituer les blocs de secours. Les producteurs écrivent via `MpscPush<'_, T>` ; la boîte aux lettres elle-même reste `!Sync`, la contrainte de consommateur unique est préservée.
- Réveil par flanc de sommeil : `CoreWakeGate<R>` coordonne les deux côtés avec quatre états — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` —, réutilisant la machine à états de `hio_queue::SleepGate` et formant avec les exécuteurs et autres composants hio le même flanc de Dekker. Le producteur publie d'abord le message, exécute `light_barrier` puis lit l'état ; seul le flanc étroit `CORE_SLEEPING -> CORE_PENDING` déclenche `RemoteWake` en passant par le noyau, et l'état est passé à `CORE_NOTIFIED` seulement après acceptation par l'arrière-plan. Un producteur qui rencontre `CORE_PENDING` attend la conclusion de cette réclamation et ne traite pas une réclamation non livrée comme notifiée ; en cas d'échec du réveil, le flanc est ramené à `CORE_SLEEPING`, le prochain producteur (ou une nouvelle tentative de l'appelant) relancera le réveil. Le consommateur `prepare_sleep` entre d'abord en état de sommeil (cette opération inclut un vidage global des buffers d'écriture du processus), re-vérifie la file, n'autorise la suspension que s'il n'y a effectivement aucun travail ; au retour de la suspension, `finish_sleep` est appelé. `WakeMatrix<R>` conserve pour chaque noyau une porte alignée sur cache-line indépendante ; elle peut être créée de manière autonome via `new` ou partager le `CoreState` de l'exécuteur via `new_with_state`.
- Exécution distante de futures `!Send` : les contraintes de `SpawnClient::spawn_on` sont `F: AsyncFnOnce() -> T + Send + 'static` et `T: Send + 'static`. L'environnement de la fermeture et la sortie doivent traverser les threads ; le future construit par la fermeture dans le noyau cible peut être `!Send`, pouvant détenir des `Rc`, `Cell`, `RefCell`. Le noyau cible exécute la fermeture après que le thread soit entré dans `CoreContext`, et planifie le future via `try_spawn_local` ; un panic est capturé et converti en `MeshError::TaskPanicked`. Le résultat est retourné par `RemoteJoinHandle<T>`, un gestionnaire basé sur le canal mono-valeur sans verrou `hio_queue::Oneshot` ; le noyau cible publie le résultat sans verrouillage, et l'attente peut se faire sur le noyau d'origine, un tiers noyau ou un exécuteur externe ; la libération du gestionnaire ne lève que l'attente, sans annuler la tâche.
- Conteneur de sharding symétrique : `Sharded<T>` construit pour chaque noyau une instance de service `!Send` sur un thread dédié ; `invoke_on` / `invoke_on_all` / `map_reduce` effectuent des appels inter-noyaux et agrègent les résultats ; `stop` vidange d'abord les tâches avant de les réclamer un à un. `invoke_on` n'envoie qu'un seul réveil : après l'enfilement de la tâche, le réveilleur racine du shard marque à la fois le Future cible et réveille la boucle ; la boucle du shard et le signal d'arrêt partagent le même slot de réveil sans verrou, le remplacement de l'ancien réveilleur ne fait que le suspendre sur la liste chaînée de mise à la retraite, et sa libération n'intervient qu'à la destruction du slot. `start_with_arg` reçoit des arguments par noyau, `start_with_enter` installe après la création du driver un gardien d'entrée qui survit avec le thread de travail jusqu'au retour, couvrant `init` et tous les appels ; `start_with_enter_tick` fait en sorte que l'exécuteur du shard réutilise le tick de temporisation du runtime de l'appelant.
- Dispatch de sockets : `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixe le nombre de noyaux, la capacité de l'anneau, la matrice de réveil et la politique de sélection ; `split` fournit pour chaque noyau un `SockCorePort`, un `Arc<CoreLoadTable>` partagé et un `Arc<WakeMatrix<R>>`. `CoreLoadTable` contient un `AtomicU32` aligné sur cache-line par noyau ; `SelectPolicy::PowerOfTwo` effectue seulement deux lectures relâchées et choisit la cible en temps constant, `RoundRobin` utilise un curseur privé au port, `LeastLoaded` effectue une analyse linéaire ; la source aléatoire est `fastrand::Rng`, la graine est fournie par l'appelant. Chaque dispatch occupe d'abord le slot de charge cible via `OwnedConnGuard::acquire` ; en cas d'anneau plein, d'annulation ou de fermeture, le retour arrière est automatique à la destruction de la boîte. Le noyau cible récupère un `AdoptedSock<S>` via `try_recv_from` ou `drain_inbox` ; le compteur de charge est maintenu pendant la durée de vie du socket, et le compteur du noyau est décrémenté à la libération du gardien, revenant à zéro s'il n'y a plus de connexions.

## Disposition des fichiers

- `src/lib.rs` : déclarations de modules, réexports à la racine de la crate, documentation au niveau de la crate et contraintes de lint globales.
- `src/error.rs` : les branches d'échec de `MeshError` et l'alias `Result<T>`.
- `src/spsc.rs` : `MeshSpscMatrix` et l'endpoint par noyau `CoreEndpoint`.
- `src/mpsc.rs` : `MpscInbox` et le handle producteur `MpscPush`.
- `src/wake.rs` : flanc à quatre états de `CoreWakeGate` et `WakeMatrix`.
- `src/spawn.rs` : `SpawnHub`, `SpawnClient`, `SpawnWorker` et `RemoteJoinHandle` basé sur `hio_queue::Oneshot`.
- `src/sharded.rs` : conteneur de sharding symétrique `Sharded<T>`, démarrage en deux phases et cycle de vie du gardien d'entrée.
- `src/dispatch.rs` : `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` et `SelectPolicy`.
- `examples/spawn_dispatch.rs` : démonstration complète de l'exécution distante de futurs `!Send` et du dispatch de sockets par noyau.

## Utilisation et interface

L'exemple complet et exécutable ci-dessous correspond à `examples/spawn_dispatch.rs` :

```rust
//! Exécuter un future `!Send` sur un noyau de travail et dispatcher les sockets entre les noyaux du mesh.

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

/// Noyau de travail qui reçoit des tâches dérivées à distance.
const SPAWN_CORE: usize = 0;

/// Nombre de sockets passés au dispatcheur.
const CONN_CNT: usize = 16;

/// Nombre de noyaux couverts par le dispatcheur.
const CORE_CNT: usize = 3;

/// Capacité de l'anneau : chaque socket dispatché peut être contenu, aucun retour arrière ne se produit en cas de file pleine.
const RING_CAP: usize = CONN_CNT;

/// Budget de jobs et de tâches traités par le thread de travail à chaque tour.
const BUDGET: usize = 32;

/// Simulation de socket linéaire : non `Copy`, il est donc déplacé lors du dispatch comme un descripteur réel.
struct MockUnboundSock {
  /// Identifiant unique remplaçant un descripteur de fichier.
  fd_id: usize,
}

/// Adresse de pair déterministe dérivée de l'identifiant de socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Gestionnaire de réveil soutenu par un canal non borné.
///
/// Un réveil émis entre la re-vérification en sommeil et la suspension reste dans la file, donc
/// le thread de travail ne bloquera pas sur une notification déjà survenue.
#[derive(Clone)]
struct ParkWake {
  /// Réveiller le thread de travail en suspension.
  tx: Sender<()>,
}

impl ParkWake {
  /// Créer l'extrémité de réception détenue par le thread de travail et le gestionnaire correspondant.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Créer un gestionnaire pour un noyau qui ne se suspend jamais.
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

/// Réveilleur de tâches locales qui lève la suspension du thread en attente.
struct ThreadWake {
  /// Thread bloqué dans `block_on`.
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

/// Faire progresser `fut` sur le thread d'appel jusqu'à achèvement.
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

/// Vider les jobs dérivés et les tâches locales d'un noyau individuel jusqu'à ce que `stop` soit positionné.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` exécute d'abord les jobs en file, puis sous la barrière complète de la porte de sommeil
    // re-vérifie la boîte aux lettres et la file locale, avant d'autoriser la suspension.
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

/// Exécuter un future `!Send` sur `SPAWN_CORE` et attendre le résultat.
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
    // Deux variables locales `Rc<Cell>` rendent ce future `!Send` ; les deux sont uniquement
    // créées et utilisées sur le noyau de travail, jamais sur le thread d'appel.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Libérer le thread de travail en suspension pour que sa boucle observe le drapeau d'arrêt.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatcher des sockets simulés par sélection aléatoire en deux essais et vérifier la libération de la charge.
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

  // Le noyau 0 agit en tant qu'accepteur : chaque socket est sélectionné par
  // la politique aléatoire en deux essais, puis acheminé via l'anneau orienté du noyau cible.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Chaque port vide les sockets destinés à son noyau.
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

  // Supprimer les sockets acceptés libère tous les gardiens et ramène le tableau de charge à zéro.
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

La communication inter-noyaux suit deux approches courantes : partager une file globale ou créer des canaux indépendants pour chaque paire de noyaux. Une file globale nécessite une synchronisation globale, et le contentieux s'aggrave à mesure que le nombre de noyaux augmente ; des canaux indépendants limitent le contentieux à une seule paire de noyaux, mais la mémoire des slots de `core_cnt²` anneaux peut largement dépasser le volume de communication effectif. `hio_mesh` conserve la propriété sans verrou des canaux indépendants tout en reportant l'allocation des slots à la première écriture : le coût fixe se limite à `core_cnt²` têtes d'anneaux et `core_cnt` portes de réveil, le coût réel croissant avec le nombre de paires orientées actives. Les paires de noyaux inactives n'allouent ni slots ni ne génèrent de contentieux de cache-line.

La conception du flanc de sommeil vise l'asymétrie des coûts entre les deux côtés. Le producteur n'exécute par message qu'un seul `light_barrier` et une seule lecture d'état ; un objectif en `CORE_RUNNING` ou `CORE_NOTIFIED` ne déclenche aucun appel système. Le consommateur n'exécute par suspension qu'un seul `heavy_barrier`, et la re-vérification de la file après l'entrée en état de sommeil verrouille la fenêtre de perte de réveil. Seul le producteur qui réclame la transition de `CORE_SLEEPING` à `CORE_PENDING` appelle le réveil de l'arrière-plan, et ne publie `CORE_NOTIFIED` qu'après acceptation ; en cas d'échec, l'état est ramené à `CORE_SLEEPING` et les notifications du producteur suivant relanceront ce réveil. Un producteur qui rencontre une réclamation `CORE_PENDING` en cours attend sa conclusion avant de décider, empêchant ainsi un flanc où une réclamation « déjà revendiquée mais jamais livrée » serait traitée comme notifiée. Les portes sont remplies en cache-line de manière indépendante par noyau, et la notification d'un producteur n'invalidera pas l'état de sommeil du noyau adjacent.

Le placement des sockets repose sur une sélection aléatoire à deux : à chaque fois, on lit seulement les compteurs relâchés de deux noyaux et on retient le moins chargé, sans verrou global ni instantané atomique de l'ensemble des noyaux. Les compteurs de `CoreLoadTable` sont chacun indépendants ; le résultat de la sélection n'est qu'un indice de placement, non un point de synchronisation. L'exactitude réelle est garantie par `OwnedConnGuard` : en cas d'anneau plein, d'annulation ou de fermeture, une occupation est rétrogradée exactement une fois lors de la destruction de l'enveloppe. L'état du sélecteur reste local au noyau via le port ; `PowerOfTwo` et `RoundRobin` sont en temps constant, `LeastLoaded` en balayage linéaire.
