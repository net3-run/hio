[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio-runtidens macOS-bakände, implementerad direkt på `kqueue`s `kevent64`-gränssnitt, tillhandahåller för en kärnbinden exekveringsloopp: topologi- och QoS-hantering, vakning mellan trådar, socket readiness-cache, TCP, UDP, Unix-domänsockets samt en filpool som startas vid behov.

macOS saknar `eventfd` och asynkrona inlämningar kan inte utföras mot socketar. `hio_mac` bär loopen på en enda `kqueue`-beskrivare; inlämning, skörd och vakning konvergerar till samma väg; vanliga filer kan inte drivas av `kqueue` och lämnas över till filpooltrådar som startas vid behov.

## Kärnfunktioner

- Händelseloop för en enda deskriptor: inskickning, skördning och väckning delar en `kqueue`; ändringar lämnas till kärnan i batchar om 128 poster och `EV_ERROR`-kvittenser läses, maxgränsen för händelsebatchar är också 128.
- Kanttriggad redo: vid första adaptionen buffras `EVFILT_READ` och `EVFILT_WRITE` (med `EV_CLEAR`) och registreras som ett samlat skick under nästa `submit_wait`-omgång; i stationärt läge skickas inga ytterligare ändringar. Varje socket har en direktkoppling till en kärnbinden `Rc<SockReady>`-cache och den varma vägen är låsfri.
- Trådöverskridande väckning: `MacWake` håller en delad vakenflagga och en registrerad `EVFILT_USER`; när målloopen kör ändras endast flaggan, först när målet sover eller är på väg att somna går `NOTE_TRIGGER` in i kärnan.
- QoS-placering: `MacTopo` tolkar prestanda- och effektivitetskärnor från `hw.perflevel*`; vid placering sätts `pthread`-QoS-klass och ett Mach-cacheaffinitetstips bifogas.
- Valfri diskpool: `FsPool` startas vid första filoperationen. Arbetstråden är pinad till prestandakärnor med `QOS_CLASS_USER_INITIATED` för att undvika att synkrona utbrott betalar vakningslatens över kärnkluster. Kärnan och arbetstråden kommunicerar via två 128-byte-alignade ringar med en producent och en konsument vardera; ringarna är begränsade till en enda cache-rad (`FsOp` ≤ 48 byte, `SubJob` och `DoneJob` ≤ 64 byte) och lediga `OpenPath`- respektive `IovSet`-boxar återanvänds via poolen.
- Synkron destruktion: `Drop` för `MacFile` och `MacSock` frigör direkt via standard `file_drop` / `sock_drop` beskrivaren och readiness-registreringen i den anropande tråden, utan att tilldela uppgifter eller bero på att loopen är i körning.
- Ortogonala funktionsdelar: `net`, `tcp`, `udp`, `uds`, `fs` grindas var för sig och motsvarande primitiver introduceras vid behov.

## Funktionsgrindar

| Egenskapsnamn     | Samkopplad aktivering | Nya funktioner                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Tom funktionsmängd (standard) | Inga | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Inga     | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabell för redo socketar                |
| `tcp`      | `net`    | `TcpDriver`-implementation, `connectx`-anslutning, vektorbaserad sändning och mottagning, hanterad paketmottagning enligt `kevent64_s::data`-antydningar |
| `udp`      | `net`    | `UdpDriver`-implementation, sändning och mottagning av 64 paket i partier, ECN-sändning och -mottagning, destinationsvalidering för anslutna socketar |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomär överföring av flera handtag via `SCM_RIGHTS`)          |
| `fs`       | Inga     | `MacFile`, `FsOp`, `FsPool`, komplett asynkron filhantering, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Inga     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rör) och `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Inga     | `ShmDriver` och `MacShm` (`shm_open` + `mmap`) |
| `proc`     | Inga     | `ProcSpawnDriver` (vitlistbaserad arv med `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty`      | Inga     | `TtyDriver` och `MacRawGuard` |
| `signal`   | Inga     | `SignalDriver` och `MacSignal` (`EVFILT_SIGNAL`) |

När både `fs` och `tcp` är aktiverade implementerar `MacDriver` dessutom `SendFileDriver` och skickar filintervall till sockets via Darwin `sendfile`.

## Filstruktur

- `src/lib.rs`: modulorganisation, funktionsgrindar och offentliga exporter från crate-roten.
- `src/error.rs`: `MacError` och konvertering till `io::Error`.
- `src/topo.rs`: `MacTopo`-topologitolkning och QoS-placering, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delad vakenflagga och implementering av `MacWake` för väckning via `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` och `kevent64`-händelseloopen.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socketadresskodning och beredskapsväntan.
- `src/tcp.rs`: `TcpDriver`, `connectx`-anslutning, vektorsändning/-mottagning, hanterad mottagning och `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, batchning med `recvmsg_x`/`sendmsg_x` och fallback per paket.
- `src/uds.rs`: `UdsDriver`, Unix-domänadresskodning och återvinning av gamla sökvägar.
- `src/fs_pool.rs`: `FsPool`, ring med en producent och en konsument, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` och `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstration av trådöverskridande väckning, hjälpdränering, mellanlagrad inskickning och återvinning vid tomgång.

