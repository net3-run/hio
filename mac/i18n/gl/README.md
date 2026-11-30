[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend de macOS do tempo de execución hio, implementado directamente sobre a interface `kevent64` de `kqueue`, que ofrece ao bucle de execución mononúcleo xestión da topoloxía e da calidade de servizo, activacións entre fíos, caché de dispoñibilidade dos sockets, TCP, UDP, sockets de dominio Unix e un pool de ficheiros iniciado baixo demanda.

macOS non ten `eventfd` e tampouco admite envíos asíncronos en sockets. `hio_mac` sostén o bucle cun único descritor de `kqueue`; os envíos, a recollida de finalizacións e as activacións converxen na mesma ruta. Os ficheiros regulares non poden xestionarse mediante `kqueue`, polo que pasan aos fíos do pool de ficheiros iniciado baixo demanda.

## Características principais

- Bucle de eventos de descrictor único: envío, recollida e despertar comparten un `kqueue`; os cambios entréganse ao núcleo por lotes de 128 e lénse os recibos de `EV_ERROR`; o límite de lotes de eventos é tamén 128.
- Dispoñibilidade activada por flancos: na primeira adopción, almacénanse temporalmente `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`) e o seu rexistro envíase en lote coa seguinte rolda de `submit_wait`; en réxime estacionario de envío e recepción xa non se envían cambios. Cada socket liga directamente a unha caché mononúcleo `Rc<SockReady>`, sen bloqueos na ruta quente.
- Despertar entre fíos: `MacWake` retén a bandeira de despierto compartida e `EVFILT_USER` rexistrado; mentres o bucle obxectivo está en execución só se modifica a bandeira, e só cando o obxectivo está en letarxgo ou a punto de entraren se chama ao núcleo mediante `NOTE_TRIGGER`.
- Colocación de calidade de servizo: `MacTopo` analiza `hw.perflevel*` para identificar núcleos de rendemento e eficientes; ao colocar, configúrase a clase de calidade de servizo de `pthread` e engádese unha indicación de afinidade de caché de Mach.
- Pool de disco opcional: `FsPool` iníciase coa primeira operación de ficheiro e os fíos traballadores residen nos núcleos de rendemento con `QOS_CLASS_USER_INITIATED`, evitando que as ráfagas síncronas asuman a latencia das activacións entre clústeres; o núcleo e os fíos traballadores comunícanse mediante dous aneis de produtor único e consumidor único aliñados a 128 bytes, coas ranuras dos aneis limitadas a unha única liña de caché (`FsOp` ≤ 48 bytes, `SubJob` e `DoneJob` ≤ 64 bytes), e as caixas `OpenPath` e `IovSet` libres devólvense ao pool para a súa reutilización.
- Destrución síncrona: o `Drop` de `MacFile` e `MacSock` libera directamente os descritores e os rexistros de dispoñibilidade no fío chamante mediante os `file_drop` / `sock_drop` predeterminados, sen asignar tarefas nin depender de que o bucle estea en execución.
- Lonches de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs` están controladas individualmente, e os primitivos correspondentes incorpóranse baixo demanda.

## Control de características

| Nome do recurso | Habilitado xunto | Novas capacidades |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Recurso baleiro por omisión | Ningún | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Ningún | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, Táboa de soquetes listos |
| `tcp` | `net` | Implementación de `TcpDriver`, `connectx` para establecer conexión, E/S por vector, recepción xestionada segundo a indicación de `kevent64_s::data` |
| `udp` | `net` | Implementación de `UdpDriver`, E/S por lotes de 64 paquedes, E/S con ECN, validación do destino no soquete conectado |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (pasaxe atómica de múltiples manexes con `SCM_RIGHTS`) |
| `fs` | Ningún | `MacFile`, `FsOp`, `FsPool`, conxunto completo de ficheiros asíncronos e `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ningún | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/canle) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ningún | `ShmDriver` e `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ningún | `ProcSpawnDriver` (herda da lista branca con `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ningún | `TtyDriver` e `MacRawGuard` |
| `signal` | Ningún | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`) |

Cando se activan `fs` e `tcp` simultaneamente, `MacDriver` implementa adicionalmente `SendFileDriver`, enviando intervalos de ficheiro a sockets mediante `sendfile` de Darwin.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos, control de características e exportacións públicas da raíz do crate.
- `src/error.rs`: `MacError` e a conversión a `io::Error`.
- `src/topo.rs`: análise topolóxica de `MacTopo` e colocación de calidade de servizo, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: a bandeira de despierto compartida e a implementación de despertar `MacWake` con `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` e o bucle de eventos de `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codificación de enderezos de sockets e espera de pronteza.
- `src/tcp.rs`: `TcpDriver`, conexión con `connectx`, envío e recepción vectorial, recepción xestionada e `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, procesamento por lotes de `recvmsg_x`/`sendmsg_x` e retroceso paquete a paquete.
- `src/uds.rs`: `UdsDriver`, codificación de enderezos de dominio Unix e recuperación de camiños obsoletos.
- `src/fs_pool.rs`: `FsPool`, cola de un produtor un consumidor, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` e `SendFileDriver`.
- `examples/wake_cancel.rs`: demostración do despertar entre fíos, a descarga auxiliar, o envío en espera e a recuperación da ociosidade.

