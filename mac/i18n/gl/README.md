# hio_mac

O backend de macOS do tempo de execución de hio, implementado directamente sobre a interface `kevent64` de `kqueue`, ofrece xestión de topoloxía e calidade de servizo, desperte interfío, caché de prontoitude de sockets, TCP, UDP, sockets de dominio Unix e un pool de ficheiros que se inicia baixo demanda.

macOS non ten `eventfd` e tampouco permite enviar solicitudes asíncronas a sockets. `hio_mac` usa un descritor de `kqueue` como soporte do bucle; envío, recoillida e desperte converxen nunha única vía; os ficheiros normais non poden ser acoplados por `kqueue` e deleganse nos fíos do pool de ficheiros que se inician baixo demanda.

## Características principais

- Bucle de eventos de descrictor único: envío, recollida e despertar comparten un `kqueue`; os cambios entréganse ao núcleo por lotes de 128 e lénse os recibos de `EV_ERROR`; o límite de lotes de eventos é tamén 128.
- Prontoitude por borda: no primeiro acollimento, `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`) gardanse provisionalmente e rexistranse en lote na seguinte chamada a `submit_wait`; no réxime estacionario o envío e a recepción xa non xeran novas modificacións; a envoltura do manipulador usa o `hio_reactor::Sock` do motor compartido, conectado directamente a unha caché de núcleo único `Rc<SockReady>`, sen peches na vía quentiña. Despois dun envío con éxito escríbese directamente `set_registered(true)` segundo o prefijo consumido, sen decodificar `udata` nin consultar táboas; o sobrecarga de marcas dos filtros de parella é independente da lonxitude da modificación; o prefijo consumido avánzase co cursor `change_head`, sen desprazar a cola. Se o prefijo se trunca a media parella, dita parella permanece pendente e só se resta o número consumido; a liberación dun socket só marca a súa modificación cunha lápide e remove a pendente correspondente; a cola compactase unha vez no seguinte envío, sen reordenar os demais índices por cada socket.
- Liberación tardía por partición: cando un bucle que está a usar un descritor pechase, os elementos de liberación agrúpanse por bucle de pertenza e colanse; cada pasada só toma o grupo deste bucle; os elementos de outros bucles pendentes non participan na exploración; os grupos de bucles desaparecidos líberanse xuntamente por este fío antes de que o kernel complete.
- Adaptación da páxina base e da aliñación: o buffer en lote de `getattrlistbulk` redóndase cara arriba segundo `hio_buf::page_byte()`; a información do volume volve á páxina base cando `statfs` non informa o tamaño de bloque; os intervalos de `F_PREALLOCATE` redóndanse cara fóra segundo `hio_buf::io_align()` (a páxina base non menor que 4 KiB), sen tratar 4 KiB como tamaño de páxina en Apple Silicon.
- Despertar entre fíos: `MacWake` retén a bandeira de despierto compartida e `EVFILT_USER` rexistrado; mentres o bucle obxectivo está en execución só se modifica a bandeira, e só cando o obxectivo está en letarxgo ou a punto de entraren se chama ao núcleo mediante `NOTE_TRIGGER`.
- Colocación de calidade de servizo: `MacTopo` analiza os núcleos de rendemento e de eficiencia a partir de `hw.perflevel*`; ao colocar, establécese a clase de calidade de servizo de `pthread` e anéxanse achegas de afinidade de caché Mach; o bucle de eventos usa `QOS_CLASS_USER_INTERACTIVE`; os fíos de traballo bloqueantes poden tomar `QOS_CLASS_UTILITY` vía `background_worker_init`; se o kernel o refusa, só se conserva a clase herdada; a clase do traballador do pool de disco determínase por `hio_fsblock`.
- Pool de disco opcional: `hio_fsblock::FsPool` iníciase na primeira operación de ficheiros; os fíos de traballo residen en núcleos de rendemento con `QOS_CLASS_USER_INITIATED`, evitando o sobrecarga de atraso de desperte intercluster en rafagas síncronas; o núcleo e os fíos de traballo comunícanse mediante dous aneis aliñados a 128 bytes de un só produtor e un só consumidor, coas ranuras do anel limitadas a unha liña de caché (`FsOp` ≤ 48 bytes, `SubJob` e `DoneJob` ≤ 64 bytes); as caixas de `OpenPath` e `IovSet` libres volven ao pool para reutilización.
- Destrución síncrona: o `Drop` de `MacFile` e `MacSock` libera directamente os descritores e os rexistros de dispoñibilidade no fío chamante mediante os `file_drop` / `sock_drop` predeterminados, sen asignar tarefas nin depender de que o bucle estea en execución.
- Lonches de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs` están controladas individualmente, e os primitivos correspondentes incorpóranse baixo demanda.

## Control de características

| Nome do recurso | Habilitado xunto | Novas capacidades |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Característica vacía por defecto | Ninguna       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Ninguna       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, táboa de prontoitude compartida de `hio_reactor`                    |
| `tcp` | `net` | Implementación de `TcpDriver`, `connectx` para establecer conexión, E/S por vector, recepción xestionada segundo a indicación de `kevent64_s::data` |
| `udp` | `net` | Implementación de `UdpDriver`, E/S por lotes de 64 paquedes, E/S con ECN, validación do destino no soquete conectado |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (pasaxe atómica de múltiples manexes con `SCM_RIGHTS`) |
| `fs`       | Ninguna       | `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, o conxunto completo de ficheiros asíncronos e `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ningún | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/canle) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ningún | `ShmDriver` e `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ningún | `ProcSpawnDriver` (herda da lista branca con `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ningún | `TtyDriver` e `MacRawGuard` |
| `signal` | Ningún | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`) |