## Användning och gränssnitt

Följande kompletta körbara exempel motsvarar `examples/wake_cancel.rs`:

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

### Grundläggande drivrutin och trådöverskridande väckning

- `MacPlatform` implementerar `Platform`, `probe_topo` returnerar `MacTopo`, `new_driver` skapar en `Rc<MacDriver>` bunden till den aktuella tråden och en trådöverskridande överförbar `MacWake`. `MacDriver::new` kan användas på motsvarande sätt.
- `MacDriver` implementerar `IoDriver` och tillhandahåller `flush_submit`, `submit_wait`, `reclaim_idle` och `local_wake`. `submit_wait(None)` väntar till slutförande, väckning eller signal; `Some(d)` begränsar väntetiden; tidsgränser över `i32::MAX` sekunder kapas.
- `MacDriver` har dessutom `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` och `register_aux_drain`. Med `net` aktiverat tillhandahålls `ready_live_cnt` och `ready_seg_cnt`; med `fs` aktiverat tillhandahålls `fs_pool_started` och `fs_pool`.
- `AuxDrain::drain` returnerar antalet poster som behandlats i denna omgång. `submit_wait` tömmer registrerade källor en gång före sömn och en gång efter återkomst, så poster som kärntråden skjuter in behöver inte vänta på en timer, medan poster som andra trådar skjuter in anländer tillsammans med väckningen.
- `MacWake` implementerar `RemoteWake`, och `wake` kan anropas från vilken tråd som helst. Efter att handtaget stängts blir anrop till en no-op; när målloopen kör sätts endast den delade flaggan, och `EVFILT_USER` utlöses först när målet är ledigt.

### Topologiprobning och klocka

