# hio_mesh

A capa de comunicación entre cores do tempo de execución de hio, dirixida a arquitecturas multi-core de memoria compartida e tempos de execución con fíos ligados. Para cada par de cores mantén un canle dirixido de un produtor e un consumidor, para cada core mantén unha caixa de entrada na que produtores externos poden escribir en concurriencia, e coordina a despertada entre cores mediante a beira de dormido.

Por encima dos canles e caixas de entrada ofrece tres subsistemas: `SockDispatcher` distribúe os soquetes non vinculados recibidos no lado de escucha entre os cores segundo a carga; `SpawnHub` crea caixas de entrada por core e divídeas en worker e client, `SpawnClient::spawn_on` envía un future `!Send` a un core designado para executalo; `Sharded<T>` mantén unha instancia de servizo `!Send` en exclusiva nun fío dedicado por core, e ofrece unha entrada de invocación entre cores. Todas estas rutas só transferen a posesión sen compartir estado de tarefas.

## Características principais

- Matriz SPSC direccional con asignación perezosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` só asigna `core_cnt²` cabeceiras `CachePad<LazySpscRing<T>>`; os arrays de slots só se asignan no primeiro escrito. Os pares direccionalmente sen tráfico e as diagonais sen usar non ocupan memoria de slots. `CachePad` alíñase a 128 bytes en x86_64 e aarch64, de forma que os pares direccionalmente adxacentes non se disputan liñas de caché. A matriz é `!Sync`; `split` separa un único `CoreEndpoint` por núcleo. Os endpoints son `Send` pero `!Sync`, o que garante que cada aro ten un só fío de produtor e un só fío de consumidor.
- Caixa de entrada MPSC segmentada sen caixón: `MpscInbox<T>` garda os valores directamente en `hio_queue::MpscSeg<T>`, sen asignación ata a primeira inserción; o tráfego estable reutiliza bloques de 64 slots e conserva dous bloques de reserva, sen empaquetar cada mensaxe. Ao inserir execútese primeiro `pending_cnt.fetch_add(1, Release)` e despois escríbese o valor, a revisión da beira de dormido non perde elementos en proceso de publicación; `try_pop` ao extraer executa `fetch_sub(1, AcqRel)`, e ao atopar un slot ocupado pero non publicado fai retroceso en vez de bucle baleiro; `trim_spare` permite devolver os bloques de reserva. O produtor escribe mediante `MpscPush<'_, T>`; a caixa de entrada en si mesma permanece `!Sync`, polo que a restrición de un só consumidor se cumpre.
- Despertada pola beira de dormido: `CoreWakeGate<R>` coordina os dous lados mediante catro estados: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; a máquina de estados reutiliza `hio_queue::SleepGate`, pechando a mesma beira de Dekker que o executor e demais compoñentes de hio. O produtor publica primeiro a mensaxe, executa `light_barrier` e despois lée o estado; só a beira estreita `CORE_SLEEPING -> CORE_PENDING` chama a `RemoteWake` para entrar no kernel, e só tras o aceito do backend se pon `CORE_NOTIFIED`. Un produtor que atopa `CORE_PENDING` agarda a que esa recollida se asente, sen tratar unha recollida non entregada como notificada; se a despertada falla, a beira revólve a `CORE_SLEEPING` e o seguinte produtor (ou o chamador ao reintentar) reinicia a despertada. O consumidor en `prepare_sleep` entra primeiro no estado de dormido (esta operación inclúe a refresca de escribas de buffer de todo o proceso), despois revisa a cola, e só se permite suspendese se realmente non hai traballo; ao volver da suspensión chámase a `finish_sleep`. `WakeMatrix<R>` garda por core unha porta aliñada a liña de caché independente, que pode crearse de forma autónoma con `new` ou compartir o `CoreState` do executor mediante `new_with_state`.
- Execución remota de future `!Send`: as restricións de `SpawnClient::spawn_on` son `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`; o entorno do peche e a saída deben atravesar fíos, pero o future construído dentro do peche no core obxectivo pode ser `!Send`, e pode manter `Rc`, `Cell`, `RefCell`. O core obxectivo executa o peche unha vez que o fío entra en `CoreContext`, e usa `try_spawn_local` para agendar o future; os panic son capturados e convertidos en `MeshError::TaskPanicked`. O resultado devólvese por `RemoteJoinHandle<T>`, un manexos baseado no canle sen bloqueos de valor único `hio_queue::Oneshot`; o core obxectivo publica o resultado sen bloquear, e pode agardarse no core orixinal, nun terceiro core ou nun executor externo; descartar o manexos só quita a espera, non cancela a tarefa.
- Contedor particionado simétrico: `Sharded<T>` constrúe unha instancia de servizo `!Send` nun fío dedicado por core; `invoke_on` / `invoke_on_all` / `map_reduce` fagan invocacións entre cores e agregan resultados; `stop` primeiro baleira as tarefas e despois recolle cada un. `invoke_on` só emite unha despertada: unha vez que a tarefa entra na cola, o despertador raíz da propia partición marca simultaneamente o obxectivo e despierta o bucle; o bucle da partición e a sinal de parada comparten o mesmo senzo de despertada sen bloqueos; ao substituír o despertador antigo só se engada a caixa vella á liña de retiro, e libérase ao descompoñerse o senzo. `start_with_arg` acepta argumentos por core; `start_with_enter`, tras establecer o conductor, instala unha garda de entrada que vive co fío de traballo ata a súa saída, cubrindo `init` e todas as invocacións; `start_with_enter_tick` fai que o executor particionado use a escala do temporizador do tempo de execución do chamador.
- Distribución de soquetes: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa o número de cores, a capacidade do anel, a matriz de despertada e a estratexia de selección; `split` devolve un `SockCorePort` por core, unha `Arc<CoreLoadTable>` e unha `Arc<WakeMatrix<R>>` compartidas. `CoreLoadTable` ten por core un `AtomicU32` aliñado a liña de caché; `SelectPolicy::PowerOfTwo` só fai dúas lecturas relaxadas e elixe o obxectivo en tempo constante; `RoundRobin` usa un cursor privado do porto; `LeastLoaded` fai un escaneo lineal; a fonte de azar é `fastrand::Rng` e a semente dálla o chamador. En cada distribución, `OwnedConnGuard::acquire` ocupa primeiro o senzo de carga do obxectivo; cando o anel está cheo, cúmpese unha anulación ou un peche, o desfazemento do sobre fai a volta automática. O core obxectivo obtén o `AdoptedSock<S>` mediante `try_recv_from` ou `drain_inbox`; durante a vida do soquete a contaxe de carga mantense, ao soltar a garda o recuento dese core dimínuese un, e a cero non hai outras conexións.

