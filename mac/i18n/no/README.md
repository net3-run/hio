[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio-kjernets macOS-bakende, implementert direkte på kqueues kevent64-grensesnitt, som gir enkjerneløkken topologi- og kvalitetstjeneste-håndtering, tværtrådsoppvåkning, sokleberedskapscache, TCP, UDP, Unix-domenesokler og en filpool som startes ved behov.

macOS mangler eventfd, og asynkrone innsendinger kan ikke utføres på sokler. hio_mac bruker én kqueue-beskriver til å bære løkken; innsending, henting og oppvåkning konvergeres til samme bane; vanlige filer kan ikke styres av kqueue, og overlates til filpooltråder som startes ved behov.

## Kjernefunksjoner

- En-beskrivelse-hendelsessykkel: innsending, henting og vekking deler én `kqueue`; endringer leveres til kjernen i partier på 128 og `EV_ERROR`-mottaksbekreftelser leses, øvre grense for hendelsespartiene er også 128.
- Kantutløst beredskap: ved første vedtak bufferes EVFILT_READ og EVFILT_WRITE (EV_CLEAR) og sendes som bulkregistrering ved neste submit_wait-runde; i stabil drift sendes det ingen endringer; hver sokkel kobles direkte til en Rc<SockReady>-enkjernelagring, og den varme banen er låsfri.
- Vekking over tråder: `MacWake` holder et delt våkenhetsflagg og en registrert `EVFILT_USER`; når målsykken kjører endres kun flagget, `NOTE_TRIGGER` sendes til kjernen bare når målet sover eller snart skal sove.
- Kvalitetstenesteplassering: `MacTopo` leser ut prestasjonskjerner og effektivitetskjerner fra `hw.perflevel*`, setter `pthread`-kvalitetstenesteklasse ved plassering, og legger til Mach-cache-affinitetshint.
- Valgfri diskpool: FsPool startes ved første filoperasjon; arbeidstråder bor på ytelseskjernene med QOS_CLASS_USER_INITIATED for å unngå at synkron plott skal betale tværcluster-oppvåkningsforsinkelse; kjerne og arbeidstråder kommuniserer via to 128 bytes justerte SPSC-ringer, der ringslot begrenses til én cache-linje (FsOp ≤ 48 byte, SubJob og DoneJob ≤ 64 byte); tomme OpenPath- og IovSet-boksene resirkuleres i poolen.
- Synkron destruksjon: MacFile og MacSock sin Drop frigjør beskrivere og beredskapsregistreringer direkte via standard file_drop / sock_drop på kalletegnstråden, uten å allokere oppgaver, og uten avhengighet av at løkken kjører.
- Ortogonale funksjonsskjær: `net`, `tcp`, `udp`, `uds`, `fs` er hver sin port, og de respektive primitiver trekkes inn etter behov.

## Funksjonsporter

| Egenskapsnavn | Medaktiveres | Nye evner                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standard tom egenskap | Ingen | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Ingen | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sokkelreadyliste                                |
| `tcp`      | `net`    | `TcpDriver`-implementasjon, tilkobling via `connectx`, vektorisert send/mottak, administrert mottak basert på indikasjon fra `kevent64_s::data`                    |
| `udp`      | `net`    | `UdpDriver`-implementasjon, partisk send/mottak av 64 pakker, ECN send/mottak, destinasjonssjekk for tilkoblet sokkel                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomær overføring av flere håndtere via `SCM_RIGHTS`)                                    |
| `fs`       | Ingen | `MacFile`, `FsOp`, `FsPool`, fullt sett asynkrone filer og `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Ingen | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rør) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Ingen | `ShmDriver` og `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Ingen | `ProcSpawnDriver` (hvitlistearv med `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Ingen | `TtyDriver` og `MacRawGuard`                                                                         |
| `signal`   | Ingen | `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Når både `fs` og `tcp` er aktivert, implementerer `MacDriver` i tillegg `SendFileDriver` ved hjelp av Darwins `sendfile` for å overføre filområder til sokketer.

## Filoppbygging

- `src/lib.rs`: modulorganisasjon, funksjonsporter og crate-rotens offentlige eksporter.
- `src/error.rs`: `MacError` og konvertering til `io::Error`.
- `src/topo.rs`: `MacTopo` topologi-parsing og kvalitetstenesteplassering, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delt våkenhetsflagg og `EVFILT_USER`-vekking-implmentasjon `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` og `kevent64`-hendelsessykkel.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sokketer-adress-koding og klarhets-forventning.
- `src/tcp.rs`: `TcpDriver`, `connectx`-oppkobling, vektor send/mottak, styrt mottak og `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-partier og pakke-for-pakke tilbakefalling.
- `src/uds.rs`: `UdsDriver`, Unix-domene-adress-koding og gjenvinning av foråldrede stier.
- `src/fs_pool.rs`: `FsPool`, single-producer-single-consumer-ringer, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` og `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrasjon av vekking over tråder, hjelpe-draining, midlertidig innsending og ledig gjenvinning.

## Bruk og grensesnitt

Følgende komplette kjørbar eksempler tilsvarer `examples/wake_cancel.rs`:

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

### Grunnleggende driver og vekking over tråder

- `MacPlatform` implementerer `Platform`, `probe_topo` returnerer `MacTopo`, `new_driver` lager en `Rc<MacDriver>` bundet til gjeldende tråd og en `MacWake` som kan overføres mellom tråder. `MacDriver::new` er også tilgjengelig.
- `MacDriver` implementerer `IoDriver` og tilbyr `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` venter til fullføring, vekking eller signal, `Some(d)` begrenser ventetid; tidsgranser over `i32::MAX` sekunder avkortes.
- `MacDriver` har også `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Når `net` er aktivert tilbys `ready_live_cnt`, `ready_seg_cnt`; når `fs` er aktivert tilbys `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer antallet elementer behandlet i denne runden. `submit_wait` drenerer registrerte kilder én gang før søvn og én gang etter retur, så elementer som kjernetråden skyver inn trenger ikke vente på tidsur, elementer som andre tråder skyver inn ankommer ved vekking.
- `MacWake` implementerer `RemoteWake`, `wake` kan kaldes fra valgfri tråd. Etter at hendelen er lukket blir kalden en ingen-operasjon; når målsykken kjører settes kun det delflagget, `EVFILT_USER` utløses bare når målet er ledig.

### Topologi-detektering og klokke

- `MacTopo` implementerer `Topology`, leser `hw.nperflevels` og `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, merker nivå null som prestasjonskjerner, resten som effektivitetskjerner; når treet mangler faller den tilbake til `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` setter `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` basert på kjertype, og skriver cache-affinitetsmerke via `thread_affinity_policy`; `pin_verify` leser tilbake affinitetspolicyen, når kjernen ikke støtter spørring brukes i stedet trådens egen kvalitetstenestehint.
- `MacClock` implementerer `Clock`, både `now_ns` og `mono_now_ns` leser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Denne klokken leveres av commpage, utlesning går ikke inn i systemkall, og holder monotont over hele prosessens levetid.
- `platform`-modulen eksisterer kun i macOS-bygg, `IS_NATIVE` er alltid sant.

### Generiske sokketer og buffere

Krever at `net`-funksjonen er aktivert.

- `UnboundSock` inkapsler en beskrivelse som ennå ikke er tilordnet en sykkel, implementerer `AsRawFd` og `AsFd`, protokollfamilie og type kan vises via `domain`, `sock_type`, og kan migreres som verdi mellom kjerner.
- `MacSock` er et sokketer som er adoptert av sykkelen, tilbyr `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Denne typen kan ikke overføres mellom tråder, klarhetsstasjonen returneres ved destruksjon.
- `MacBufPool` tilbyr `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `MacManagedBuf` tilbyr `len`, `cap`, `is_empty`, `class`, `as_slice`, og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- MacDriver implementerer NetDriver og tilbyr sock_open, sock_adopt, sock_from_std_tcp, sock_from_std_udp, buf_pool_new, sock_close og standard sock_drop. Nye beskrivere settes til ublokkert, FD_CLOEXEC og SO_NOSIGPIPE, og SockCfg anvendes for adressegjenbruk, TCP_NODELAY, send- og mottaksbufferer samt IPV6_V6ONLY.
- Adress-koding skriver til `sin_len` eller `sin6_len`; ved dekoding valideres det først at lengden dekker adressfamiliene og tilhørende varianter, før feltene leses.

### TCP-overføring og filsending

- Når `tcp`-funksjonen er aktivert implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` foretrekker å kalle `connectx` og sende første pakke med SYN; når kjernen forkaster kalden faller den tilbake til vanlig `connect` plussending. Ved fullført asynkron oppkobling skilles suksess fra avvisning med `SO_ERROR`.
- Vektor send/mottak bruker `readv` og `writev`; opptil 16 `iovec` plasseres på stakk, over det flyttes til hobb og begrenses av `IOV_MAX`. `tcp_send_zc` har ingen null-kopi-vei på Darwin, og handler som `tcp_send`.
- `tcp_recv_managed` leser byte-hintet fra klarhendelsen, ved behov verifiseres med `FIONREAD` og én `MSG_PEEK`, og en minimums-størrelse pool-blokk lånes basert på hintet; når hintet er tomt returneres pool-blokken og sykkelen sovner igjen.
- Når både `fs` og `tcp` er aktivert bruker `MacDriver::send_file_fd` og `SendFileDriver::send_file_raw` `sendfile` for å overføre filområder. Kjernen skriver også ut antall fremkommende bytes ved `EAGAIN` eller signal-interrupsjon, sykkelen forskutterer offseten deretter; null-lengde forespørsler returneres direkte før kalden.

### UDP-partier og ECN

Krever at `udp`-funksjonen er aktivert.

- `MacDriver` implementerer `UdpDriver` med synkrone konfigurasjoner (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkrone en-pakke og parti send/mottak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikke-blokkerende snarveier (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- En parti er begrenset til 64 datagram. `recvmsg_x` og `sendmsg_x` resves via `dlsym(RTLD_DEFAULT, ...)` ved første bruk og kaches per prosess; når symbolet mangler eller returnerer `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` faller det tilbake til pakke-for-pakke `recvmsg` og `sendmsg`. I debug-bygg kan `HIO_MAC_UDP_NO_MSG_X` settes for å tvinge tilbakefallingen.
- `MsghdrX` erklæres etter XNUs `struct msghdr_x`, med kompilerings-tidspåstander som låser hvert felt-offset i det offentlige `msghdr` og den totale størrelsen/justeringen til strukturen.
- Mottaks-siden leser per-pakke trafikk-klasser via `IP_RECVTOS` eller `IPV6_RECVTCLASS` og tar de to laveste bitene som ECN-kodepunkt; `set_tos_ecn` skriver til `IP_TOS` og `IPV6_TCLASS` henholdsvis.
- Partisending på tilkoblede sokketer leser først ut motparten med `getpeername` og sammenligner pakke for pakke, ved ubeskrivelse rapporteres `EISCONN` for å unngå at `sendmsg_x` stiller ignorerer destinasjonsadressen i tilkoblet snarvei.
- `set_gro` aksepterer forespørselen, men utfører ikke sammenføyning, `gso_max_seg` returnerer 1; `udp_send_gso` leverer hvert segment som uavhengig datagram til parts-kalden.

### Unix-domene-sokketer

Krever at `uds`-funksjonen er aktivert.

- `MacDriver` implementerer `UdsDriver` og tilbyr `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien må være en ikke-tom filsystemsti: abstrakte navn med NUL som første byte forkastes, NUL i midten og stier som ikke sammen med avsluttende NUL får rom i `sun_path`-lengden gir også feil; ved koding skrives `sun_len`, lengden dekker adressfamilie, sti og avsluttende NUL.
- `uds_bind` med `EADDRINUSE` bruker først et datagram-sondering til å koble til stien: kun foråldrede oppføringer som fortsatt er sokketer-filer og returnerer `ECONNREFUSED` slettes og forsøkes på nytt; aktive lyttere, vanlige filer, kataloger og symbolske lenker forblir urørt.

### Filoperasjoner og filpool

Krever at `fs`-funksjonen er aktivert.

- `MacFile` tilbyr `raw_fd`, `AsRawFd` og `Debug`. Beskrivelser lagres som `Rc<OwnedFd>`, pågående operasjoner holder sine egne kloner, etter at future avbrytes og henelen kastes lukes den av den siste eieren.
- `FsPool` initieres på forespørsel via `MacDriver::fs_pool`. `submit` returnerer `FsFuture`, `submit_batch` returnerer en `Vec<FsFuture<R>>` i inngangsrekkefølge, output er alltid `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` brukes for overvåking.
- `FsOp` tilbyr `nop`, `callback`, samt upertrykte konstruktører `read_at`, `write_at` som krever at kalleren garanterer at beskrivelse og buffer overlever. Når future kastes for tidlig kortsluttes via ring-stasjonens avbrytelsesflagg, forlatt last stoppes ved stasjonen og frigis av kjernetråden ved drenering av fullførings-hendelser.
- Mellom kjernetråd og arbeids-tråder er det to 256-stasjons single-producer-single-consumer-ringer, to indekser opptar hver sin 128 bytes cache-line; arbeids-tråden før søvn og kjernetråden før vekking utfører begge `SeqCst`-gjerder for å unngå at ARM64 omordner skrivinger og lesninger og mister vekking. Arbeids-tråden fanger operasjonspanser og publiserer feilfullføring, slik at ring-stasjonen ikke tapes for alltid.
- MacDriver implementerer FsDriver: direct_supported, file_open, file_read_at, file_write_at, file_sync, file_set_len, file_alloc, file_advise, file_stat, file_close, standard file_drop, samt fs_stat, fs_mkdir, fs_mkdir_all, fs_unlink, fs_rmdir, fs_rename, fs_sync_dir, fs_read_dir.
- Darwin har ikke `O_DIRECT`, `direct_supported` returnerer sant, ved åpning settes `F_NOCACHE` for å slå av den delte buffer-cachen for beskrivelsen, å forkaste dette hintet gjør at åpningen feiler; `no_cache` forsøker best mulig å stenge cachen. Vanlige les/skriv overleveres til arbeids-tråder med henholdsvis `pread` og `pwrite`, enkelt-lengde ikke over `i32::MAX`; henkel med `O_APPEND` bruker i stedet `write`, fordi XNU forkaster append-semantikk på `pwrite`.
- `file_sync` sin `SyncMode::Data` og `SyncMode::Barrier` går via `F_BARRIERFSYNC`, `SyncMode::Full` via `F_FULLFSYNC`; når volumet ikke støtter kommandoen faller den tilbake til `fsync`. `fs_sync_dir` åpner katalogen med `O_DIRECTORY` og utfører `F_FULLFSYNC`.
- `file_alloc` bruker `F_PREALLOCATE` og `F_PEOFPOSMODE` for å reservere til ønsket slutt, krever kontinuitet først, fjerner kontinuitet ved feil og prøver igjen; `file_advise` bruker `F_RDAHEAD` for å slå på/av sekvensiel pre-lesning, `Advise::DontNeed` returneres direkte.

### Ikke-macOS kryssbygg

På ikke-macOS mål kompileres ikke driver-, nett- eller filmodulene, kun `MacError` og `From<MacError> for io::Error` eksporteres, `platform`-modulen eksisterer ikke. Øverste arbeidsrommet kan derfor fullføre plattform-overbygg og sjekk på Linux, Windows osv.
