[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

De macOS-backend van de hio-runtime, direct gebouwd op de `kevent64`-interface van `kqueue`, biedt de single-core uitvoercyclus topologie- en QoS-beheer, cross-thread wekken, socket-ready-cache, TCP, UDP, Unix-domain sockets en een op aanvraag gestarte bestandspool.

macOS heeft geen `eventfd` en kan geen asynchrone submit op sockets uitvoeren. `hio_mac` draagt de lus via een `kqueue`-descriptor; submit, oogsten en wekken convergeren allemaal in één pad; reguliere bestanden kunnen niet door `kqueue` worden gedreven en worden daarom overgelaten aan de op aanvraag gestarte bestandspool-threads.

## Kerneigenschappen

- Enkele-descriptor eventcyclus: submit, oogsten en wake-up delen één `kqueue`; wijzigingen worden in batches van 128 aan de kernel doorgegeven en `EV_ERROR`-bevestigingen worden gelezen, de maximale batchgrootte voor events is eveneens 128.
- Randgevoelige readiness: bij de eerste adoptions worden `EVFILT_READ` en `EVFILT_WRITE`（`EV_CLEAR`）tijdelijk opgeslagen en via de volgende `submit_wait` in batch geregistreerd; in de stationaire staat worden er geen wijzigingen meer verstuurd; elke socket is rechtstreeks gekoppeld aan een `Rc<SockReady>` single-core cache, het hotpad is lockvrij.
- Cross-thread wake-up: `MacWake` houdt een gedeelde wake-up-vlag en een geregistreerde `EVFILT_USER`; terwijl de doellycus actief is wordt alleen de vlag gewijzigd, pas wanneer de doellycus slaapt of op het punt staat te slapen, wordt via `NOTE_TRIGGER` naar de kernel gestuurd.
- Servicequality-placement: `MacTopo` ontcodeert prestatiekerns en efficiëntiekerns uit `hw.perflevel*`, stelt bij placement de `pthread`-servicequalityklasse in en voegt Mach-cache-affiniteitshint toe.
- Optionele schijvpool: `FsPool` wordt bij de eerste bestandoperatie gestart; de werkthread blijft resident op de prestatiekernels met `QOS_CLASS_USER_INITIATED` en voorkomt de kosten van cross-cluster wakeup-latency bij synchrone pieken; de kernel en de werkthread communiceren via twee 128-byte uitgelijnde single-producer single-consumer ringen; ring-slots zijn beperkt tot één cache-line（`FsOp` ≤ 48 bytes, `SubJob` en `DoneJob` ≤ 64 bytes）; inactieve `OpenPath`- en `IovSet`-boxen worden naar de pool teruggestuurd voor hergebruik.
- Synchronische destructie: de `Drop` van `MacFile` en `MacSock` maakt via de standaard `file_drop` / `sock_drop` op het aanroepende thread de descriptors en readiness-registraties direct vrij; er wordt geen taak toegewezen en er is geen afhankelijkheid van een draaiende lus.
- Orthogonale feature-slices: `net`, `tcp`, `udp`, `uds`, `fs` zijn elk afzonderlijk ge-gated; de bijbehorende primitieven worden op aanvraag ingevoerd.

## Feature-gates

| Functienaam  | Meegeschakeld | Nieuwe mogelijkheden                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standaard leeg | Geen      | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Geen     | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sockets-ready-tabel                        |
| `tcp`      | `net`    | `TcpDriver`-implementatie, `connectx`-verbindingen, vectorieel zenden/ontvangen, beheerde ontvangst op basis van `kevent64_s::data`-aanwijzing |
| `udp`      | `net`    | `UdpDriver`-implementatie, batch-zenden/ontvangen van 64 pakketten, ECN-zenden/ontvangen, bestemmingsvalidatie van verbonden sockets |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomaire overdracht van meerdere handlers via `SCM_RIGHTS`)      |
| `fs`       | Geen     | `MacFile`, `FsOp`, `FsPool`, volledige asynchrone bestandsfunctionaliteit, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Geen     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipelines) en `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Geen     | `ShmDriver` en `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc`     | Geen     | `ProcSpawnDriver` (whitelist-erfenis via `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                   |
| `tty`      | Geen     | `TtyDriver` en `MacRawGuard`                                                                          |
| `signal`   | Geen     | `SignalDriver` en `MacSignal` (`EVFILT_SIGNAL`)                                                        |

