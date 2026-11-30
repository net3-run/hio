[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS-efni hio-runtíma, beint framkvæmt á `kevent64` gögnvörunni `kqueue`, veitir einkjarna keyrsluhringi toppólógu- og gæðastýringu, vakningu milli þráða, sokk-tilbúnaðarsafnað, TCP, UDP, Unix-svæðissokka og skráarsafnað sem vaknar eftir beiðni.

macOS hefur ekki `eventfd` og getur ekki sent óvinsamlegar innfærslur á sokka. `hio_mac` notar einn `kqueue`-lýsara sem birtingastað hringjarinnar; innfærsla, innsöfnun og vakning ganga allir í gegnum sömu braut; venjulegir skrár geta ekki verið knúnir af `kqueue` og eru gefnar í hönd skráarsafnaðarþráðar sem vaknar eftir beiðni.

## Kjarnaeinkenni

- Atburðalúppa með einni lýsingu: innsending, uppskera og vakning deila einum `kqueue`; breytingum er skilað til kjarnans í lotum af 128 og `EV_ERROR` kvittanir eru lesnar, atburðalotur eru að hámarki 128.
- Skautahrafið tilbúnaður: við fyrstu upptöku eru `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`) geymdar til tíðis og skráðar samstundis við næstu `submit_wait` umferð; sending og móttöka í stöðuhálsi senda ekki framar breytingar; hver soki er beint tengdur `Rc<SockReady>` safnaðarsafnað einum kjarna, heitur leiðin án spenna.
- Þverþráða vakning: `MacWake` heldur á sameiginlegu vakandimerki og skráðu `EVFILT_USER`; þegar marklúppan er í keyrslu er aðeins merkinu breytt, og aðeins þegar markið sefur eða er að fara að sofa er `NOTE_TRIGGER` látið ganga inn í kjarnann.
- Þjónustugæðastaðsetning: `MacTopo` greinir afkastakjarna og skilvirknikjarna úr `hw.perflevel*`, stillir `pthread` þjónustugæðaflokk við staðsetningu og bætir við Mach-ábendingu um skyndiminnisnálægð.
- Valkvæður diskasafnaður: `FsPool` vaknar við fyrstu skráardeild, vinnuþráður íbýr afköstukjarna með `QOS_CLASS_USER_INITIATED`, til að forðast samstillt spretti sem greiðir vakningarskekkju yfir klústa; kjarninn og vinnuþráður samskiptast með tveimur 128-byta samhægðum einum framleiðandi einum neytanda hringum, hringaslóðir takmarkaðar að einni safnaðarslóð (`FsOp` ≤ 48 börum, `SubJob` og `DoneJob` ≤ 64 börum), tómir `OpenPath` og `IovSet` safnir fara aftur í safnað til endurnýtingar.
- Samstillt niðurrifun: `Drop` fyrir `MacFile` og `MacSock` frjálsar lýsara og tilbúnaðarskráning beint í gegnum sjálfgefn `file_drop` / `sock_drop` í boðandiþráð, án þess að skipta út verkefnum eða reiða á hringkeyrslu.
- Réttstæðar einkennissneiðar: `net`, `tcp`, `udp`, `uds` og `fs` eru hvert um sig hliðað og taka inn samsvarandi frumaðgerðir eftir þörf.

## Einkennishlið