Cando se activan `fs` e `tcp` simultaneamente, `MacDriver` implementa adicionalmente `SendFileDriver`, enviando intervalos de ficheiro a sockets mediante `sendfile` de Darwin.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos, control de características e exportacións públicas da raíz do crate.
- `src/tune.rs`: derivación pura independente da plataforma: mapeo de clases de calidade de servizo, redondeo do tempo de espera ao tique, redondeo de intervalos de `io_align` e retroceso na sonda; probable en probas unitarias en anfitrións non Darwin.
- `src/topo.rs`: análise da topoloxía de `MacTopo` e colocación de calidade de servizo, sonda de páxina base e batería baixa, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: a bandeira de despierto compartida e a implementación de despertar `MacWake` con `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` e bucle de eventos de `kevent64`, estado de prontoitude compartido `ReactorInner`; a lista provisional usa o cursor `change_head` e marcas de lápide para eliminar o desprazamento socket a socket; o rexistro de baleirado auxiliar reutiliza `hio_posix::aux`.
- `src/watch.rs`: implementación de `WatchDriver` para monitoreo de directorios, finalización de procesos e descritores nus; a táboa de ranuras reutiliza `hio_slab::GenSlab`; o fío de monitoreo conserva a marca de observación no bit alto.
- `src/net.rs`: implementación de `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, e reenvío de `NetDriver` / `NetStdDriver` ao motor compartido.
- `src/tcp.rs`: reenvío de `TcpDriver`, establecemento de conexión con `connectx`, e envío disperso de `sendfile` e `writev` de `StreamVecHost`.
- `src/udp.rs`: reenvío de `UdpDriver` e procesamento en lote de `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` con retroceso paqueto a paqueto.
- `src/uds.rs`: reenvío de `UdsDriver`; os enderezos de dominio Unix, o vinculado e a recollida de obsoletas rutas son proporcionados polo motor compartido e `hio_posix::uds`.
- `src/fs.rs`: manipulador opaco de `MacFile`, vinculado de `FsBlockHost`, reenvío de `FsDriver` e `SendFileDriver`; `file_alloc` redonda o intervalo segundo `io_align` antes de entregalo ao pool de disco; o pool de disco e as operacións xerais de ficheiros veñen de `hio_fsblock`; as utilidades de ficheiros POSIX de `hio_posix`.
- `src/fs_bulk.rs`: exploración en lote de `getattrlistbulk` e lectura de información do volume de `FsBulkDirDriver`; o buffer en lote redóndase cara arriba á páxina base.
- `src/mount.rs`: instantánea e fusión de diferenzas da táboa de montaxes con `EVFILT_FS` + `getfsstat` (reutiliza `hio_trait::diff_mount_li`; os cambios de capacidade restante e total non se computan como remontaxe); as ranuras de manipulador reutilizan `hio_slab::GenSlab`; cando falta o tamaño de bloque do volume, volve a `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demostración do despertar entre fíos, a descarga auxiliar, o envío en espera e a recuperación da ociosidade.

