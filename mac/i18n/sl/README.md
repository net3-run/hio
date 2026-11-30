[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS ozadje hio delovnega časa, neposredno izpeljano na podlagi vmesnika `kevent64` v `kqueue`, ki enojedrnemu izvajalnemu krogu zagotavlja upravljanje topologije in kakovosti storitve, mednitno budenje, predpomnilnik pripravljenosti natežev, TCP, UDP, nateže v Unix domenskem prostoru ter po potrebi zagnan datotečni bazen.

macOS nima `eventfd` in ne omogoča asinhronih oddaj na natežih. `hio_mac` z enim samim opisovalcem `kqueue` nosi krog; oddaja, nabiranje in budenje so zbrani v eno samo pot. Običajnih datotek ne more pogoniti `kqueue`, zato so prepuščene delovnim nitim datotečnega bazena, ki se po potrebi zaženejo.

## Ključne značilnosti

- Zanka dogodkov z enim deskriptorjem: oddaja, pobiranje in zbujanje si delijo en `kqueue`; spremembe se jedru posredujejo v serijah po 128, ob tem pa se preberejo potrdila `EV_ERROR`. Tudi serija dogodkov je omejena na 128.
- Rojstveno sprožena pripravljenost: ob prvem prevzemu se začasno shranita `EVFILT_READ` in `EVFILT_WRITE` (`EV_CLEAR`), z naslednjo serijo `submit_wait` pa se registracije pošljejo skupaj; v stabilnem stanju prejem in oddaja več ne oddajata sprememb. Vsak natež je neposredno povezan z enojedrnim predpomnilnikom `Rc<SockReady>`, vroča pot je brez zaklepov.
- Zbujanje med nitmi: `MacWake` hrani skupno zastavico budnosti in registriran `EVFILT_USER`; ko ciljna zanka teče, spremeni le zastavico, v jedro pa z `NOTE_TRIGGER` vstopi šele, ko ciljna zanka spi ali naj bi zaspala.
- Razporejanje glede na kakovost storitve: `MacTopo` iz `hw.perflevel*` razčleni zmogljivostna in učinkovita jedra, ob razporeditvi nastavi razred kakovosti storitve `pthread` in doda namig afinitete predpomnilnika Mach.
- Izbiren diskovni bazen: `FsPool` se zažene ob prvi datotečni operaciji, delovne niti so razporejene na jedra za zmogljivost s prednostnim razredom `QOS_CLASS_USER_INITIATED`, s čimer se izognemo zakasnitvam medskupinskega budjenja ob sinhronih izbruhih; jedro in delovne niti komunicirata prek dveh enoproizvajalcev–enopotrpotnikovih kol, poravnanih na 128 bajtov, pri čemer je velikost kol omejena na en predpomnilniški vrst (`FsOp` ≤ 48 B, `SubJob` in `DoneJob` ≤ 64 B), prosti `OpenPath` in `IovSet` škatle se vrnejo v bazen za ponovno uporabo.
- Sinhrono uničevanje: `Drop` za `MacFile` in `MacSock` prek privzete `file_drop` / `sock_drop` sprostijo opisovalce in prijave pripravljenosti neposredno v klični niti, ne dodeljujeta naloge in nista odvisna od izvajanja kroga.
- Neodvisni sklopi značilnosti: `net`, `tcp`, `udp`, `uds` in `fs` so ločeno pogojeni in po potrebi vključijo ustrezne primitive.

## Pogojevanje z značilnostmi

| Ime lastnosti | Hkrati omogoči | Nove zmogljivosti |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Privzeta prazna lastnost | Nič | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Nič | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela pripravljenosti vtičnic |
| `tcp` | `net` | implementacija `TcpDriver`, vzpostavljanje povezav s `connectx`, vektorsko pošiljanje in prejemanje, upravljano prejemanje paketov po namigu `kevent64_s::data` |
| `udp` | `net` | implementacija `UdpDriver`, serijsko pošiljanje in prejemanje po 64 paketov, pošiljanje in prejemanje ECN, preverjanje cilja povezane vtičnice |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomski prenos več ročajev s `SCM_RIGHTS`) |
| `fs` | Nič | `MacFile`, `FsOp`, `FsPool`, celoten nabor asinhronih datotek ter `FsExtDriver` in `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nič | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cevi) in `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Nič | `ShmDriver` in `MacShm` (`shm_open` + `mmap`) |
| `proc` | Nič | `ProcSpawnDriver` (dedovanje po belem seznamu s `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Nič | `TtyDriver` in `MacRawGuard` |
| `signal` | Nič | `SignalDriver` in `MacSignal` (`EVFILT_SIGNAL`) |

Ko sta hkrati omogočeni značilnosti `fs` in `tcp`, `MacDriver` dodatno implementira `SendFileDriver`, ki prek Darwinovega `sendfile` pošilja obseg datoteke v vtičnico.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov, pogojevanje z značilnostmi in javni izvozi v korenu crate-a.
- `src/error.rs`: `MacError` in pretvorba v `io::Error`.
- `src/topo.rs`: razčlenjevanje topologije `MacTopo` in razporejanje glede na kakovost storitve, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: implementacija zbujanja `MacWake` s skupno zastavico budnosti in `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` in zanka dogodkov `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodiranje naslovov vtičnic in čakanje na pripravljenost.
- `src/tcp.rs`: `TcpDriver`, vzpostavljanje povezav s `connectx`, vektorsko pošiljanje in prejemanje, upravljano prejemanje in `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, serijska obdelava `recvmsg_x`/`sendmsg_x` in povratek na obdelavo posameznih paketov.
- `src/uds.rs`: `UdsDriver`, kodiranje naslovov domene Unix in odstranjevanje zastarelih poti.
- `src/fs_pool.rs`: `FsPool`, obroča z enim proizvajalcem in enim potrošnikom, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` in `SendFileDriver`.
- `examples/wake_cancel.rs`: predstavitev zbujanja med nitmi, pomožnega praznjenja, pripravljenih oddaj in povrnitve virov v prostem teku.

## Uporaba in vmesniki

Naslednji popoln primer, ki ga je mogoče zagnati, ustreza datoteki `examples/wake_cancel.rs`:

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

### Osnovni gonilnik in zbujanje med nitmi

- `MacPlatform` implementira `Platform`, `probe_topo` vrne `MacTopo`, `new_driver` pa ustvari `Rc<MacDriver>`, vezan na trenutno nit, in `MacWake`, ki ga je mogoče prenašati med nitmi. Enakovredno je mogoče uporabiti `MacDriver::new`.
- `MacDriver` implementira `IoDriver` in ponuja `flush_submit`, `submit_wait`, `reclaim_idle` ter `local_wake`. `submit_wait(None)` čaka na dokončanje, prebuditev ali signal, `Some(d)` pa omeji trajanje čakanja; časovne omejitve, daljše od `i32::MAX` sekund, se skrajšajo.
- `MacDriver` ponuja še `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` in `register_aux_drain`. Po omogočitvi `net` ponuja `ready_live_cnt` in `ready_seg_cnt`, po omogočitvi `fs` pa `fs_pool_started` in `fs_pool`.
- `AuxDrain::drain` vrne število vnosov, obdelanih v tem krogu. `submit_wait` registrirane vire izprazni enkrat pred spanjem in enkrat po vrnitvi, zato vnosi, ki jih potisne jedrna nit, ne čakajo na časovnik, vnosi drugih niti pa prispejo skupaj s prebuditvijo.
- `MacWake` implementira `RemoteWake`, `wake` pa je mogoče poklicati iz poljubne niti. Po zaprtju ročaja klic postane prazna operacija; ko ciljna zanka teče, nastavi le skupno zastavico, `EVFILT_USER` pa sproži šele, ko je ciljna zanka v prostem teku.

### Zaznavanje topologije in ura

- `MacTopo` implementira `Topology`, bere `hw.nperflevels` ter `hw.perflevel{level}.logicalcpu` in `hw.perflevel{level}.physicalcpu`, raven nič označi kot zmogljivostna jedra, preostale pa kot učinkovita jedra. Če tega drevesa ni, se vrne na `hw.logicalcpu`, `hw.ncpu` in `hw.physicalcpu`.
- `pin_current` glede na vrsto jedra nastavi `QOS_CLASS_USER_INTERACTIVE` ali `QOS_CLASS_UTILITY` in prek `thread_affinity_policy` vpiše oznako afinitete predpomnilnika; `pin_verify` prebere politiko afinitete, če pa jedro ne podpira poizvedbe, uporabi namig kakovosti storitve trenutne niti.
- `MacClock` implementira `Clock`, `now_ns` in `mono_now_ns` pa oba bereta `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. To uro zagotavlja commpage, vzorčenje ne zahteva sistemskega klica, ura pa ostane monotona skozi celotno življenje procesa.
- Modul `platform` obstaja le v gradnjah za macOS, `IS_NATIVE` pa je vedno resničen.

### Splošne vtičnice in medpomnilniki

Zahteva omogočeno značilnost `net`.

- `UnboundSock` ovija deskriptor, ki še ne pripada nobeni zanki, implementira `AsRawFd` in `AsFd`, z `domain` in `sock_type` omogoča vpogled v družino protokolov in vrsto, med jedri pa ga je mogoče prenesti po vrednosti.
- `MacSock` je vtičnica, ki jo je prevzela zanka, in ponuja `raw_fd`, `domain`, `sock_type` ter `AsRawFd`. Tega tipa ni mogoče prenašati med nitmi, ob uničenju pa vrne režo pripravljenosti.
- `MacBufPool` ponuja `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` in `mapped_byte_cnt`; `MacManagedBuf` ponuja `len`, `cap`, `is_empty`, `class`, `as_slice`, implementira pa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` in `SetLen`.
- `MacDriver` izpolnjuje `NetDriver` in ponuja `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ter privzeto `sock_drop`. Novi opisovalci so enotno nastavljeni kot neblokajoči, s `FD_CLOEXEC` in `SO_NOSIGPIPE`, ter po `SockCfg` z ponovno uporabo naslova, `TCP_NODELAY`, prejemno-oddajnimi medpomnilniki in `IPV6_V6ONLY`.
- Kodiranje naslovov vpiše `sin_len` ali `sin6_len`; pri dekodiranju najprej preveri, ali je dolžina zadostna za družino naslovov in ustrezno različico, šele nato prebere polja.

### Prenos TCP in pošiljanje datotek

- Po omogočitvi značilnosti `tcp` `MacDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- `tcp_connect_with` prednostno pokliče `connectx` in prvi paket pošlje skupaj s SYN; če jedro ta klic zavrne, se vrne na običajni `connect`, ki mu sledi pošiljanje. Po dokončanju asinhrone vzpostavitve povezave `SO_ERROR` loči uspeh od zavrnitve.
- Vektorsko pošiljanje in prejemanje uporabljata `readv` in `writev`; do vključno 16 elementov `iovec` je na skladu, pri več jih premakne na kopico, velja pa omejitev `IOV_MAX`. `tcp_send_zc` v Darwinu nima poti brez kopiranja in je enak `tcp_send`.
- `tcp_recv_managed` prebere namig o številu bajtov iz dogodka pripravljenosti, ga po potrebi preveri s `FIONREAD` in enim `MSG_PEEK`, nato pa glede nanj izposodi najmanjši ustrezen blok bazena. Če se namig ne uresniči, blok vrne in ponovno zaspi.
- Ko sta hkrati omogočeni značilnosti `fs` in `tcp`, `MacDriver::send_file_fd` in `SendFileDriver::send_file_raw` za prenos obsega datoteke uporabljata `sendfile`. Tudi ob `EAGAIN` ali prekinitvi s signalom jedro sporoči število bajtov, do katerih je napredovalo, zanka pa na tej podlagi premakne odmik. Zahteve z ničelno dolžino se zaključijo neposredno, pred klicem.

### Serijska obdelava UDP in ECN

Zahteva omogočeno značilnost `udp`.

- `MacDriver` implementira `UdpDriver`, ki vključuje sinhrono konfiguracijo (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhrono pošiljanje in prejemanje posameznih paketov ter serij (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) in neblokirajoče hitre poti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Zgornja meja posamezne serije je 64 datagramov. `recvmsg_x` in `sendmsg_x` se ob prvi uporabi razrešita prek `dlsym(RTLD_DEFAULT, ...)` in predpomnita na ravni procesa; ob manjkajočem simbolu ali vrnitvi `ENOSYS`, `ENOTSUP` oziroma `EOPNOTSUPP` se za vsak paket posebej uporabita `recvmsg` in `sendmsg`. V razhroščevalnih gradnjah lahko nastavitev `HIO_MAC_UDP_NO_MSG_X` vsili nadomestno pot.
- `MsghdrX` je deklariran po strukturi `struct msghdr_x` sistema XNU, trditve ob prevajanju pa zagotovijo, da se odmiki vseh polj javnega `msghdr` ter skupna velikost in poravnava ujemajo s to strukturo.
- Prejemna stran prek `IP_RECVTOS` ali `IPV6_RECVTCLASS` prebere razred prometa posameznega paketa, spodnja dva bita pa uporabi kot kodno točko ECN; `set_tos_ecn` piše v `IP_TOS` oziroma `IPV6_TCLASS`.
- Serijsko pošiljanje na povezanih vtičnicah najprej z `getpeername` prebere naslov nasprotne strani in ga primerja z vsakim paketom, ob neujemanju pa sporoči `EISCONN`. Tako prepreči, da bi `sendmsg_x` na hitri poti povezanih vtičnic tiho prezrl naslov cilja.
- `set_gro` sprejme zahtevo, vendar ne izvede združevanja, `gso_max_seg` vrne 1; `udp_send_gso` pa vsak segment posreduje serijskemu klicu kot samostojen datagram.

### Vtičnice domene Unix

Zahteva omogočeno značilnost `uds`.

- `MacDriver` implementira `UdsDriver` in ponuja `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ter `uds_shutdown`.
- Pot mora biti neprazna pot v datotečnem sistemu: zavrnjena so abstraktna imena, katerih prvi bajt je NUL, napako pa povzročijo tudi notranji znaki NUL in dolžine, pri katerih pot z zaključnim znakom NUL ne gre v `sun_path`. Pri kodiranju se vpiše `sun_len`, dolžina pa zajema družino naslovov, pot in zaključni NUL.
- Ko `uds_bind` naleti na `EADDRINUSE`, najprej z datagramsko sondo poskusi vzpostaviti povezavo s to potjo: samo zastarele vnose, ki so še vedno datoteke vtičnic in vrnejo `ECONNREFUSED`, izbriše in nato poskusi znova. Aktivni poslušalci, običajne datoteke, imeniki in simbolne povezave ostanejo nespremenjeni.

### Datotečne operacije in diskovni bazen

Zahteva omogočeno značilnost `fs`.

- `MacFile` ponuja `raw_fd`, `AsRawFd` in `Debug`. Deskriptor je shranjen kot `Rc<OwnedFd>`, nedokončane operacije hranijo lasten klon, po preklicu objekta future in zavrženju ročaja pa deskriptor zapre zadnji imetnik.
- `FsPool` na zahtevo zažene `MacDriver::fs_pool`. `submit` vrne `FsFuture`, `submit_batch` pa `Vec<FsFuture<R>>`, razvrščen po vrstnem redu vhodov; izhod vseh je `(FsOutcome, R)`. `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` in `worker_qos` služijo opazovanju.
- `FsOp` ponuja `nop`, `callback` ter nevarna konstruktorja `read_at` in `write_at`, ki zahtevata, da klicatelj zagotovi ohranitev deskriptorja in medpomnilnika. Ob prezgodnji opustitvi objekta future se izvajanje skrajša glede na zastavico preklica reže obroča; zapuščeni tovor ostane ob reži, jedrna nit pa ga sprosti ob praznjenju dokončanih dogodkov.
- Med jedrom in delavskimi nitmi sta dva obroča z enim proizvajalcem in enim potrošnikom ter 256 režami; vsak od obeh indeksov zavzema lastno 128-bajtno vrstico predpomnilnika. Tako delavska nit pred spanjem kot jedrna nit pred sprožitvijo zvonca izvedeta ograjo `SeqCst`, da na ARM64 prerazporejanje shranjevanj in nalaganj ne povzroči izgube prebuditev. Delavske niti ujamejo paniko operacije in objavijo zaključek z napako, da reža obroča ne ostane trajno izgubljena.
- `MacDriver` izpolnjuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, privzeto `file_drop`, ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nima `O_DIRECT`, vendar `direct_supported` vrne resnico; ob odpiranju s `F_NOCACHE` onemogoči poenoteni medpomnilnik za ta deskriptor, zavrnitev namiga pa povzroči neuspeh odpiranja. `no_cache` predpomnjenje onemogoči le po najboljših močeh. Običajno branje in pisanje se s `pread` oziroma `pwrite` posredujeta delavskim nitim, dolžina posamezne operacije pa ne presega `i32::MAX`. Ročaji z `O_APPEND` uporabljajo `write`, ker XNU pri `pwrite` zanemari semantiko dodajanja.
- Pri `file_sync` `SyncMode::Data` in `SyncMode::Barrier` uporabljata `F_BARRIERFSYNC`, `SyncMode::Full` pa `F_FULLFSYNC`; če nosilec ne podpira ustreznega ukaza, se uporabi `fsync`. `fs_sync_dir` odpre imenik z `O_DIRECTORY` in nato izvede `F_FULLFSYNC`.
- `file_alloc` s `F_PREALLOCATE` in `F_PEOFPOSMODE` rezervira prostor do ciljnega konca, najprej zahteva zvezen prostor, po neuspehu pa zahtevo za zveznost opusti in poskusi znova. `file_advise` s `F_RDAHEAD` vklaplja in izklaplja zaporedno branje vnaprej, `Advise::DontNeed` pa se vrne neposredno.

### Navzkrižno grajenje za sisteme, ki niso macOS

Pri ciljih, ki niso macOS, se moduli gonilnika, omrežja in datotek ne prevajajo; izvozita se le `MacError` in `From<MacError> for io::Error`, modul `platform` pa prav tako ne obstaja. Nadrejeni delovni prostor zato lahko v okoljih Linux, Windows in drugih opravi medplatformno prevajanje in preverjanje.