| Eiginleiknafn     | Samvirkt virkjun | Nýjar getur                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Sjálfgefinn tómur eiginleiki | Ekkert | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Ekkert | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sokkurklártafla                                |
| `tcp`      | `net`    | útfærsla `TcpDriver`, `connectx` tengingarupphaf, vektor-I/O, stjórnuð mottátak samkvæmt vísun í `kevent64_s::data`                    |
| `udp`      | `net`    | útfærsla `UdpDriver`, forfærsla 64 pakka, ECN sendimóttöka, skýring á áfangastaði tengdss sokk                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atómsamflutningur fleiri handfanga með `SCM_RIGHTS`)                                    |
| `fs`       | Ekkert | `MacFile`, `FsOp`, `FsPool`, fullt ósamhliða skráakerfi og `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Ekkert | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pípur) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Ekkert | `ShmDriver` og `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Ekkert | `ProcSpawnDriver` (hvítlista arf `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Ekkert | `TtyDriver` og `MacRawGuard`                                                                         |
| `signal`   | Ekkert | `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Þegar `fs` og `tcp` eru virk samtímis innleiðir `MacDriver` einnig `SendFileDriver` og sendir skráarbil inn í socket gegnum Darwin `sendfile`.

## Skráaskipan

- `src/lib.rs`: einingaskipulag, einkennishlið og opinber útflutningur crate-rótar.
- `src/error.rs`: `MacError` og umbreyting í `io::Error`.
- `src/topo.rs`: `MacTopo` staðfræðigreining og þjónustugæðastaðsetning, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: sameiginlegt vakandimerki og `EVFILT_USER` vakningarinnleiðing `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` og `kevent64` atburðalúppa.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-vistfangskóðun og bið eftir tilbúnum.
- `src/tcp.rs`: `TcpDriver`, `connectx` tenging, vektorsending og -móttaka, stýrð móttaka og `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, lotuvinnsla `recvmsg_x`/`sendmsg_x` og afturhvarf fyrir hvern pakka.
- `src/uds.rs`: `UdsDriver`, Unix-lén vistfangskóðun og endurheimt úreltra slóða.
- `src/fs_pool.rs`: `FsPool`, hringrás með einum framleiðanda og einum neytanda, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` og `SendFileDriver`.
- `examples/wake_cancel.rs`: sýnishorn af þverþráða vakningu, hjálpartæmingu, biðminnisinnsendingu og aðgerðalausri endurheimt.

## Notkun og viðmót

Eftirfarandi fullkomlega keyranlegt dæmi samsvarar `examples/wake_cancel.rs`:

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

### Grunnrekill og þverþráða vakning

- `MacPlatform` innleiðir `Platform`, `probe_topo` skilar `MacTopo`, `new_driver` býr til `Rc<MacDriver>` bundið núverandi þræði og `MacWake` sem má flytja milli þráða. `MacDriver::new` er jafngilt og tiltækt.
- `MacDriver` innleiðir `IoDriver` og býður upp á `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` bíður þar til lokið er, vaknað er eða merki berst, `Some(d)` takmarkar biðtímann; tímamörk lengri en `i32::MAX` sekúndur eru stytt.
- `MacDriver` hefur einnig `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Þegar `net` er virkt er boðið upp á `ready_live_cnt` og `ready_seg_cnt`; þegar `fs` er virkt er boðið upp á `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` skilar fjölda færslna sem unnar voru í þessari umferð. `submit_wait` tæmir skráðar uppsprettur einu sinni fyrir svefn og aftur eftir að það snýr til baka, þannig að færslur sem kjarnaþráðurinn ýtir inn þurfa ekki að bíða tímamælis, og færslur sem aðrir þræðir ýta inn berast með vakningunni.
- `MacWake` innleiðir `RemoteWake`, má kalla `wake` á hvaða þræði sem er. Eftir að handfangið er lokað verður kallið aðgerðalaust; þegar marklúppan er í keyrslu er aðeins sameiginlega merkinu breytt, og aðeins þegar markið er aðgerðalaust er `EVFILT_USER` kveikt.

### Staðfræðikönnun og klukka

- `MacTopo` innleiðir `Topology`, les `hw.nperflevels` auk `hw.perflevel{level}.logicalcpu` og `hw.perflevel{level}.physicalcpu`, merkir stig núll sem afkastakjarna og hin sem skilvirknikjarna; þegar þetta tré vantar er fallið aftur á `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` stillir `QOS_CLASS_USER_INTERACTIVE` eða `QOS_CLASS_UTILITY` eftir kjarnategund og skrifar skyndiminnisnálægðarmerki með `thread_affinity_policy`; `pin_verify` les nálægðarstefnuna til baka og notar þjónustugæðaábendingu þessa þráðs þegar kjarninn styður ekki fyrirspurn.
- `MacClock` innleiðir `Clock`, `now_ns` og `mono_now_ns` lesa bæði `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Þessi klukka er veitt af commpage, sýnataka fer ekki inn í kerfiskall og helst einhneig í líftíma ferlisins.
- `platform` einingin er aðeins til staðar í macOS byggingum, `IS_NATIVE` er ávallt satt.

### Almenn socket og biðminni

`net` einkennið þarf að vera virkt.

- `UnboundSock` umlykur lýsingu sem er ekki enn orðin hluti af lúppu, innleiðir `AsRawFd` og `AsFd`, hægt er að skoða samskiptafjölskyldu og tegund með `domain`, `sock_type`, og flytja hann milli kjarna eftir gildi.
- `MacSock` er socket sem lúppa hefur þegar ættleitt, býður `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Þessi tegund er ekki færanleg milli þráða og skilar tilbúnu hólfi við eyðingu.
- `MacBufPool` býður `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `MacManagedBuf` býður `len`, `cap`, `is_empty`, `class`, `as_slice`, og innleiðir `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` útfærir `NetDriver`, veitir `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og sjálfgefn `sock_drop`. Nýir lýsarar eru samstundir settir á óvinnandi, `FD_CLOEXEC` og `SO_NOSIGPIPE`, og geymd samkvæmt `SockCfg` með endurnýtingu netfangana, `TCP_NODELAY`, sendi- og móttöku búnaðarsafnað og `IPV6_V6ONLY`.
- Vistfangskóðun skrifast í `sin_len` eða `sin6_len`; við afkóðun er fyrst staðfest að lengdin nægi fyrir vistfangafjölskylduna og samsvarandi afbrigði, síðan er sviðunum lesið.

### TCP-flutningur og sending skráa

- Þegar `tcp` einkennið er virkt innleiðir `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` kallar fyrst `connectx` og sendir fyrsta pakkann með SYN; þegar kjarninn hafnar því fellur það aftur á venjulegt `connect` með sendingu. Þegar ósamstilltri tengingu er lokið er árangur og höfnun greind með `SO_ERROR`.
- Vektorsending og -móttaka notar `readv` og `writev`; allt að 16 `iovec` eru á staflanum, umfram það er flutt á hrúguna og takmarkað af `IOV_MAX`. `tcp_send_zc` hefur ekki núllafritsslóð á Darwin og er eins og `tcp_send`.
- `tcp_recv_managed` les bætavísbendinguna sem tilbúinn atburður ber, endurskoðar hana þegar þörf krefur með `FIONREAD` og einum `MSG_PEEK`, og lánar síðan minnstu mögulegu sundlaugarblokk samkvæmt vísbendingunni; þegar vísbendingin stenst ekki er blokkinni skilað í sundlaugina og sofnað á ný.
- Þegar `fs` og `tcp` eru virk samtímis nota `MacDriver::send_file_fd` og `SendFileDriver::send_file_raw` `sendfile` til að flytja skráarbil. Kjarninn skrifar líka þann fjölda bæta sem þegar hefur verið fluttur við `EAGAIN` eða truflun vegna merkis, og lúppan færir skráarstöðuna áfram í samræmi við það; beiðni um núll lengd skilar sér beint fyrir kallið.

### UDP-lotuvinnsla og ECN

`udp` einkennið þarf að vera virkt.

- `MacDriver` innleiðir `UdpDriver`, sem felur í sér samstilltar stillingar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ósamstilltar einpakka- og lotusendingar og -móttökur (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ótálmandi hraðslóðir (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Hver lota er að hámarki 64 gagnapakkar. `recvmsg_x` og `sendmsg_x` eru leyst við fyrstu notkun með `dlsym(RTLD_DEFAULT, ...)` og skyndiminnuð á hvern feril; ef táknið vantar eða skilar `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` er fallið aftur á `recvmsg` og `sendmsg` fyrir hvern pakka. Í villuleitarbyggingum má setja `HIO_MAC_UDP_NO_MSG_X` til að þvinga afturhvarfssloðina.
- `MsghdrX` er skilgreint í samræmi við `struct msghdr_x` XNU, og þýðingartíma fullyrðingar festa hverja reitahliðrun opinbers `msghdr`, auk heildarstærðar og jöfnunar, við þá byggingu.
- Móttökuhliðin les umferðarflokk hvers pakka gegnum `IP_RECVTOS` eða `IPV6_RECVTCLASS` og tekur neðstu tvo bitana sem ECN-kóðapunkt; `set_tos_ecn` skrifar í `IP_TOS` og `IPV6_TCLASS` hvort fyrir sig.
- Lotusending tengdra socket-a les fyrst jafningjann með `getpeername` og ber hann saman fyrir hvern pakka; ef hann passar ekki er skilað `EISCONN`, svo `sendmsg_x` hunsar ekki áfangastaðinn þegjandi á hraðslóð tengingarinnar.
- `set_gro` tekur við beiðni en framkvæmir enga samruna, `gso_max_seg` skilar 1; `udp_send_gso` sendir hvern hluta sem sjálfstæðan gagnapakka í lotukallið.

### Unix-lén socket

`uds` einkennið þarf að vera virkt.

- `MacDriver` innleiðir `UdsDriver` og býður `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Slóðin verður að vera ekki tóm skráarkerfisslóð: óhlutbundin nöfn þar sem fyrsta bætið er NUL eru hafnað, innri NUL og slóðir ásamt lokandi NUL sem komast ekki fyrir í `sun_path` að lengd eru einnig villur; í kóðun er `sun_len` skrifað og lengdin nær yfir vistfangafjölskyldu, slóð og lokandi NUL.
- Þegar `uds_bind` rekst á `EADDRINUSE` tengist það fyrst slóðinni með gagnapakkasond: aðeins úreltar færslur sem enn eru socket-skrár og skila `ECONNREFUSED` eru eytt og reynt aftur, virkir hlustendur, venjulegar skrár, möppur og táknpóstar (symlinks) haldast óbreyttir.

### Skráaraðgerðir og disksundlaug

`fs` einkennið þarf að vera virkt.

- `MacFile` býður `raw_fd`, `AsRawFd` og `Debug`. Lýsingar eru geymdar sem `Rc<OwnedFd>`; aðgerðir sem eru í gangi eiga sínar eigin klónir, og eftir að future er afturkallað og handfanginu hent er lokað af síðasta eigandanum.
- `FsPool` er ræst eftir þörf af `MacDriver::fs_pool`. `submit` skilar `FsFuture`, `submit_batch` skilar `Vec<FsFuture<R>>` í röð samkvæmt inntaki, úttak þeirra er alltaf `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` eru notuð til að fylgjast með.
- `FsOp` býður `nop`, `callback`, auk óöruggra smiðja `read_at`, `write_at` þar sem kallandinn verður að tryggja að lýsingin og biðminnið haldist lifandi. Ef future er hent snemma er farið stutta leið með hættumerki hringrásarhólfs; yfirgefin hleðsla bíður við hlið hólfsins og kjarnaþráðurinn losar hana þegar tæmingaratburðurinn kemur.
- Milli kjarnaþráðsins og verkþráða eru tvær 256-hólfa hringrásir með einum framleiðanda og einum neytanda, hvor vísirinn tekur eina 128 bæta skyndiminnislínu; áður en verkþræðir sofna og áður en kjarnaþráðurinn bankar á bjölluna er framkvæmd `SeqCst` girðing til að koma í veg fyrir að endurröðun geymslu og hleðslu á ARM64 tapi vakningunni. Verkþræðir grípa panic í aðgerðum og birta lok með villu, svo hringrásarhólf glatist ekki varanlega.
- `MacDriver` útfærir `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefn `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin hefur ekkert `O_DIRECT`; `direct_supported` skilar satt. Við opnun er `F_NOCACHE` notað til að slökkva á sameiginlega biðminnisskyndiminninu fyrir lýsinguna; að hafna þeirri ábendingu myndi gera opnunina að mistökum. `no_cache` reynir aðeins að slökkva á skyndiminninu. Venjuleg les- og skrif eru send til verkþráða með `pread` og `pwrite` hvort fyrir sig; einstök lengd fer ekki yfir `i32::MAX`. Handföng með `O_APPEND` nota `write` í staðinn, því XNU myndi henda viðbótarvirkninni á `pwrite`.
- `SyncMode::Data` og `SyncMode::Barrier` í `file_sync` nota `F_BARRIERFSYNC`, `SyncMode::Full` notar `F_FULLFSYNC`; ef bindið styður ekki viðkomandi skipun er fallið aftur á `fsync`. `fs_sync_dir` opnar möppuna með `O_DIRECTORY` og keyrir síðan `F_FULLFSYNC`.
- `file_alloc` notar `F_PREALLOCATE` og `F_PEOFPOSMODE` til að taka frá til enda marksins, krefst fyrst samfellu; ef það mistekst er reynt aftur án samfellu. `file_advise` notar `F_RDAHEAD` til að kveikja og slökkva á raðbundinni forlestur og `Advise::DontNeed` skilar beint.

### Þverbygging fyrir önnur stýrikerfi en macOS

Í markstýrikerfum sem eru ekki macOS eru rekil-, net- og skráareiningar ekki þýddar; aðeins eru flutt út `MacError` og `From<MacError> for io::Error`, og `platform` einingin er ekki til. Vinnusvæðið sem stendur ofar getur því lokið þverkerfis þýðingu og athugun í Linux, Windows og öðrum umhverfum.
