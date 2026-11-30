[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Capa de comunicación intercore del tiempo de ejecución de hio, orientada a arquitecturas multicore con memoria compartida y tiempos de ejecución con vinculación de hilos. Mantiene un canal direccional de un solo productor y un solo consumidor para cada par de núcleos, una bandeja de entrada por núcleo a la que los productores externos pueden escribir de forma concurrente, y un borde de suspensión de tres estados para coordinar despertados entre núcleos.

Sobre los canales y la bandeja de entrada se ofrecen dos subsistemas: `SockDispatcher` distribuye los sockets no vinculados recibidos en el lado de escucha entre los núcleos según la carga; `SpawnHub` crea una bandeja de entrada por núcleo y la divide en worker y client, y `SpawnClient::spawn_on` entrega un futuro `!Send` para su ejecución en un núcleo designado. Ambas rutas solo transfieren la propiedad y no comparten estado de tareas.

## Características principales

- Matriz SPSC direccional de asignación perezosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` solo asigna `core_cnt²` encabezados de `CachePad<LazySpscRing<T>>`; los arrays de ranuras se asignan en la primera escritura. Pares direccionales que no se comunican y la diagonal sin uso no ocupan memoria de ranuras. `CachePad` se alinea a 128 bytes en x86_64 y aarch64, de modo que pares direccionales adyacentes no compiten por líneas de caché. La matriz es `!Sync`; `split` extrae un `CoreEndpoint` único por núcleo; el endpoint es `Send` pero `!Sync`, lo que garantiza que cada anillo tenga un único hilo productor y un único hilo consumidor.
- Bandeja de entrada MPSC intrusiva: `MpscInbox<T>` asigna un sobre `#[repr(C)]` por valor, con el nodo de encadenamiento en el campo cero, de modo que cada encolado implica una sola asignación de empaquetado y un `swap` sin espera. El encolado incrementa primero el contador pendiente y luego publica el enlace; la reconsulta del borde de suspensión no omite elementos en proceso de enlazarse; el `try_pop` del lado consumidor usa retroceso al encontrar `PopRes::Busy` y no entra en bucle vacío. Los productores escriben a través de `MpscPush<'_, T>`; la bandeja de entrada en sí permanece `!Sync` y la restricción de un solo consumidor se mantiene.
- Despertado por borde de suspensión de tres estados: `CoreWakeGate<R>` coordina ambos lados con tres estados: `CORE_RUNNING`, `CORE_SLEEPING` y `CORE_NOTIFIED`. El productor publica primero el mensaje, ejecuta un `light_barrier` y lee el estado; solo el estrecho borde `CORE_SLEEPING -> CORE_NOTIFIED` invoca `RemoteWake` para entrar al núcleo. El consumidor `prepare_sleep` primero entra al estado de suspensión, ejecuta un `heavy_barrier`, reconsulta la cola y solo permite suspenderse si de veras no hay trabajo; al regresar de la suspensión, invoca `finish_sleep`. `WakeMatrix<R>` guarda una puerta alineada por línea de caché independiente para cada núcleo; puede crearse de forma independiente con `new` o compartir el `CoreState` del ejecutor con `new_with_state`.
- Ejecución remota de futuros `!Send`: la restricción de `SpawnClient::spawn_on` es `F: AsyncFnOnce() -> T + Send + 'static` y `T: Send + 'static`; el entorno del cierre y la salida deben atravesar hilos, pero el futuro construido dentro del núcleo destino puede ser `!Send` y contener `Rc`, `Cell`, `RefCell`. El núcleo destino ejecuta el cierre cuando el hilo entra en `CoreContext` y agenda el futuro con `try_spawn_local`; un pánico se captura y convierte en `MeshError::TaskPanicked`. El resultado se devuelve a través de `RemoteJoinHandle<T>`, un mango basado en una ranura atómica de un solo valor, que puede esperarse en el núcleo original, un tercer núcleo o un ejecutor externo; descartar el mango solo libera la espera, no cancela la tarea.
- Distribución de sockets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fija el número de núcleos, la capacidad del anillo, la matriz de despertar y la política de selección; `split` entrega un `SockCorePort` por núcleo, un `Arc<CoreLoadTable>` y un `Arc<WakeMatrix<R>>` compartidos. `CoreLoadTable` tiene un `AtomicU32` alineado por línea de caché por núcleo; `SelectPolicy::PowerOfTwo` realiza solo dos lecturas relajadas y selecciona el destino en tiempo constante, `RoundRobin` usa un cursor privado del puerto y `LeastLoaded` hace un barrido lineal. Cada distribución primero reserva la ranura de carga del destino mediante `OwnedConnGuard::acquire`; al llenarse el anillo, cancelarse o cerrarse, la reserva se revierte automáticamente al desestructurarse el sobre. El núcleo destino obtiene un `AdoptedSock<S>` a través de `try_recv_from` o `drain_inbox`; mientras el socket esté vivo, el contador de carga se mantiene; al liberar el guardián, el contador de ese núcleo se decrementa en uno y se pone a cero si no hay otras conexiones.

## Estructura de módulos

- `src/lib.rs`: declaraciones de módulos, reexportaciones en la raíz del crate, documentación a nivel de crate y restricciones globales de linter.
- `src/error.rs`: ramas de fallo de `MeshError` y el alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` y el endpoint por núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` y el mango de productor `MpscPush`.
- `src/wake.rs`: borde de suspensión de tres estados de `CoreWakeGate` y `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` y la ranura de retorno de un solo valor.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` y `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostración completa de ejecución remota de futuros `!Send` y distribución de sockets por núcleo.

## Ejemplo de uso

El siguiente ejemplo completo y ejecutable corresponde a `examples/spawn_dispatch.rs`:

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

## Contexto de diseño

La comunicación intercore tiene dos enfoques comunes: compartir una cola global o establecer un canal independiente para cada par de núcleos. Una cola global requiere sincronización global y, a más núcleos, mayor contención; los canales independientes limitan la contención a un par de núcleos, pero la memoria de ranuras de `core_cnt²` anillos puede superar con creces el tráfico de comunicación real. `hio_mesh` preserva la naturaleza sin bloqueo de los canales independientes y retrasa la asignación de ranuras hasta la primera escritura: el costo fijo son solo `core_cnt²` encabezados de anillo y `core_cnt` puertas de despertar, y el costo real crece con los pares direccionales activos. Un par de núcleos inactivo ni asigna ranuras ni genera contención de líneas de caché.

El diseño del borde de suspensión aborda la asimetría de costos entre ambos lados. El productor ejecuta un solo `light_barrier` y una sola lectura de estado por mensaje; los destinos en ejecución o ya notificados no disparan llamadas al sistema; el consumidor ejecuta un solo `heavy_barrier` por suspensión y cierra la ventana de despertar perdido con una reconsulta de la cola tras entrar al estado de suspensión. Solo los mensajes que realmente cruzan `CORE_SLEEPING -> CORE_NOTIFIED` invocan el despertar de fondo, de modo que la ruta de alto rendimiento permanece en espacio de usuario y solo la ruta inactiva asume el costo del núcleo. Las puertas rellenan líneas de caché de forma independiente por núcleo; la notificación de un productor no invalida el estado de suspensión de núcleos adyacentes.

La colocación de sockets usa selección aleatoria cuadrática: se leen solo los contadores relajados de dos núcleos y se elige el menos cargado, sin necesidad de un bloqueo global ni de una instantánea atómica de todos los núcleos. Los contadores de `CoreLoadTable` son independientes entre sí y el resultado de la selección es una pista de colocación, no un punto de sincronización; la correcta exactitud la garantiza `OwnedConnGuard`, que revierte exactamente una reserva al desestructurarse el sobre cuando el anillo está lleno, se cancela o se cierra. El estado del selector permanece en el núcleo del puerto; `PowerOfTwo` y `RoundRobin` son de tiempo constante y `LeastLoaded` de barrido lineal.