## Uso e interfaces

O seguinte exemplo completo e executable corresponde a `examples/wake_cancel.rs`:

```rust
//! Desperte interfío, baleirado auxiliar e envío provisional nun bucle de eventos de macOS único.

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

  /// Tempo que se permite ao transmisor que opere na demostración.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalo entre dous despertes do transmisor.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Limite curto de espera para rematar a demostración.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Número de entradas que o produtor empurra en cada desperte.
  const ITEM_CNT: usize = 3;

  /// Fonte auxiliar que o bucle baleira antes e despois de cada espera.
  struct DrainHook {
    /// Número de entradas que o produtor xa empurrou pero que o bucle aínda non liberou.
    pending: Arc<AtomicUsize>,
    /// Número de entradas que este gancho libera durante o ciclo de vida do bucle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Executa a demostración.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS non pode fixar un identificador de fío; ao colocar, pídese en vez a clase de calidade de servizo do núcleo escollido,
    // e anéxase unha achega de afinidade de caché Mach ao seu carón.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // O bucle só retén unha referencia débil; a fonte xestiona o propio ciclo de vida.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Un fío do sistema operativo normal non retén o bucle, polo que só incrementa a contaxe de desperte
    // e empurra traballo para o baleirado auxiliar.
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
    // Un desperte que chega antes de que o bucle se reponga ao repouso converterá a seguinte pasada nun escaneado
    // non bloqueante sen eventos do kernel; polo que o transmisor segue despertando ata recoillar de verbo un evento de desperte.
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

    // A compilación base non provisionaliza ningún cambio de kernel, polo que a lavado non presenta nada.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A espera acoutada, aínda que non se complete, devolverá cando expire o cronómetro.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // A recollida en repouso libera os buffers deixados pola rafaga baleirada.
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

- `MacPlatform` implementa `Platform`; `probe_topo` devolve `MacTopo`; `new_driver` crea un `Rc<MacDriver>` vinculado ao fío actual e un `MacWake` transferible entre fíos, e esforzase por establecer o fío actual en `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` é equivalente e dispoñible; `new_with_tick` recibe directamente a escala de espera.
- `MacDriver` implementa `IoDriver` e ofrece `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` agarda ata completado, desperte ou sinal; `Some(d)` acouta a duración da espera; coa escala instalada, esperas non nulas redóndanse cara arriba a dita escala; sen escala instalada ou con espera nula mantense a duración orixinal; os tempos de espera que superen `i32::MAX` segundos trónanse.
- `MacDriver` ten tamén `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Coa característica `net` activada ofrécese `ready_live_cnt` e `ready_seg_cnt`; coa característica `fs` activada ofrécese `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` devolve o número de elementos procesados nesa rolda. `submit_wait` esvarece as fontes rexistradas unha vez antes de entrar en letarxgo e outra ao devolver, de modo que os elementos inseridos polo fío do núcleo non requiren esperar a un temporizador, mentres que os inseridos por outros fíos chegan xunto co despertar.
- `MacWake` implementa `RemoteWake`; `wake` pódese chamar desde calquera fío. Despois de pechar o identificador, a chamada convértese nunha operación nula; mentres o bucle obxectivo está en execución só se establece a bandeira compartida, e só cando está ocioso se activa `EVFILT_USER`.

### Detección topolóxica e reloxo

