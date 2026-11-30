[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

El backend de macOS del runtime de hio, implementat directament sobre la interfície `kevent64` de `kqueue`, ofereix al cicle d'execució en nucli únic gestió de topologia i qualitat de servei, activació entre fils, memòria cau de disponibilitat de sòcol, TCP, UDP, sòcols de domini Unix i un pool de fitxers d'inici per demanda.

macOS no disposa de `eventfd` i tampoc permet l'enviament asíncron a sòcols. `hio_mac` utilitza un descriptor de `kqueue` per sostenir el cicle; l'enviament, la recollida i l'activació convergeixen en el mateix camí; els fitxers regulars no es poden impulsar per `kqueue` i es deleguen als fils del pool de fitxers d'inici per demanda.

## Característiques principals

- Bucle d'esdeveniments de descriptor únic: sol·licituds, recollida i despertament comparteixen un sol `kqueue`; els canvis es lliuren al nucli per lots de 128 i es llegeix el reconeixement `EV_ERROR`; el límit dels lots d'esdeveniments també és 128.
- Preparació per canvi de nivell: en la primera adopció s'apitxen `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), i s'envien en lot amb el registre de la propera ronda de `submit_wait`; en estat estacionari de transmissió i recepció ja no s'envien canvis; cada sòcol connecta directament a la memòria cau de nucli únic `Rc<SockReady>`, amb camí calent sense perrutes.
- Despertament entre fils: `MacWake` manté un senyal de vigília compartit i un `EVFILT_USER` ja registrat; quan el bucle objectiu executa, només es modifica el senyal, i només quan el bucle objectiu està inactiu o a punt d'aturar-se s'entra al nucli amb `NOTE_TRIGGER`.
- Col·locació per qualitat de servei: `MacTopo` interpreta els nuclis de rendiment i d'eficiència a partir de `hw.perflevel*`; en col·locar, es configura la classe de qualitat de servei de `pthread` i s'afegeix una indicació d'afinitat de memòria cau de Mach.
- Pool de disc opcional: `FsPool` s'inicia en la primera operació de fitxers; els fils de treball residuen en nuclis de rendiment amb `QOS_CLASS_USER_INITIATED`, evitant el cost de la latència d'activació entre clústers en picos síncrones; el nucli i els fils de treball comuniquen mitjançant dos anells de productor únic i consumidor únic alineats a 128 bytes, amb slots limitats a una línia de memòria cau (`FsOp` ≤ 48 bytes, `SubJob` i `DoneJob` ≤ 64 bytes); les caixes `OpenPath` i `IovSet` en repòs es retornen al pool per a reutilització.
- Destrucció síncrona: el `Drop` de `MacFile` i `MacSock` allibera directament els descriptors i els registres de preparació al fil crident mitjançant `file_drop` / `sock_drop` per defecte, sense assignar tasques i sense dependre de l'execució del cicle.
- Talls de funcions ortogonals: `net`, `tcp`, `udp`, `uds`, `fs` es controlen cadascun de forma independent i es introduceixen els primitius corresponents sota demanda.

## Control de funcions

| Nom de la característica | També activa | Noves capacitats |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Característica buida per defecte | Cap | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Cap | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, taula de disponibilitat de sòcols |
| `tcp` | `net` | Implementació de `TcpDriver`, establiment de connexions amb `connectx`, enviament i recepció vectorials, recepció gestionada de paquets segons les indicacions de `kevent64_s::data` |
| `udp` | `net` | Implementació de `UdpDriver`, enviament i recepció per lots de 64 paquets, enviament i recepció d'ECN, validació de la destinació dels sòcols connectats |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (transferència atòmica de diversos descriptors amb `SCM_RIGHTS`) |
| `fs` | Cap | `MacFile`, `FsOp`, `FsPool`, conjunt complet d'operacions de fitxers asíncrones, `FsExtDriver` i `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Cap | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/canonades) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Cap | `ShmDriver` i `MacShm` (`shm_open` + `mmap`) |
| `proc` | Cap | `ProcSpawnDriver` (herència de la llista blanca de `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Cap | `TtyDriver` i `MacRawGuard` |
| `signal` | Cap | `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`) |

Quan s'activen `fs` i `tcp` simultàniament, `MacDriver` implementa a més `SendFileDriver`, que envia intervals de fitxers al socquet mitjançant `sendfile` de Darwin.

## Estructura de fitxers

- `src/lib.rs`: organització de mòduls, control de funcions i exportacions públiques a l'arrel del crate.
- `src/error.rs`: `MacError` i la conversió a `io::Error`.
- `src/topo.rs`: interpretació de la topologia i col·locació per qualitat de servei de `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: senyal de vigília compartit i implementació de despertament amb `EVFILT_USER` de `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` i el bucle d'esdeveniments `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codificació d'adreces de socquet i espera de disponibilitat.
- `src/tcp.rs`: `TcpDriver`, connexió amb `connectx`, enviament i rebuda vectorials, rebuda gestionada i `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, processament per lots amb `recvmsg_x`/`sendmsg_x` i retrocés paquet a paquet.
- `src/uds.rs`: `UdsDriver`, codificació d'adreces de domini Unix i recollida de camins obsolets.
- `src/fs_pool.rs`: `FsPool`, anells un productor–un consumidor, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` i `SendFileDriver`.
- `examples/wake_cancel.rs`: demostració de despertament entre fils, buidat auxiliar, sol·licituds en espera i recollida en ocisi.

## Ús i interfícies

L'exemple complet i executable següent correspon a `examples/wake_cancel.rs`:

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

### Controlador bàsic i despertament entre fils

- `MacPlatform` implementa `Platform`; `probe_topo` retorna `MacTopo`; `new_driver` crea un `Rc<MacDriver>` lligat al fil actual i un `MacWake` transmissible entre fils. `MacDriver::new` és equivalent.
- `MacDriver` implementa `IoDriver` i ofereix `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` espera la finalització, un despertament o un senyal; `Some(d)` limita la durada de l'espera; un temps d'espera superior a `i32::MAX` segons es trunca.
- `MacDriver` ofereix a més `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. En activar `net`, proporciona `ready_live_cnt` i `ready_seg_cnt`; en activar `fs`, proporciona `fs_pool_started` i `fs_pool`.
- `AuxDrain::drain` retorna el nombre d'entrades tractades en el cicle actual. `submit_wait` buida les fonts registrades abans d'adormir-se i una altra vegada en tornar, de manera que les entrades inserides pel fil principal no calgui esperar un temporitzador, i les entrades inserides per altres fils arribin conjuntament amb el despertament.
- `MacWake` implementa `RemoteWake`; `wake` es pot cridar des de qualsevol fil. En tancar el mànec, la crida esdevé un no-operació; quan el bucle objectiu executa, només es configura el senyal compartit, i només quan el bucle objectiu està inactiu es dispara `EVFILT_USER`.

### Detecció de topologia i rellotge

- `MacTopo` implementa `Topology`, llegeix `hw.nperflevels` i `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; marca el nivell zero com a nucli de rendiment i la resta com a nuclis d'eficiència; si falta aquest arbre, retrocedeix a `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`.
- `pin_current` configura `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` segons el tipus de nucli i escriu una etiqueta d'afinitat de memòria cau amb `thread_affinity_policy`; `pin_verify` llegeix la política d'afinitat; si el nucli no admet la consulta, s'usa l'indicació de qualitat de servei del propi fil.
- `MacClock` implementa `Clock`; `now_ns` i `mono_now_ns` llegeixen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Aquest rellotge el proporciona commpage; la mostra no entra al nucli i manté la monotonia durant tot el cicle de vida del procés.
- El mòdul `platform` només existeix en compilacions per a macOS; `IS_NATIVE` és sempre cert.

### Socquets i memòries intermèdies generals

Cal activar la funció `net`.

- `UnboundSock` encapsula un descriptor que encara no ha estat assignat a cap bucle; implementa `AsRawFd` i `AsFd`, permet consultar la família de protocol i el tipus amb `domain` i `sock_type`, i es pot traslladar per valor entre nuclis.
- `MacSock` és un socquet adoptat pel bucle; ofereix `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Aquest tipus no es pot traslladar entre fils; en destruir-se, es retorna la ranura de disponibilitat.
- `MacBufPool` ofereix `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `MacManagedBuf` ofereix `len`, `cap`, `is_empty`, `class`, `as_slice` i implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` i `SetLen`.
- `MacDriver` implementa `NetDriver` i ofereix `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` i `sock_drop` per defecte. Els descriptors nous es configuren uniformament com a no bloquejants, amb `FD_CLOEXEC` i `SO_NOSIGPIPE`, i s'apliquen la reutilització d'adreces, `TCP_NODELAY`, els tampons de transmissió i recepció i `IPV6_V6ONLY` segons `SockCfg`.
- La codificació d'adreces escriu `sin_len` o `sin6_len`; en decodificar, primer es valida que la longitud sigui suficient per cobrir la família d'adreces i la variant corresponent, i després es llegeixen els camps.

### Transmissió TCP i enviament de fitxers

- En activar la funció `tcp`, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` crida prioritàriament `connectx` i envia el primer paquet amb el SYN; si el nucli rebutja la crida, retrocedeix a `connect` convencional més enviament. En finalitzar la connexió asíncrona, `SO_ERROR` distingeix l'èxit del rebuig.
- L'enviament i la rebuda vectorials fan servir `readv` i `writev`; fins a 16 `iovec` es col·loquen a la pila; en excedir-lo, es mouen al heap i estan limitats per `IOV_MAX`. `tcp_send_zc` no té camí de còpia zero a Darwin i és equivalent a `tcp_send`.
- `tcp_recv_managed` llegeix l'indicació de bytes que acompanya l'esdeveniment de disponibilitat; si cal, verifica amb `FIONREAD` i una `MSG_PEEK`, i després pren a préstec el bloc del pool de mida mínima segons l'indicació; si l'indicació no és vàlida, retorna el bloc del pool i torna a adormir-se.
- Quan s'activen `fs` i `tcp` simultàniament, `MacDriver::send_file_fd` i `SendFileDriver::send_file_raw` fan servir `sendfile` per transferir intervals de fitxers. El nucli escriu el nombre de bytes avançats també en cas de `EAGAIN` o interrupció per senyal; el bucle avança el desplaçament a partir d'aquest valor; les sol·licituds de longitud zero retornen directament abans de la crida.

### Processament per lots de UDP i ECN

Cal activar la funció `udp`.

- `MacDriver` implementa `UdpDriver` i inclou configuració síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), enviament i rebuda asíncrona de paquets individuals i per lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i camins ràpids no bloquejants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límit d'un lot és de 64 datagrames. `recvmsg_x` i `sendmsg_x` es resolen amb `dlsym(RTLD_DEFAULT, ...)` al primer ús i es memoritzen per procés; si falta el símbol o es retorna `ENOSYS`, `ENOTSUP` o `EOPNOTSUPP`, es retrocedeix paquet a paquet a `recvmsg` i `sendmsg`. En compilacions de depuració, definir `HIO_MAC_UDP_NO_MSG_X` força el camí de retrocés.
- `MsghdrX` es declara segons `struct msghdr_x` de XNU; assercions en temps de compilació fixen el desplaçament de cada camp del `msghdr` públic i la mida i l'alineació globals a aquesta estructura.
- El receptor llegeix la classe de trànsit de cada paquet amb `IP_RECVTOS` o `IPV6_RECVTCLASS` i pren els dos bits inferiors com a punt de codi ECN; `set_tos_ecn` escriu a `IP_TOS` i `IPV6_TCLASS` respectivament.
- En enviament per lots d'un socquet connectat, primer s'obté el punt extrem amb `getpeername` i es compara paquet a paquet; en cas de discrepància es notifica `EISCONN`, evitant que `sendmsg_x` ignorï silenciosament l'adreça de destí en el camí ràpid de connexió.
- `set_gro` accepta la sol·licitud però no executa la fusion; `gso_max_seg` retorna 1; `udp_send_gso` entrega cada segment com a datagrama independent a la crida per lots.

### Socquets de domini Unix

Cal activar la funció `uds`.

- `MacDriver` implementa `UdsDriver` i ofereix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- El camí ha de ser un camí del sistema de fitxers no buit: els noms abstractes amb el primer byte NUL es rebutgen, i també s'informa d'error si un NUL intern o la longitud del camí més el NUL final no hi caben a `sun_path`; en codificar s'escriu `sun_len`, que cobreix la família d'adreces, el camí i el NUL final.
- `uds_bind`, en trobar `EADDRINUSE`, primer fa una connexió de prova per datagrama al camí: només les entrades obsoletes que continuen sent fitxers de socquet i retornen `ECONNREFUSED` es suprimiran i es tornarà a provar; els escoltadors actius, fitxers comuns, directoris i enllaços simbòlics no es toquen.

### Operacions de fitxers i pool de disc

Cal activar la funció `fs`.

- `MacFile` ofereix `raw_fd`, `AsRawFd` i `Debug`. El descriptor es desa com `Rc<OwnedFd>`; les operacions en curs mantenen el seu propi clon, i fins i tot en cancel·lar el future i descartar el mànec, el tancament el fa l'últim propietari.
- `FsPool` s'activa sota demanda per `MacDriver::fs_pool`. `submit` retorna `FsFuture`; `submit_batch` retorna un `Vec<FsFuture<R>>` ordenat segons l'ordre d'entrada; la sortida de tots ells és `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` s'usen per a la telemetria.
- `FsOp` ofereix `nop`, `callback`, i constructors insegurs `read_at` i `write_at` que exigeixen que el cridador garanteixi la supervivència del descriptor i la memòria intermèdia. Quan un future es descarta primer, es fa un curtircuit pel senyal de cancel·lació de la ranura de l'anell; la càrrega abandonada roman a la ranura i el fil principal la allibera quan buida els esdeveniments de finalització.
- Entre el fil principal i els fils de treball hi ha dos anells un productor–un consumidor de 256 ranures; cada un dels dos índexs ocupa una línia de memòria cau de 128 bytes; abans que el fil de treball s'adormi i abans que el fil principal tocï el timbre, s'executa una barrera `SeqCst` per evitar que a ARM64 el reordenament d'escriutes i lectures faci perdre el despertament. El fil de treball captura el pànic de l'operació i publica una finalització d'error, evitant que la ranura de l'anell es perdi permanentment.
- `MacDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` per defecte, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` i `fs_read_dir`.
- Darwin no té `O_DIRECT`; `direct_supported` retorna cert; en obrir, es tanca la memòria cau de l'espai de fitxer unificat del descriptor amb `F_NOCACHE`; rebutjar aquesta indicació fa fallar l'obertura; `no_cache` només intenta tancar la memòria cau. Les lectures i escriptures convencionals es deleguen als fils de treball amb `pread` i `pwrite`, amb una longitud màxima per crida de `i32::MAX`; els mànecs amb `O_APPEND` fan servir `write`, perquè XNU descarta la semàntica d'apendatge amb `pwrite`.
- A `file_sync`, `SyncMode::Data` i `SyncMode::Barrier` fan servir `F_BARRIERFSYNC`, i `SyncMode::Full` fa servir `F_FULLFSYNC`; si el volum no admet l'ordre corresponent, es retrocedeix a `fsync`. `fs_sync_dir` obre el directori amb `O_DIRECTORY` i executa `F_FULLFSYNC`.
- `file_alloc` reserva fins a l'extrem objectiu amb `F_PREALLOCATE` i `F_PEOFPOSMODE`, primer exigint contigüitat i, en cas d'error, reintentant sense contigüitat; `file_advise` activa o desactiva la prellegida seqüencial amb `F_RDAHEAD`, i `Advise::DontNeed` retorna directament.

### Compilació creuada en objectius no macOS

En objectius no macOS no es compilen els mòduls de controlador, xarxa i fitxers; només s'exporten `MacError` i `From<MacError> for io::Error`, i el mòdul `platform` tampoc existeix. Així, l'espai de treball superior pot completar la compilació i la verificació multiplataforma en entorns com Linux o Windows.
