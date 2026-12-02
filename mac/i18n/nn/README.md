# hio_mac

hio-kjørnetid for macOS, implementert direkte over `kevent64`-grensesnittet i `kqueue`, som tilgjøer éinkjern-kjøreløkka topologi- og kvalitetstjenesteforvaltning, vekking over trådar, kopiarlagring for sokkelklarheit, TCP, UDP, Unix-domene-sokklar og ein filpool som startar etter behov.

macOS har ikkje `eventfd`, og asynkron innsending til sokklar er ikkje mogleg. `hio_mac` brukar éin `kqueue`-deskriptor for kjøreløkka; innsending, innsamling og vekking er samla i éin veg; vanlege filar kan ikkje drivast av `kqueue` og vert overlate til filpool-trådar som startar etter behov.

## Kjerneeigenskapar

- Eit-beskrivar-hendingssløyfe: innsending, høgging og veking deler éin `kqueue`; endringar leverast til kjernen i partar på 128 og `EV_ERROR`-mottak lesast, med 128 som øvre grense for hendingstak.
- Kantutløyst klarheit: ved fyrste adopsjon vert `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`) midlertidig lagde, sende samla ved registrerering i neste runde av `submit_wait`; i jamnstand vekt og mottak vert det ikkje lenger sendt endringar; handle-pakkering deler motor si `hio_reactor::Sock`, direkte kopla til `Rc<SockReady>`-éinkjern-kopiarlagring, utan lås i varm veg. Etter vellykka innsending vert `set_registered(true)` skrive direkte etter det forbrukte prefikset, ikkje lenger vert `udata` dekodert eller slått opp i tabell; merke-kostnaden for par-filteret er uavhengig av endringslengda; det forbrukte prefikset vert framdrifta med `change_head`-peikaren, ikkje lenger flyttast auka. Når prefikset er avkorta midt i eit par, held paret seg open og berre det forbrukte talet vert trekt frå; fritaking av ein sokkel slår berre gravstein på endringane sine og fjernar dei tilsvarende opene punkta; auka vert komprimert i eitt ved neste innsending, ikkje lenger omordna dei øvrigaste indeksa for kvar sokkel.
- Partisjonert utsett fritaking: når kjøreløkka som lånar deskriptoren vert stengt, vert fritakingspunkt grupperte og stilde i kø etter kva kjøreløkk dei høyrer til; kvar runde tek berre grupperinga for denne kjøreløkka, forventa fritakingspunkt frå andre kjøreløkkar vert ikkje skanna, og grupperingar frå forværene kjøreløkkar vert samla frigjorte av denne tråden før kjernen er ferdig.
- Sjølvlaging av baseside og justering: samla bufferen for `getattrlistbulk` vert rund opp til `hio_buf::page_byte()`, voluminfo fell tilbake til basesida når `statfs` ikkje rapporterar blokkstorleik; `F_PREALLOCATE`-intervalla vert rund yttre til `hio_buf::io_align()` (baseside på minst 4 KiB), og 4 KiB blir ikkje lenger teke som sidestorleik for Apple Silicon.
- Veking mellom trådar: `MacWake` held den delte vakneflagget og den registrerte `EVFILT_USER`; når målet kjører endrar det berre flagget, og først når målet søv eller er i ferd med å sovne, gals det inn i kjernen med `NOTE_TRIGGER`.
- Plassering av kvalitetsteneste: `MacTopo` tolkar ytningskjerner og effektivitetskjerner frå `hw.perflevel*`, set `pthread`-kvalitetstenesteklassen ved plassering og legg til Mach-kopiarlagring-tilknytingstips; hendingar-løkk tek `QOS_CLASS_USER_INTERACTIVE`, blokkerande arbeidstrådar kan via `background_worker_init` få `QOS_CLASS_UTILITY`, og når kjernen slår av vert berre arva klassen bevart; worker-klassen for disken-poolen vert sjølvoppdaga av `hio_fsblock`.
- Valfrí disken-pool: `hio_fsblock::FsPool` startar ved fyrste filoperasjon, arbeidstrådene held seg på ytningskjerner med `QOS_CLASS_USER_INITIATED` for å unngå at synkroniserte utbrot betaler vekkingssening over kluster; kjernen og arbeidstrådene kommunikarer via to 128-byte-justerte ringar med éin produksjon og éin konsument, ringslottet er avgrensa til éin kopiarlagringlinje (`FsOp` ≤ 48 byte, `SubJob` og `DoneJob` ≤ 64 byte), ledige `OpenPath`- og `IovSet`-bokser vert sende tilbake til poolen for gjennbruk.
- Synkron dekonstruksjon: `Drop` for `MacFile` og `MacSock` frigjer deskriptorane og klargjortregistreringane direkte via standard `file_drop` / `sock_drop` i kallande tråd, utan å tildele oppgåver, og utan å vere avhengig av at løypa kjör.
- Ortogonale eigskapssnip: `net`, `tcp`, `udp`, `uds`, `fs` er kvar for seg portkontrollerte, med tilhørande primarar som trekkjast inn ved behov.

