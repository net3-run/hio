[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend de chaos déterministe de hio, il fournit à la boucle d'événements mono-cœur une injection de pannes reproductible, un système de fichiers et un réseau purement en mémoire, ainsi qu'une horloge pilotée manuellement. Il place la soumission, la complétion, l'annulation et la récupération des opérations de type future dans une même boucle de test, permettant de vérifier à répétition les chemins de zéro copie, de location de tampons et de récupération de pages, sans noyau réel.

## Caractéristiques principales

- Injection de pannes mono-cœur : toutes les opérations sont mis en file d'attente sur le driver d'un seul et même thread ; le chaos injecte, en fonction de la graine, des complétions désordonnées, des transferts tronqués, des épuisements de tampons gérés et des complétions en retard.
- Table de slots paginée : `PagedSlab` accueille 64 slots en cours sur des pages de 4 Ko ; les pages entièrement vides sont libérées lors de la récupération périodique ou manuelle, selon un seuil de niveau à moyenne mobile exponentielle ; la récupération élève `gen_floor`, de sorte qu'une complétion tardive ne tombe pas sur un slot réutilisé.
- Zéro copie en deux phases : `tcp_send_zc` reçoit d'abord une complétion avec `MORE`, le tampon restant détenu par le noyau ; ensuite `NOTIF` réveille la tâche et lui rend le même bloc. Si la tâche est abandonnée, le jeton `ManuallyDrop` laisse la propriété dans le slot, et la libération n'intervient qu'à l'arrivée de la notification.
- Backend purement en mémoire : `MockFs` conserve l'arborescence des répertoires et le contenu des fichiers ; `MockNet` relie les extrémités de flux par des anneaux de bytes ; les datagrammes prennent en charge la réception et l'émission par lots, l'offload de segmentation et le bit de notification explicite de congestion.
- Injection de signaux en mémoire : `SignalState` maintient l'écoute de `MockSignal` via une liste de disponibilité des emplacements ; `inject_signal` et `inject_signal_err` mémorisent la distribution des signaux et des pannes selon le masque de bits. Aucun événement n'est perdu entre des `await` consécutifs, sans appel système ni instruction atomique.
- Horloge manuelle : `MockClock` ne lit pas l'heure du système d'exploitation ; la boucle de test l'avance pas à pas, le driver faisant progresser exactement 1 ms par pas.
- Reproductibilité par graine : une même graine dans `ChaosCfg` produit la même séquence de pannes ; les compteurs et les variations de slots et de pages sont comparables pas à pas.

## Organisation des fichiers

| Fichier                  | Contenu                                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportation des modules ; toutes les interfaces publiques sont importées depuis la racine du paquet.                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` et le flux aléatoire.                                        |
| `src/clock.rs`           | `MockClock` et la constante du nombre de nanosecondes par milliseconde.                                                |
| `src/wake.rs`            | `MockWake`, l'enregistrement local de thread pour les réveils et l'identifiant du driver.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` et liste de disponibilité des emplacements de signaux.                                |
| `src/topo.rs`            | `MockTopo` et la disposition fixe de 12 processeurs.                                                                   |
| `src/fs.rs`              | Arborescence de répertoires purement en mémoire de `MockFs` et poignée `MockFile`.                                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` et `MockUnboundSock`.                                           |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, file d'attente des opérations et diverses tâches asynchrones.                            |
| `examples/mock_chaos.rs` | Démonstration complète : topologie, zéro copie, annulation, fichiers, tampons locés, récupération de pages et horloge. |

## Utilisation et interface

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Pour une démonstration complète et exécutable, voir [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interface

### Driver et plateforme

`MockPlatform` implémente `Platform` : `probe_topo` renvoie `MockTopo`, `new_driver` renvoie le driver et le poignee de réveil ; les types associés `Topo`, `Wake` et `Driver` sont respectivement `MockTopo`, `MockWake` et `MockDriver`.

`MockDriver` détient l'état complet de la boucle de test et ne peut être utilisé que sur le thread qui l'a créé.

- `new` / `with_chaos` : crée un driver calme selon `DriverCfg`, ou avec une configuration de chaos explicite ; les deux renvoient `Rc<Self>` et `MockWake`.
- `tick` : déplace la file tampon dans la liste des opérations en cours et fait avancer d'un pas ; renvoie le nombre d'opérations complétées à ce pas.
- `advance_clock` / `now_ns` : fait avancer ou lit l'heure simulée manuellement.
- `chaos_stat` : récupère un instantané des compteurs.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt` : nombre de slots en cours, nombre de pages de 4 Ko, plancher de génération et nombre cumulé de pages récupérées.
- `tcp_pair` / `uds_pair` : crée une paire d'extrémités de flux déjà connectées.
- `set_direct_supported` : choisit si l'ouverture en mode sans tampon est acceptée.
- `take_wake_cnt` / `take_wake_record` : lit et remet à zéro les enregistrements de réveil locaux ; le second renvoie également le cœur source de la dernière inscription faite sur le thread propriétaire via `wake_from_core`.
- Implémente `Clock` : `now_ns` transmet vers l'horloge simulée.
- Implémente `IoDriver` : `flush_submit` déplace la file tampon, `submit_wait` fait avancer d'un pas, `reclaim_idle` récupère immédiatement les pages inactives, `local_wake` renvoie le poignee de réveil pointant vers cette boucle.
- Implémente également `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` et `FsDriver`, plaçant les requêtes fichiers et sockets dans la même liste en cours.

### Configuration de chaos et compteurs

`ChaosCfg` décrit les taux de pannes ; les champs en pourcentage sont tronqués à 100 lorsqu'ils sont définis via les méthodes `with_*`.

- `seed` : graine du flux aléatoire reproductible.
- `reorder_pct` : pourcentage de complétions désordonnées.
- `short_io_pct` : pourcentage de transferts tronqués.
- `short_max_len` : longueur maximale en bytes des transferts courts.
- `enobufs_pct` : pourcentage d'échecs d'allocation de tampons gérés.
- `zc_notif_delay_max` : nombre maximal de battements de délai avant la notification zéro copie.
- `stale_cqe_pct` : pourcentage de complétions tardives laissées en suspens.
- `reclaim_every_tick` : intervalle en battements entre deux récupérations de pages inactives ; zéro désactive la récupération.
- `new` : configuration calme, aucune panne injectée ; `Default` équivaut à `new(0)`.
- `stress` : configuration à haute intensité — désordre 40 %, transferts courts 35 %, plafond 64 bytes, épuisement 15 %, délai de notification 3 battements, retard 30 %, récupération tous les 16 battements.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick` : remplacement individuel du champ correspondant.

`ChaosStat` conserve les compteurs : `submit_cnt` nombre de soumissions, `complete_cnt` nombre de complétions, `reorder_cnt` nombre de désordres, `short_io_cnt` nombre de transferts courts, `enobufs_cnt` nombre d'épuisements (épuisement du pool et épuisement injecté comptés tous deux), `zc_more_cnt` nombre de premières complétions avec `MORE`, `zc_notif_cnt` nombre de complétions de notification, `cancel_cnt` nombre de tâches en cours abandonnées, `orphan_drop_cnt` nombre de slots orphelins libérés (slots orphelins libérés à la complétion et extrémités non adoptées libérées à la destruction, tous comptés), `stale_cqe_injected_cnt` nombre de complétions tardives injectées, `stale_cqe_ignored_cnt` nombre de complétions tardives ignorées, `reclaim_page_cnt` nombre de pages récupérées.

`MOCK_ENOBUFS_MSG` est le message d'erreur porté lors d'un épuisement injecté ; `is_enobufs` détermine si une erreur correspond à cette injection, la condition étant `OutOfMemory` avec un message contenant `ENOBUFS`.

### Topologie

`MockTopo` simule 2 nœuds NUMA ; chaque nœud dispose de 2 cœurs de performance et de 2 cœurs d'efficacité, chaque cœur de performance étant associé à 2 frères en hyper-threading, soit 12 processeurs logiques au total.

- `new` / `with_cpu_li` / `Default` : construit la disposition par défaut, ou selon la liste de processeurs fournie par l'appelant.
- `reset_pin` : efface l'enregistrement d'attachement à un cœur du thread courant.
- `Topology` : `probe` renvoie la disposition fixe, `allowed_cpu_li` fournit la liste des processeurs, `pin_current` enregistre le processeur courant, `pin_verify` vérifie l'enregistrement.

### Réveil

`MockWake` est un poignee de réveil inter-thread, implémentant `RemoteWake`.

- `wake` / `wake_from_core` : sur le thread propriétaire, incrémentent le compteur ; `wake_from_core` enregistre en plus le cœur source. Sur un autre thread, les deux appellent simplement `Thread::unpark` sans modifier le registre.
- Un réveil arrivé après la destruction du driver ne recrée pas l'entrée du registre ; le registre local au thread ne reste pas en suspens.
- `MockDriver::take_wake_record` lit et remet à zéro le compteur et le cœur source le plus récent ; `take_wake_cnt` ne renvoie que le compteur, mais remet également ce enregistrement à zéro.

### Horloge

`MockClock` est une horloge monotone qui ne lit pas l'heure du système d'exploitation.

- `new` : l'horloge reste au zéro absolu.
- `now_ns` / `tick_cnt` : nombre de nanosecondes courants et nombre de pas exécutés.
- `advance` / `advance_ns` : avance par intervalle de temps ou par nombre de nanosecondes, avec addition saturée.
- `step_tick` : avance du nombre de nanosecondes indiqué et incrémente le compteur de pas.
- `Clock::now_ns` : porte le même nom que la méthode intrinsèque ; renvoie vers la même lecture.

### Système de fichiers

`MockFs` est l'implémentation purement en mémoire derrière `FsDriver` : le répertoire racine est `/`, les chemins sont découpés sur `/` et `\` avec résolution de `.` et `..` ; chaque fichier ouvert correspond à une poignée, et la liste des répertoires est triée par nom. `MockFile` est une poignée numérotée, implémentant `Debug`.

- L'ouverture vérifie `direct`, `create`, `create_new` et `truncate` ; le chemin parent doit être un répertoire, et une création en doublon renvoie `AlreadyExists`.
- La lecture et l'écriture vérifient les permissions selon le mode d'ouverture ; l'écriture en append tombe en fin de fichier ; l'écriture étend le fichier par zéros ; `file_alloc` réserve seulement la capacité ; `file_set_len` ajuste la longueur.
- Les opérations sur répertoires couvrent la création, la création récursive, la suppression de fichier, la suppression de répertoire vide, le renommage, la synchronisation de répertoire et la listation ; le répertoire racine ne peut ni être supprimé ni renommé, et le renommage ne peut pas déplacer un répertoire dans sa propre sous-arborescence.
- Un chemin non UTF-8 valide, une plage dépassant l'espace d'adresses, un répertoire non vide, etc. sont mappés sur le `io::ErrorKind` correspondant.

Le type associé `File` de `FsDriver` est `MockFile` ; les méthodes comprennent `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` et `fs_read_dir`.

`send_file_raw` de `SendFileDriver` lit l'intervalle indiqué dans le fichier simulé et l'écrit vers l'extrémité de flux ; renvoie le nombre de bytes réellement transmis.

### Pool de tampons et sockets

`MockBufPool` est créé par `NetDriver::buf_pool_new` ; il conserve un nombre fixe de blocs initialisés à zéro.

- `total_cap` / `buf_len` / `free_cnt` : nombre total de blocs, taille en bytes de chaque bloc et nombre actuellement libre.
- Un échec d'acquisition de bloc renvoie `ENOBUFS` ; l'épuisement injecté aboutit à la même erreur.
- `MockManagedBuf` est un bloc locé : `as_slice` renvoie le préfixe initialisé, `cap` renvoie la capacité totale du bloc ; implémente `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` et `SetLen` ; à la destruction, le bloc est restitué au pool.

`MockSock` est une poignée de socket enregistrée sur le driver. `MockUnboundSock` est une poignée ouverte par le driver mais pas encore remise à la boucle d'événements ; `sock_adopt` vérifie le driver et le thread propriétaire, une poignée étrangère renvoie `Unsupported` ; une poignée acceptée mais non adoptée est enregistrée lors de la destruction du thread propriétaire, et le driver libère l'extrémité au pas suivant.

Les méthodes de `NetDriver` sont `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` et `sock_close` ; les deux méthodes de récupération de socket standard renvoient `Unsupported`.

`TcpDriver` couvre `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown` ; `tcp_connect_with` connecte d'abord puis transmet la zone tampon.

`UdpDriver` couvre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` et `udp_send_gso` ; il offre également en mode non bloquant `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` et `try_send_gso`. La charge de segmentation par défaut est de 1472 bytes ; les ports éphémères datagrammes sont attribués à partir de 50000.

`UdsDriver` couvre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown` ; la table d'écoute par chemin garantit qu'un même chemin ne peut être lié qu'une seule fois ; l'adresse locale est représentée par une adresse non spécifiée.

### Simulation de chaos étendue

- `ExtChaosCfg` et `ExtChaosStat` : injectent respectivement le dépassement de surveillance de répertoires (`watch_overflow_pct`), le réordonnancement (`watch_reorder_pct`), les conflits de verrous de plage (`lock_conflict_pct`), le plafond de quota de descripteurs UDS (`handle_quota_cap`) et la troncature des messages de contrôle (`cmsg_trunc_pct`).
- Contrats de couverture : `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, liens physiques, liens symboliques, verrous de plage, horodatage et E/S vectorielle), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` et `TtyDriver`, le tout restant mono-cœur, sans appel système, et compatible avec les vérifications strictes de Miri.