- `MacTopo` implementa `Topology`; lee `hw.nperflevels` e `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, marcando o nivel cero como núcleo de rendemento e o resto como núcleos eficientes; se non dispón deste árbol, retrocede a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` configura `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` segundo o tipo de núcleo e escribe a etiqueta de afinidade de caché con `thread_affinity_policy`; `pin_verify` relee a política de afinidade e, cando o núcleo non soporta a consulta, emplázase a indicación de calidade de servizo do propio fío.
- `probe_page_byte` le primeiro `hw.pagesize`; se falla, volve a `hio_buf::page_byte()`; se tamén falla, volve a 4 KiB. `probe_low_power` só le `HIO_LOW_POWER`; se está ausente ou é `0`, devolve `false`; non activa erroneamente a exploración en bucle por fallo de sonda.
- `profile_env` combina a páxina base, a batería baixa e os preaxustes nun `ProfileEnv`; macOS non ten NUMA nin cgroups, polo que ambas as opcións permanecen desactivadas.
- `background_worker_init` pode pasarse directamente a `hio_exec::BlockingCfg::with_worker_init`; ao crearse `MacDriver`, o mesmo primitivo establece o fío actual na clase interactiva. Ambos usan `pthread_set_qos_class_np` para establecer o fío actual; en caso de fracaso só se conserva a clase herdada.
- `MacClock` implementa `Clock`; tanto `now_ns` como `mono_now_ns` leen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Este reloxo é proporcionado pola commpage; a mostra non entra nunha chamada de sistema e mantén a monotonicidade durante o ciclo de vida do proceso.
- O módulo `platform` só existe en compilacións para macOS; `IS_NATIVE` é sempre verdadeiro.

### Axuste adaptativo de hardware

- O tamaño de páxina segue a `hw.pagesize`; `io_align` toma `max(4 KiB, page_byte)`; as páxinas de 16 KiB de Apple Silicon restrinxen así simultaneamente os buffers de I/O directo e os intervalos de preasignación.
- O bucle de eventos conserva por defecto a espera precisa do chamador; cando `new_with_tick` introduce unha escala non nula, o tempo de espera acoutado redóndase cara arriba a dita escala; un tempo nulo só realiza un escaneado non bloqueante.
- Os núcleos P/E determínanse por `hw.perflevel*`; se falta, todos reemprézanse como núcleos de rendemento; o bucle de eventos toma a clase interactiva; os fíos bloqueantes poden instalar a clase de utilidade; a configuración pode fallar en execución con seguridade; os fíos xa vinculados a un núcleo conservan a súa clase de núcleo.
- A batería baixa declárase polo iniciador mediante `HIO_LOW_POWER` (actívase se non está baleira nin é `0`); unha vez activada, o tempo de execución forza `Interrupt` e pecha NAPI; o backend de macOS non supoñe por si mesmo o estado da batería.

### Sockets xerais e búferes

Requírese activar a característica `net`.

- `UnboundSock` encapsula descridores aínda non asignados a ningún bucle, implementa `AsRawFd` e `AsFd`, permite consultar a familia de protocolos e o tipo mediante `domain` e `sock_type`, e móvese por valor entre núcleos.
- `MacSock` é un socket xa adoptado por un bucle; ofrece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Este tipo non pode transferirse entre fíos; na destrución devolve a ranura de pronteza.
- `MacBufPool` e `MacManagedBuf` son, respectivamente, pseudónimos de tipo de `hio_buf::ManagedBufPool` e `ManagedBuf`, compartidos co mesmo implementación dos demais backends. O pool ofrece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; o buffer ofrece `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver` e ofrece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e o `sock_drop` predeterminado. Os descritores recén creados configúranse sempre como non bloqueantes e con `FD_CLOEXEC` e `SO_NOSIGPIPE` e, segundo `SockCfg`, aplícanse a reutilización de enderezos, `TCP_NODELAY`, os búferes de envío e recepción e `IPV6_V6ONLY`.
- A codificación de enderezos escribe en `sin_len` ou `sin6_len`; ao decodificar, verifícase primeiro que a lonxitude cobre a familia de enderezos e o variado correspondente, e despois léense os campos.

### Transmisión TCP e envío de ficheiros

