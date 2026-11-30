[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio izpildes vides macOS aizmugure, tieši balstīta uz `kqueue` `kevent64` saskarni; vienkodola izpildes ciklam tā nodrošina topoloģijas un pakalpumu kvalitātes vadību, starptrādu pamošanu, ligzdu gatavības kešoti, TCP, UDP, Unix domēna ligzdas un pēc pieprasījuma palaietu failu pulku.

macOS nav `eventfd`, un ligzdām nevar uzsākt asinhronus iesniegumus. `hio_mac` ar vienu `kqueue` deskriptoru nes izpildes ciklu — iesniegšana, rašana un pamošana konverģē vienā ceļā; parastus failus `kqueue` nevar dzin, tos uztic pēc pieprasījuma palaietais failu pulka vadam.

## Pamatīpašības

- Viena deskriptora notikumu cikls: iesniegšana, novākšana un pamošanās kopā izmanto vienu `kqueue`; izmaiņas partijām pa 128 tiek nodotas kodolam un lasīti `EV_ERROR` atbilžu, notikumu partiju augšējaislimits ir tāds pats — 128.
- Malas izraisīta gatavība: pie pirmās pieņemšanas pagaidu saglabā `EVFILT_READ` un `EVFILT_WRITE` (`EV_CLEAR`), ko kopīgi iesniedz ar nākamo `submit_wait` reģistrāciju; stabilā stāvoklī saņemšana un sūtīšana vairs neiesniedz izmaiņas; katra ligzda tieši savienota ar `Rc<SockReady>` vienkodola kešu, karajā ceļā bez slēdzenejām.
- Pamošanās starp vadiem: `MacWake` tur kopīgu modrības karogu un reģistrēto `EVFILT_USER`; mērķa cikla darbības laikā tiek mainīts tikai karogs, un `NOTE_TRIGGER` tiek nosūtīts kodolā tikai tad, kad mērķis guļ vai ir gandrīz nogājis miegā.
- Servisa kvalitātes novietošana: `MacTopo` no `hw.perflevel*` interpretē veiktspējas un efektivitātes kodolus, novietojot iestata `pthread` servisa kvalitātes klasi un pievieno Mach kešatmiņas afinitātes norādu.
- Pēc izvēles failu pulks: `FsPool` palaižas pie pirmās faila darbības, darba vadi ar `QOS_CLASS_USER_INITIATED` uzturas veiktspējas kodolā, lai izvairītos no sinhronas spraugas maksājot starpklastera pamošanas aizkavi; kodols un darba vadi komunikē ar divām 128 baitu līmenētām vienas ražotājas vienas patērētājas gredzeniem, gredzenu šķivis ierobežoti vienā keša rindā (`FsOp` ≤ 48 baiši, `SubJob` un `DoneJob` ≤ 64 baiti), tukšās `OpenPath` un `IovSet` kastes atgriežas pulkā atkārtota izmantošanai.
- Sinhrona iznīcināšana: `MacFile` un `MacSock` `Drop` tieši cao noklusējuma `file_drop` / `sock_drop` izsaukuma vadā atbrīvo deskriptorus un gatavības reģistrāciju, neuzdod uzdevumus un nav atkarīgs no cikla darbības.
- Perpendikulāras funkcionalitātes šķēles: `net`, `tcp`, `udp`, `uds`, `fs` katra atsevišķi slēdzēta, un atbilstošas primitīvas tiek ieviestas pēc pieprasījuma.

## Funkcionalitātes slēdži

| Iezīmes nosaukums | Lieto kopā ar | Jaunās funkcionalitātes |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Tukša iezīme pēc noklusējuma | Nav | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Nav | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soketa gatavības tabula |
| `tcp` | `net` | `TcpDriver` implementācija, `connectx` savienojuma izveide, vektoru sūšana un saņemšana, pārvaldīta saņemšana pēc `kevent64_s::data` norādes |
| `udp` | `net` | `UdpDriver` implementācija, 64 pakšu partiju sūšana un saņemšana, ECN sūšana un saņemšana, savienota soketa galamērķa validācija |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` atomāra vairāku rokturu pārraudzīšana) |
| `fs` | Nav | `MacFile`, `FsOp`, `FsPool`, pilns asinhro failu kopums un `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nav | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/caurule) un `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Nav | `ShmDriver` un `MacShm` (`shm_open` + `mmap`) |
| `proc` | Nav | `ProcSpawnDriver` (`posix_spawnp` baltā saraksta mantošana, `Suspend`/`Resume`/`Kill`) |
| `tty` | Nav | `TtyDriver` un `MacRawGuard` |
| `signal` | Nav | `SignalDriver` un `MacSignal` (`EVFILT_SIGNAL`) |

Ja vienlaikus ir ieslēgtas gan `fs`, gan `tcp`, `MacDriver` papildus īsina `SendFileDriver`, izmantojot Darwin `sendfile`, lai faila intervālus nosūtītu ligzā.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, funkcionalitātes slēdži un crate saknes publiskā eksportēšana.
- `src/error.rs`: `MacError` un pārvēršana uz `io::Error`.
- `src/topo.rs`: `MacTopo` topoloģijas interpretācija un servisa kvalitātes novietošana, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: kopīgais modrības karogs un `EVFILT_USER` pamošanās īsinājums `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` un `kevent64` notikumu cikls.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ligzu adrešu kodējums un gatavības gaidīšana.
- `src/tcp.rs`: `TcpDriver`, `connectx` savienojums, vektoru saņemšana un sūtīšana, pārtvertā saņemšana un `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` sīpolu apstrāde un pakšu pa pakšu atkāpe.
- `src/uds.rs`: `UdsDriver`, Unix domēna adrešu kodējums un sena ceļa atpakaļiegūšana.
- `src/fs_pool.rs`: `FsPool`, viena producenta viena patērētāja aplis, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` un `SendFileDriver`.
- `examples/wake_cancel.rs`: pamošanās starp vadiem, palīgas iztukšošana, pagaidu iesniegumi un brīvā laika atpakaļiegūšana — demonstrācija.

