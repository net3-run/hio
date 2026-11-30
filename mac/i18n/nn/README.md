[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS-backenden til hio-løypetida, implementert direkte på `kqueue`-grensesnittet `kevent64`, som gjev toppologi- og tenestekvalitetshandsaming, vekking på kryss trådar, sokkelklargjort-mellomminne, TCP, UDP, Unix-domene-sokklar og ein filpool starta etter behov, for den enkjerneutførande løypa.

macOS manglar `eventfd`, og ein kan ikkje starta asynkrone avsetjingar for sokklar. `hio_mac` bår løypa i ein `kqueue`-deskriptor; avsetjing, høst og vekking konvergerer til éin same veg; vanlege filar kan ikkje drivast av `kqueue` og vert handla over til filpooltrådar som startast etter behov.

## Kjerneeigenskapar

- Eit-beskrivar-hendingssløyfe: innsending, høgging og veking deler éin `kqueue`; endringar leverast til kjernen i partar på 128 og `EV_ERROR`-mottak lesast, med 128 som øvre grense for hendingstak.
- Kantbaset klargjort: ved første adopsjon vert `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`) oppbevart midluleg, og sendt i samansett registrering med neste runde av `submit_wait`; i stabilt driftsmønster vert det ikkje sende nokon endringar; kvart sokkel er direkte kopla til `Rc<SockReady>`-enkjernelagret, og den varme vegen er låsfri.
- Veking mellom trådar: `MacWake` held den delte vakneflagget og den registrerte `EVFILT_USER`; når målet kjører endrar det berre flagget, og først når målet søv eller er i ferd med å sovne, gals det inn i kjernen med `NOTE_TRIGGER`.
- Kvalitetstjenesteplassering: `MacTopo` parsar ytelses- og effektivitetssjauer frå `hw.perflevel*`, set `pthread`-kvalitetstjenesteklasse ved plassering, og legg til Mach-kasjering-nærheitstip.
- Valfritt diskpool: `FsPool` startast ved første filoperasjon; arbeidstråden held seg på ytringskjernene med `QOS_CLASS_USER_INITIATED`, for å unngå at synkronbranningar betaler vekkingsskvend på kryss klyngjer; kjernen og arbeidstråden kommunikarer via to enkeltprodusent-enkeltkonsument-ringar med 128 bytes jamstillingsjustert; ringslot er avgrensa til éin kasselinje (`FsOp` ≤ 48 bytes, `SubJob` og `DoneJob` ≤ 64 bytes), og ledige `OpenPath`- og `IovSet`-boksar vert sende tilbake til poolen til gjenbruk.
- Synkron dekonstruksjon: `Drop` for `MacFile` og `MacSock` frigjer deskriptorane og klargjortregistreringane direkte via standard `file_drop` / `sock_drop` i kallande tråd, utan å tildele oppgåver, og utan å vere avhengig av at løypa kjör.
- Ortogonale eigskapssnip: `net`, `tcp`, `udp`, `uds`, `fs` er kvar for seg portkontrollerte, med tilhørande primarar som trekkjast inn ved behov.

## Eigskapsporskontroll

| Eigenskapsnamn | Medaktivering | Nye funksjonar                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standardtom eigenskap | Ingen | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | Ingen   | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、sokkelrøydskapstabell                        |
| `tcp`      | `net`    | `TcpDriver`-implementasjon、`connectx`-tilkopling、vektorsending og -mottaking、forvalta pakkmottak styrt av `kevent64_s::data`  |
| `udp`      | `net`    | `UdpDriver`-implementasjon、64-pakksending og -mottaking、ECN-sending og -mottaking、destinasjonsvalidering for tilkopla sokkel  |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` atomar overføring av fleire handteringar）          |
| `fs`       | Ingen   | `MacFile`、`FsOp`、`FsPool`、fullt sett asynkrone filoperasjonar med `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）  |
| `watch`    | Ingen   | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/røyr）og `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Ingen   | `ShmDriver` og `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Ingen   | `ProcSpawnDriver`（`posix_spawnp` hvitelistarving、`Suspend`/`Resume`/`Kill`）                        |
| `tty`      | Ingen   | `TtyDriver` og `MacRawGuard`                                                                           |
| `signal`   | Ingen   | `SignalDriver` og `MacSignal`（`EVFILT_SIGNAL`）                                                       |

