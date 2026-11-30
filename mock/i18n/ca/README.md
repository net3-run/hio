[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend de caos determinista de hio que proporciona injecció de falles reproducible, sistema de fitxers i xarxa purament de memòria i rellotge avançat manualment per al bucle d'esdeveniments de nucli únic. Col·loca la submissió, el completament, la cancel·lació i la recuperació de les operacions de tipus completament dins del mateix bucle de proves, de manera que les passes de còpia zero, lloguer de búfers i recuperació de pàgines es puguin verificar repetidament sense un nucli real.

## Característiques principals

- Injecció de falles de nucli únic: totes les operacions es cerquen al conductor del mateix fil i, segons la llavor, s'injecten completaments en desordre, transferències curtes, esgotament del búfer gestionat i completaments tardans.
- Taula de ranures paginades: `PagedSlab` allotja 64 ranures en trànsit en pàgines de 4 KB; les pàgines completament buides es lliberen en la recuperació periòdica o manual segons el nivell de mitjana mòbil exponencial; la recuperació fa pujar `gen_floor` i els completaments tardans no acerteixen ranures reutilitzades.
- Còpia zero en dues fases: `tcp_send_zc` primer rep un completament amb `MORE`, el búfer segueix sota retenció del nucli i després `NOTIF` desperta la tasca i retorna el mateix bloc; quan la tasca es descarta, el testimoni `ManuallyDrop` deixa la propietat a la ranura i només es llibera quan arriba la notificació.
- Backend purament de memòria: `MockFs` emmagatzema l'arbre de directoris i el contingut dels fitxers; `MockNet` connecta els endpoints de flux amb anells de bytes; els datagrames admeten enviament i recepció en lot, descàrrega de segmentació i bit de notificació explícita de congestió.
- Injecció de senyals en memòria: `SignalState` manté les subscripcions de `MockSignal` mitjançant una llista lliure de llocs, i `inject_signal` i `inject_signal_err` llastrellen la entrega i les falles segons el mapa de bits del senyal, sense perdre esdeveniments entre `await` consecutius, i sense crides al sistema ni instruccions atòmiques.
- Rellotge manual: `MockClock` no llegeix l'hora del sistema operatiu; el bucle de proves el fa avançar pas a pas i el conductor avança un mil·lisegon fix per pas.
- Reproducible amb llavor: la mateixa llavor de `ChaosCfg` genera la mateixa seqüència de falles; els comptadors i els canvis de pàgines de ranures es poden comparar pas a pas.

## Disposició dels fitxers

| Fitxer                   | Contingut                                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportació de mòduls; les interfícies públiques s'importen des de l'arrel del paquet.                                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` i flux aleatori.                                              |
| `src/clock.rs`           | `MockClock` i la constant de nanosegons per mil·lisegon.                                                                |
| `src/wake.rs`            | `MockWake`, registre local de fil de desperts i número de conductor.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` i la llista lliure de llocs de senyal.                                |
| `src/topo.rs`            | `MockTopo` i disposició fixa de 12 processadors.                                                                        |
| `src/fs.rs`              | Arbre de directoris purament de memòria de `MockFs` i mànecs de `MockFile`.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` i `MockUnboundSock`.                                             |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, cua d'operacions i tasques asíncrones variades.                                           |
| `examples/mock_chaos.rs` | Demonstració completa: topologia, còpia zero, cancel·lació, fitxers, búfers llogats, recuperació de pàgines i rellotge. |

## Ús i interfícies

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

Es pot trobar una demostració completa i executable a [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfícies

### Conductor i plataforma

`MockPlatform` implementa `Platform`: `probe_topo` retorna `MockTopo`, `new_driver` retorna el conductor i el mànec de despert; els tipus associats `Topo`, `Wake` i `Driver` són `MockTopo`, `MockWake` i `MockDriver` respectivament.

`MockDriver` reté l'estat de tot el bucle de proves i només es pot utilitzar al fil que el va crear.

- `new` / `with_chaos`: crea un conductor tranquil segons `DriverCfg` o amb una configuració de caos explícita; tots dos retornen `Rc<Self>` i `MockWake`.
- `tick`: mou la cua temporal a la llista en trànsit i avança un pas; retorna el nombre d'operacions completades en aquest pas.
- `advance_clock` / `now_ns`: avança manualment o llegeix el temps simulat.
- `chaos_stat`: obté una instantània dels comptadors.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: nombre de ranures en trànsit, pàgines de 4 KB, fons de generació i pàgines recuperades acumulades.
- `tcp_pair` / `uds_pair`: crea un parell d'endpoints de flux ja connectats.
- `set_direct_supported`: selecciona si s'admet l'obertura sense búfer.
- `take_wake_cnt` / `take_wake_record`: llegeix i posa a zero el registre local de desperts; el segon retorna també el nucli d'origen de l'últim registre al fil propietari mitjançant `wake_from_core`.
- Implementa `Clock`: `now_ns` redirigeix al rellotge simulat.
- Implementa `IoDriver`: `flush_submit` mou la cua temporal, `submit_wait` avança un pas, `reclaim_idle` recupera immediatament les pàgines lliures i `local_wake` retorna el mànec de despert que apunta a aquest bucle.
- També implementa `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` i `FsDriver`, i insereix les peticions de fitxers i connectors a la mateixa llista en trànsit.

### Configuració de caos i comptadors

`ChaosCfg` descriu les taxes de falles; els camps percentuals es trunquen a 100 quan es configuren amb els mètodes `with_*`.

- `seed`: llavor del flux aleatori reproducible.
- `reorder_pct`: percentatge de completaments en desordre.
- `short_io_pct`: percentatge de transferències truncades.
- `short_max_len`: nombre màxim de bytes d'una transferència curta.
- `enobufs_pct`: percentatge d'errors d'assignació del búfer gestionat.
- `zc_notif_delay_max`: nombre màxim de pas de retard abans de la notificació de còpia zero.
- `stale_cqe_pct`: percentatge de completaments tardans que es deixen.
- `reclaim_every_tick`: cada quants pas es recuperen les pàgines lliures; zero significa desactivat.
- `new`: configuració tranquil·la sense injecció de falles; `Default` és equivalent a `new(0)`.
- `stress`: configuració d'alta intensitat: 40 % de desordre, 35 % de transferències curtes, límit de transferència curta de 64 bytes, 15 % d'esgotament, retard de notificació de 3 pas, 30 % de tardanes i recuperació cada 16 pas.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: solapeja cada camp corresponent.

`ChaosStat` emmagatzema els comptadors: `submit_cnt` nombre de submissos, `complete_cnt` nombre de completaments, `reorder_cnt` nombre de desordres, `short_io_cnt` nombre de transferències curtes, `enobufs_cnt` nombre d'esgotaments (s'hi inclouen tant l'esgotament del pou com l'injecció d'esgotament), `zc_more_cnt` nombre de primers completaments amb `MORE`, `zc_notif_cnt` nombre de completaments per notificació, `cancel_cnt` nombre de tasques en trànsit descartades, `orphan_drop_cnt` nombre de ranures òrfes lliberades (s'hi inclouen tant les ranures òrfes lliberades en el completament com els endpoints no adoptats lliberats en la destrucció), `stale_cqe_injected_cnt` nombre de completaments tardans injectats, `stale_cqe_ignored_cnt` nombre de completaments tardans descartats i `reclaim_page_cnt` nombre de pàgines recuperades.

`MOCK_ENOBUFS_MSG` és el missatge d'error que s'adhereix en injectar esgotament; `is_enobufs` verifica si l'error és aquesta injecció, amb la condició que sigui `OutOfMemory` i que el missatge contingui `ENOBUFS`.

### Topologia

`MockTopo` simula 2 nodes d'accés a memòria no coherent; cada node té 2 nuclis de rendiment i 2 nuclis d'eficiència energètica, i cada nucli de rendiment duu 2 germans de superhil, amb un total de 12 processadors lògics.

- `new` / `with_cpu_li` / `Default`: construeix la disposició per defecte o, en cas contrari, la construeix amb la llista de processadors aportada pel cridador.
- `reset_pin`: neteja el registre de fixació al nucli del fil actual.
- `Topology`: `probe` retorna la disposició fixa, `allowed_cpu_li` proporciona la llista de processadors, `pin_current` registra el processador actual i `pin_verify` comprova el registre.

### Despert

`MockWake` és un mànec de despert entre fils i implementa `RemoteWake`.

- `wake` / `wake_from_core`: al fil propietari s'acumulen els comptadors i `wake_from_core` registra també el nucli d'origen; en altres fils, ambdós només criden `Thread::unpark` i no modifiquen el registre.
- Els desperts que arriben després de destruir el conductor no reinicien els elements registrats i el registre local de fil no es reté.
- `MockDriver::take_wake_record` llegeix i posa a zero els comptadors i el nucli d'origen més recent; `take_wake_cnt` només retorna el comptador, però també posa a zero aquest registre.

### Rellotge

`MockClock` és un rellotge monòton que no llegeix l'hora del sistema operatiu.

- `new`: queda parat en el moment zero.
- `now_ns` / `tick_cnt`: nombre actual de nanosegons i nombre de pas executats.
- `advance` / `advance_ns`: avança segons un interval de temps o un nombre de nanosegons, amb suma saturada.
- `step_tick`: avança el nombre de nanosegons indicat i incrementa el comptador de pas en un.
- `Clock::now_ns`: té el mateix nom que el mètode inherent i redirigeix a la mateixa lectura.

### Sistema de fitxers

`MockFs` és la implementació purament de memòria darrere de `FsDriver`: l'arrel és `/`, les rutes es seccionen per `/` i `\` i es resolen `.` i `..`, cada fitxer obert correspon a un mànec i les llistes de directoris s'ordenen per nom. `MockFile` és un mànec numerat que implementa `Debug`.

- En obrir es comproven `direct`, `create`, `create_new` i `truncate`; la ruta parental ha de ser un directori i la creació duplicada retorna `AlreadyExists`.
- La lectura i l'escriptura verifiquen permisos segons el mode d'obertura; l'escriptura additiva cau al final del fitxer; l'escriptura expandeix el fitxer amb zeros; `file_alloc` només reserva capacitat; `file_set_len` ajusta la longitud.
- Les operacions de directoris cobreixen creació, creació recursiva, eliminació de fitxers, eliminació de directoris buids, canvi de nom, sincronització de directori i llistat; l'arrel no es pot eliminar ni canviar de nom, i el canvi de nom no pot moure un directori dins del seu propi arbre.
- Rutes no UTF-8 vàlides, desbordaments de rang a l'espai d'adreces, directoris no buids, etc., es mapegen al corresponent `io::ErrorKind`.

El tipus associat `File` de `FsDriver` és `MockFile`; els mètodes inclouen `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat` i `file_close`, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` i `fs_read_dir`.

`send_file_raw` de `SendFileDriver` llegeix un interval del fitxer simulat i l'escriu a l'endpoint de flux, retornant el nombre real de bytes.

### Pou de búfers i connectors

`MockBufPool` es crea amb `NetDriver::buf_pool_new` i emmagatzema un nombre fix de blocs inicialitzats a zero.

- `total_cap` / `buf_len` / `free_cnt`: nombre total de blocs, bytes per bloc i nombre actual de buits.
- L'error d'obtenir un bloc emet `ENOBUFS`, i l'esgotament injectat també condueix al mateix error.
- `MockManagedBuf` és un bloc llogat: `as_slice` dona el prefix inicialitzat, `cap` dona la capacitat total del bloc, i implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` i `SetLen`; en destruir-se, el bloc es retorna al pou.

`MockSock` és un mànec de connector registrat al conductor. `MockUnboundSock` és un mànec obert pel conductor però encara no lliurat al bucle d'esdeveniments; `sock_adopt` comprova el conductor i el fil propietari, i un mànec extern emet `Unsupported`; un mànec acceptat però no adoptat es registra en destruir-se al fil propietari, i el conductor allibera l'endpoint al pas següent.

Els mètodes de `NetDriver` són `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`; els dos mètodes que assumeixen connectors de la biblioteca estàndard retornen `Unsupported`.

`TcpDriver` cobreix `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`; `tcp_connect_with` primer connecta i després envia el búfer.

`UdpDriver` cobreix `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` i `udp_send_gso`, a més dels no bloquejants `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` i `try_send_gso`. La càrrega de segmentació per defecte és de 1472 bytes i els ports temporals de datagrama s'assignen a partir de 50000.

`UdsDriver` cobreix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; la taula d'espera de rutes garanteix que una mateixa ruta només es pugui enllaçar un cop, i la direcció local es representa amb la direcció no especificada.

### Simulació de caos ampliada

- `ExtChaosCfg` i `ExtChaosStat`: injecten respectivament desbordament de subscripcions de directoris (`watch_overflow_pct`), desordre (`watch_reorder_pct`), conflictes de pels per bytes (`lock_conflict_pct`), límit de quota de mànecs UDS (`handle_quota_cap`) i truncament de missatges de control (`cmsg_trunc_pct`).
- Contracte de coberta: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inodes, enllaços durs, enllaços tous, pels de rang, marques de temps i lectura/escriptura vectorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` i `TtyDriver`, tots ells en un nucli únic, sense crides al sistema i compatibles amb les comprovacions estrictes de Miri.
