[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio se macOS-agterkant, direk gebaseer op die `kevent64`-koppelvlak van `kqueue`, wat die enkelkern-uitvoerlus topologie- en dienskwaliteid-bestuur, inter-thread-wekker, sokkellys-gereedheidskas, TCP, UDP, Unix-domein-sokkellys en 'n op-verzoek-gestarte lêerpoel verskaf.

macOS het geen `eventfd` nie en kan ook nie asistiese opdragte vir sokkellys indien nie. `hio_mac` dra die lus met 'n `kqueue`-beskrywer; indiens, oes en wekker konvergeer na dieselfde paadjie; gewone lêers kan nie deur `kqueue` aangedryf word nie en word aan 'n op-verzoek-gestarte lêerpoel-draad oorgegee.

## Kernkarakters

- Enkelbeskrywer-gebeurtenissiklus: insending, oes en wekker deel een `kqueue`; veranderinge word in batchs van 128 aan die kern gegee en `EV_ERROR`-kwitansies word gelees, en die gebeurtenis-batchlimiet is eweneens 128.
- Rand-geaktiveerde gereedheid: by eerste aanneem word `EVFILT_READ` en `EVFILT_WRITE` (`EV_CLEAR`) tydelik gestoor en in die volgende `submit_wait`-siklus in batches geregistreer; in stywe toestand word geen veranderinge meer ingedien nie; elke sokkellys is direk gekoppel aan 'n `Rc<SockReady>`-enkelkern-kas, warm paaie sonder sluitings.
- Kruisgedraaiewekker: `MacWake` hou 'n gedeelde waakvlag en 'n geregistreerde `EVFILT_USER`; terwyl die teikelsiklus loop word slegs die vlag verander, en slegs wanneer die teikelsiklus slaap of aan die slaap is word `NOTE_TRIGGER` in die kern ingediens.
- Dienskwaliteitspleasing: `MacTopo` ontleed prestasiekerns en effisiensiekerns uit `hw.perflevel*`, stel `pthread`-dienskwaliteitsklasse tydens pleasing en voeg Mach-cache-afhanklike hintes by.
- Opsionele skypool: `FsPool` word by die eerste lêeroperasie begin; die werkersdraad bly in presteerkerns met `QOS_CLASS_USER_INITIATED` om sinkrone uitbreings se oor-kluster-wekker-vertraging te vermy; die kern en werkersdraad kommuniseer via twee 128-biet-gelynde enkele-produkter-enkelle-verbruiker-ringe; ringslete is beperk tot 'n enkele storslyst (`FsOp` ≤ 48 biet, `SubJob` en `DoneJob` ≤ 64 biet); ongebruikte `OpenPath`- en `IovSet`-doose word na die poel teruggesorteer vir hergebruik.
- Sinkrone dekonstruksie: `MacFile` en `MacSock` se `Drop` bevry beskrywers en gereedheid-registrasies direk via die verstekte `file_drop` / `sock_drop` in die roeper-draad; geen taakke word toegewys nie, en dit is ook nie afhanklik van die lus se uitvoering nie.
- Orthonale eienskapsnitte: `net`, `tcp`, `udp`, `uds`, `fs` word elkeen geskeur en ooreenstemmende primities word op-eis ingebring.

## Eienskapskies

| Eienskapsnaam     | Verwante inskakeling | Bygevoegde vermoëns                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Verstek-leegteienskap | Geen       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | Geen       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、sokkel-gereedheidstabel                                |
| `tcp`      | `net`    | `TcpDriver`-implementasie、`connectx`-verbinding, vektor-IO、gebêrede paket-ondervatting volgens `kevent64_s::data`-duiel                    |
| `udp`      | `net`    | `UdpDriver`-implementasie、64-pakket-bat-IO、ECN-IO、destinationverifikasie van gekoppelde sokkels                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` atoomvee handvatsel-oordrag）                                    |
| `fs`       | Geen       | `MacFile`、`FsOp`、`FsPool`、volledige asinkrone lêerstelsel en `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | Geen       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/pyp）en `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Geen       | `ShmDriver` en `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Geen       | `ProcSpawnDriver`（`posix_spawnp` witlys-erfenis、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Geen       | `TtyDriver` en `MacRawGuard`                                                                         |
| `signal`   | Geen       | `SignalDriver` en `MacSignal`（`EVFILT_SIGNAL`）                                                     |

Wanneer `fs` en `tcp` saam aangeskakel word, implementeer `MacDriver` ook `SendFileDriver` en gebruik Darwin se `sendfile` om lêersintervalle na 'n socket te verskuif.

## Lêerindeling

- `src/lib.rs`: moduulorganisering, eienskapskies en crate-wortel se openbare uitvoer.
- `src/error.rs`: `MacError` en omsetting na `io::Error`.
- `src/topo.rs`: `MacTopo` topologie-ontleding en dienskwaliteitspleasing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: gedeelde waakvlag en `EVFILT_USER`-wekkerimplementasie `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` en die `kevent64`-gebeurtenissiklus.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-adreskodeering en gereedheid-wag.
- `src/tcp.rs`: `TcpDriver`, `connectx`-verbinding, vektor-ontvangst en -oorsending, gemanaseerde ontvangste en `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-batchverwerking en pakket-vir-pakket terugval.
- `src/uds.rs`: `UdsDriver`, Unix-domein adreskodeering en outdated padderherstel.
- `src/fs_pool.rs`: `FsPool`, enkel-verbruiker-enkelsprodusent ringe, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` en `SendFileDriver`.
- `examples/wake_cancel.rs`: kruisgedraaiewekker, bykomstige uitspoeling, opgestelde insendinge en onbesige-herstel demo.

## Gebruik en interfasie

Die volgende volledige, uitvoerbare voorbeeld stem ooreen met `examples/wake_cancel.rs`:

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

### Basisgedryf en kruisgedraaiewekker

- `MacPlatform` implementeer `Platform`, `probe_topo` gee `MacTopo` terug, `new_driver` skep 'n aan die huidige gedraai gebonde `Rc<MacDriver>` en 'n `MacWake` wat oor gedraaies oorgedra kan word. `MacDriver::new` is ook ekwivalent beskikbaar.
- `MacDriver` implementeer `IoDriver` en bied `flush_submit`, `submit_wait`, `reclaim_idle` en `local_wake`. `submit_wait(None)` wag tot voltooi, wekker of sein; `Some(d)` beperk die wagtyd; uitsonderings oor `i32::MAX` sekondes word afgesny.
- `MacDriver` het ook `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` en `register_aux_drain`. Nadat `net` aangeskakel is, word `ready_live_cnt` en `ready_seg_cnt` verskaf; nadat `fs` aangeskakel is, word `fs_pool_started` en `fs_pool` verskaf.
- `AuxDrain::drain` gee die aantal verwerkte inligtinge in hierdie ronde terug. `submit_wait` spoel geregistreerde bronne een keer voor slaap en een keer na terugkeer uit, dus hoef inligtinge wat deur die kerngedraai ingestuur word nie op die timer wag nie, en inligtinge wat deur ander gedraaies ingestuur word kom saam met die wekker aan.
- `MacWake` implementeer `RemoteWake`; `wake` kan in enige gedraai aangeroep word. Na die handvatsel se sluiting word oproepe no-op; wanneer die teikelsiklus loop word slegs die gedeelde vlag gestel, en slegs wanneer die teikelsiklus inaktief is word `EVFILT_USER` geaktiveer.

### Topologie-ondersoek en klok

- `MacTopo` implementeer `Topology`, lees `hw.nperflevels` asook `hw.perflevel{level}.logicalcpu` en `hw.perflevel{level}.physicalcpu`, en merk vlak nul as prestasiekern en die res as effisiensiekerns; wanneer hierdie boom ontbreek word teruggeval op `hw.logicalcpu`, `hw.ncpu` en `hw.physicalcpu`.
- `pin_current` stel `QOS_CLASS_USER_INTERACTIVE` of `QOS_CLASS_UTILITY` af gebaseer op kerntipe en skryf cache-afhanklike etikette via `thread_affinity_policy`; `pin_verify` lees die afhanklikheidsbeleër terug, en wanneer die kern geen query ondersteun nie, word die huidige gedraai se dienskwaliteithint gebruik.
- `MacClock` implementeer `Clock`; `now_ns` en `mono_now_ns` lees beide `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Hierdie klok word deur commpage verskaf, monster sonder sistemooproep en bly monotoon oor die proses se lewensduur.
- Die `platform`-moduul bestaan slegs in macOS-bou; `IS_NATIVE` is altyd waar.

### Generieke sockets en buffers

Vereis dat die `net`-eienskap aangeskakel word.

- `UnboundSock` omsluit 'n beskrywer wat nog aan geen siklus toegeken is nie, implementeer `AsRawFd` en `AsFd`, en kan protokol-familie en tipe via `domain` en `sock_type` insien; dit kan per waarde tussen kerne gemigreer word.
- `MacSock` is 'n socket wat deur die siklus geadopteer is; dit bied `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Hierdie tipe kan nie oor gedraaies oorgedra word nie; by ontskoping word die gereedheidspos teruggegee.
- `MacBufPool` bied `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; `MacManagedBuf` bied `len`, `cap`, `is_empty`, `class`, `as_slice` en implementeer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` en `SetLen`.
- `MacDriver` implementeer `NetDriver` en verskaf `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` en die verstekte `sock_drop`. Nuwe beskrywers word verenig nie-blokkerend gestel met `FD_CLOEXEC` en `SO_NOSIGPIPE`, en pas volgens `SockCfg` adreshergebruik, `TCP_NODELAY`, stuur- en ontvangbuffergrotte en `IPV6_V6ONLY` toe.
- Adreskodeering skryf na `sin_len` of `sin6_len`; by ontkodeering word eers verifieer dat die lengte toereikend is om die adresfamilie en ooreenstemmende variant te bedek, dan word velders gelees.

### TCP-oordrag en lêer-oorsending

- Nadat die `tcp`-eienskap aangeskakel word, implementeer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` roep voorkeurlik `connectx` aan en stuur die eerste pakket saam met die SYN; wanneer die kern die oproep verwerp, word teruggeval op gewone `connect` plus oorsending. Na asinchronie verbinding voltooi, word `SO_ERROR` gebruik om sukses van verwerping te onderskei.
- Vektor-ontvangst en -oorsending gebruik `readv` en `writev`; tot 16 `iovec`-items word op die stek gelê, en oordie word na die hoop geskuif en deur `IOV_MAX` beperk. `tcp_send_zc` het op Darwin geen nul-kopie-pad nie; dit is dieselfde as `tcp_send`.
- `tcp_recv_managed` lees die byte-hint wat deur die gereedheidsgebeurtenis saamgedra word; indien nodig word `FIONREAD` en 'n `MSG_PEEK` gebruik om te herbevestig, en dan word 'n minimum-grootte pulblok geleen op grond van die hint; wanneer die hint mis word die pulblok teruggegee en die gedraai slaap weer.
- Wanneer `fs` en `tcp` saam aangeskakel word, gebruik `MacDriver::send_file_fd` en `SendFileDriver::send_file_raw` `sendfile` om lêersintervalle te verskuif. Die kern skryf by `EAGAIN` of sein-interskying ook die aantal vordering bytes uit; die siklus skuif die verskuiwing daarvolgens. Nul-lengte versoekke word voor die oproep direk teruggegee.

### UDP-batchverwerking en ECN

Vereis dat die `udp`-eienskap aangeskakel word.

- `MacDriver` implementeer `UdpDriver`, insluitende sinchroniese konfigurasie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinchroniese enkel-pakket en batch-ontvangst en -oorsending (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en nie-blokkerende vinnigspad (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die enkele-batch limiet is 64 datagramme. `recvmsg_x` en `sendmsg_x` word via `dlsym(RTLD_DEFAULT, ...)` by eerste gebruik opgelos en per proses geras; wanneer die simbool ontbreek of `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` teruggee, word pakket-vir-pakket terugval op `recvmsg` en `sendmsg` gebruik. Debug-boue kan `HIO_MAC_UDP_NO_MSG_X` stel om die terugvalpad te dwing.
- `MsghdrX` word volgens XNU se `struct msghdr_x` verklaar; kompiltietyd-asserties veranker elke veldafwyking en die algehele grootte en uitlyn van die openbare `msghdr` aan hierdie struktuur.
- Die ontvangkant lees per-pakket verkeerklas via `IP_RECVTOS` of `IPV6_RECVTCLASS` en neem die laaste twee bits as ECN-kodepunte; `set_tos_ecn` skryf onderskeidelik na `IP_TOS` en `IPV6_TCLASS`.
- Verbindingssocket se batch-oorsending lees eers die peer via `getpeername` en vergelyk per pakket; by onkennis word `EISCONN` gerapporteer om te voorkom dat `sendmsg_x` die bestemmingsadres op die verbinding-vinnigspad swygend ignoreer.
- `set_gro` aanvaar die versoek maar voer geen samevoeging uit nie; `gso_max_seg` gee 1 terug; `udp_send_gso` gee elke segment as 'n onafhanklike datagram aan die batchoproep.

### Unix-domein sockets

Vereis dat die `uds`-eienskap aangeskakel word.

- `MacDriver` implementeer `UdsDriver` en bied `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Die pad moet 'n nie-leë leiersisteempad wees: 'n abstrakte naam wat met NUL begin word verwerp; interne NUL's en pae wat saam met die afsluitende NUL nie in `sun_path` se lengte pas nie gee ook 'n fout; by kodeering word `sun_len` geskryf, en die lengte bedek die adresfamilie, pad en afsluitende NUL.
- `uds_bind` by `EADDRINUSE` gebruik eers 'n datagram-probe om na die pad te verbind: slegs outdated items wat steeds 'n socket-lêer is en `ECONNREFUSED` teruggee word gedeeltig en dan herbepoog; aktiewe luisteraars, gewone lêers, gidse en simboliese skakels bly onaangetas.

### Lêerbewerkings en skifpul

Vereis dat die `fs`-eienskap aangeskakel word.

- `MacFile` bied `raw_fd`, `AsRawFd` en `Debug`. Beskrywers word as `Rc<OwnedFd>` gestoor; in-vlug bewerkings hou eie kopies; wanneer 'n future gekanselleer word en die handvatsel weggeskep word, word dit steeds deur die laaste houers gedraai.
- `FsPool` word deur `MacDriver::fs_pool` op-eis gestart. `submit` gee 'n `FsFuture` terug; `submit_batch` gee 'n `Vec<FsFuture<R>>` terug wat volgens invoer-orde georganiseer is; die uitgang is almal `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` en `worker_qos` word vir waarneming gebruik.
- `FsOp` bied `nop`, `callback` en onveilige konstruksie `read_at` en `write_at` wat vereis dat die aanroeper die beskrywer en buffer lewendig hou. Wanneer 'n future te vroeg weggeskep word, word die ringpos se kansellervlag gebruik om te kortsluit; verwerpelike belasting word langs die pos geparkeer en deur die kerngedraai by uitspoel-voltooide gebeurtenisse vrygestel.
- Tussen die kern- en werkersgedraaies is twee 256-pos enkel-verbruiker-enkelsprodusent ringe; elke indeks neem een 128-byte cache-lyn in. Beide die werkersgedraai voor slaap en die kerngedraai voor bel word 'n `SeqCst`-skerm uitgevoer om ARM64-opslag-en-laai herordening wat 'n wekker verloor, te voorkom. Werkersgedraaies vang operasie-panics en publiseer 'n foutvoltooiing om te voorkom dat ringposse permanent verloor word.
- `MacDriver` implementeer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, die verstekte `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` en `fs_read_dir`.
- Darwin het geen `O_DIRECT` nie; `direct_supported` gee waar terug, en by oopmaak word `F_NOCACHE` gebruik om die beskrywer se verenigde bufferkas te sluit; as die hint verwerp word, misluk die oopmaak. `no_cache` probeer net om die kas te sluit. Gewone lees en skryf word onderskeidelik via `pread` en `pwrite` aan die werkersgedraai opgedra, met 'n enkele lengte nie groter as `i32::MAX` nie; handvattels met `O_APPEND` gebruik `write` aangesien XNU die byvoeg-semantiek by `pwrite` weggooi.
- `file_sync` se `SyncMode::Data` en `SyncMode::Barrier` gebruik `F_BARRIERFSYNC`, en `SyncMode::Full` gebruik `F_FULLFSYNC`; as die skif nie die ooreenstemmende opdrag ondersteun nie, word teruggeval op `fsync`. `fs_sync_dir` maak 'n gids oop met `O_DIRECTORY` en voer `F_FULLFSYNC` uit.
- `file_alloc` gebruik `F_PREALLOCATE` en `F_PEOFPOSMODE` om tot die teiketeind te reserveer; eers word kontinuëis vereis en by mislukkering word die kontinuëis vereiste gewis en nog 'n poging gedoen; `file_advise` gebruik `F_RDAHEAD` om volgorde-vorlees aan of af te skakel, en `Advise::DontNeed` gee direk terug.

### Nie-macOS kruis-bou

Op nie-macOS doele word die gedryf, netwerk en lêer module nie gekompyleer nie; slegs `MacError` en `From<MacError> for io::Error` word geëksporteer, en die `platform`-moduul bestaan ook nie. Die hoërwerkkruis kan sodoende op Linux, Windows en ander omgewings kruisplatform-kompilasie en nagaan voltooi.