## Uso e interfaces

O seguinte exemplo completo e executable corresponde a `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Condutor base e despertar entre fíos

- `MacPlatform` implementa `Platform`; `probe_topo` devolve `MacTopo`; `new_driver` crea un `Rc<MacDriver>` ligado ao fío actual e un `MacWake` transferíbel entre fíos. `MacDriver::new` está dispoñible como equivalente.
- `MacDriver` implementa `IoDriver` e ofrece `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` agarda ata a finalización, o despertar ou un sinal; `Some(d)` limita a duración da espera; un tempo de espera superior a `i32::MAX` segundos tróncase.
- `MacDriver` ten tamén `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Ao activar `net`, dispoñibles `ready_live_cnt` e `ready_seg_cnt`; ao activar `fs`, dispoñibles `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` devolve o número de elementos procesados nesa rolda. `submit_wait` esvarece as fontes rexistradas unha vez antes de entrar en letarxgo e outra ao devolver, de modo que os elementos inseridos polo fío do núcleo non requiren esperar a un temporizador, mentres que os inseridos por outros fíos chegan xunto co despertar.
- `MacWake` implementa `RemoteWake`; `wake` pódese chamar desde calquera fío. Despois de pechar o identificador, a chamada convértese nunha operación nula; mentres o bucle obxectivo está en execución só se establece a bandeira compartida, e só cando está ocioso se activa `EVFILT_USER`.

### Detección topolóxica e reloxo

- `MacTopo` implementa `Topology`; lee `hw.nperflevels` e `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, marcando o nivel cero como núcleo de rendemento e o resto como núcleos eficientes; se non dispón deste árbol, retrocede a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` configura `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` segundo o tipo de núcleo e escribe a etiqueta de afinidade de caché con `thread_affinity_policy`; `pin_verify` relee a política de afinidade e, cando o núcleo non soporta a consulta, emplázase a indicación de calidade de servizo do propio fío.
- `MacClock` implementa `Clock`; tanto `now_ns` como `mono_now_ns` leen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Este reloxo é proporcionado pola commpage; a mostra non entra nunha chamada de sistema e mantén a monotonicidade durante o ciclo de vida do proceso.
- O módulo `platform` só existe en compilacións para macOS; `IS_NATIVE` é sempre verdadeiro.

### Sockets xerais e búferes

Requírese activar a característica `net`.