## Lietošana un saskarnes

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/wake_cancel.rs`:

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

### Pamata vadītājs un pamošanās starp vadiem

- `MacPlatform` īsina `Platform`, `probe_topo` atgriež `MacTopo`, `new_driver` izveido ar esošo vadu saistītu `Rc<MacDriver>` un starp vadiem pārraidāmu `MacWake`. `MacDriver::new` ir ekvivalenti lietojams.
- `MacDriver` īsina `IoDriver`, sniedzot `flush_submit`, `submit_wait`, `reclaim_idle` un `local_wake`. `submit_wait(None)` gaida pabeigšanu, pamošanos vai signālu; `Some(d)` ierobežo gaidīšanas ilgumu; laika pārkāpumi, kas pārsniedz `i32::MAX` sekundes, tiek saīsināti.
- `MacDriver` papildus sniedz `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` un `register_aux_drain`. Ieslēdzot `net` tiek sniegti `ready_live_cnt` un `ready_seg_cnt`; ieslēdzot `fs` — `fs_pool_started` un `fs_pool`.
- `AuxDrain::drain` atgriež šajā ciklā apstrādāto ierakstu skaitu. `submit_wait` pirms gulēšanas un pēc atgriešanās katru reizi iztukšo reģistrētos avotus, tāpēc kodola vada iesniegtie ieraksti negaida taimeru, bet citu vadu iesniegtie ieraksti nonāk kopā ar pamošanos.
- `MacWake` īsina `RemoteWake`, un `wake` var izsaukt jebkurā vadā. Pēc roktura aizvēršanas izsaukums kļūst tukša darbība; ja mērķa cikls darbojas, tiek mainīts tikai kopīgais karogs, un `EVFILT_USER` tiek izraisīts tikai tad, kad mērķis ir brīvs.

### Topoloģijas noteikšana un pulkstenis

- `MacTopo` īsina `Topology`, lasa `hw.nperflevels` kā arī `hw.perflevel{level}.logicalcpu` un `hw.perflevel{level}.physicalcpu`, atzīmē līmeni nulli par veiktspējas kodolu un pārējos par efektivitātes kodoliem; ja šis koks nav pieejams, tiek pārgāts uz `hw.logicalcpu`, `hw.ncpu` un `hw.physicalcpu`.
- `pin_current` atbilstoši kodola tipam iestata `QOS_CLASS_USER_INTERACTIVE` vai `QOS_CLASS_UTILITY` un ar `thread_affinity_policy` ieraksta kešatmiņas afinitātes etiķeti; `pin_verify` atgriezt lasa afinitātes politiku, un, ja kodols neatbalsto izmeklēšanu, izmanto šī vada servisa kvalitātes norādi.
- `MacClock` īsina `Clock`; `now_ns` un `mono_now_ns` abi lasa `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Šo pulksteni nodrošina commpage; paraugņemšana neiet sistēmas izsaukumā un procesa mūža laikā paliek monotona.
- `platform` modulis pastāv tikai macOS kompilācijā; `IS_NATIVE` vienmēr ir patiess.

### Vispārējās ligzes un buferi

Jāieslēdz `net` funkcionalitāte.

