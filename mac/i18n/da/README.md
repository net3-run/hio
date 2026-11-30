[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio-kørets macOS-bagende, implementeret direkte over `kqueue`'s `kevent64`-interface, leverer topologi- og QoS-håndtering, tværtråds-opvågning, sokletilstandscache, TCP, UDP, Unix-domænesokler samt en filpool med on-demand-opstart til enkeltkernens udførelsessløjfe.

macOS har ingen `eventfd`, og asynkron indsendelse kan ikke udføres på sokler. `hio_mac` bruger en `kqueue`-beskrivelse som bærende for løkken, og indsendelse, indsamling og opvågning konvergerer i én enkelt sti; almindelige filer kan ikke drives af `kqueue` og overlades til filpoolens tråd med on-demand-opstart.

## Kerneegenskaber

- Enhedsbeskrivelse-hændelsesloop: submission, indhøstning og vækkelse deler én `kqueue`; ændringer leveres til kernen i partier på 128 med læsning af `EV_ERROR`-kvitteringer, og hændelsespartiets maks. grænse er ligeledes 128.
- Kanttriggeret tilstand: ved første adoption cache af `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`), indsendes som batch i næste `submit_wait`-runde; i steady-state udføres afsendelse og modtagelse uden yderligere registreringsændringer; hver sokkel er direkte koblet til en `Rc<SockReady>` enkeltkerne-cache, hot path er ulåsløs.
- Tværgående trådvækkelse: `MacWake` indeholder et fælles vådt flag og en registreret `EVFILT_USER`; når målløbet kører, ændres kun flaget, og først når målet er i dvale eller om kort tid falder i dvale, anvendes `NOTE_TRIGGER` for at indgå i kernen.
- Kvalitetstjenestepositionering: `MacTopo` fortolker ydeevnekern og effektivitetskern fra `hw.perflevel*`; ved positionering sættes `pthread`-kvalitetstjenesteklasse, og der tilføjes Mach-cache-affinitetshint.
- Valgfri diskpool: `FsPool` starter ved første filoperation, arbejstråden er placeret på ydelseskernerne med `QOS_CLASS_USER_INITIATED` for at undgå synkron burst-betaling af tværgående opvågningsforsinkelser; kernen og arbejstråden kommunikerer via to 128 byte-justerede enkelt-producent-enkelt-forbruger-ringe, ringslotter er begrænset til én cache-line (`FsOp` ≤ 48 byte, `SubJob` og `DoneJob` ≤ 64 byte), inaktive `OpenPath`- og `IovSet`-bokse genbruges fra poolen.
- Synkron destruktør: `MacFile` og `MacSock`'s `Drop` frigiver beskrivelsen og tilstandsregistreringen direkte via standard `file_drop` / `sock_drop` i kaldertråden, allokerer ikke opgaver og er ikke afhængig af at løkken kører.
- Ortogonale funktionsmoduler: `net`, `tcp`, `udp`, `uds` og `fs` er hver for sig gated; de tilsvarende primitive indlæses efter behov.

## Funktionsgating

