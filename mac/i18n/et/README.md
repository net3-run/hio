[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ajakava macOS backend, rakendatud otse `kqueue` `kevent64` liidese alusel, pakkudes üksiktuuma täitmistsüklele topoloogia- ja teenusekvaliteedi haldust, karkede vahelisi ärkatusi, pesade valmisoleku puhverdamist, TCP, UDP, Unixi-domeeni pesi ning vajadusel käivitatavat failipaaki.

macOS-is puudub `eventfd` ja pesadele ei saa algatada asünkroone edastamisi. `hio_mac` kannab tsükle ühe `kqueue` kirjeldusega; saatmine, koristamine ja ärkamine konvergeerivad sama teele; tavapärast faili ei saa juhtida `kqueue` abil, need antakse vajadusel käivitatavale failipaagi töökaartele.

## Põhiomadused

- Ühe kirjeldise sündmustsükkel: esitamine, korjamine ja ärkamine jagavad üht `kqueue`-t; muudatused saadetakse tuumale 128-itemeliste partiiena ja lugetakse `EV_ERROR` kinnitusi, sündmuste parti määra on samuti 128.
- Kantsipõhine valmisolek: esimesel omamisel salvestatakse ajutiselt `EVFILT_READ` ja `EVFILT_WRITE` (`EV_CLEAR`), mis edastatakse järgmisel `submit_wait` partiis registreerimisele; stabiilses saates ja vastuvõttes muutusi enam ei edastata; iga pesa on otse ühendatud `Rc<SockReady>` üksiktuuma puhveriga, kuumpiis on lukustuseta.
- Lõimede vaheline ärkamine: `MacWake` hoiab jagatud ärkveipaarti ja registreeritud `EVFILT_USER`-t; sihttseks tsükli käimisel muudetakse ainult märki, sihttseks on uneas või varsti uhtesse jäämas, siis siseneb tuumasse `NOTE_TRIGGER`-iga.
- Teenusekvaliteedi paigutamine: `MacTopo` dekodeerib `hw.perflevel*`-st jõudlustuuma ja efektiivsustuuma, paigutamisel määratleb `pthread` teenusekvaliteediklassi ning lisab Machi puhverpaigutamise vihje.
- Valikuline kettapaak: `FsPool` käivitub esimesel failioperatsioonil, töökaarded elavad jõudlustuumadel `QOS_CLASS_USER_INITIATED` prioriteediga, vältides sünkroonsete pursete korral ristklasti ärkamislatentsust; tuum ja töökaarded suhtlevad kahe 128 baiti joondatud ühtse tootja-ühtse tarbija rõnga kaudu, rõngaste paigad on piiratud ühe puhverreauni (`FsOp` ≤ 48 baiti, `SubJob` ja `DoneJob` ≤ 64 baiti), vabad `OpenPath` ja `IovSet` kastid saadetakse tagasi paaki taaskasutamiseks.
- Sünkroonne lagundamine: `MacFile` ja `MacSock` `Drop` vabastab kirjeldajad ja valmisoleku registreeringud otse kutsuva kaarda kaudu vaikimisi `file_drop` / `sock_drop` abil, ilma ülesande jagamiseta ja ilma sõltuvuseta tsükli töötamisest.
- Ortogoonaalsed omaduseliigendused: `net`, `tcp`, `udp`, `uds` ja `fs` on igaühel oma lülitus, vastavad primaarsed tuuakse vajadusel kasutusele.

## Omaduseliigenduste lukustus

| Omadus | Kaas aktiveeritakse | Lisafunktsionaalsus |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Vaikimisi tühi omadus | Pole | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Pole | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soketi valmisoleku tabel |
| `tcp` | `net` | `TcpDriver`i implementatsioon, `connectx` ühenduse loomine, vektorite I/O, `kevent64_s::data` viitluse põhjal haldatav vastuvõtt |
| `udp` | `net` | `UdpDriver`i implementatsioon, 64 paki partii I/O, ECN-i saatmine ja vastuvõtt, ühendatud soketi sihtkontroll |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` mitme käepide atomaarne edastamine) |
| `fs` | Pole | `MacFile`, `FsOp`, `FsPool`, kogu asünkroonsete failide komplekt koos `FsExtDriver`i ja `FsBulkDirDriver`i (`getattrlistbulk`) |
| `watch` | Pole | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/paip) ja `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Pole | `ShmDriver` ja `MacShm` (`shm_open` + `mmap`) |
| `proc` | Pole | `ProcSpawnDriver` (`posix_spawnp` valgelaini pärandumine, `Suspend`/`Resume`/`Kill`) |
| `tty` | Pole | `TtyDriver` ja `MacRawGuard` |
| `signal` | Pole | `SignalDriver` ja `MacSignal` (`EVFILT_SIGNAL`) |

Kui `fs` ja `tcp` on mõlemad sisse lülitatud, rakendab `MacDriver` lisaks `SendFileDriver`-i, kasutades Darwini `sendfile`-t, et failivahemikud pesasse edastada.

## Failide paigutus

- `src/lib.rs`: moodulite organiseerimine, omaduseliigenduste lukustus ja crate'i juure avalikud eksportid.
- `src/error.rs`: `MacError` ja konverteerimine `io::Error`-iks.
- `src/topo.rs`: `MacTopo` topoloogia dekodeerimine ja teenusekvaliteedi paigutamine, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: jagatud ärkveipaart ja `EVFILT_USER` ärkamise rakendus `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ja `kevent64` sündmustsükkel.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, pesa aadresside kodeering ja valmisoleku ootamine.
- `src/tcp.rs`: `TcpDriver`, `connectx` ühenduse loomine, vektori saade-vastuvõtt, hallatud vastuvõtt ja `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` parteerimine ja pakikeha kaupa tagasilükkamine.
- `src/uds.rs`: `UdsDriver`, Unixi domeni aadresside kodeering ja vananenud teekondade korralikustamine.
- `src/fs_pool.rs`: `FsPool`, ühe tootja ja ühe tarbija rõngad, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ja `SendFileDriver`.
- `examples/wake_cancel.rs`: lõimede vahelise ärkamise, abidraeni tühjenemise, lompude esitamise ja tühjaoleku tagasivõtu demonstratsioon.

## Kasutamine ja liidesed

Järgnev täielik ja täituv näidis vastab `examples/wake_cancel.rs`-le:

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

### Põhiasja draiver ja lõimede vaheline ärkamine

- `MacPlatform` rakendab `Platform`-i, `probe_topo` tagastab `MacTopo`, `new_driver` loob praegusele liimele seotud `Rc<MacDriver>` ja lõimede vahel edastatava `MacWake`. `MacDriver::new` on samaväärne alternatiiv.
- `MacDriver` rakendab `IoDriver`-i, pakkudes `flush_submit`-i, `submit_wait`-i, `reclaim_idle`-t ja `local_wake`-i. `submit_wait(None)` ootab lõpetamist, ärkamist või signaali, `Some(d)` piirab ootusaega; `i32::MAX` sekundit ületav ajaeg murrakse maha.
- `MacDriver` pakub lisaks `cfg`-t, `kq_fd`-t, `wake_event_cnt`-i, `pending_change_cnt`-i ja `register_aux_drain`-i. `net` lubamisel pakub ta `ready_live_cnt`-t ja `ready_seg_cnt`-i; `fs` lubamisel pakub ta `fs_pool_started`-i ja `fs_pool`-i.
- `AuxDrain::drain` tagastab käesolevas voorus töödeldud kirjedekogu. `submit_wait` tühjendab registreeritud allikad enne und ja peale naasmist, mistõttu tuumaliime poolt lükatud kirjed ei vaja ajastit, teiste liimede poolt lükatud kirjed jõuavad koos ärkamisega.
- `MacWake` rakendab `RemoteWake`-i, `wake`-i saab helistada suvalisel liimel. Kaasaja suletud helistus muutub nulltoiminguks; sihttseks tsükkel on käimas, muudetakse ainult jagatud märki, sihttseks on tühjaolekus, siis aktiveeritakse `EVFILT_USER`.

### Topoloogia tuvastamine ja kell

- `MacTopo` rakendab `Topology`-t, loeb `hw.nperflevels` ning `hw.perflevel{level}.logicalcpu` ja `hw.perflevel{level}.physicalcpu`, märgitab taseme nulla jõudlustuumaks ja ülejäänud efektiivsustuumadeks; puuduliku puu korral lülitatakse tagasi `hw.logicalcpu`-le, `hw.ncpu`-le ja `hw.physicalcpu`-le.
- `pin_current` määrab tuuma tüübi põhjal `QOS_CLASS_USER_INTERACTIVE` või `QOS_CLASS_UTILITY` ning kirjutab puhverpaigutuse märgist `thread_affinity_policy`-iga; `pin_verify` loeb paigutuse poliitika tagasi, kui tuum ei toeta päringut, kasutatakse selle liime teenusekvaliteedi vihjet.
- `MacClock` rakendab `Clock`-i, `now_ns` ja `mono_now_ns` loevad mõlemad `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. See kell pakub commpage, proovivõtt ei sisene süsteemikutsesse ja jääb protsessi eluajaks monotoonseks.
- `platform` moodul on olemas ainult macOSi koormisel, `IS_NATIVE` on alati tõene.

### Üldised pesad ja puhvrid

Nõuab `net` omaduse lubamist.

- `UnboundSock` kapseldab kirjelise, mis ei ole veel ühelegi tsükli jaoks omistatud, rakendab `AsRawFd`-t ja `AsFd`-t, aadressiperekonda ja tüüpi saab vaadata `domain` ja `sock_type` abil ning see saab tuumade vahel väärtuse järgi liigutada.
- `MacSock` on tsükli poolt adopteeritud pesa, pakkudes `raw_fd`-t, `domain`-i, `sock_type`-t ja `AsRawFd`-t. See tüüp ei saa lõimede vahel edastada, hävitamisel tagastatakse valmisoleku slot.
- `MacBufPool` pakub `buf_cap`-i, `buf_len`-i, `live_block_cnt`-i, `total_arena_cnt`-i ja `mapped_byte_cnt`-i; `MacManagedBuf` pakub `len`-i, `cap`-i, `is_empty`-t, `class`-i, `as_slice`-i ning rakendab `Deref<[u8]>`-i, `AsRef<[u8]>`-t, `IoBuf`-i, `IoBufMut`-i ja `SetLen`-i.
- `MacDriver` rakendab `NetDriver`i, pakkudes `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ja vaikimisi `sock_drop`i. Uued kirjeldajad seatakse ühtlaselt mittesünkroonseks, `FD_CLOEXEC` ja `SO_NOSIGPIPE`ga, ning `SockCfg` järgi rakendatakse aadressi taaskasutamist, `TCP_NODELAY`, saatmis- ja vastuvõtmispuhvreid ning `IPV6_V6ONLY`i.
- Aadresside kodeerimisel kirjutatakse `sin_len`-i või `sin6_len`-i; dekodeerimisel kontrollitakse esmalt, et pikkus kataks piisavalt aadressiperekonda ja vastava variandi, seejärel loetakse väljad.

### TCP edastus ja failide saatmine

- `tcp` omaduse lubamisel rakendab `MacDriver` `TcpDriver`-i: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` eelistab helistada `connectx`-ile ja saadab esimese paki SYN-i kaasa; kui tuum selle helistuse keelab, lülitatakse tavalisele `connect`-ile koos saatmisega. Asünkroonse ühenduse loomisel lõpetamisel eristatakse õnnestumist ja keelamist `SO_ERROR`-iga.
- Vektori saade-vastuvõtt kasutab `readv`-t ja `writev`-t; kuni 16 `iovec`-i pannakse stackile, üle selle liigutatakse heapile ja kehtib `IOV_MAX` piirang. `tcp_send_zc`-l pole Darwil nullkoopia teed, see on `tcp_send`-ga samaväärne.
- `tcp_recv_managed` loeb valmisoleku sündmuse kaasaantava baitide vihje, vajadusel korrastatakse `FIONREAD`-i ja ühe `MSG_PEEK`-iga ning laenatakse vihjega vastava miinimumsuurusega poodi; kui viide ei klapi, tagastatakse poodi ja uhtestatakse ümber.
- Kui `fs` ja `tcp` on mõlemad sisse lülitatud, kasutavad `MacDriver::send_file_fd` ja `SendFileDriver::send_file_raw` Darwini `sendfile`-t failivahemike kandmiseks. Tuumal kirjutatakse `EAGAIN` või signaaliga katkestamisel ka juba edasi lükatud baitide arv, tsükkel nihutab vastavalt nihket; null pikkusega taotlused tagastatakse enne helistust otse.

### UDP parteerimine ja ECN

Nõuab `udp` omaduse lubamist.

- `MacDriver` rakendab `UdpDriver`-i, hõlmates sünkroonset seadistamist (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asünkroonset ühepaki ja parteelise saade-vastuvõttu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ning mitteblokeerivat kiirtee (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ühe parte määra on 64 datagrammi. `recvmsg_x` ja `sendmsg_x` lahendatakse esimesel kasutuskorral `dlsym(RTLD_DEFAULT, ...)`-iga ja cache'dakse protsessis; sümbooli puudulikkusel või `ENOSYS`-, `ENOTSUP`-, `EOPNOTSUPP` tagastamisel tagasilükatakse pakikeha kaupa `recvmsg`-ile ja `sendmsg`-ile. Silumisversioonile `HIO_MAC_UDP_NO_MSG_X` määramine sunnib tagasilükkamistee kasutamist.
- `MsghdrX` on deklareeritud XNU `struct msghdr_x` järgi, kopeerisperioodi assertid kindlustavad avaliku `msghdr` iga väli nihke, terviku mõõdu ja joonduse selle struktuuri suhtes.
- Vastuvõtja loeb `IP_RECVTOS`-i või `IPV6_RECVTCLASS`-i kaudu iga paki liiklusklassi, võtab madalamad kaks biti ECN-i kohaks; `set_tos_ecn` kirjutab vastavalt `IP_TOS`-i ja `IPV6_TCLASS`-i.
- Ühendatud pesa parteeritud saatmisel lugemakse esmalt `getpeername`-iga vastasosa ja võrreldakse pakikeha kaupa; mittesobimisel teavitatakse `EISCONN`-i, et vältida `sendmsg_x` ühenduse kiirtee peal sihtmärgi hääletu ignoreerimist.
- `set_gro` aktsepteerib taotluse, kuid ei teosta koonerit; `gso_max_seg` tagastab 1; `udp_send_gso` edastab iga segment eraldi datagrammina parteeritud kutsel.

### Unixi domeni pesad

Nõuab `uds` omaduse lubamist.

- `MacDriver` rakendab `UdsDriver`-i, pakkudes `uds_bind`-i, `uds_listen`-i, `uds_accept_unbound`-i, `uds_connect`-i, `uds_recv`-i, `uds_send`-i ja `uds_shutdown`-i.
- Teekonnal peab olema mittetühi failisüsteemi teekond: esimese baýti NUL abstraktne nimi keelatakse, sisemine NUL ja teekonna koos lõpp-NUL-iga mitte kappamist `sun_path` pikkusesse samuti toovad viga; kodeerimisel kirjutatakse `sun_len`, pikkus katab aadressiperekonna, teekonna ja lõpp-NUL-i.
- `uds_bind`-i puhul `EADDRINUSE`-i koheselt proovitakse datagrammi kauba ühendada sellele teekonnale: ainult vananenud kirje, mis on endiselt pesa fail ja tagastab `ECONNREFUSED`, kustutatakse ning proovitakse uuesti; aktiivne kuulaja, tavaline fail, kaust ja sümboliline link jäävad muutmata.

### Failitoimingud ja kettapood

Nõuab `fs` omaduse lubamist.

- `MacFile` pakub `raw_fd`-t, `AsRawFd`-t ja `Debug`-i. Kirjeldis salvestatakse `Rc<OwnedFd>`-na, käimasolevate toimingute puhul hoiab igaühem oma klooni, tühistatud future ja kätte heidetud käepide järel suletakse ikka viimase kandja poolt.
- `FsPool` käivitatakse `MacDriver::fs_pool` kaudu vajadusel. `submit` tagastab `FsFuture`, `submit_batch` tagastab sisendjärjekorras paigutatud `Vec<FsFuture<R>>`, mõlema väljund on `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ja `worker_qos` teenivad jälgimiseks.
- `FsOp` pakub `nop`-i, `callback`-i ning kirjelise ja puhi eluajaks garanteerivate ebaturvaliste konstruktorite `read_at` ja `write_at`. Future'i varajase hüljamise korral lühendatakse rõnga sloti tühistamise märgiga, hüljatud koormus parkitakse sloti kõrval, tuumaliiem vabastab seda sündmuste tühjenemisel.
- Tuum ja tööliiem vahel on kaks 256 sloti ühe tootja ja ühe tarbija rõngast, mõlemad indeksid hõivavad igaühest 128 baýti puhverjoone; tööliiem enne und ja tuumaliiem enne ukse helistamist teostavad mõlemad `SeqCst` aia, et vältida ARM64-il salvestuse ja lugemise ümberjärjestamisest ärkamise kaotamist. Tööliiem püüab toimingute paniku ja teavitab vea lõpetamist, et vältida rõnga sloti jäädavate kaotust.
- `MacDriver` rakendab `FsDriver`i: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop`, samuti `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwil puudub `O_DIRECT`, `direct_supported` tagastab tõese, avamisel lülitatakse selle kirjeldise ühine puhver puhver `F_NOCACHE`-iga välja, selle viiä keelamine laseb avamisel ebaõnnestuda; `no_cache` proovib parima võimega puhvet välja lülitada. Tavaline lugemine ja kirjutamine delegeeritakse tööliimele vastavalt `pread`-i ja `pwrite`-ile, ühekordne pikkus ei ületa `i32::MAX`-i; `O_APPEND`-iga käepide kasutab `write`-i, kuna XNU `pwrite`-il kaob lisamissemantika.
- `file_sync` puhul `SyncMode::Data` ja `SyncMode::Barrier` läbivad `F_BARRIERFSYNC`-i, `SyncMode::Full` läbib `F_FULLFSYNC`-i; kui käik ei toeta vastavat käsku, lülitatakse tagasi `fsync`-ile. `fs_sync_dir` avab kausta `O_DIRECTORY`-iga ja teostab `F_FULLFSYNC`.
- `file_alloc` varru `F_PREALLOCATE`-i ja `F_PEOFPOSMODE`-i kasutades sihtotsani, esmalt nõutakse kooskõla, ebaõnnestumisel eemaldatakse kooskõlanõue ja proovitakse uuesti; `file_advise` lülitab `F_RDAHEAD`-iga järjestikuse eellugemist, `Advise::DontNeed` tagastab otse.

### MittemacOSi ristkompilatsioon

MittemacOSi sihtudel ei kompilde draivereid, võrgu- ja failmooduleid, eksporditakse ainult `MacError` ja `From<MacError> for io::Error`, `platform` moodul pole olemas. Ülemine tööruum suudab seetõttu Linuxis, Windowses ja muudes keskkondades teostada platvormisübergava kompideerimise ja kontrolli.