- `UnboundSock` ietver deskriptoru, kas vēl nav piešķirts kādam cikliem; īsina `AsRawFd` un `AsFd`; ar `domain` un `sock_type` var apskatīt protokola ģimeni un tipu, un starp kodoliem to var pārvietot pēc vērtības.
- `MacSock` ir ligze, ko cikls jau ir pieņēmis; sniedz `raw_fd`, `domain`, `sock_type` un `AsRawFd`. Šis tips nevar pāriet starp vadiem; destrukcijas laikā gatavības vieta tiek atgriezta.
- `MacBufPool` sniedz `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` un `mapped_byte_cnt`; `MacManagedBuf` sniedz `len`, `cap`, `is_empty`, `class`, `as_slice` un īsina `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` un `SetLen`.
- `MacDriver` realizē `NetDriver`, piedāvājot `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` un noklusējuma `sock_drop`. Jauni deskriptori vienoti iestatīti kā nesabloķējoši ar `FD_CLOEXEC` un `SO_NOSIGPIPE`, un pēc `SockCfg` piemēroti adreses atkārtota izmantošana, `TCP_NODELAY`, saņemšanas/sūtīšanas buferi un `IPV6_V6ONLY`.
- Adrešu kodēšanā tiek ierakstīts `sin_len` vai `sin6_len`; atkodēšanas laikā vispirms tiek pārbaudīts, ka garums ir pietiekams, lai segtu adrešu ģimeni un atbilstošo variantu, tad tiek lasīti lauki.

### TCP pārsūtīšana un failu sūtīšana

- Ieslēdzot `tcp` funkcionalitāti, `MacDriver` īsina `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- `tcp_connect_with` prioritāri izsauc `connectx` un nosūta pirmo paketi kopā ar SYN; ja kodols to noraida, tiek pārgāts uz parasto `connect` ar sūtīšanu. Asinhrono savienojuma pabeigšanā `SO_ERROR` atšķir veiksmi no noraides.
- Vektoru saņemšanai un sūtīšanai tiek izmantots `readv` un `writev`; ne vairāk kā 16 `iovec` tiek ievietoti stogā, lielākam skaitam pārcelti uz krājumu ar `IOV_MAX` ierobežojumu. `tcp_send_zc` Darwin nav nulles kopēšanas ceļš — tas ir tāds pats kā `tcp_send`.
- `tcp_recv_managed` lasa gatavības notikumā ietverto baitsu norādi; pie vajadzības izmanto `FIONREAD` un vienu `MSG_PEEK`, lai pārbaudītu, pēc tam pēc norādas izmanto mazākā izmēra pulka bloku; ja norāde nav precīza, pulka bloks tiek atgriezts un cikls atkal ieiet gulēšanā.
- Ja vienlaikus ir ieslēgtas gan `fs`, gan `tcp`, `MacDriver::send_file_fd` un `SendFileDriver::send_file_raw` izmanto `sendfile`, lai pārvietotu faila intervālus. Kodols pie `EAGAIN` vai signāla pārtraukuma uzraksta arī jau pārvietoto baitsu skaitu, un cikls pēc tā virza nobīdi; nulles garuma pieprasījumi pirms izsaukuma tiek tūlīt atgrieztīti.

### UDP sīpolu apstrāde un ECN

Jāieslēdz `udp` funkcionalitāte.

- `MacDriver` īsina `UdpDriver`, kas ietver sinhrono konfigurāciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhrono viena pakša un sīpolu saņemšanu un sūtīšanu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kā arī neblokojošos ātros ceļus (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Viena sīpol augšējaislimits ir 64 datapakoti. `recvmsg_x` un `sendmsg_x` pirmajā izmantojumā tiek risināta ar `dlsym(RTLD_DEFAULT, ...)` un kešatmiņā processa līmenī; ja simbols nav pieejams vai atgriež `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, tiek atgriezts pakšu pa pakšu `recvmsg` un `sendmsg`. Atkļūdošā konfigurācijā iestatījums `HIO_MAC_UDP_NO_MSG_X` var piespiest izmantot atpakaļgaitas ceļu.
- `MsghdrX` tiek deklarēts atbilstoši XNU `struct msghdr_x`; kompilācijas laika apstiprinājumi nostiprina publiskā `msghdr` katra lauka nobīdi un kopējo izmēru un izlīdzinājumu pret šo struktūru.
- Saņēmēja pusē ar `IP_RECVTOS` vai `IPV6_RECVTCLASS` tiek lasīta katra pakša plūsmas klase, ņemot zemākās divas bitus kā ECN kodu; `set_tos_ecn` atsevišķi raksta `IP_TOS` un `IPV6_TCLASS`.
- Savienotas ligzes sīpolu sūtīšanā vispirms ar `getpeername` tiek izlasīts pretinieks un katrs pakots salīdzināts; nesakritībai tiek paziņots `EISCONN`, lai novērstu `sendmsg_x` klusās galapunkta adrešu ignorēšanu savienojuma ātrajā ceļā.
- `set_gro` pieņem pieprasījumu, bet apvienošanu neizpilda; `gso_max_seg` atgriež 1; `udp_send_gso` katru segmentu nodod kā atsevišķu datapaku sīpolu izsaukumam.