| Featurenavn | Medaktivering | Nye evner |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standard tom feature | Ingen | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Ingen | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-klarhedstabel |
| `tcp` | `net` | Implementering af `TcpDriver`, `connectx`-forbindelse, vektor-sende/modtag, håndteret modtag af pakker baseret på `kevent64_s::data`-hint |
| `udp` | `net` | Implementering af `UdpDriver`, batch-sende/modtag af 64 pakker, ECN-sende/modtag, destination-validering for forbundne sockets |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomar overførsel af multiple handles via `SCM_RIGHTS`) |
| `fs` | Ingen | `MacFile`, `FsOp`, `FsPool`, komplet suite af asynkrone filer samt `FsExtDriver` og `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ingen | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ingen | `ShmDriver` og `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ingen | `ProcSpawnDriver` (hvidliste-arv i `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ingen | `TtyDriver` og `MacRawGuard` |
| `signal` | Ingen | `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`) |

Når både `fs` og `tcp` er aktiveret, implementerer `MacDriver` yderligere `SendFileDriver` og sender filintervaller ind i socket via Darwin `sendfile`.

## Filstruktur

- `src/lib.rs`: modulorganisation, funktionsgating og offentlig export på crate-roden.
- `src/error.rs`: `MacError` og konvertering til `io::Error`.
- `src/topo.rs`: `MacTopo`-topologifortolkning og kvalitetstjenestepositionering, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: fælles vådt flag og `EVFILT_USER`-vækkelse implementeret i `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` og `kevent64`-hændelsesloop.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-adresskodering og beredskabspause.
- `src/tcp.rs`: `TcpDriver`, `connectx`-forbindelse, vektorbaseret send/modtag, administreret modtagelse og `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-partibehandling og pakkevis tilbagesving.
- `src/uds.rs`: `UdsDriver`, Unix-domæne-adresskodering og genopretning af forældede stivej.
- `src/fs_pool.rs`: `FsPool`, single-producer-single-forbruger-ringe, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` og `SendFileDriver`.
- `examples/wake_cancel.rs`: demo for tværgående trådvækkelse, aux-drain, stillet submission og idle-genopretning.

## Brug og grænseflader

Følgende komplet kørbart eksempel svarer til `examples/wake_cancel.rs`:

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

### Grundlæggende driver og tværgående trådvækkelse

- `MacPlatform` implementerer `Platform`, `probe_topo` returnerer `MacTopo`, `new_driver` opretter en `Rc<MacDriver>` bundet til den aktuelle tråd samt en `MacWake` der kan overføres tværgående tråde. `MacDriver::new` er ækvivalent.
- `MacDriver` implementerer `IoDriver` og tilbyder `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` venter på fuldførelse, vækkelse eller signal; `Some(d)` begrænser ventetiden; timeouts der overstiger `i32::MAX` sekunder kanoneres.
- `MacDriver` har yderligere `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Når `net` er aktiveret, tilbydes `ready_live_cnt` og `ready_seg_cnt`; når `fs` er aktiveret, tilbydes `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer antallet af indlæg behandlet i runden. `submit_wait` dræner registrerede kilder én gang før dvale og igen efter returnering, så indlæg fra kerne-tråden behøver ikke at vente på en timer, mens indlæg fra andre tråde ankommer sammen med vækkelsen.
- `MacWake` implementerer `RemoteWake`, og `wake` kan kaldes fra vilken tråd. Når handtaget er lukket, bliver kaldet en no-op; når målløbet kører, sættes kun det fælles flag, og `EVFILT_USER` udløses kun når målet er i idle-tilstand.

### Topologiopdagelse og ur

- `MacTopo` implementerer `Topology`, læser `hw.nperflevels` samt `hw.perflevel{level}.logicalcpu` og `hw.perflevel{level}.physicalcpu`, mærker niveau nul som ydeevnekern og de øvrige som effektivitetskern; mangler træet, bruges `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu` som fallback.
- `pin_current` sætter `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` baseret på kerne-type og skriver cache-affinitetsmærker via `thread_affinity_policy`; `pin_verify` læser affinitetspolitikken tilbage, og når kernen ikke understøtter forespørgsel, bruges i stedet trådens kvalitetstjenestehint.
- `MacClock` implementerer `Clock`; både `now_ns` og `mono_now_ns` læser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Uret leveres af commpage, sampling foregår uden systemkald, og ur forbliver monoton gennem processens levetid.
- `platform`-modulen eksisterer kun i macOS-builds; `IS_NATIVE` er altid sand.

### Generelle socketer og buffere

Kræver at `net`-funktionen er aktiveret.

- `UnboundSock` kapsler en beskrivelse der endnu ikke er tildelt et loop, implementerer `AsRawFd` og `AsFd`; protokollefamilie og type kan tjekkes via `domain` og `sock_type`, og kan flyttes værbaseret mellem kerner.
- `MacSock` er en socket, der er adopteret af loopet, og tilbyder `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikke overføres tværgående tråde; ved destruktionsdrift returneres beredskabsslotet.
- `MacBufPool` tilbyder `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `MacManagedBuf` tilbyder `len`, `cap`, `is_empty`, `class` og `as_slice`, og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` implementerer `NetDriver` og leverer `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` samt standard `sock_drop`. Nye beskrivelser sættes entydigt til ikke-blokerende, `FD_CLOEXEC` og `SO_NOSIGPIPE`, og adressegenbrug, `TCP_NODELAY`, afsend-/modtagebufferstørrelser og `IPV6_V6ONLY` anvendes efter `SockCfg`.
- Adresskodering skriver til `sin_len` eller `sin6_len`; ved dekodering valideres først at længden dækker adressfamilie og tilsvarende variant, før felterne læses.

### TCP-overførsel og filsend

- Når `tcp`-funktionen er aktiveret, implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` forsøger først `connectx` og sender første pakke med SYN; afsvises kaldet af kernen, der faldes tilbage til almindelig `connect` med efterfølgende send. Ved asynkron forbindelsesfuldførelse adskilles succes fra afvisning via `SO_ERROR`.
- Vektorbaseret send/modtag bruger `readv` og `writev`; op til 16 `iovec` placeres på stakken, derover flyttes de til heap og begrænses af `IOV_MAX`. `tcp_send_zc` har ingen zero-copy-pas på Darwin og opfører sig som `tcp_send`.
- `tcp_recv_managed` læser bytehintet fra beredskabshændelsen; efterverificerer ved behov med `FIONREAD` og én `MSG_PEEK`, og låner derefter en poolblok af minimal størrelse ifølge hintet. Når hintet fejler, returneres poolblokken og der falder igen i dvale.
- Når både `fs` og `tcp` er aktiveret, bruger `MacDriver::send_file_fd` og `SendFileDriver::send_file_raw` `sendfile` til at flytte filintervaller. Kernen skriver også det fremskredne byteantal ved `EAGAIN` eller signalinterruption, hvorefter loopet fremskridter offset; nul-længdeforespørgsler returneres direkte før kaldet.

### UDP-partibehandling og ECN

Kræver at `udp`-funktionen er aktiveret.

- `MacDriver` implementerer `UdpDriver` og indeholder synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkelt-pakke- og partibaseret send/modtag (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokerende hurtigstier (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maks. 64 datagram pr. parti. `recvmsg_x` og `sendmsg_x` løsnes via `dlsym(RTLD_DEFAULT, ...)` ved første brug og caches pr. proces; når symbolet mangler eller returnerer `ENOSYS`, `ENOTSUP` eller `EOPNOTSUPP`, faldes tilbage til pakkevis `recvmsg` og `sendmsg`. I debug-build kan `HIO_MAC_UDP_NO_MSG_X` sættes for at tvinge tilbagefaldsstien.
- `MsghdrX` erklæres i henhold til XNUs `struct msghdr_x`; compile-time-assertioner fastlåser hver felt-offset i den offentlige `msghdr` samt det samlede størrelse og alignment på strukturen.
- Modtageren læser per-pakke trafikklasse via `IP_RECVTOS` eller `IPV6_RECVTCLASS`, og de to laveste bits udgør ECN-kodepunkt; `set_tos_ecn` skriver henholdsvis til `IP_TOS` og `IPV6_TCLASS`.
- Partibaseret send på tilsluttede socketer læser først modparten via `getpeername` og sammenligner pakkevis; ved uoverensstemmelse rapporteres `EISCONN` for at undgå at `sendmsg_x` stilhedt ignorerer destinationsadressen på den tilsluttede hurtigsti.
- `set_gro` accepterer forespørgslen, men udfører ikke samling; `gso_max_seg` returnerer 1; `udp_send_gso` overleverer hvert segment som uafhængigt datagram til partikaldet.

### Unix-domænesocketer

Kræver at `uds`-funktionen er aktiveret.

- `MacDriver` implementerer `UdsDriver` og tilbyder `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien skal være en ikke-tom filsystemsti: abstrakte navne med NUL som første byte afvises; interne NUL'er samt stier hvor stien plus afsluttende NUL ikke passer i `sun_path`'s længde giver også fejl. Ved kodering skrives `sun_len`, hvor længden dækker adressfamilie, sti og afsluttende NUL.
- `uds_bind` ved `EADDRINUSE` forsøger først en datagram-probe-forbindelse til stien: kun forældede indlægs der stadig er socket-filer og returnerer `ECONNREFUSED` slettes og forsøges igen; aktive lyttere, almindelige filer, kataloger og symbolske links forbliver uændrede.

### Filoperationer og diskpool

Kræver at `fs`-funktionen er aktiveret.

- `MacFile` tilbyder `raw_fd`, `AsRawFd` og `Debug`. Beskrivelsen opbevares som `Rc<OwnedFd>`; in-flight-operations holder deres egen klon, og selv efter at future er annulleret og handtaget er smidt ud, lukkes den af den sidste ejer.
- `FsPool` startes efter behov via `MacDriver::fs_pool`. `submit` returnerer `FsFuture`; `submit_batch` returnerer en input-ordnede `Vec<FsFuture<R>>` hvor alle output er `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` bruges til observabilitet.
- `FsOp` tilbyder `nop`, `callback` samt usikre konstruktører `read_at` og `write_at` der forudsætter at kaller sikrer at beskrivelse og buffer overlever. Når future smides for tidligt, kortsluttes via ringens slot-aflysningflag; forladte laster parkeres ved siden af slotet og frigives af kerne-tråden ved dræning af fuldførelses-hændelser.
- Mellem kerne- og arbejds-tråden er der to 256-slot single-producer-single-forbruger-ringe, hvor hver indeks bruger én 128-byte cache-linje; arbejds-tråden udfører en `SeqCst`-barriere før dvale og kerne-tråden før dørknald, for at undgå at ARM64-reakkuration af store/load medfører mistet vækkelse. Arbejds-tråden fanger operation-panics og udsender fejlfuldførelse for at undgå permanent tab af ringslot.
- `MacDriver` implementerer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin har ingen `O_DIRECT`; `direct_supported` returnerer sand, og ved åbning slås beskrivelsens unified-bug-cache fra med `F_NOCACHE` – afsvisning af hintet får åbning til at fejle; `no_cache` lukker bare cache best-effort. Almindelig læs/skriv udleveres henholdsvis som `pread` og `pwrite` til arbejds-tråden med maksimal længde pr. kald på `i32::MAX`; handles med `O_APPEND` skifter til `write` fordi XNU forsvinder append-semantik på `pwrite`.
- `file_sync`'s `SyncMode::Data` og `SyncMode::Barrier` bruger `F_BARRIERFSYNC`, `SyncMode::Full` bruger `F_FULLFSYNC`; når volumet ikke understøtter kommandoen, faldes tilbage til `fsync`. `fs_sync_dir` åbner katalog med `O_DIRECTORY` og udfører derefter `F_FULLFSYNC`.
- `file_alloc` forreserverer til mål-slut med `F_PREALLOCATE` og `F_PEOFPOSMODE`; kræver først sammenhæng, og fjerner sammenhæng hvis det fejler; `file_advise` bruger `F_RDAHEAD` til at slå sekventiel pre-reading til/fra, og `Advise::DontNeed` returneres direkte.

### Ikke-macOS cross-build

På ikke-macOS-mål kompileres driver-, netværks- og filmoduler ikke; der eksporteres kun `MacError` og `From<MacError> for io::Error`, og `platform`-modulen findes heller ikke. Overliggende workspace kan derfor fuldføre cross-platform-kompilation og checks i miljøer som Linux og Windows.