Wanneer zowel `fs` als `tcp` zijn ingeschakeld, implementeert `MacDriver` additioneel `SendFileDriver` en stuurt bestandsintervallen via Darwin `sendfile` naar de socket.

## Bestandslay-out

- `src/lib.rs`: moduleorganisatie, feature-gates en openbare exporten op crate-wortelniveau.
- `src/error.rs`: `MacError` en de conversie naar `io::Error`.
- `src/topo.rs`: `MacTopo`-topologieontleding en servicequality-placement, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: gedeelde wake-up-vlag en de `EVFILT_USER`-wake-up-implementatie `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` en de `kevent64`-eventcyclus.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-adressencoding en readiness-wacht.
- `src/tcp.rs`: `TcpDriver`, `connectx`-verbindingen, vector I/O, managed ontvangst en `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-batchverwerking en per-pakketterugval.
- `src/uds.rs`: `UdsDriver`, Unix-domain-adressencoding en opruimen van verouderde paden.
- `src/fs_pool.rs`: `FsPool`, single-producer single-consumer-ringen, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` en `SendFileDriver`.
- `examples/wake_cancel.rs`: demo van cross-thread wake-up, aux-drain, opgestelde submit en idle-herwinning.

## Gebruik en interfaces

Het volgende complete, draaibare voorbeeld komt overeen met `examples/wake_cancel.rs`:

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

### Basisdriver en cross-thread wake-up

- `MacPlatform` implementeert `Platform`, `probe_topo` retourneert `MacTopo`, `new_driver` maakt een aan de huidige thread gebonden `Rc<MacDriver>` en een overdraagbare `MacWake` voor cross-thread gebruik. `MacDriver::new` is equivalent bruikbaar.
- `MacDriver` implementeert `IoDriver` en biedt `flush_submit`, `submit_wait`, `reclaim_idle` en `local_wake`. `submit_wait(None)` wacht tot voltooiing, wake-up of signaal; `Some(d)` beperkt de wachttijd; timeouts langer dan `i32::MAX` seconden worden afgekapt.
- `MacDriver` heeft tevens `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` en `register_aux_drain`. Bij ingeschakelde `net` worden `ready_live_cnt` en `ready_seg_cnt` geboden; bij ingeschakelde `fs` worden `fs_pool_started` en `fs_pool` geboden.
- `AuxDrain::drain` retourneert het aantal verwerkte items in deze ronde. `submit_wait` leegt de geregistreerde bronnen één keer voor het inslapen en één keer na het terugkeren, zodat items die de core-thread pusht geen timer hoeven af te wachten, en items die andere threads pushen samen met de wake-up aankomen.
- `MacWake` implementeert `RemoteWake`; `wake` kan vanuit elke thread worden aangeroepen. Na het sluiten van de handle wordt de oproep een no-op; terwijl de doellycus actief is wordt alleen de gedeelde vlag gezet, en pas wanneer de doellycus idle is wordt `EVFILT_USER` getriggerd.

### Topologiedetectie en klok

- `MacTopo` implementeert `Topology`, leest `hw.nperflevels` alsook `hw.perflevel{level}.logicalcpu` en `hw.perflevel{level}.physicalcpu`, markeert niveau nul als prestatiekern en de overige niveaus als efficiëntiekern; wanneer deze boom ontbreekt wordt teruggesmvallen op `hw.logicalcpu`, `hw.ncpu` en `hw.physicalcpu`.
- `pin_current` stelt op basis van kerntype `QOS_CLASS_USER_INTERACTIVE` of `QOS_CLASS_UTILITY` in en schrijft via `thread_affinity_policy` cache-affiniteitslabels; `pin_verify` leest het affiniteitsbeleid terug en schakelt over op de servicequalityhint van de huidige thread wanneer de kernel dit niet kan opvragen.
- `MacClock` implementeert `Clock`; zowel `now_ns` als `mono_now_ns` lezen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Deze klok wordt door de commpage geleverd; het bemonsteren komt niet in een systeemcall en blijft monotoon over de levensduur van het proces.
- Het `platform`-module bestaat alleen in macOS-builds; `IS_NATIVE` is altijd waar.

### Generieke sockets en buffers

Vereist de `net`-feature.