### Unix domēna ligzes

Jāieslēdz `uds` funkcionalitāte.

- `MacDriver` īsina `UdsDriver`, sniedzot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`.
- Ceļam jābūt ne tukšam failu sistēmas ceļam: abstrākts nosaukums ar pirmo NUL bāiti tiek noraidīts; iekšējs NUL un ceļš kopā ar beigu NUL, kas neietilpst `sun_path` garumā, arī izsauc kļūdu; kodēšanas laikā tiek rakstīts `sun_len`, kura garums seg adrešu ģimeni, ceļu un beigu NUL.
- `uds_bind`, sastopot `EADDRINUSE`, vispirms izmanto datapakas sondu, lai savienotu ar šo ceļu: tiek dzesti un mēģināts vēlreiz tikai tie senie ieraksti, kas joprojām ir ligzes faili un atgriež `ECONNREFUSED`; aktīvie klausītāji, parastie faili, katalogi un simboliskās saites paliek nemainīti.

### Faila darbības un diska pulks

Jāieslēdz `fs` funkcionalitāte.

- `MacFile` sniedz `raw_fd`, `AsRawFd` un `Debug`. Deskriptors tiek saglabāts kā `Rc<OwnedFd>`; iejoņotas darbības tur savus klonus, un pēc nākotnes atcelšanas un roktura izmetšanas to aizver pēdējais turētājs.
- `FsPool` tiek palaists pēc pieprasījuma ar `MacDriver::fs_pool`. `submit` atgriež `FsFuture`; `submit_batch` atgriež pēc ievades kārtības sakārtotu `Vec<FsFuture<R>>`, kuru izvade ir `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` un `worker_qos` tiek izmantoti novērošanai.
- `FsOp` sniedz `nop`, `callback` kā arī nesekurus konstruktorus `read_at` un `write_at`, kas prasa no izsaukuma puces garantēt, ka deskriptors un buferis paliek dzīvā stāvoklī. Ja nākotne tiek izmesta priekšlaicīgi, atbilstoši apļa vietas atcelšanas karogam notiek īsa pāreja; pamestā slodze tiek atstāta blakus vietai, un kodola vadu to atbrīvo, iztukšojot pabeigšanas notikumus.
- Starp kodola un darba vadu ir divi 256 vietu viena producenta viena patērētāja apļi, un divi indeksi katrs aizņem vienu 128 baītu kešatmiņas rindu; darba vadu pirms gulēšanas un kodola vadu pirms zvana izpilda `SeqCst` ģeiti, lai ARM64 izvairītos no uzkrājumu un ielādu pārkārtošanās, kas izraisītu pamošanās zudumu. Darba vadu noķer darbības paniku un publicē kļūdas pabeigumu, lai novērstu apļa vietu pastāvīgu zaudējumu.
- `MacDriver` realizē `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusējuma `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nav `O_DIRECT`; `direct_supported` atgriež patiesu — atverot ar `F_NOCACHE` tiek izslēgts šī deskriptora vienotais buferētais kešatmiņas režīms, un noraidot šo norādi atveršana izdodas neizdevīga; `no_cache` tikai mēģina izslēgt kešatmiņu. Parastie lasīšanas un rakstīšanas darbinājumi atsevišķi ar `pread` un `pwrite` tiek nodoti darba vadum, un vienreizējais garums nepārsniedz `i32::MAX`; rokturi ar `O_APPEND` izmanto `write`, jo XNU pie `pwrite` atmet pievienošanas semantiku.
- `file_sync`: `SyncMode::Data` un `SyncMode::Barrier` izmanto `F_BARRIERFSYNC`; `SyncMode::Full` izmanto `F_FULLFSYNC`; ja datnes neatbalsto atbilstošo komandu, tiek pārgāts uz `fsync`. `fs_sync_dir` atver katalogu ar `O_DIRECTORY` un izpilda `F_FULLFSYNC`.
- `file_alloc` ar `F_PREALLOCATE` un `F_PEOFPOSMODE` rezervē līdz mērķa galam vispirms prādot nepārtrauktību, un, ja tas neizdodas, mēģina bez tās; `file_advise` ar `F_RDAHEAD` ieslēdz secīgo iepriekšlasīšanu, bet `Advise::DontNeed` atgriežas tūlīt.

### Ne-macOS krustveida kompilācija

Ne-macOS mērķos netiek kompilēti vadītāja, tīkla un failu moduļi; tiek eksportēta tikai `MacError` un `From<MacError> for io::Error`, un `platform` modulis nav pieejams. Augšlīme darba zona tādējādi var pabeigt starpplatformas kompilāciju un pārbaudi Linux, Windows u. c. vidēs.