- `UnboundSock` encapsula descridores aínda non asignados a ningún bucle, implementa `AsRawFd` e `AsFd`, permite consultar a familia de protocolos e o tipo mediante `domain` e `sock_type`, e móvese por valor entre núcleos.
- `MacSock` é un socket xa adoptado por un bucle; ofrece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Este tipo non pode transferirse entre fíos; na destrución devolve a ranura de pronteza.
- `MacBufPool` ofrece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `MacManagedBuf` ofrece `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver` e ofrece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e o `sock_drop` predeterminado. Os descritores recén creados configúranse sempre como non bloqueantes e con `FD_CLOEXEC` e `SO_NOSIGPIPE` e, segundo `SockCfg`, aplícanse a reutilización de enderezos, `TCP_NODELAY`, os búferes de envío e recepción e `IPV6_V6ONLY`.
- A codificación de enderezos escribe en `sin_len` ou `sin6_len`; ao decodificar, verifícase primeiro que a lonxitude cobre a familia de enderezos e o variado correspondente, e despois léense os campos.

### Transmisión TCP e envío de ficheiros

- Ao activar a característica `tcp`, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` chama en primeira instancia a `connectx` e envía o primeiro paquete xunto co SYN; cando o núcleo rexeita a chamada, retrocede a un `connect` común seguido dun envío. Despois de completar a conexión asíncrona, `SO_ERROR` distingue o éxito do rexeitamento.
- O envío e a recepción vectoriais usan `readv` e `writev`; ata 16 `iovec` colócanse na pila; ao superalo móvanse ao montón e súbdense a `IOV_MAX`. `tcp_send_zc` non ten unha vía de copia cero en Darwin, sendo equivalente a `tcp_send`.
- `tcp_recv_managed` le a indicación de bytes que achega o evento de pronteza; cando é necesario, verifícase con `FIONREAD` e un `MSG_PEEK` único, e empréstase dazo un bloco do pool de menor tamaño segundo a indicación; se a indicación non é válida, devólvese o bloco ao pool e vólvese a letarxgo.
- Cando se activan `fs` e `tcp` simultaneamente, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usan `sendfile` para transferir intervalos de ficheiro. O núcleo tamén escribe os bytes xa avanzados en casos de `EAGAIN` ou interrupción por sinal; o bucle avanza o desprazamento en consecuencia. Unha solicitude de lonxitude cero devólvese directamente antes da chamada.

### Procesamento por lotes UDP e ECN

Requírese activar a característica `udp`.

- `MacDriver` implementa `UdpDriver` e inclúe configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío e recepción asíncrona de paquetes unitarios e por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e vías rápidas non bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O límite por lote é de 64 datagramas. `recvmsg_x` e `sendmsg_x` resólvense mediante `dlsym(RTLD_DEFAULT, ...)` no primeiro uso e cachéanse por proceso; se o símbolo falta ou se devolve `ENOSYS`, `ENOTSUP` ou `EOPNOTSUPP`, retrocede se a `recvmsg` e `sendmsg` paquete a paquete. En configuracións de depuración, establecer `HIO_MAC_UDP_NO_MSG_X` forza a vía de retroceso.
- `MsghdrX` declárase segundo `struct msghdr_x` de XNU; as asercións en tempo de compilación fixan o desprazamento de cada campo do `msghdr` público, así como a dimensión e o alinhamento xeral, sobre esa estrutura.
- No lado receptor, o tipo de tráfico por paquete lése mediante `IP_RECVTOS` ou `IPV6_RECVTCLASS`, extráense os dous bits inferiores como punto de código ECN; `set_tos_ecn` escribe en `IP_TOS` e `IPV6_TCLASS` respectivamente.
- O envío por lotes en sockets conectados lée primeiro o extremo oposto con `getpeername` e compárase paquete a paquete; en caso de desaxuste infírase `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente o enderezo de destino na vía rápida de conexión.
- `set_gro` acepta a solicitude pero non executa a agregación; `gso_max_seg` devolve 1; `udp_send_gso` entrega cada segmento como datagrama independente á chamada por lotes.

### Sockets de dominio Unix

Requírese activar a característica `uds`.