- `UnboundSock` omsluit een descriptor die nog niet aan een cyclus is toegewezen, implementeert `AsRawFd` en `AsFd`, biedt `domain` en `sock_type` om protocolfamilie en type te inspecteren, en kan per waarde tussen cores worden verplaatst.
- `MacSock` is een door de cyclus geadopteerde socket; biedt `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Dit type is niet thread-safe en geeft bij destructie het readiness-slot terug.
- `MacBufPool` biedt `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; `MacManagedBuf` biedt `len`, `cap`, `is_empty`, `class`, `as_slice` en implementeert `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` en `SetLen`.
- `MacDriver` implementeert `NetDriver` en biedt `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` en de standaard `sock_drop`. Nieuwe descriptors worden uniform ingesteld op niet-blokkerend, `FD_CLOEXEC` en `SO_NOSIGPIPE`; afhankelijk van `SockCfg` worden adreshergebruik, `TCP_NODELAY`, verzend- en ontvangstbuffers en `IPV6_V6ONLY` toegepast.
- Adressencoding schrijft `sin_len` of `sin6_len`; bij decoding wordt eerst geverifieerd dat de lengte voldoende is om de adresfamilie en de bijbehorende variant te dekken, daarna worden de velden gelezen.

### TCP-transmissie en bestandsverzending

- Bij ingeschakelde `tcp`-feature implementeert `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` geeft de voorkeur aan `connectx` en stuurt het eerste pakket samen met de SYN; wanneer de kernel deze oproep weigert, wordt teruggevallen op een gewone `connect` plus verzending. Na de asynchrone verbinding wordt via `SO_ERROR` onderscheid gemaakt tussen succes en weigering.
- Vector I/O gebruikt `readv` en `writev`; tot 16 `iovec`-items worden op de stack geplaatst, daarbovenop op de heap, met als limiet `IOV_MAX`. `tcp_send_zc` heeft op Darwin geen zero-copy-pad en is identiek aan `tcp_send`.
- `tcp_recv_managed` leest de bytehint uit het readiness-event, controleert indien nodig met `FIONREAD` en een `MSG_PEEK`-oproep, en leent vervolgens een poolblok van de minimale vereiste grootte op basis van de hint; wanneer de hint onjuist is, wordt het poolblok teruggegeven en wordt er opnieuw ingeslapen.
- Bij zowel ingeschakelde `fs` als `tcp` gebruiken `MacDriver::send_file_fd` en `SendFileDriver::send_file_raw` `sendfile` om bestandsintervallen over te schakelen. De kernel schrijft ook bij `EAGAIN` of een signaalinterruption het aantal al doorgestuurde bytes; de cyclus schuift de offset hierop door. Verzoeken met nul-lengte worden vóór de oproep direct geretourneerd.

### UDP-batchverwerking en ECN

Vereist de `udp`-feature.