## Disposición de ficheiros

- `src/lib.rs`: declaracións de módulos, reexportacións na raíz do crate, documentación a nivel de crate e restricións globais de lint.
- `src/error.rs`: as ramas de fallo de `MeshError` e o sinónimo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e o endpoint de cada núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e a manxa do produtor `MpscPush`.
- `src/wake.rs`: a beira de catro estados de `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` e `RemoteJoinHandle` baseado en `hio_queue::Oneshot`.
- `src/sharded.rs`: contedor particionado simétrico `Sharded<T>`, inicio en dúas fases e ciclo de vida da garda de entrada.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostración completa de execución remota de futuros `!Send` e despache de soquetes por núcleo.

## Uso e interface

O seguinte exemplo completo e executábel corresponde a `examples/spawn_dispatch.rs`:

```rust
//! Executa un future `!Send` no core de traballo e distribúe soquetes entre os cores da mesh.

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

/// Recibe o core de traballo xerado a distncia.
const SPAWN_CORE: usize = 0;

/// Número de soquetes entregados ao distribuidor.
const CONN_CNT: usize = 16;

/// Número de cores cubertos polo distribuidor.
const CORE_CNT: usize = 3;

/// Capacidade do anel: cada soquete distribuído cabe, sen volta por cola chea.
const RING_CAP: usize = CONN_CNT;

/// Orzamento de traballos e tarefas que o fío de traballo procesa por rolda.
const BUDGET: usize = 32;

/// Soquete lineal simulado: non é `Copy`, polo que ao distribuírse move como un descriptor real.
struct MockUnboundSock {
  /// Identificador único que sustitúe o descriptor de ficheiro.
  fd_id: usize,
}

/// Enderezo de contraparte determinista derivado do identificador do soquete.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Manexo de despertada sostido por un canle sen limites.
///
/// Unha despertada emitida entre a revisión do dormido e a suspensión queda na cola, polo que
/// o fío de traballo non se bloquea nunha notificación xa producida.
#[derive(Clone)]
struct ParkWake {
  /// Despierta o fío de traballo suspendido.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea o extremo receptor mantido polo fío de traballo e o manexo correspondente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un manexo para un core que nunca se suspende.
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

/// Despertador de tarefas locais que levanta a suspensión do fío agardente.
struct ThreadWake {
  /// Fío bloqueado en `block_on`.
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

/// Impulsa `fut` no fío chamador ata a súa completude.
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

/// Baleira os traballos xerados e as tarefas locais dun só core ata que `stop` se pon.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` primeiro executa os traballos en cola, despois, baixo a barreira completa da porta de dormido,
    // revisa a caixa de entrada e a cola local, e só entón permite a suspensión.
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