Når både `fs` og `tcp` er aktiverte, implementerer `MacDriver` i tillegg `SendFileDriver`, som bruker Darwin `sendfile` til å sende filintervall til sokkelen.

## Filsamansetjing

- `src/lib.rs`: modulorganisering, eigskapsporskontroll og offentleg eksport frå crate-roten.
- `src/error.rs`: `MacError` og konvertering til `io::Error`.
- `src/topo.rs`: `MacTopo` toppologiparset og kvalitetstjenesteplassering, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delede vakneflagg og `EVFILT_USER`-veking, implementert som `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` og `kevent64`-hendingssløyfe.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sokkeladressekoding og klarheitsvent.
- `src/tcp.rs`: `TcpDriver`, `connectx`-forbinding, vektorsend og -mottak, administrert mottak og `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-partar og pakkevise tilbakefall.
- `src/uds.rs`: `UdsDriver`, Unix-domeneadressekoding og rydding av gamle stiar.
- `src/fs_pool.rs`: `FsPool`, ringbuffrar med éin produserande og éin forbrukande, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` og `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrasjon av veking mellom trådar, aux-drening, midlertidig innsending og inaktiv gjenvinning.

## Bruk og grensesnitt

Følgjande fullstendig køyrbart døme samsvarar med `examples/wake_cancel.rs`:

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

### Grunndriver og veking mellom trådar

- `MacPlatform` implementerer `Platform`, `probe_topo` returnerer `MacTopo`, `new_driver` skaper ein `Rc<MacDriver>` bunden til gjeldande tråd og ein `MacWake` som kan halast mellom trådar. `MacDriver::new` er ekvivalent og tilgjengeleg.
- `MacDriver` implementerer `IoDriver` og gjev `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` ventar til fullføring, veking eller signal, `Some(d)` avgrensar ventetida; tidamar over `i32::MAX` sekund blir avkorta.
- `MacDriver` har dessutan `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Med `net` aktivert gjev han `ready_live_cnt` og `ready_seg_cnt`; med `fs` aktivert gjev han `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer talet på handteknande innfør i runda. `submit_wait` drener registrerte kjelder éin gong før innsøvn og éin gong ved returnering, slik at innfør frå kjernen ikkje treng å vente på tidar, medan innfør frå andre trådar kjem saman med vekinga.
- `MacWake` implementerer `RemoteWake`, `wake` kan kallast i valfri tråd. Etter at handtak er lukka, blir kallet ein tomoperasjon; når målsløyfa er i drift set han berre det delte flagget, og først når målet er inaktiv triggar han `EVFILT_USER`.

### Toppologideteleksjon og klokke

- `MacTopo` implementerer `Topology`, les `hw.nperflevels` og `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, og merkjer nivå null som ytelsessjau, dei øvriga som effektivitetssjauer; når treet er mangelande, faller han tilbake til `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` set `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` basert på sjauetype, og skriv kasjering-nærheitsmerke med `thread_affinity_policy`; `pin_verify` les tilbake nærheitsstrategi, og når kjernen ikkje støttar spyrjing, brukar han kvalitetstjenestetip for gjeldande tråd.
- `MacClock` implementerer `Clock`, og både `now_ns` og `mono_now_ns` les `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Klokka blir gjeven av commpage, sampling går ikkje inn i systemkall, og han held seg monotone over heile prosessliveduren.
- `platform`-modulen finst berre i macOS-kompile, `IS_NATIVE` er alltid sann.

### Generelle sokklar og buffar

Krev at `net`-eigskapen er aktivert.

- `UnboundSock` innkapslar ein beskrivar som enno ikkje er tilordna ein sløyfe, implementerer `AsRawFd` og `AsFd`, og ein kan sjå protokollfamilie og type med `domain` og `sock_type`, og flytte han mellom kjerner som verdi.
- `MacSock` er ein sokkel som er adoptert av sløyfa, og gjev `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikkje halast mellom trådar, og ved destruksjon vert klarheitsblokken sende tilbake.
- `MacBufPool` gjev `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `MacManagedBuf` gjev `len`, `cap`, `is_empty`, `class`, `as_slice`, og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` implementerer `NetDriver`, og gjev `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og standard `sock_drop`. Nye deskriptorar vert samstundes sett til ikkje-blokkerande, `FD_CLOEXEC` og `SO_NOSIGPIPE`, og `SockCfg` vert brukt til å gjere gjeldande adressegjenbruk, `TCP_NODELAY`, mottaks- og sendebuffert og `IPV6_V6ONLY`.
- Adresskoding skriv til `sin_len` eller `sin6_len`; ved dekoding validerar ein først at lengda dekkjer adressefamilie og tilsvarande variant, og les deretter felt.

### TCP-overføring og filsending

- Med `tcp`-eigskapen aktivert, implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` prøver fyrst `connectx` og sender den fyrste pakken saman med SYN; når kjernen nektar kallet, faller han tilbake til vanleg `connect` med sending. Etter asynkron forbinding vert suksess og avslag skildra med `SO_ERROR`.
- Vektorsend og -mottak brukar `readv` og `writev`; opp til 16 `iovec` setast på staden, og over det flyttast dei til høgen og er avgrensa av `IOV_MAX`. `tcp_send_zc` har ingen null-kopiering-veg i Darwin, og oppfører seg som `tcp_send`.
- `tcp_recv_managed` les byte-tysinga som kjem med klarheitshendelsen, og ved behov kontrollerer med `FIONREAD` og éin `MSG_PEEK`, før han låner det minste poolblokket som passar; når tysinga misstreff, gjev han tilbake poolblokket og søv igjen.
- Når både `fs` og `tcp` er aktiverte, brukar `MacDriver::send_file_fd` og `SendFileDriver::send_file_raw` `sendfile` til å flytte filintervall. Kjernen skriv ut talet på framskride byte òg ved `EAGAIN` eller signalavbrot, og sløyfa påbyggjer offset på det; null-lengde-forespurningar returnerer direkte før kallet.

