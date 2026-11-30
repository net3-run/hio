[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend de caos determinista de hio que proporciona inyección de fallos reproducible, sistema de archivos y red en memoria pura, y un reloj de avance manual para bucles de eventos de un solo núcleo. Coloca la presentación, finalización, cancelación y recuperación de operaciones de tipo finalización en un mismo bucle de prueba, lo que permite verificar repetidamente las rutas de cero copias, préstamo de buffers y recuperación de páginas sin un kernel real.

## Características principales

- Inyección de fallos de un solo núcleo: todas las operaciones se encolan en el driver de un mismo hilo; según la semilla se inyectan finalizaciones desordenadas, transferencias cortas, agotamiento de buffers gestionados y finalizaciones tardías.
- Tabla de ranuras paginadas: `PagedSlab` aloja 64 ranuras en tránsito en páginas de 4 KB; las páginas completamente vacías se liberan durante la recuperación periódica o manual según un nivel de agua de media móvil exponencial; la recuperación eleva `gen_floor`, por lo que las finalizaciones tardías no afectan ranuras reutilizadas.
- Cero copias en dos fases: `tcp_send_zc` primero recibe una finalización con `MORE`, el buffer sigue retenido por el kernel; luego `NOTIF` despierta la tarea y devuelve el mismo bloque. Si la tarea se descarta, el token `ManuallyDrop` retiene la propiedad en la ranura y la liberación ocurre al llegar la notificación.
- Backend en memoria pura: `MockFs` guarda el árbol de directorios y el contenido de archivos; `MockNet` conecta extremos de flujo mediante anillos de bytes; los datagramas admiten envío y recepción por lotes, descarga de segmentación y el bit de notificación de congestión explícita.
- Inyección de señales en estado de memoria: `SignalState` gestiona las escuchas de `MockSignal` mediante una lista de slots libres; `inject_signal` e `inject_signal_err` latchingean la entrega y los fallos según la máscara de señales, sin pérdida de eventos entre `await` consecutivos y sin necesidad de llamadas al sistema ni instrucciones atómicas.
- Reloj manual: `MockClock` no lee la hora del sistema operativo; el bucle de prueba lo avanza paso a paso y el driver avanza un milisegundo fijo por paso.
- Semilla reproducible: la misma semilla de `ChaosCfg` produce la misma secuencia de fallos; los contadores y los cambios de ranuras y páginas pueden compararse paso a paso.

## Distribución de archivos

| Archivo                  | Contenido                                                                                                                   |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportación de módulos; todas las interfaces públicas se importan desde la raíz del paquete.                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` y el flujo de aleatoriedad.                                       |
| `src/clock.rs`           | `MockClock` y la constante de nanosegundos por milisegundo.                                                                 |
| `src/wake.rs`            | `MockWake`, registro de despertar local al hilo y numeración del driver.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` y lista de slots libres de señales.                                |
| `src/topo.rs`            | `MockTopo` y el fijo layout de 12 procesadores.                                                                             |
| `src/fs.rs`              | Árbol de directorios en memoria pura de `MockFs` y manejadores de `MockFile`.                                               |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` y `MockUnboundSock`.                                                 |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, colas de operaciones y tareas asíncronas de diversas clases.                                  |
| `examples/mock_chaos.rs` | Demostración completa: topología, cero copias, cancelación, archivos, préstamo de buffers, recuperación de páginas y reloj. |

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

Para una demostración completa y ejecutable, ver [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfaces

### Driver y plataforma

`MockPlatform` implementa `Platform`: `probe_topo` devuelve `MockTopo`, `new_driver` devuelve el driver y el manejador de despertar; los tipos asociados `Topo`, `Wake` y `Driver` son respectivamente `MockTopo`, `MockWake` y `MockDriver`.

`MockDriver` mantiene el estado de todo el bucle de prueba; solo puede usarse en el hilo que lo creó.

- `new` / `with_chaos`: crea un driver en reposo según `DriverCfg`, o uno con una configuración de caos explícita; ambos devuelven `Rc<Self>` y `MockWake`.
- `tick`: transfiere la cola temporal a la lista de en tránsito y avanza un paso; devuelve la cantidad de operaciones completadas en ese paso.
- `advance_clock` / `now_ns`: avanza o lee el tiempo simulado manualmente.
- `chaos_stat`: recupera una instantánea de los contadores.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: número de ranuras en tránsito, páginas de 4 KB, piso de generación y páginas recuperadas acumuladas.
- `tcp_pair` / `uds_pair`: crea un par de extremos de flujo ya conectados.
- `set_direct_supported`: selecciona si se aceptan aperturas sin buffer.
- `take_wake_cnt` / `take_wake_record`: lee y pone en cero el registro local de despertares; el segundo devuelve además el núcleo de origen de la última entrada registrada en el hilo propietario mediante `wake_from_core`.
- Implementa `Clock`: `now_ns` reenvía al reloj simulado.
- Implementa `IoDriver`: `flush_submit` transfiere la cola temporal, `submit_wait` avanza un paso, `reclaim_idle` recupera páginas inactivas de inmediato y `local_wake` devuelve el manejador de despertar que apunta a este bucle.
- Implementa además `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` y `FsDriver`, encolando peticiones de archivos y sockets en la misma lista de en tránsito.

### Configuración y contadores de caos

`ChaosCfg` describe las tasas de fallo; los campos porcentuales se recortan a 100 al configurarse mediante los métodos `with_*`.

- `seed`: semilla del flujo de aleatoriedad reproducible.
- `reorder_pct`: porcentaje de finalizaciones desordenadas.
- `short_io_pct`: porcentaje de transferencias truncadas.
- `short_max_len`: longitud máxima en bytes de las transferencias cortas.
- `enobufs_pct`: porcentaje de fallos en la asignación de buffers gestionados.
- `zc_notif_delay_max`: número máximo de latidos de retardo antes de la notificación de cero copias.
- `stale_cqe_pct`: porcentaje de finalizaciones tardías que se dejan pendientes.
- `reclaim_every_tick`: frecuencia de recuperación de páginas inactivas en latidos; cero la desactiva.
- `new`: configuración en reposo sin inyección de fallos; `Default` es equivalente a `new(0)`.
- `stress`: configuración de alta intensidad: 40 % de desorden, 35 % de transferencias cortas, límite de transferencia corta de 64 bytes, 15 % de agotamiento, retardo de notificación de 3 latidos, 30 % de tardías y recuperación cada 16 latidos.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sobrescribe cada campo individualmente.

`ChaosStat` almacena contadores: `submit_cnt` número de presentaciones, `complete_cnt` número de finalizaciones, `reorder_cnt` número de desordenes, `short_io_cnt` número de transferencias cortas, `enobufs_cnt` número de agotamientos (se cuentan tanto el agotamiento del pool como el inyectado), `zc_more_cnt` número de primeras finalizaciones con `MORE`, `zc_notif_cnt` número de finalizaciones de notificación, `cancel_cnt` número de tareas en tránsito descartadas, `orphan_drop_cnt` número de ranuras huérfanas liberadas (se cuentan las liberadas al finalizar y las de extremos no adoptados liberadas en la destrucción), `stale_cqe_injected_cnt` número de finalizaciones tardías inyectadas, `stale_cqe_ignored_cnt` número de finalizaciones tardías descartadas, `reclaim_page_cnt` número de páginas recuperadas.

`MOCK_ENOBUFS_MSG` es el mensaje de error que se porta al inyectar agotamiento; `is_enobufs` determina si el error es esa inyección, con la condición de ser `OutOfMemory` y que el mensaje contenga `ENOBUFS`.

### Topología

`MockTopo` simula 2 nodos de acceso de memoria no uniforme; cada nodo tiene 2 núcleos de rendimiento y 2 de eficiencia energética, y cada núcleo de rendimiento lleva 2 hermanos de superhilos, para un total de 12 procesadores lógicos.

- `new` / `with_cpu_li` / `Default`: construye el layout por defecto o según la lista de procesadores aportada por el llamador.
- `reset_pin`: borra el registro de fijación de núcleo del hilo actual.
- `Topology`: `probe` devuelve el layout fijo, `allowed_cpu_li` proporciona la lista de procesadores, `pin_current` registra el procesador actual y `pin_verify` verifica el registro.

### Despertar

`MockWake` es un manejador de despertar entre hilos; implementa `RemoteWake`.

- `wake` / `wake_from_core`: en el hilo propietario incrementan el contador; `wake_from_core` además registra el núcleo de origen. En cualquier otro hilo ambos solo llaman a `Thread::unpark` y no modifican el registro.
- Los despertares que llegan tras la destrucción del driver no recrean la entrada del registro; el registro local al hilo no se retiene.
- `MockDriver::take_wake_record` lee y pone en cero el contador y el último núcleo de origen; `take_wake_cnt` solo devuelve el contador, pero también lo pone en cero.

### Reloj

`MockClock` es un reloj monótono que no lee la hora del sistema operativo.

- `new`: queda detenido en el momento cero.
- `now_ns` / `tick_cnt`: nanosegundos actuales y pasos ejecutados.
- `advance` / `advance_ns`: avanza por intervalo de tiempo o nanosegundos, con suma saturada.
- `step_tick`: avanza los nanosegundos indicados e incrementa el contador de pasos en uno.
- `Clock::now_ns`: mismo nombre que el método propio; reenvía a la misma lectura.

### Sistema de archivos

`MockFs` es la implementación en memoria pura detrás de `FsDriver`: la raíz es `/`, las rutas se dividen por `/` y `\` y se resuelven `.` y `..`, cada archivo abierto corresponde a un manejador y los listados de directorio van ordenados por nombre. `MockFile` es un manejador numerado que implementa `Debug`.

- Al abrir se comprueban `direct`, `create`, `create_new` y `truncate`; la ruta padre debe ser un directorio y la creación duplicada devuelve `AlreadyExists`.
- Lectura y escritura verifican permisos según el modo de apertura; la escritura en modo apéndice se coloca al final del archivo; la escritura expande el archivo con ceros; `file_alloc` solo reserva capacidad y `file_set_len` ajusta la longitud.
- Las operaciones de directorio cubren creación, creación recursiva, eliminación de archivos, eliminación de directorios vacíos, renombrado, sincronización de directorio y listado; la raíz no puede eliminarse ni renombrarse, y el renombrado no permite mover un directorio dentro de su propio subárbol.
- Situaciones como rutas no válidas en UTF-8, rangos que desbordan el espacio de direcciones y directorios no vacíos se mapean a los correspondientes `io::ErrorKind`.

El tipo asociado `File` de `FsDriver` es `MockFile`; los métodos incluyen `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.

El `send_file_raw` de `SendFileDriver` lee el intervalo indicado del archivo simulado y lo escribe en el extremo de flujo, devolviendo el número de bytes reales.

### Pool de buffers y sockets

`MockBufPool` se crea mediante `NetDriver::buf_pool_new` y almacena un número fijo de bloques inicializados a cero.

- `total_cap` / `buf_len` / `free_cnt`: número total de bloques, bytes por bloque y bloques libres actuales.
- El fallo al tomar un bloque emite `ENOBUFS`; el agotamiento inyectado también conduce al mismo error.
- `MockManagedBuf` es un bloque prestado: `as_slice` devuelve el prefijo inicializado, `cap` da la capacidad total del bloque; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` y `SetLen`; al destruirse, devuelve el bloque al pool.

`MockSock` es un manejador de socket registrado en el driver. `MockUnboundSock` es un manejador abierto por el driver pero aún no entregado al bucle de eventos; `sock_adopt` verifica el driver y el hilo propietario, un manejador ajeno emite `Unsupported`; los manejadores aceptados pero no adoptados se registran al destruirse en el hilo propietario, y el driver libera el extremo en el siguiente paso.

Los métodos de `NetDriver` son `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` y `sock_close`; los dos métodos de adopción desde sockets de la biblioteca estándar devuelven `Unsupported`.

`TcpDriver` cubre `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`; `tcp_connect_with` primero conecta y luego envía el buffer.

`UdpDriver` cubre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` y `udp_send_gso`, además de `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` y `try_send_gso` no bloqueantes. La carga de segmentación por defecto es de 1472 bytes y los puertos efímeros de datagramas se asignan a partir de 50000.

`UdsDriver` cubre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`; la tabla de rutas en escucha garantiza que una misma ruta solo puede vincularse una vez, y la dirección local se representa con la dirección no especificada.

### Extensión de la simulación de caos

- `ExtChaosCfg` y `ExtChaosStat`: inyectan respectivamente desbordamiento de observación de directorios (`watch_overflow_pct`), desorden (`watch_reorder_pct`), conflictos de bloqueo por bytes (`lock_conflict_pct`), límite de cuota de manejadores UDS (`handle_quota_cap`) y truncamiento de mensajes de control (`cmsg_trunc_pct`).
- Contrato de cobertura: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, enlaces duros, enlaces blandos, bloqueos por rango, marcas de tiempo y lecturas/escrituras vectoriales), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` y `TtyDriver`, todos en un solo núcleo, sin llamadas al sistema y adaptados a las comprobaciones estrictas de Miri.