/// Executa un future `!Send` en `SPAWN_CORE` e agarda o resultado.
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
    // Dúas variables locais `Rc<Cell>` fan que este future sexa `!Send`; ambas só
    // se crean e usan no core de traballo, nunca no fío chamador.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Libera o fío de traballo suspendido para que o seu bucle observe a bandexa de parada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribúe soquetes simulados por selección azarosa de dous e comprobando a liberación da carga.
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

  // O core 0 actúa como receptor: cada soquete é elixido pola estratexia de azar de dous
  // e móvese polo anel dirixido do core obxectivo.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada porto baleira os soquetes dirixidos ao seu core.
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

  // Descartar os soquetes aceptados solta todas as gardas e pón a táboa de carga a cero.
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

## Contexto do deseño

A comunicación entre cores ten dúas aproximacións comúns: compartir unha cola global ou establecer un canle independente para cada par de cores. A cola global require sincronización global, e a contenda escala co número de cores; os canles independentes limitan a contenda a un par de cores, pero a memoria de slots de `core_cnt²` anéis pode superar moi amplamente o volume de comunicación real. `hio_mesh` conserva a natureza sen bloqueos dos canles independentes, e adia a asignación de slots ata o primeiro escrito: o custo fixo son só `core_cnt²` cabezas de anel e `core_cnt` portas de despertada; o custo real crece coas parellas dirixidas activas. Un par de cores inactivo nin asigna slots nin xera contenda de liñas de caché.

O deseño da beira de dormido ataca a asimetría de custos entre os dous lados. O produtor executa por mensaxe só unha `light_barrier` e unha lectura de estado; se o obxectivo está en `CORE_RUNNING` ou `CORE_NOTIFIED` non se dispara ningunha chamada de sistema. O consumidor executa por suspensión só unha `heavy_barrier`, e a revisión da cola tras entrar no estado de dormido tapa a xanela de perda de despertada. Só o produtor que recolle de `CORE_SLEEPING` a `CORE_PENDING` chama á despertada de fondo; só tras o aceito do backend publícase `CORE_NOTIFIED`; en caso de fallo revólve a `CORE_SLEEPING` e a notificación do seguinte produtor reinicia a despertada. Un produtor que atopa unha recollida en tránsito en `CORE_PENDING` agarda a que se asente antes de decidir, polo que non hai unha beira de «recollido pero nunca entregado» que se trate como notificado. As portas ocúpan liñas de caché independentes por core, e a notificación dun produtor non invalida o estado de dormido dun core veciño.

A colocación de soquetes emprega selección aleatoria de segunda orde: cada vez só se leen os contadores relaxados de dous núcleos e escóllese o máis lixeiro, sen necesidade de candado global nin de instantánea atómica de todos os núcleos. Os contadores de `CoreLoadTable` son independentes cada un; o resultado da selección é só unha pista de colocación e non un punto de sincronización. A corrixidese verdadeira garantíse por `OwnedConnGuard`, e o aro cheo, a cancelación e o peche revogan exactamente unha ocupación ao destruírse o envoltorio. O estado do selector permanece no núcleo do porto; `PowerOfTwo` e `RoundRobin` son en tempo constante, e `LeastLoaded` é un escaneo lineal.