### UDP-partar og ECN

Krev at `udp`-eigskapen er aktivert.

- `MacDriver` implementerer `UdpDriver`, med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkrone einpaks- og partsending (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikkje-blokerande snarvegar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Partsgrensa er 64 datagram. `recvmsg_x` og `sendmsg_x` blir resolvert med `dlsym(RTLD_DEFAULT, ...)` ved fyrste bruk og kassert pr prosess; når symbolet manglar eller returnerer `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, faller ein tilbake til pakkevis `recvmsg` og `sendmsg`. Ved å setje `HIO_MAC_UDP_NO_MSG_X` i debug-bygg kan ein tvinge tilbakefallvegen.
- `MsghdrX` er deklarert i samsvar med XNU si `struct msghdr_x`, med kompileringsperiodiske påstandar som fester kvart feltaoffset og heilheitsstorleik og justering av det offentlege `msghdr` til strukturen.
- Mottaksida les pakketransportklasse med `IP_RECVTOS` eller `IPV6_RECVTCLASS`, og tek dei to nedste bitane som ECN-kodepunkt; `set_tos_ecn` skriv til `IP_TOS` og `IPV6_TCLASS` henholdsvis.
- Partsending for bundne sokklar les fyrst motparten med `getpeername` og samanliknar pakke for pakke; ved uoverstemming rapporter `EISCONN` for å unngå at `sendmsg_x` stillstillande ignorerer destinasjonsadressa på bundings-snarvegen.
- `set_gro` tek i mot førespurdinga, men utfører ikkje samanslåing; `gso_max_seg` returnerer 1; `udp_send_gso` leverer kvar segment som eige datagram til partskallet.

### Unix-domene-sokklar

Krev at `uds`-eigskapen er aktivert.

- `MacDriver` implementerer `UdsDriver` og gjev `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien må vere ei ikkje-tom filsystemsti: abstrakte namn med NUL som fyrste byte blir avviste, interne NUL og stiar som saman med avsluttande NUL ikkje passar i `sun_path`-lengda gjev òg feil; ved koding skrivast `sun_len`, der lengda dekkjer adressefamilie, sti og avsluttande NUL.
- `uds_bind` prøver ved `EADDRINUSE` fyrst å forbinde stia med datagram-probe: berre gamle innfør som framleis er sokkelfil og som returnerer `ECONNREFUSED` blir sletta og prøvd på ny; aktive lyttarar, vanlege filar, katalogar og symbolsle lenkjer står att.

### Filoperasjonar og diskpool

Krev at `fs`-eigskapen er aktivert.

- `MacFile` gjev `raw_fd`, `AsRawFd` og `Debug`. Beskrivarar vert haldne som `Rc<OwnedFd>`, og pågåande operasjonar held eigne kopiar; etter at ein future er annullert og handtak kasta, vert han lukka av den siste innehavaren.
- `FsPool` startast ved behov via `MacDriver::fs_pool`. `submit` returnerer `FsFuture`, `submit_batch` returnerer ei `Vec<FsFuture<R>>` i inngangsrekkefølge, med utdata i form av `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` er til obs.
- `FsOp` gjev `nop`, `callback`, og uskikke konstruktørar `read_at` og `write_at` som krev at kallar sikrar at beskrivar og buffer held seg i live. Når ein future vert kasta tidleg, kortsluttar han på annulleringsflagget i ringblokka, og forlaten laste blir parka ved blokka og friger av kjernen når fullføringshendings drenerast.
- Mellom kjernen og arbeidstråda er det to ringbuffrar på 256 blokkar med éin produserande og éin forbrukande, kvar index opptek ein 128-byte kasjeringslinje; både arbeidstråda før innsøvn og kjernen før doorbell-kall utfører `SeqCst`-gjerde for å unngå at ARM64-omordning av skriving og lesing får veking til å gå glipp. Arbedstråda fangar panik i operasjonar og gjev ut feilfull fullføring, for å unngå at ringblokkar blir tapt permanent.
- `MacDriver` implementerer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin har ingen `O_DIRECT`; `direct_supported` returnerer sann, og ved opning stengjer `F_NOCACHE` den samla bufferkassja for beskrivaren – avslag på tysinga gjer at opning feilslagg; `no_cache` forsøk berre å stenge kassja. Vanlege lesing og skriving handast over til arbeidstråda med høvevis `pread` og `pwrite`, med lengd per operasjon ikkje over `i32::MAX`; handtak med `O_APPEND` brukar `write` i staden, sidan XNU forkastar tilleggsemantikk på `pwrite`.
- For `file_sync` brukar `SyncMode::Data` og `SyncMode::Barrier` `F_BARRIERFSYNC`, medan `SyncMode::Full` brukar `F_FULLFSYNC`; når volumet ikkje støttar komandoen, faller ein tilbake til `fsync`. `fs_sync_dir` opnar katalogen med `O_DIRECTORY` og utfører deretter `F_FULLFSYNC`.
- `file_alloc` reserverer til sluttet med `F_PREALLOCATE` og `F_PEOFPOSMODE`, krev fyrst samanheng og fjernar det ved feil før nytt forsøk; `file_advise` slår på sekvensiell førelæs med `F_RDAHEAD`, og `Advise::DontNeed` returnerer direkte.

### Korskompilering utanfor macOS

For ikkje-macOS-mål vert ikkje driver-, nett- og filmodular kompile, berre `MacError` og `From<MacError> for io::Error` blir eksportert, og `platform`-modulen finst ikkje. Overordna workspace kan difor fullføre plattformtverrgåande kompiler og sjekk i miljø som Linux og Windows.