- Ao activar a característica `tcp`, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` chama en primeira instancia a `connectx` e envía o primeiro paquete xunto co SYN; cando o núcleo rexeita a chamada, retrocede a un `connect` común seguido dun envío. Despois de completar a conexión asíncrona, `SO_ERROR` distingue o éxito do rexeitamento.
- O envío e a recepción vectoriais usan `readv` e `writev`; ata 16 `iovec` colócanse na pila; ao superalo móvanse ao montón e súbdense a `IOV_MAX`. `tcp_send_zc` non ten unha vía de copia cero en Darwin, sendo equivalente a `tcp_send`.
- `tcp_recv_managed` le a indicación de bytes que achega o evento de pronteza; cando é necesario, verifícase con `FIONREAD` e un `MSG_PEEK` único, e empréstase dazo un bloco do pool de menor tamaño segundo a indicación; se a indicación non é válida, devólvese o bloco ao pool e vólvese a letarxgo.
- Coas características `fs` e `tcp` activadas simultaneamente, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usan `sendfile` para transferir intervalos de ficheiros. O kernel escribe tamén o número de bytes avanzados en `EAGAIN` ou interrupción por sinal; o bucle avanza o desprazamento en consecuencia; as solicitudes de lonxitude cero devólvense directamente antes da chamada; os sockets non en fluxo devolven `InvalidInput`.

### Procesamento por lotes UDP e ECN

Requírese activar a característica `udp`.

- `MacDriver` implementa `UdpDriver` e inclúe configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío e recepción asíncrona de paquetes unitarios e por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e vías rápidas non bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O límite por lote é de 64 datagramas. `recvmsg_x` e `sendmsg_x` resólvese na primeira utilización mediante `dlsym(RTLD_DEFAULT, ...)` e cachéase por proceso; se o símbolo falta ou se devolve `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, rétrocede paqueto a paqueto a `recvmsg` e `sendmsg`. Na compilación de depuración, establecer `HIO_MAC_UDP_NO_MSG_X` forza o camiño de retroceso; a variável léese unha vez por proceso.
- `udp_send_connected` e `try_send_connected` omiten a dirección de destino en sockets xa conectados, evitando que XNU a refute cun `EISCONN` fronte a unha dirección explícita.
- `MsghdrX` declárase segundo `struct msghdr_x` de XNU; as asercións en tempo de compilación fixan o desprazamento de cada campo do `msghdr` público, así como a dimensión e o alinhamento xeral, sobre esa estrutura.
- No lado receptor, o tipo de tráfico por paquete lése mediante `IP_RECVTOS` ou `IPV6_RECVTCLASS`, extráense os dous bits inferiores como punto de código ECN; `set_tos_ecn` escribe en `IP_TOS` e `IPV6_TCLASS` respectivamente.
- O envío por lotes en sockets conectados lée primeiro o extremo oposto con `getpeername` e compárase paquete a paquete; en caso de desaxuste infírase `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente o enderezo de destino na vía rápida de conexión.
- `set_gro` acepta a solicitude pero non executa a agregación; `gso_max_seg` devolve 1; `udp_send_gso` entrega cada segmento como datagrama independente á chamada por lotes.

### Sockets de dominio Unix

Requírese activar a característica `uds`.

- `MacDriver` implementa `UdsDriver` e ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O camiño debe ser un camiño de sistema de ficheiros non baleiro: os nomes abstractos co primeiro byte NUL rexeítanse; un NUL interno ou un camiño que xunto co NUL final non caiba na lonxitude de `sun_path` tamén xera un erro; ao codificar escríbese `sun_len`, cuxa lonxitude cobre a familia de enderezos, o camiño e o NUL final.
- Cando `uds_bind` encontra `EADDRINUSE`, proba a conexión con ese camiño mediante un sondeador de datagramas: só as entradas obsoletas que sexan aínda ficheiros de socket e devolvan `ECONNREFUSED` elimínanse e reintentanse; os supervisores activos, os ficheiros comúns, os directorios e as ligazóns simbólicas permanecen intactos.

### Liberación tardía dos manipuladores de monitoreo

- Cando os manipuladores de monitoreo de directorios e de montaxe se destrúen mentres o estado do bucle está a ser usado, a ranura e o descritor entréganse á cola de diferido local ao fío; pechanse na seguinte `submit_wait`; o descritor mantense aberto ata que `EV_DELETE` complete, evitando que unha nova monitorización reutilice o mesmo símbolo de descritor.
- Cando a cola de liberación de sockets está baleira, omítense a degradación de referencia débil e a comparación de propiedade; as pasadas en repouso xa non pagan este sobrecarga.

### Operacións de ficheiros e pool de disco

Requírese activar a característica `fs`.

- `MacFile` ofrece `raw_fd`, `AsRawFd` e `Debug`. Os descridores guárdanse como `Rc<OwnedFd>`; as operacións en voo manteñen o seu propio clon, e ao cancelar o futuro e desechar o identificador, o último titular pecha o descriptor.
- `hio_fsblock::FsPool` iníciase baixo demanda vía `MacDriver::fs_pool`. `submit` devolve `FsFuture`; `submit_batch` devolve un `Vec<FsFuture<R>>` ordenado segundo a orde de entrada, cunha saída `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` serven para observación.
- `FsOp` ofrece `nop`, `callback` e os constructores non seguros `read_at` e `write_at`, que requiren que o chamador garanta a vida útil do descriptor e do búfer. Cando o futuro se descarta adiantado, a bandeira de cancelamento da ranura da cola fai un atallo; a carga abandonada queda aparcada xunto á ranura e libérana o fío do núcleo ao esvarecer os eventos de finalización.
- Entre o núcleo e os fíos de traballo hai dúas colas de 256 ranuras de un produtor un consumidor; cada índice ocupa unha liña de caché de 128 bytes. Antes de que o fío de traballo entre en letarxgo e antes de que o fío do núcleo toque a campana, execútase unha barrera `SeqCst` para evitar que o reordenamento de almacenamentos e cargas en ARM64 perda o despertar. O fío de traballo capta o panic da operación e publica unha finalización de erro, evitando que a ranura da cola se perda permanentemente.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, e tamén `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin non ten `O_DIRECT`; `Cap::direct_io` é verdadeiro; ao abrir, úsase `F_NOCACHE` para pechar a caché unificada de buffers de dicho descritor; rexeitar dita achega faría fallar a apertura; `no_cache` só se esforza por pechar a caché. As lecturas e escrituras normais entréganse aos fíos de traballo mediante `pread` e `pwrite` respectivamente, cunha lonxitude individual non maior que `i32::MAX`; os manipuladores con `O_APPEND` usan en vez `write`, porque XNU descarta a semántica de adición en `pwrite`.
- `SyncMode::Data` e `SyncMode::Barrier` de `file_sync` usan `F_BARRIERFSYNC`; `SyncMode::Full` usa `F_FULLFSYNC`; cando o volume non soporte o comando correspondente, retrocede a `fsync`. `fs_sync_dir` abre o directorio con `O_DIRECTORY` e executa `F_FULLFSYNC`.
- `file_alloc` redonda primeiro `[off, off + len)` cara fóra segundo `io_align`, e despois reserva ata o final do obxectivo con `F_PREALLOCATE` e `F_PEOFPOSMODE`, esixindo antes continuidade; se falla, retírase a continuidade e inténtase de novo; cando o redondeo superaría `i64::MAX`, consérvase o intervalo orixinal para que a comprobación de alcance decida; as solicitudes que xa estaban fóra de límites devolven entrada non válida, sen rebasamento.
- Os descritores abertos con `F_NOCACHE` non pasan pola caché unificada; os buffers de lectura/escritura e os intervalos de ficheiros deben aliñarse ás fronteiras de `io_align`; no lado do buffer garántese por `hio_buf::AlignedBuf`; `file_advise` usa `F_RDAHEAD` para activar/desactivar a prelectura secuencial, e `Advise::DontNeed` devolve directamente.

### Compilación cruzada non macOS

Nun obxectivo non macOS non se compilan os módulos de controlador, rede e ficheiros, nin existe o módulo `platform`; o crate só conserva un módulo raiz baleiro. O espazo de traballos superior pode así completar compilación e revisión entre plataformas en entornos como Linux, Windows, etc.