- `MacDriver` implementeert `UdpDriver`, inclusief synchrone configuratie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrone enkel-pakket- en batchverzending/-ontvangst (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en non-blockende fast-paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- De maximale batchgrootte is 64 datagrammen. `recvmsg_x` en `sendmsg_x` worden bij eerste gebruik opgelost via `dlsym(RTLD_DEFAULT, ...)` en per proces gecachet; wanneer het symbool ontbreekt of `ENOSYS`, `ENOTSUP` of `EOPNOTSUPP` wordt teruggegeven, wordt per pakket teruggesvallen op `recvmsg` en `sendmsg`. In debug-builds kan `HIO_MAC_UDP_NO_MSG_X` worden gezet om de terugvalpad dwingend te activeren.
- `MsghdrX` is gedeclareerd conform de XNU `struct msghdr_x`; compile-time-asserts pinnen elke veldoffset van het openbare `msghdr` evenals de totale grootte en uitlijning op deze struct.
- De ontvanger leest per pakket de traffic class via `IP_RECVTOS` of `IPV6_RECVTCLASS` en gebruikt de twee laagste bits als ECN-codepunt; `set_tos_ecn` schrijft respectievelijk naar `IP_TOS` en `IPV6_TCLASS`.
- Batchverzending via verbonden sockets leest eerst via `getpeername` de tegenpartij op en vergelijkt per pakket; bij een mismatch wordt `EISCONN` gerapporteerd, om te voorkomen dat `sendmsg_x` op de verbinding-fast-path het bestemmingsadres stilletjes negeert.
- `set_gro` accepteert het verzoek maar voert geen aggregatie uit; `gso_max_seg` retourneert 1; `udp_send_gso` behandelt elk segment als een onafhankelijk datagram en doorgeeft ze aan de batchoproep.

### Unix-domainsockets

Vereist de `uds`-feature.

- `MacDriver` implementeert `UdsDriver` en biedt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Het pad moet een niet-lege bestandssysteempad zijn: abstracte namen met een NUL als eerste byte worden geweigerd; interne NUL-tekens en paden die samen met de afsluitende NUL niet in `sun_path` passen geven eveneens een fout; bij encoding wordt `sun_len` geschreven, waarbij de lengte de adresfamilie, het pad en de afsluitende NUL dekt.
- Bij `EADDRINUSE` probeert `uds_bind` eerst via een datagramprobeer naar het pad te verbinden: alleen verouderde items die nog steeds een socketbestand zijn en `ECONNREFUSED` retourneren worden verwijderd en opnieuw geprobeerd; actieve luisters, gewone bestanden, mappen en symbolische links blijven ongewijzigd.

### Bestandsoperaties en schijfpool

Vereist de `fs`-feature.

- `MacFile` biedt `raw_fd`, `AsRawFd` en `Debug`. De descriptor wordt opgeslagen als `Rc<OwnedFd>`; in-flight operaties houden hun eigen kloon, en zelfs na het annuleren van een future en het weggooien van de handle wordt de descriptor gesloten door de laatste houder.
- `FsPool` wordt op aanvraag gestart via `MacDriver::fs_pool`. `submit` retourneert een `FsFuture`; `submit_batch` retourneert een `Vec<FsFuture<R>>` in invoerorde, waarbij de output steeds `(FsOutcome, R)` is; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` en `worker_qos` dienen ter observatie.
- `FsOp` biedt `nop` en `callback`, alsmede de onveilige constructoren `read_at` en `write_at` die van de aanroeper vereisen dat de descriptor en buffers levend blijven. Wanneer een future vroegtijdig wordt weggegooid, wordt via de annuleringsvlag van de ring-slot kortgesloten; de opgegeven payload wordt geparkeerd naast het slot, waar de core-thread hem vrijgeeft bij het ledigen van voltooiingsevents.
- Tussen de core en de werkthreads bestaan twee 256-slot single-producer single-consumer-ringen, waarbij elke index een 128-byte cache-line belegt; zowel de werkthread voor het inslapen als de core-thread voor het signaleren van de wake-up voeren een `SeqCst`-barrière uit, om herordening van stores en loads op ARM64 die een wake-up zou laten missen te voorkomen. Werkthreads vangen panics in operaties op en publiceren een foutvoltooiing, zodat ring-slots niet permanent verloren gaan.
- `MacDriver` implementeert `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, de standaard `file_drop`, alsook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` en `fs_read_dir`.
- Darwin kent geen `O_DIRECT`; `direct_supported` retourneert `true`. Bij het openen wordt `F_NOCACHE` gebruikt om de unified-buffer-cache van de descriptor uit te schakelen; wanneer de kernel deze hint weigert, faalt het openen. `no_cache` schakelt de cache alleen op best-effort-basis uit. Gewone lees- en schrijfoperaties worden respectievelijk via `pread` en `pwrite` aan de werkthread doorgegeven, met een maximumlengte van `i32::MAX` per call; handlers met `O_APPEND` gebruiken i.p.v. `pwrite` de `write`-call, omdat XNU de append-semantiek op `pwrite` weggooit.
- `SyncMode::Data` en `SyncMode::Barrier` van `file_sync` gebruiken `F_BARRIERFSYNC`; `SyncMode::Full` gebruikt `F_FULLFSYNC`; wanneer de volume het betreffende commando niet ondersteunt, wordt teruggesvallen op `fsync`. `fs_sync_dir` opent de map met `O_DIRECTORY` en voert daarna `F_FULLFSYNC` uit.
- `file_alloc` reserveert tot het doel-einde met `F_PREALLOCATE` en `F_PEOFPOSMODE`, eerst met continuïteit; bij falen wordt de continuïteitseis weggehaald en opnieuw geprobeerd. `file_advise` schakelt sequentiële voorlees via `F_RDAHEAD` in of uit; `Advise::DontNeed` retourneert direct.

### Niet-macOS cross-builds

Op niet-macOS-doelen worden de driver-, netwerk- en bestandsmodules niet gecompileerd; er worden alleen `MacError` en `From<MacError> for io::Error` geëxporteerd, en het `platform`-module bestaat niet. Hogerplafonds workspaces kunnen daardoor cross-platform compilatie en checks voltooien in omgevingen zoals Linux en Windows.