- `MacTopo` implementerar `Topology` och läser `hw.nperflevels` samt `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; nivå noll markeras som prestandakärnor och övriga som effektivitetskärnor. Om trädet saknas faller den tillbaka på `hw.logicalcpu`, `hw.ncpu` och `hw.physicalcpu`.
- `pin_current` ställer in `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` beroende på kärntyp och skriver cacheaffinitetsetikett med `thread_affinity_policy`; `pin_verify` läser tillbaka affinitetspolicyn och använder, när kärnan inte stöder frågan, denna tråds QoS-tips i stället.
- `MacClock` implementerar `Clock`, och både `now_ns` och `mono_now_ns` läser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Klockan tillhandahålls av commpage, sampling går inte in i ett systemanrop och den förblir monoton under processens livstid.
- Modulen `platform` finns endast i macOS-byggen, och `IS_NATIVE` är alltid sant.

### Generiska sockets och buffertar

Kräver att funktionen `net` är aktiverad.

- `UnboundSock` kapslar in en deskriptor som ännu inte tillhör någon loop, implementerar `AsRawFd` och `AsFd`, låter `domain` och `sock_type` visa protokollfamilj och typ, och kan flyttas mellan kärnor som ett värde.
- `MacSock` är en socket som redan adopterats av loopen och tillhandahåller `raw_fd`, `domain`, `sock_type` och `AsRawFd`. Typen får inte flyttas mellan trådar och återlämnar beredskapsplatsen vid destruktion.
- `MacBufPool` tillhandahåller `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` och `mapped_byte_cnt`; `MacManagedBuf` tillhandahåller `len`, `cap`, `is_empty`, `class`, `as_slice` och implementerar `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` och `SetLen`.
- `MacDriver` implementerar `NetDriver` och tillhandahåller `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` samt standard `sock_drop`. Nya beskrivare sälls enhetligt som icke-blockerande med `FD_CLOEXEC` och `SO_NOSIGPIPE`; enligt `SockCfg` appliceras adressåteranvändning, `TCP_NODELAY`, sänd-/mottagningsbuffertstorlekar samt `IPV6_V6ONLY`.
- Adresskodning skriver `sin_len` eller `sin6_len`; vid avkodning kontrolleras först att längden räcker för att täcka adressfamilj och motsvarande variant, därefter läses fälten.

### TCP-transport och filutskick

- Med funktionen `tcp` aktiverad implementerar `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` och `tcp_shutdown`.
- `tcp_connect_with` anropar i första hand `connectx` och skickar första paketet med SYN; om kärnan avvisar anropet faller den tillbaka på vanlig `connect` följt av sändning. När asynkron anslutning slutförts skiljer `SO_ERROR` framgång från avslag.
- Vektorsändning och -mottagning använder `readv` och `writev`; upp till 16 `iovec` läggs på stacken, fler flyttas till heapen och begränsas av `IOV_MAX`. `tcp_send_zc` har ingen zero-copy-väg på Darwin och är identisk med `tcp_send`.
- `tcp_recv_managed` läser den byte-hint som beredskapshändelsen bär, verifierar vid behov med `FIONREAD` och en `MSG_PEEK`, och lånar sedan ett poolblock av minsta storlek enligt tipset; om tipset inte slår in återlämnas poolblocket och funktionen går tillbaka till vila.
- När både `fs` och `tcp` är aktiverade använder `MacDriver::send_file_fd` och `SendFileDriver::send_file_raw` `sendfile` för att flytta filintervall. Kärnan skriver även ut antalet framflyttade byte vid `EAGAIN` eller avbrott av signal, och loopen avancerar offset enligt detta; nollängdsförfrågningar returneras direkt före anropet.

### UDP-batchning och ECN

Kräver att funktionen `udp` är aktiverad.

- `MacDriver` implementerar `UdpDriver`, med synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkelpaket- och batchsändning/-mottagning (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt icke-blockerande snabbvägar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maxgränsen per batch är 64 datagram. `recvmsg_x` och `sendmsg_x` slås upp via `dlsym(RTLD_DEFAULT, ...)` vid första användningen och cachelagras per process; om symbolen saknas eller returnerar `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` faller den tillbaka på `recvmsg` och `sendmsg` per paket. I felsökningsbyggen kan `HIO_MAC_UDP_NO_MSG_X` anges för att tvinga fram reservvägen.
- `MsghdrX` deklareras enligt XNU:s `struct msghdr_x`, och kompileringstidsassertioner fäster varje fältförskjutning i den publika `msghdr` samt strukturens storlek och justering vid den strukturen.
- Mottagningssidan läser varje pakets trafikklass via `IP_RECVTOS` eller `IPV6_RECVTCLASS` och tar de två låga bitarna som ECN-kodpunkt; `set_tos_ecn` skriver till `IP_TOS` respektive `IPV6_TCLASS`.
- Batchsändning på anslutna sockets läser först ut motparten med `getpeername` och jämför per paket; vid avvikelse rapporteras `EISCONN`, så att `sendmsg_x` inte tyst ignorerar destinationsadressen på den anslutna snabbvägen.
- `set_gro` accepterar begäran men utför ingen sammanslagning, `gso_max_seg` returnerar 1; `udp_send_gso` lämnar varje segment som ett fristående datagram till batchanropet.

### Unix-domänsockets

Kräver att funktionen `uds` är aktiverad.

- `MacDriver` implementerar `UdsDriver` och tillhandahåller `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` och `uds_shutdown`.
- Sökvägen måste vara en icke-tom filsystemssökväg: abstrakta namn med NUL som första byte avvisas, och interna NUL-tecken samt sökvägar som tillsammans med avslutande NUL inte får plats i `sun_path`-längden ger också fel; vid kodning skrivs `sun_len`, och längden täcker adressfamilj, sökväg och avslutande NUL.
- När `uds_bind` stöter på `EADDRINUSE` ansluter den först till sökvägen med en datagram-prob: endast föråldrade poster som fortfarande är socketfiler och returnerar `ECONNREFUSED` tas bort och försöket görs om; aktiva lyssnare, vanliga filer, kataloger och symboliska länkar lämnas orörda.

### Filoperationer och diskpool

Kräver att funktionen `fs` är aktiverad.

- `MacFile` tillhandahåller `raw_fd`, `AsRawFd` och `Debug`. Deskriptorn lagras som `Rc<OwnedFd>`, pågående operationer håller sin egen klon, och efter att en future avbrutits och handtaget släppts stängs den fortfarande av den sista ägaren.
- `FsPool` startas på begäran av `MacDriver::fs_pool`. `submit` returnerar `FsFuture`, `submit_batch` returnerar en `Vec<FsFuture<R>>` ordnad enligt indata, och deras utdata är alla `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` och `worker_qos` används för observerbarhet.
- `FsOp` tillhandahåller `nop`, `callback` samt de osäkra konstruktorerna `read_at` och `write_at`, som kräver att anroparen garanterar att deskriptor och buffert lever. När en future släpps i förtid kortsluts den enligt ringfackets avbrytflagga; den övergivna nyttolasten parkeras intill facket och frigörs av kärntråden när slutförandehändelserna töms.
- Mellan kärn- och arbetstrådar finns två ringar med en producent och en konsument och 256 fack, och de två indexen upptar var sin 128-byte-cacherad; arbetstråden utför en `SeqCst`-barriär före sömn och kärntråden före signalering, vilket undviker att omordning av lagringar och laddningar på ARM64 tappar bort väckningen. Arbetstråden fångar upp panik i operationer och publicerar ett felresultat, vilket undviker att ringfack förloras permanent.
- `MacDriver` implementerar `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` och `fs_read_dir`.
- Darwin saknar `O_DIRECT`; `direct_supported` returnerar sant, och vid öppning stängs deskriptorns enhetliga buffertcache av med `F_NOCACHE`; att avvisa detta tips får öppningen att misslyckas; `no_cache` stänger bara av cachen i bästa möjliga mån. Vanliga läsningar och skrivningar lämnas till arbetstrådar med `pread` respektive `pwrite`, och en enskild längd överstiger inte `i32::MAX`; handtag med `O_APPEND` använder i stället `write`, eftersom XNU kastar bort append-semantiken vid `pwrite`.
- `file_sync`:s `SyncMode::Data` och `SyncMode::Barrier` går via `F_BARRIERFSYNC`, `SyncMode::Full` via `F_FULLFSYNC`; om volymen inte stöder motsvarande kommando faller den tillbaka på `fsync`. `fs_sync_dir` öppnar katalogen med `O_DIRECTORY` och utför sedan `F_FULLFSYNC`.
- `file_alloc` reserverar fram till målslutet med `F_PREALLOCATE` och `F_PEOFPOSMODE`, begär först sammanhängande utrymme och försöker igen utan sammanhängande krav om det misslyckas; `file_advise` slår på/av sekventiell förläsning med `F_RDAHEAD`, och `Advise::DontNeed` returnerar direkt.

### Korsbygge för icke-macOS

För icke-macOS-mål kompileras inte drivrutins-, nätverks- och filmodulerna; endast `MacError` och `From<MacError> for io::Error` exporteras, och modulen `platform` finns inte heller. Den överordnade arbetsytan kan därför utföra plattformsoberoende kompilering och kontroll i miljöer som Linux och Windows.
