[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

O backend de caos determinista de hio, que fornece inxección de fallos reproducíbel, sistema de ficheiros e rede en memoria pura, e un reloxo que se avanza manualmente para o bucle de eventos de núcleo único. Coloca a envía, completación, cancelación e recollida de operacións de completación nun mesmo bucle de proba, permitindo validar repetidamente os camiños de copia nula, préstamo de búfer e recollida de páxinas sen un núcleo real.

## Características principais

- Inxección de fallos de núcleo único: todas as operacións colanse na cola do conductor da mesma liña, e inxectanse completacións desordenadas, transmisións curtas, esgotamento de búfers xestionados e completacións tardías segundo a semente.
- Táboa de ranuras por páxinas: `PagedSlab` aloa 64 ranuras en tránsito en páxinas de 4KB; as páxinas totalmente baleiras libéranse na recollida periódica ou manual segundo un nivel medio por media móbil exponencial; a recollida fai subir o `gen_floor`, de modo que as completacións tardías non impactan nas ranuras reutilizadas.
- Copia nula de dúas etapas: `tcp_send_zc` primeiro recibe unha completación con `MORE`, o búfer segue a estar retido polo núcleo, e despois `NOTIF` desperta a tarefa e devolve a mesma peza; cando a tarefa se descarta, o fío de `ManuallyDrop` mantén a posesión na ranura, e só se libera cando chega a notificación.
- Backend en memoria pura: `MockFs` garda a árbore de directorios e o contido dos ficheiros; `MockNet` conecta os extremos de fluxo con aneis de bytes; os datagramas admiten envío e recepción por lotes, despregue de segmentación e bits de notificación de congestión explícita.
- Inxección de sinais en memoria: `SignalState` mantén a monitorización de `MockSignal` mediante unha lista libre de slots; `inject_signal` e `inject_signal_err` retén a entrega e os fallos segundo o mapa de bits de sinais; sen perda de eventos entre `await` consecutivos, sen necesidade de chamadas de sistema nin instrucións atómicas.
- Reloxo manual: `MockClock` non le o tempo do sistema operativo; o bucle de proba avántao por pasos, e cada paso do conductor avanza un milisegundo fixo.
- Reprodución por semente: a mesma semente de `ChaosCfg` produce a mesma secuencia de fallos; os contadores e o cambio de páxinas de ranuras pódense comparar pasadas a pasada.

## Disposición dos ficheiros

| Ficheiro                 | Conteúdo                                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportacións de módulos; todas as interfaces públicas impórtanse da raíz do paquete.                                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` e o fluxo aleatorio.                                         |
| `src/clock.rs`           | `MockClock` e a constante de nanosegundos por milisegundo.                                                             |
| `src/wake.rs`            | `MockWake`, rexistro de despertares a nivel de liña e identificación do conductor.                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` e lista libre de slots de sinais.                                |
| `src/topo.rs`            | `MockTopo` e o disposición fixo de 12 procesadores.                                                                    |
| `src/fs.rs`              | Árbore de directorios en memoria pura de `MockFs` e manexas de `MockFile`.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` e `MockUnboundSock`.                                            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, colas de operacións e tarefas asíncronas de varios tipos.                                |
| `examples/mock_chaos.rs` | Demostración completa: topoloxía, copia nula, cancelación, ficheiros, búfers prestados, recollida de páxinas e reloxo. |

## Uso e interfaces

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

Véxase a demostración completa e executable en [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfaces

### Conductor e plataforma

`MockPlatform` implementa `Platform`: `probe_topo` devolve `MockTopo`, `new_driver` devolve o conductor e a manexa de despertar; os tipos asociados `Topo`, `Wake` e `Driver` son `MockTopo`, `MockWake` e `MockDriver`.

`MockDriver` retén o estado completo do bucle de proba; só se pode usar na liña que o creou.

- `new` / `with_chaos`: crea un conductor en calma segundo `DriverCfg`, ou cunha configuración de caos explícita; ambos devolven `Rc<Self>` e `MockWake`.
- `tick`: transfíre a cola de pendentes á lista de en tránsito e avanza un paso; devolve o número de operacións completadas nese paso.
- `advance_clock` / `now_ns`: avanza manualmente ou le o tempo simulado.
- `chaos_stat`: recupera unha instantánea dos contadores.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: número de ranuras en tránsito, número de páxinas de 4KB, comezo da xeración e páxinas recollidas acumuladas.
- `tcp_pair` / `uds_pair`: crea unha parella de extremos de fluxo conectados.
- `set_direct_supported`: elixe se se acepta a apertura sen búfer.
- `take_wake_cnt` / `take_wake_record`: leen e pogen a cero o rexistro local de despertares; o segundo devolve tamén o núcleo orixe máis recente rexistrado mediante `wake_from_core` na liña propietaria.
- Implementa `Clock`: `now_ns` reenvía ao reloxo simulado.
- Implementa `IoDriver`: `flush_submit` traslada a cola de pendentes, `submit_wait` avanza un paso, `reclaim_idle` recolla páxinas baleiras de inmediato, `local_wake` devolve a manexa de despertar que apunta a este bucle.
- Implementa tamén `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` e `FsDriver`, colando as peticións de ficheiros e sockets na mesma lista de en tránsito.

### Configuración de caos e contadores

`ChaosCfg` describe as taxas de fallo; os campos porcentuais trábanse a 100 cando se configuran mediante os métodos `with_*`.

- `seed`: semente do fluxo aleatorio reproducíbel.
- `reorder_pct`: porcentaxe de completacións desordenadas.
- `short_io_pct`: porcentaxe de transmisións truncadas.
- `short_max_len`: número máximo de bytes nunha transmisión curta.
- `enobufs_pct`: porcentaxe de fallos de asignación de búfers xestionados.
- `zc_notif_delay_max`: número máximo de pasos de retardo antes da notificación de copia nula.
- `stale_cqe_pct`: porcentaxe de completacións tardías que se inxectan.
- `reclaim_every_tick`: cada cantos pasos se recollen páxinas baleiras; cero significa desactivado.
- `new`: configuración en calma sen inxección de fallos; `Default` equivale a `new(0)`.
- `stress`: configuración de alta intensidade: 40 % de desorden, 35 % de transmisións curtas, tope de 64 bytes, 15 % de esgotamento, 3 pasos de retardo de notificación, 30 % de tardías, recollida cada 16 pasos.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sobrescriben individualmente cada campo correspondente.

`ChaosStat` garda os contadores: `submit_cnt` envíos, `complete_cnt` completacións, `reorder_cnt` desordens, `short_io_cnt` transmisións curtas, `enobufs_cnt` esgotamentos (contan tanto os do pool coma os inxectados), `zc_more_cnt` primeiras completacións con `MORE`, `zc_notif_cnt` completacións de notificación, `cancel_cnt` tarefas en tránsito descartadas, `orphan_drop_cnt` ranuras órfás liberadas (contan as liberadas na completación coma as de extremos non adoptados na destrución), `stale_cqe_injected_cnt` completacións tardías inxectadas, `stale_cqe_ignored_cnt` completacións tardías descartadas, `reclaim_page_cnt` páxinas recollidas.

`MOCK_ENOBUFS_MSG` é a mensaxe de erro que se transporta ao inxectar un esgotamento; `is_enobufs` compróba se o erro é dese tipo: condición `OutOfMemory` e a mensaxe contén `ENOBUFS`.

### Topoloxía

`MockTopo` simula 2 nós de acceso a memoria non uniforme, cada un con 2 núcleos de rendemento e 2 de eficiencia enerxética; cada núcleo de rendemento ten 2 irmáns de hiperfío, para un total de 12 procesadores lóxicos.

- `new` / `with_cpu_li` / `Default`: constrúe o disposición predeterminado ou segundo a lista de procesadores que forneza o chamador.
- `reset_pin`: borra o rexistro de anclaxe da liña actual.
- `Topology`: `probe` devolve o disposición fixo, `allowed_cpu_li` dá a lista de procesadores, `pin_current` rexistra o procesador actual, `pin_verify` verifica o rexistro.

### Despertares

`MockWake` é unha manexa de despertar entre liñas e implementa `RemoteWake`.

- `wake` / `wake_from_core`: na liña propietaria incrementan o contador; `wake_from_core` rexistra tamén o núcleo orixe; noutras liñas, ambas chaman só a `Thread::unpark` sen modificar a táboa de rexistro.
- Os despertares que chegan tras a destrución do conductor non reconstrúen a entrada de rexistro; a táboa local de liña non se retén.
- `MockDriver::take_wake_record` le e pon a cero o contador e o núcleo orixe máis recente; `take_wake_cnt` devolve só o contador, tamén poñéndoo a cero.

### Reloxo

`MockClock` é un reloxo monotónico que non le o tempo do sistema operativo.

- `new`: queda no instante cero.
- `now_ns` / `tick_cnt`: nanosegundos actuais e pasos executados.
- `advance` / `advance_ns`: avanza por intervalos ou nanosegundos, con suma saturante.
- `step_tick`: avanza os nanosegundos indicados e suma un paso.
- `Clock::now_ns`: mesmo nome que o método inxerente; reenvía á mesma lectura.

### Sistema de ficheiros

`MockFs` é a implementación en memoria pura por detrás de `FsDriver`: o directorio raíz é `/`, as rutas divídense por `/` e `\` e resólvense `.` e `..`, cada ficheiro aberto ten unha manexa, e a listaxe de directorios ordenase por nome. `MockFile` é unha manexa con número que implementa `Debug`.

- Ao abrir compróbanse `direct`, `create`, `create_new` e `truncate`; a ruta pai debe ser un directorio; crear un duplicado devolve `AlreadyExists`.
- As lecturas e escrituras compróbanse segundo o modo de apertura; a escritura de apéndice vai ao fin do ficheiro; a escritura expande o ficheiro a cero; `file_alloc` só reserva capacidade; `file_set_len` axusta o lonxitude.
- As operacións de directorio cubren creación, creación recursiva, borrado de ficheiro, borrado de directorio baleiro, renomado, sincronización de directorio e listaxe; o directorio raíz non se pode borrar nin renomar, e o renomado non pode mover un directorio dentro da súa propia árbore.
- Rutas non UTF-8 válidas, desbordes no espazo de enderezamento e directorios non baleiros mapeanase aos `io::ErrorKind` correspondentes.

O tipo asociado `File` de `FsDriver` é `MockFile`; os métodos inclúen `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.

`send_file_raw` de `SendFileDriver` le a parte indicada dun ficheiro simulado e escríbena nun extremo de fluxo, devolvendo o número real de bytes.

### Pool de búfers e sockets

`MockBufPool` créase mediante `NetDriver::buf_pool_new` e garda un número fixo de fragmentos inicializados a cero.

- `total_cap` / `buf_len` / `free_cnt`: número total de fragmentos, bytes por fragmento e libres no momento.
- Un fallo ao conseguir un fragmento dá `ENOBUFS`; un esgotamento inxectado tamén chega ao mesmo erro.
- `MockManagedBuf` é un fragmento prestado: `as_slice` dá o prefío inicializado, `cap` dá a capacidade total; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` e `SetLen`; na destrución, devolve o fragmento ao pool.

`MockSock` é unha manexa de socket rexistrada no conductor. `MockUnboundSock` é unha manexa aberta polo conductor pero aínda non entregada ao bucle de eventos; `sock_adopt` verifica o conductor e a liña propietaria, e unha manexa estranxeira dá `Unsupported`; unha manexa aceptada pero non adoptada rexístrase na destrución na liña propietaria, e o conductor libera o extremo no paso seguinte.

Os métodos de `NetDriver` son `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`; os dous métodos de adopción desde sockets da biblioteca estándar devolven `Unsupported`.

`TcpDriver` cubre `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`; `tcp_connect_with` conecta primeiro e despois envía o búfer.

`UdpDriver` cubre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` e `udp_send_gso`, máis os non bloqueantes `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` e `try_send_gso`. O tamaño de carga de segmentación predeterminado é de 1472 bytes; os portos temporais de datagramas asígnanse desde 50000.

`UdsDriver` cubre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; a táboa de escucha por ruta garante que unha mesma ruta só se pode ligar unha vez; a dirección local represéntase coa dirección non especificada.

### Simulación de caos extendida

- `ExtChaosCfg` e `ExtChaosStat`: inxección respectivamente de desbordamento na monitorización de directorios (`watch_overflow_pct`), desorde (`watch_reorder_pct`), conflictos de bloqueo de bytes (`lock_conflict_pct`), límite de cota de manexos UDS (`handle_quota_cap`) e truncamento de mensaxes de control (`cmsg_trunc_pct`).
- Contratos cubertos: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, enlaces duros, enlaces moi, bloqueos por rango, marcas temporais e lectura/escritura vectorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` e `TtyDriver`, todos mantendo mononúcleo sen chamadas de sistema e adaptados ás comprobacións estritas de Miri.