- `MacDriver` implementa `UdsDriver` e ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O camiño debe ser un camiño de sistema de ficheiros non baleiro: os nomes abstractos co primeiro byte NUL rexeítanse; un NUL interno ou un camiño que xunto co NUL final non caiba na lonxitude de `sun_path` tamén xera un erro; ao codificar escríbese `sun_len`, cuxa lonxitude cobre a familia de enderezos, o camiño e o NUL final.
- Cando `uds_bind` encontra `EADDRINUSE`, proba a conexión con ese camiño mediante un sondeador de datagramas: só as entradas obsoletas que sexan aínda ficheiros de socket e devolvan `ECONNREFUSED` elimínanse e reintentanse; os supervisores activos, os ficheiros comúns, os directorios e as ligazóns simbólicas permanecen intactos.

### Operacións de ficheiros e pool de disco

Requírese activar a característica `fs`.

- `MacFile` ofrece `raw_fd`, `AsRawFd` e `Debug`. Os descridores guárdanse como `Rc<OwnedFd>`; as operacións en voo manteñen o seu propio clon, e ao cancelar o futuro e desechar o identificador, o último titular pecha o descriptor.
- `FsPool` actívase baixo demanda mediante `MacDriver::fs_pool`. `submit` devolve `FsFuture`; `submit_batch` devolve un `Vec<FsFuture<R>>` orado segundo a orde de entrada, cuxa saída é sempre `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` úzanse para a observación.
- `FsOp` ofrece `nop`, `callback` e os constructores non seguros `read_at` e `write_at`, que requiren que o chamador garanta a vida útil do descriptor e do búfer. Cando o futuro se descarta adiantado, a bandeira de cancelamento da ranura da cola fai un atallo; a carga abandonada queda aparcada xunto á ranura e libérana o fío do núcleo ao esvarecer os eventos de finalización.
- Entre o núcleo e os fíos de traballo hai dúas colas de 256 ranuras de un produtor un consumidor; cada índice ocupa unha liña de caché de 128 bytes. Antes de que o fío de traballo entre en letarxgo e antes de que o fío do núcleo toque a campana, execútase unha barrera `SeqCst` para evitar que o reordenamento de almacenamentos e cargas en ARM64 perda o despertar. O fío de traballo capta o panic da operación e publica unha finalización de erro, evitando que a ranura da cola se perda permanentemente.
- `MacDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, o `file_drop` predeterminado e, ademais, `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- Darwin non ten `O_DIRECT`; `direct_supported` devolve verdadeiro, e ao abrir, `F_NOCACHE` desactiva a caché de búfer unificada dese descriptor; rexeitar a indicación faría fallar a apertura; `no_cache` só intenta desactivar a caché. A lectura e a escritura ordinarias entréganse ao fío de traballo mediante `pread` e `pwrite` respectivamente, cunha lonxitude máxima por operación de `i32::MAX`; os identificadores con `O_APPEND` usan `write` en vez, porque XNU descarta a semántica de engadido en `pwrite`.
- `SyncMode::Data` e `SyncMode::Barrier` de `file_sync` usan `F_BARRIERFSYNC`; `SyncMode::Full` usa `F_FULLFSYNC`; cando o volume non soporte o comando correspondente, retrocede a `fsync`. `fs_sync_dir` abre o directorio con `O_DIRECTORY` e executa `F_FULLFSYNC`.
- `file_alloc` reserva ata o fin do obxectivo con `F_PREALLOCATE` e `F_PEOFPOSMODE`, esixindo en primeiro lugar continuidade; se falla, quita a continuidade e vólveo intentar; `file_advise` activa a prelectura secuencial con `F_RDAHEAD`, e `Advise::DontNeed` devólvese directamente.

### Compilación cruzada non macOS

En obxectivos non macOS, non se compilan os módulos de condutor, rede e ficheiros; só se exportan `MacError` e `From<MacError> for io::Error`, e o módulo `platform` tamén non existe. O espazo de traballo superior pode así completar a compilación e a comprobación multiplataforma en entornos como Linux, Windows, etc.