## Eigskapsporskontroll

| Eigenskapsnamn | Medaktivering | Nye funksjonar                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standard tom eigenskap | Ingen       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Ingen       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` delte klarheitstabell                    |
| `tcp`      | `net`    | `TcpDriver`-implementasjon、`connectx`-tilkopling、vektorsending og -mottaking、forvalta pakkmottak styrt av `kevent64_s::data`  |
| `udp`      | `net`    | `UdpDriver`-implementasjon、64-pakksending og -mottaking、ECN-sending og -mottaking、destinasjonsvalidering for tilkopla sokkel  |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` atomar overføring av fleire handteringar）          |
| `fs`       | Ingen       | `MacFile`, `FsOp`/`FsPool` frå `hio_fsblock`, heile settet av asynkrone filar med `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Ingen   | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/røyr）og `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Ingen   | `ShmDriver` og `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Ingen   | `ProcSpawnDriver`（`posix_spawnp` hvitelistarving、`Suspend`/`Resume`/`Kill`）                        |
| `tty`      | Ingen   | `TtyDriver` og `MacRawGuard`                                                                           |
| `signal`   | Ingen   | `SignalDriver` og `MacSignal`（`EVFILT_SIGNAL`）                                                       |

Når både `fs` og `tcp` er aktiverte, implementerer `MacDriver` i tillegg `SendFileDriver`, som bruker Darwin `sendfile` til å sende filintervall til sokkelen.

## Filsamansetjing

- `src/lib.rs`: modulorganisering, eigskapsporskontroll og offentleg eksport frå crate-roten.
- `src/tune.rs`: platform-uhengande rein utleiing: kvalitetstenesteklass-mapping, ventetidsavgrensing rund til skalasteg, `io_align`-intervall-runding og oppdagingstilbakefall, kan enkeltestastast på ikkje-Darwin vertshytte.
- `src/topo.rs`: `MacTopo` topolitolkning og kvalitetstenesteplassering, baseside og låg straumoppdaging, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delede vakneflagg og `EVFILT_USER`-veking, implementert som `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` og `kevent64`-hendingsløkk, delte klarheitsstatus `ReactorInner`; midlertidig lagringsliste brukar `change_head`-peikar og gravstein-merke for å fjerne sokkelvis flytting, hjelpe-utløyting registrerer ved å gjennbruke `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver`-implementasjon for katalog, prosessslut og rå deskriptor-lysing; slottstabell gjennbrukar `hio_slab::GenSlab`, lysingstoken held høgste watch-merket.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-implementasjonar, samt `NetDriver` / `NetStdDriver` vidarsending til delte motor.
- `src/tcp.rs`: `TcpDriver`-vidarsending, `connectx`-tilkopling, `sendfile` og `StreamVecHost` `writev`-sprett sending.
- `src/udp.rs`: `UdpDriver`-vidarsending og `UdpBatchHost` `recvmsg_x`/`sendmsg_x` samla handtering og pakkevis tilbakefall.
- `src/uds.rs`: `UdsDriver`-vidarsending; Unix-domeneadresse, binding og innsamling av utgåande stiar vert tilgjengelege frå delte motor og `hio_posix::uds`.
- `src/fs.rs`: ugjennsiktig `MacFile`-handle, `FsBlockHost`-festing, `FsDriver` og `SendFileDriver`-vidarsending; `file_alloc` rund intervall til `io_align` før overføring til disken-poolen, disken-pool og generelle filoperasjonar kjem frå `hio_fsblock`, POSIX-filhjelp kjem frå `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk`-samla skrading og voluminfo-lesing; samla buffer rund opp til baseside.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` monteringstabell-snapskot og samanslåing av endringar (gjennbrukar `hio_trait::diff_mount_li`, endringar i rest- og total kapasitet tel ikkje som gjenmontering); handle-slott gjennbrukar `hio_slab::GenSlab`, når volumblokkstorleik manglar fell det tilbake til `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demonstrasjon av veking mellom trådar, aux-drening, midlertidig innsending og inaktiv gjenvinning.

## Bruk og grensesnitt

Følgjande fullstendig køyrbart døme samsvarar med `examples/wake_cancel.rs`:

```rust
//! Vekking over trådar, hjelpe-utløyting og midlertidig innsending på éin macOS-hendingsløkk.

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

  /// Tid senderen får køyre.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Mellomrom mellom to vekkingar frå senderen.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort ventingstekiste for å avslutte demonstrasjonen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Talet på element produseren legg inn ved kvar vekking.
  const ITEM_CNT: usize = 3;

  /// Hjelpeskilte løkka drenerer før og etter kvart vent.
  struct DrainHook {
    /// Talet på element produseren har lagt inn men løkka ikkje har frigjort.
    pending: Arc<AtomicUsize>,
    /// Talet på element denne hoka frigjer i løkka sin levetid.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Køyr demonstrasjonen.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan ikkje feste trådid; ved plassering ber om vald kjerne sin kvalitetstenesteklasse,
    // og legg til Mach-kopiarlagring-tilknytingstips ved sida.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Løkka held berre svake referansar; skiljet styrer si eiga levetid.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Vanlege OS-trådar held ikkje løkka og stig berre vekkingstellet,
    // og legg arbeid inn i hjelpe-utløytinga.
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
    // Vekking som kjem til før løkka nullstiller til ledig, gjer berre at neste runde
    // blir ein ikkje-blokkerande skrading utan kjernehendingar; senderen vekkar difor kontinuerleg inntil éin vekking i verke er innhenta.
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

    // I basesamansetning vert det ikkje lagre noko kjerneendringar midlertidig, difor leverer tømji ingenting.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Avgrensa venting gir attende ved tidsvisar-utgang sjølv om ikkje fullført.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Ledig-gjenvinning frigjer buffer som drenera utbrot har attlat.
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

- `MacPlatform` implementerer `Platform`, `probe_topo` gir attende `MacTopo`, `new_driver` skaper éin `Rc<MacDriver>` festa til gjeldande tråd og éin `MacWake` som kan sendast over trådar, og set gjeldande tråd til `QOS_CLASS_USER_INTERACTIVE` så godt det lèt seg. `MacDriver::new` er ekvivalent brukbar; `new_with_tick` tek venteskalasteg direkte.
- `MacDriver` implementerer `IoDriver` og gjev `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` ventar til fullføring, vekking eller signal; `Some(d)` avgrensar vetid; ved installert skalasteg vert ikkje-null veting rund opp til skalastegget, utan skalasteg eller null veting held den opphavlege tida, og timeout over `i32::MAX` sekund vert korta.
- `MacDriver` har også `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Med `net`-eigenskap gjev den `ready_live_cnt` og `ready_seg_cnt`; med `fs`-eigenskap gjev den `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer talet på handteknande innfør i runda. `submit_wait` drener registrerte kjelder éin gong før innsøvn og éin gong ved returnering, slik at innfør frå kjernen ikkje treng å vente på tidar, medan innfør frå andre trådar kjem saman med vekinga.
- `MacWake` implementerer `RemoteWake`, `wake` kan kallast i valfri tråd. Etter at handtak er lukka, blir kallet ein tomoperasjon; når målsløyfa er i drift set han berre det delte flagget, og først når målet er inaktiv triggar han `EVFILT_USER`.

### Toppologideteleksjon og klokke

- `MacTopo` implementerer `Topology`, les `hw.nperflevels` og `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, og merkjer nivå null som ytelsessjau, dei øvriga som effektivitetssjauer; når treet er mangelande, faller han tilbake til `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` set `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` basert på sjauetype, og skriv kasjering-nærheitsmerke med `thread_affinity_policy`; `pin_verify` les tilbake nærheitsstrategi, og når kjernen ikkje støttar spyrjing, brukar han kvalitetstjenestetip for gjeldande tråd.
- `probe_page_byte` les `hw.pagesize` først, fell tilbake til `hio_buf::page_byte()` ved mislukk og 4 KiB som sist utveg; `probe_low_power` les berre `HIO_LOW_POWER`, manglar eller er `0` gjev `false`, og oppdagingsmislykkar slår ikkje på brumming.
- `profile_env` set baseside, låg straum og standardinnstillingar i éin `ProfileEnv`; macOS har ikkje NUMA eller cgroup, begge heldst stengde.
- `background_worker_init` kan sendast direkte til `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` set gjeldande tråd til interaktiv klasse med same primittel ved oppretting. Begge brukar `pthread_set_qos_class_np` for gjeldande tråd, mislukk held berre arva klassen.
- `MacClock` implementerer `Clock`, og både `now_ns` og `mono_now_ns` les `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Klokka blir gjeven av commpage, sampling går ikkje inn i systemkall, og han held seg monotone over heile prosessliveduren.
- `platform`-modulen finst berre i macOS-kompile, `IS_NATIVE` er alltid sann.

### Hardware-sjøltilpassande nivå

- Sidestorleik følgjer `hw.pagesize`, `io_align` tek `max(4 KiB, page_byte)`; Apple Silicon si 16 KiB-side avgrensar difor både direkte I/O-buffer og forutlagnsintervall.
- Hendingsløkk held kallar sin nøyakte venting som standard; ved ikkje-null skalasteg frå `new_with_tick` vert avgrensa timeout rund opp til skalastegget, null timeout gjer berre éin ikkje-blokkerande skrading.
- P/E-kjerner skiljest frå `hw.perflevel*`; ved manglande vert alt tatt som ytningskjerner; hendingsløkk tek interaktiv klasse, blokkerande trådar kan montere verktøysklasse, setjing kan feilast trygt under køyring, og trådar med allereide festa kjerne held sin klasse.
- Låg straum vert kring av startaren via `HIO_LOW_POWER` (ikkje tom og ikkje `0` slår på); ved aktivert vert kjørnetida tvinga til `Interrupt` og NAPI slått av, macOS-bakenden gjeng ikkje sjølv om batteritilstand.

### Generelle sokklar og buffar

Krev at `net`-eigskapen er aktivert.

- `UnboundSock` innkapslar ein beskrivar som enno ikkje er tilordna ein sløyfe, implementerer `AsRawFd` og `AsFd`, og ein kan sjå protokollfamilie og type med `domain` og `sock_type`, og flytte han mellom kjerner som verdi.
- `MacSock` er ein sokkel som er adoptert av sløyfa, og gjev `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikkje halast mellom trådar, og ved destruksjon vert klarheitsblokken sende tilbake.
- `MacBufPool` og `MacManagedBuf` er typetalias for høvesvis `hio_buf::ManagedBufPool` og `ManagedBuf`, og deler same implementasjon som andre bakendar. Poolen gjev `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; buffer gjev `len`, `cap`, `is_empty`, `class`, `as_slice`, og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` implementerer `NetDriver`, og gjev `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og standard `sock_drop`. Nye deskriptorar vert samstundes sett til ikkje-blokkerande, `FD_CLOEXEC` og `SO_NOSIGPIPE`, og `SockCfg` vert brukt til å gjere gjeldande adressegjenbruk, `TCP_NODELAY`, mottaks- og sendebuffert og `IPV6_V6ONLY`.
- Adresskoding skriv til `sin_len` eller `sin6_len`; ved dekoding validerar ein først at lengda dekkjer adressefamilie og tilsvarande variant, og les deretter felt.

### TCP-overføring og filsending

- Med `tcp`-eigskapen aktivert, implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` prøver fyrst `connectx` og sender den fyrste pakken saman med SYN; når kjernen nektar kallet, faller han tilbake til vanleg `connect` med sending. Etter asynkron forbinding vert suksess og avslag skildra med `SO_ERROR`.
- Vektorsend og -mottak brukar `readv` og `writev`; opp til 16 `iovec` setast på staden, og over det flyttast dei til høgen og er avgrensa av `IOV_MAX`. `tcp_send_zc` har ingen null-kopiering-veg i Darwin, og oppfører seg som `tcp_send`.
- `tcp_recv_managed` les byte-tysinga som kjem med klarheitshendelsen, og ved behov kontrollerer med `FIONREAD` og éin `MSG_PEEK`, før han låner det minste poolblokket som passar; når tysinga misstreff, gjev han tilbake poolblokket og søv igjen.
- Når både `fs` og `tcp` er slått på, brukar `MacDriver::send_file_fd` og `SendFileDriver::send_file_raw` `sendfile` for å flytte filintervall. Kjernen skriv ut forskotvis forlengde ved `EAGAIN` eller signalavbrot, løkka forlengjer difor posisjonen; null-lengde førespurnad gir null før kalling, og ikkje-stream-sokklar gjev `InvalidInput`.

### UDP-partar og ECN

Krev at `udp`-eigskapen er aktivert.

- `MacDriver` implementerer `UdpDriver`, med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkrone einpaks- og partsending (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikkje-blokerande snarvegar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Einsemd maksimum er 64 datagram. `recvmsg_x` og `sendmsg_x` vert tolkte ved fyrste bruk via `dlsym(RTLD_DEFAULT, ...)` og kopiarlagre per prosess; ved manglande symbol eller `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` fell ein tilbake pakkevis til `recvmsg` og `sendmsg`. I debug-samansetjing slår `HIO_MAC_UDP_NO_MSG_X` tila pakkervis tilbakefall, variablen vert lese eitt gong per prosess.
- `udp_send_connected` og `try_send_connected` sløyter mottakaradresse på festa sokklar for å unngå at XNU avvísar eksplicit adresse med `EISCONN`.
- `MsghdrX` er deklarert i samsvar med XNU si `struct msghdr_x`, med kompileringsperiodiske påstandar som fester kvart feltaoffset og heilheitsstorleik og justering av det offentlege `msghdr` til strukturen.
- Mottaksida les pakketransportklasse med `IP_RECVTOS` eller `IPV6_RECVTCLASS`, og tek dei to nedste bitane som ECN-kodepunkt; `set_tos_ecn` skriv til `IP_TOS` og `IPV6_TCLASS` henholdsvis.
- Partsending for bundne sokklar les fyrst motparten med `getpeername` og samanliknar pakke for pakke; ved uoverstemming rapporter `EISCONN` for å unngå at `sendmsg_x` stillstillande ignorerer destinasjonsadressa på bundings-snarvegen.
- `set_gro` tek i mot førespurdinga, men utfører ikkje samanslåing; `gso_max_seg` returnerer 1; `udp_send_gso` leverer kvar segment som eige datagram til partskallet.

### Unix-domene-sokklar

Krev at `uds`-eigskapen er aktivert.

- `MacDriver` implementerer `UdsDriver` og gjev `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien må vere ei ikkje-tom filsystemsti: abstrakte namn med NUL som fyrste byte blir avviste, interne NUL og stiar som saman med avsluttande NUL ikkje passar i `sun_path`-lengda gjev òg feil; ved koding skrivast `sun_len`, der lengda dekkjer adressefamilie, sti og avsluttande NUL.
- `uds_bind` prøver ved `EADDRINUSE` fyrst å forbinde stia med datagram-probe: berre gamle innfør som framleis er sokkelfil og som returnerer `ECONNREFUSED` blir sletta og prøvd på ny; aktive lyttarar, vanlege filar, katalogar og symbolsle lenkjer står att.

### Utsett fritaking av lysingshandlar

- Handler for kataloglysing og monteringlysing som dekonstruerast medan løkkstatus er låna, vert stilde i trådlokal utsett kø og stengde i neste `submit_wait`; deskriptoren held seg open til `EV_DELETE` er fullført, for å unngå at ei ny lysing på same deskriptorteken vert fjerna i staden.
- Når sokkelfritakingskøa er tom, slepp ein nedgradering av svake referansar og eigersamanlikning, og ledige rundar betalar ikkje lengre for denne kostnaden.

### Filoperasjonar og diskpool

Krev at `fs`-eigskapen er aktivert.

- `MacFile` gjev `raw_fd`, `AsRawFd` og `Debug`. Beskrivarar vert haldne som `Rc<OwnedFd>`, og pågåande operasjonar held eigne kopiar; etter at ein future er annullert og handtak kasta, vert han lukka av den siste innehavaren.
- `hio_fsblock::FsPool` vert starta etter behov via `MacDriver::fs_pool`. `submit` gir `FsFuture`, `submit_batch` gir `Vec<FsFuture<R>>` i inngangsrekkefølgje, med utgang `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` er til overvaking.
- `FsOp` gjev `nop`, `callback`, og uskikke konstruktørar `read_at` og `write_at` som krev at kallar sikrar at beskrivar og buffer held seg i live. Når ein future vert kasta tidleg, kortsluttar han på annulleringsflagget i ringblokka, og forlaten laste blir parka ved blokka og friger av kjernen når fullføringshendings drenerast.
- Mellom kjernen og arbeidstråda er det to ringbuffrar på 256 blokkar med éin produserande og éin forbrukande, kvar index opptek ein 128-byte kasjeringslinje; både arbeidstråda før innsøvn og kjernen før doorbell-kall utfører `SeqCst`-gjerde for å unngå at ARM64-omordning av skriving og lesing får veking til å gå glipp. Arbedstråda fangar panik i operasjonar og gjev ut feilfull fullføring, for å unngå at ringblokkar blir tapt permanent.
- `MacDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin har ikkje `O_DIRECT`, `Cap::direct_io` er sann, ved opning vert `F_NOCACHE` brukt for å slå av den samla bufferen for deskriptoren, å avvisse hintet gjev opningsfeil; `no_cache` slår berre av bufferen besteforenken. Vanlege lesing og skriving vert overlate til arbeidstrådene via høvesvis `pread` og `pwrite`, lengd per kalling ikkje over `i32::MAX`; handlar med `O_APPEND` brukar `write` i staden, sidan XNU kastar append-semantikk på `pwrite`.
- For `file_sync` brukar `SyncMode::Data` og `SyncMode::Barrier` `F_BARRIERFSYNC`, medan `SyncMode::Full` brukar `F_FULLFSYNC`; når volumet ikkje støttar komandoen, faller ein tilbake til `fsync`. `fs_sync_dir` opnar katalogen med `O_DIRECTORY` og utfører deretter `F_FULLFSYNC`.
- `file_alloc` rund først `[off, off + len)` yttre til `io_align`, reserverer deretter til målte med `F_PREALLOCATE` og `F_PEOFPOSMODE`, ber om samanheng først, fjernar samanheng ved mislukk og prøv nytt; ved runding over `i64::MAX` held det opphavlege intervallet for reiskapsprøving, opphavleg utover-gåande førespurnad gjev ugyldig inndata utan omløp.
- Deskriptor opna med `F_NOCACHE` går ikkje via samla buffer, lese/skrive-buffer og filintervall bør liggje på `io_align`-grenser; buffer-sida garanterst av `hio_buf::AlignedBuf`, `file_advise` brukar `F_RDAHEAD` for sekvensiell forlesing, `Advise::DontNeed` gir rett.

### Korskompilering utanfor macOS

For ikkje-macOS-mål vert driver, nettverk og filmodular ikkje kompile, `platform`-modulen finst ikkje, crate held berre ein tom rotmodul. Overbygde arbeidsrom kan difor fullføre krossplattform-kompilering og kontroll i Linux, Windows m.m.
