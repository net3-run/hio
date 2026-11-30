[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend-ul macOS pentru runtime-ul hio, implementat direct pe interfața `kevent64` din `kqueue`, oferă buclei monocore de execuție gestionarea topologiei și a calității de serviciu, trezirea inter-firească, memoria cache pentru gata-socket, TCP, UDP, soclete de domeniul Unix și un pool de fișiere pornit la cerere.

macOS nu dispune de `eventfd` și nu permite trimiterea asincronă la soclete. `hio_mac` folosește un descriptor `kqueue` pentru a susține bucla; trimiterea, recoltarea și trezirea se confluiează pe aceeași cale; fișierele obișnuite nu pot fi conduse de `kqueue`, fiind preluate de firele de fișiere din pool, pornite la cerere.

## Trăsături esențiale

- Bucle de evenimente cu descriptor unic: trimiterea, recoltarea și trezirea împart un singur `kqueue`; modificările se transmit kernel-ului în loturi de 128, cu citirea răspunsului `EV_ERROR`; plafonul lotului de evenimente este tot 128.
- Gata-socket pe flanc: la prima adoptare se stochează provizoriu `EVFILT_READ` și `EVFILT_WRITE` (`EV_CLEAR`), înregistrate prin trimitere în lot la următorul `submit_wait`; în regim staționar, trimiterea și primirea nu mai generează modificări; fiecare socket este conectat direct la memoria cache monocore `Rc<SockReady>`, calea fierbinte fiind fără lock.
- Trezire inter-threads: `MacWake` deține un indicator comun de stare activă și un `EVFILT_USER` înregistrat; când bucla țintă rulează, se modifică doar indicatorul, iar intrarea în kernel prin `NOTE_TRIGGER` are loc doar când ținta este în somn sau pe cale să intre în somn.
- Plasare pe clasă de service: `MacTopo` determină nucleele de performanță și nucleele de eficiență din `hw.perflevel*`; la plasare se setează clasa de service a firului `pthread` și se atașează un indiciu de afinitate la cache Mach.
- Pool opțional de disc: `FsPool` pornește la prima operație de fișier; firele de lucru rezidă pe nucleele de performanță cu `QOS_CLASS_USER_INITIATED`, evitând costul latenței de trezire inter-cluster la vârfurile sincrone; nucleul și firele de lucru comunică prin două inele SPSC aliniate la 128 de octeți, cu sloturile limitate la o linie de cache unică (`FsOp` ≤ 48 octeți, `SubJob` și `DoneJob` ≤ 64 octeți); cutiile `OpenPath` și `IovSet` aflate în repaus se reîntorc în pool pentru reutilizare.
- Distruccie sincronă: `Drop` pentru `MacFile` și `MacSock` eliberează direct descriptorii și înregistrările de gata-socket prin `file_drop` / `sock_drop` implicite, pe firul apelant, fără a aloca sarcini și fără a depinde de bucla de execuție.
- Felii de funcționalități ortogonale: `net`, `tcp`, `udp`, `uds`, `fs` sunt controlate individual prin poarte, introducând primitivele corespunzătoare la cerere.

## Poarte de funcționalități

| Nume funcționalitate | Activare asociată | Funcționalități noi |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Set implicit (gol) | Niciuna | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Niciuna | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabel de stare gata a soclurilor |
| `tcp` | `net` | implementare `TcpDriver`, conectare prin `connectx`, trimitere/primire vectorială, primire gestionată conform indicățiilor `kevent64_s::data` |
| `udp` | `net` | implementare `UdpDriver`, trimitere/primire în loturi de 64 de pachete, trimitere/primire ECN, validare destinație pentru soclurile cu conectare |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (transmitere atomică a mai multor handle-uri prin `SCM_RIGHTS`) |
| `fs` | Niciuna | `MacFile`, `FsOp`, `FsPool`, completul set de fișiere asincrone și `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Niciuna | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/conducte) și `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Niciuna | `ShmDriver` și `MacShm` (`shm_open` + `mmap`) |
| `proc` | Niciuna | `ProcSpawnDriver` (moștenire pe listă albă cu `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Niciuna | `TtyDriver` și `MacRawGuard` |
| `signal` | Niciuna | `SignalDriver` și `MacSignal` (`EVFILT_SIGNAL`) |

Când sunt active simultan `fs` și `tcp`, `MacDriver` implementează suplimentar `SendFileDriver`, transferând intervale de fișiere către socket-uri prin `sendfile` Darwin.

## Dispoziție fișiere

- `src/lib.rs`: organizarea modulelor, poartele de funcționalități și exporturile publice la rădăcina crate-ului.
- `src/error.rs`: `MacError` și conversia către `io::Error`.
- `src/topo.rs`: analizarea topologiei și plasarea pe clasă de service prin `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: indicatorul comun de stare activă și implementarea trezirii `EVFILT_USER` prin `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` și bucla de evenimente `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codificarea adreselor de socket și așteptarea stării de gata.
- `src/tcp.rs`: `TcpDriver`, conectare cu `connectx`, primire/trimitere pe vectori, primire gestionată și `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, procesarea pe loturi cu `recvmsg_x`/`sendmsg_x` și revenirea pachet cu pachet.
- `src/uds.rs`: `UdsDriver`, codificarea adreselor de domeniul Unix și recuperarea căilor părăsite.
- `src/fs_pool.rs`: `FsPool`, inel SPSC, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` și `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrație a trezirii inter-threads, golirii auxiliare, trimiteri în stadiu intermediar și recuperării la inactivitate.

## Utilizare și interfață

Următorul exemplu complet, funcțional, corespunde fișierului `examples/wake_cancel.rs`:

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

### Motor de bază și trezire inter-threads

- `MacPlatform` implementează `Platform`; `probe_topo` returnează `MacTopo`; `new_driver` creează un `Rc<MacDriver>` legat de firul curent și un `MacWake` transmisibil între fire. `MacDriver::new` este echivalent și poate fi folosit.
- `MacDriver` implementează `IoDriver` și oferă `flush_submit`, `submit_wait`, `reclaim_idle` și `local_wake`. `submit_wait(None)` așteaptă finalizare, trezire sau semnal; `Some(d)` limitează durata așteptării; un timeout peste `i32::MAX` secunde este trunchiat.
- `MacDriver` expune de asemenea `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` și `register_aux_drain`. Cu `net` activat, se oferă `ready_live_cnt` și `ready_seg_cnt`; cu `fs` activat, se oferă `fs_pool_started` și `fs_pool`.
- `AuxDrain::drain` returnează numărul de intrări procesate în această rundă. `submit_wait` golește sursele înregistrate o dată înainte de somn și o dată la returnare, astfel încât intrările push-uite de firul de nucleu nu trebuie să aștepte un temporizator, iar cele push-uite de alte fire ajung odată cu trezirea.
- `MacWake` implementează `RemoteWake`; `wake` poate fi apelat din orice fir. După închiderea mănușii, apelul devine o operație nulă; dacă bucla țintă rulează, se setează doar indicatorul comun, iar `EVFILT_USER` se declanșează doar când ținta este inactivă.

### Detectarea topologiei și ceasul

- `MacTopo` implementează `Topology`; citește `hw.nperflevels` precum și `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, marcând nivelul zero ca nucleu de performanță și restul ca nuclee de eficiență; în absența acestui arbore, se revine la `hw.logicalcpu`, `hw.ncpu` și `hw.physicalcpu`.
- `pin_current` setează `QOS_CLASS_USER_INTERACTIVE` sau `QOS_CLASS_UTILITY` în funcție de tipul nucleului și scrie eticheta de afinitate la cache prin `thread_affinity_policy`; `pin_verify` citește înapoi politica de afinitate, iar dacă kernel-ul nu suportă interogarea, se folosește indiciul de clasă de service al firului curent.
- `MacClock` implementează `Clock`; `now_ns` și `mono_now_ns` citesc `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Acest ceas este furnizat de commpage; eșantionarea nu intră în apel de sistem și rămâne monoton pe durata vieții procesului.
- Modulul `platform` există doar în compilări macOS; `IS_NATIVE` este întotdeauna adevărat.

### Socket-uri generice și bufe

Necesită funcționalitatea `net` activată.

- `UnboundSock` encapsulează un descriptor care nu aparține încă unei bucle; implementează `AsRawFd` și `AsFd`, permite verificarea familiei de protocol și a tipului prin `domain` și `sock_type`, și se mută pe valoare între nuclee.
- `MacSock` este un socket adoptat de bucla; oferă `raw_fd`, `domain`, `sock_type` și `AsRawFd`. Tipul nu poate fi transmis între fire; la destrucție, slotul de gata este returnat.
- `MacBufPool` oferă `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` și `mapped_byte_cnt`; `MacManagedBuf` oferă `len`, `cap`, `is_empty`, `class`, `as_slice` și implementează `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` și `SetLen`.
- `MacDriver` implementează `NetDriver`, oferind `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` și `sock_drop` implicit. Descritorii noi sunt setate uniform în mod neblocant, cu `FD_CLOEXEC` și `SO_NOSIGPIPE`, iar conform `SockCfg` se aplică reutilizarea adreselor, `TCP_NODELAY`, bufelele de trimitere/primire și `IPV6_V6ONLY`.
- Codificarea adreselor scrie în `sin_len` sau `sin6_len`; la decodificare se verifică mai întâi că lungimea acoperă familia de adrese și varianta corespunzătoare, apoi se citesc câmpurile.

### Transfer TCP și trimitere de fișiere

- Cu funcționalitatea `tcp` activată, `MacDriver` implementează `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- `tcp_connect_with` apelează preferințial `connectx`, trimițând primul pachet împreună cu SYN; dacă kernel-ul respinge apelul, se revine la `connect` obișnuit urmat de trimitere. La finalizarea conectării asincrone, `SO_ERROR` distinge succesul de respingere.
- Primirea/trimiterea pe vectori folosește `readv` și `writev`; până la 16 `iovec` se alocă pe stivă, peste care se mută pe heap, limitat de `IOV_MAX`. `tcp_send_zc` nu are o cale zero-copy pe Darwin și este identic cu `tcp_send`.
- `tcp_recv_managed` citește indiciul de octeți din evenimentul de gata; dacă este necesar, verifică cu `FIONREAD` și un `MSG_PEEK`, apoi împrumută un bloc din piscină cu dimensiunea minimă corespunzătoare indiciului; dacă indiciul nu corespunde, se returnează blocul în piscină și se intră din nou în somn.
- Când sunt active simultan `fs` și `tcp`, `MacDriver::send_file_fd` și `SendFileDriver::send_file_raw` transferă intervale de fișiere prin `sendfile`. Kernel-ul scrie și la `EAGAIN` sau la întrerupere prin semnal numărul de octeți deja avansați, iar bucla actualizează offset-ul în consecință; o cerere de lungime zero se returnează direct, înainte de apel.

### Procesare pe loturi UDP și ECN

Necesită funcționalitatea `udp` activată.

- `MacDriver` implementează `UdpDriver`, incluzând configurare sincrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), primire/trimitere asincronă pe pachet individual și pe loturi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) și cale rapidă neblocantă (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Plafonul unui lot este de 64 de datagrame. `recvmsg_x` și `sendmsg_x` se rezolvă la prima utilizare prin `dlsym(RTLD_DEFAULT, ...)` și se cache-uiesc pe proces; dacă simbolul lipsește sau se întorc `ENOSYS`, `ENOTSUP` sau `EOPNOTSUPP`, se revine pachet cu pachet la `recvmsg` și `sendmsg`. În compilări de depanare, configurarea `HIO_MAC_UDP_NO_MSG_X` forțează calea de revenire.
- `MsghdrX` este declarat conform `struct msghdr_x` din XNU; aserțiuni la compilare fixează offsetul fiecărui câmp din `msghdr` public, precum și dimensiunea și alinierea întregii structuri, la acest tip.
- La primire, clasa de trafic per pachet se citește prin `IP_RECVTOS` sau `IPV6_RECVTCLASS`; ultimele două biți formează codul ECN. `set_tos_ecn` scrie, respectiv, în `IP_TOS` și `IPV6_TCLASS`.
- Trimiterea pe loturi pentru socket-uri conectate citește mai întâi partenerul prin `getpeername` și compară pachet cu pachet; la neconcordanță se raportează `EISCONN`, evitând ca `sendmsg_x` să ignore silențios adresa de destinație pe calea rapidă de conectare.
- `set_gro` acceptă cererea, dar nu execută agregarea; `gso_max_seg` returnează 1; `udp_send_gso` transmite fiecare segment ca datagramă independentă prin apelul pe loturi.

### Socket-uri de domeniul Unix

Necesită funcționalitatea `uds` activată.

- `MacDriver` implementează `UdsDriver` și oferă `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`.
- Căile trebuie să fie căi de sistem de fișiere nengoale: numele abstracte cu primul octet NUL sunt respinse, iar NUL-urile interne sau o care, împreună cu NUL-ul final, nu încăpează în lungimea `sun_path` generează eroare; la codificare se scrie `sun_len`, iar lungimea acoperă familia de adrese, calea și NUL-ul final.
- `uds_bind` la întâlnirea cu `EADDRINUSE` probează mai întâi calea cu un datagram test: doar intrările părăsite care sunt încă fișiere de socket și returnează `ECONNREFUSED` sunt eliminate și se reîncearcă; ascultătorii activi, fișierele obișnuite, directoarele și legăturile simbolice rămân neschimbate.

### Operații de fișiere și piscină de disc

Necesită funcționalitatea `fs` activată.

- `MacFile` oferă `raw_fd`, `AsRawFd` și `Debug`. Descriptorul se păstrează ca `Rc<OwnedFd>`; operațiile în curs de execuție dețin propriile clone, iar după anularea unui future și abandonarea mănușii, închiderea este efectuată de ultimul deținător.
- `FsPool` se pornește la cerere prin `MacDriver::fs_pool`. `submit` returnează un `FsFuture`; `submit_batch` returnează un `Vec<FsFuture<R>>` ordonat după ordinea intrărilor, toate ieșirile fiind de tip `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` și `worker_qos` sunt destinate observării.
- `FsOp` oferă `nop`, `callback`, precum și constructori nesiguri `read_at`, `write_at` care impun ca apelantul să garanteze viața descriptorului și a buferului. Dacă un future este abandonat prematur, se curcircuitează pe baza flag-ului de anulare din slotul inelului; sarcina abandonată stă parcată lângă slot și este eliberată de firul de nucleu la golirea evenimentelor de finalizare.
- Între firul de nucleu și firele de lucru există două inele SPSC de 256 de sloturi, fiecare indice ocupând o linie de cache de 128 de octeți; atât înainte ca firul de lucru să intre în somn, cât și înainte ca firul de nucleu să bată la clopot, se execută o barieră `SeqCst`, pentru a evita pierderea trezirii prin rearanjarea stocărilor și încărcărilor pe ARM64. Firele de lucru capturează panicele operațiilor și publică o finalizare cu eroare, evitând pierderea definitivă a unui slot din inel.
- `MacDriver` implementează `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` implicit, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nu are `O_DIRECT`; `direct_supported` returnează adevărat, iar la deschidere se dezactivează cache-ul de buferizare unificat al descriptorului prin `F_NOCACHE`; respingerea acestui indiciu face eșecul deschiderii. `no_cache` dezactivează cache-ul doar pe cât posibil. Citierea și scrierea obișnuite se încredințază firelor de lucru prin `pread` și `pwrite`, cu o lungime maximală de `i32::MAX` per apel; handle-urile cu `O_APPEND` folosesc `write`, deoarece XNU ar abandona semantica de adăugare la `pwrite`.
- `file_sync`: `SyncMode::Data` și `SyncMode::Barrier` folosesc `F_BARRIERFSYNC`, iar `SyncMode::Full` folosește `F_FULLFSYNC`; dacă volumul nu suportă comanda corespunzătoare, se revine la `fsync`. `fs_sync_dir` deschide directorul cu `O_DIRECTORY` și apoi execută `F_FULLFSYNC`.
- `file_alloc` rezervă până la finalul țintei cu `F_PREALLOCATE` și `F_PEOFPOSMODE`, cerând mai întâi contiguitate; la eșec, se renunță la contiguitate și se reîncearcă. `file_advise` comută pre-încărcarea secvențială prin `F_RDAHEAD`; `Advise::DontNeed` se returnează direct.

### Compilare cross pentru platforme non-macOS

Pentru ținte non-macOS, modulele de motor, rețea și fișiere nu se compilează; se exportă doar `MacError` și `From<MacError> for io::Error`, iar modulul `platform` nu există. Astfel, spațiul de lucru de nivel superior poate finaliza compilarea și verificarea multiplatformă în medii Linux, Windows etc.
