# hio_mac

Izvajalno zaledje hio za macOS, implementirano neposredno na vmesniku `kevent64` sistema `kqueue`; enojedrni izvajalni zanki zagotavlja upravljanje topologije in kakovosti storitve, prebujanje med nitmi, predpomnilnik pripravljenosti vtičnic, TCP, UDP, vtičnice domene Unix ter datotečni bazen, ki se zažene po potrebi.

macOS nima `eventfd` in ne more asinhrono oddajati operacij za vtičnice. `hio_mac` z enim deskriptorjem `kqueue` nosi zanko; oddaja, pobiranje in prebujanje se združijo v isti poti; običajnih datotek `kqueue` ne more poganjati, zato jih prevzamejo niti datotečnega bazena, ki se zaženejo po potrebi.

## Ključne značilnosti

- Zanka dogodkov z enim deskriptorjem: oddaja, pobiranje in zbujanje si delijo en `kqueue`; spremembe se jedru posredujejo v serijah po 128, ob tem pa se preberejo potrdila `EV_ERROR`. Tudi serija dogodkov je omejena na 128.
- Pripravljenost, sprožena na fronto: ob prvem prevzemu se začasno shranita `EVFILT_READ` in `EVFILT_WRITE` (`EV_CLEAR`), registracija pa se serijsko odda z naslednjim `submit_wait`; v ustaljenem stanju pošiljanje in prejemanje ne oddajata več sprememb. Ročaj ovije `hio_reactor::Sock` skupnega motorja in se neposredno poveže z enojedrnim predpomnilnikom `Rc<SockReady>`, zato je vroča pot brez zaklepanja. Po uspešni oddaji se glede na porabljeno predpono neposredno zapiše `set_registered(true)`, brez dekodiranja `udata` ali iskanja v tabeli; strošek označevanja parov filtrov ni odvisen od dolžine sprememb. Porabljeno predpono premika kazalec `change_head`, repa ni treba več prestavljati. Če se predpona konča sredi para, ta par ostane v čakajočem stanju, odšteje pa se le število porabljenih; sprostitev vtičnice le označi njene spremembe z nagrobnimi oznakami in odstrani ustrezne čakajoče elemente, rep pa se ob naslednji oddaji enkrat strni, zato za vsako vtičnico ni treba več prerazporejati preostalih indeksov.
- Odloženo sproščanje po particijah: ko se zanka z izposojenimi deskriptorji zapre, se elementi za sprostitev združijo in uvrstijo v čakalno vrsto po pripadajoči zanki; v vsakem krogu se odvzame le skupina te zanke, elementi za sprostitev drugih zank niso vključeni v pregled, skupine zank, ki so že izginile, pa pred zaključkom jedra enotno sprosti ta nit.
- Prilagodljiva osnovna stran in poravnava: serijski medpomnilniki `getattrlistbulk` se zaokrožijo navzgor glede na `hio_buf::page_byte()`, podatki o nosilcu pa se, če `statfs` ne poroča o velikosti bloka, zatečejo k osnovni strani; intervali `F_PREALLOCATE` se navzven zaokrožijo glede na `hio_buf::io_align()` (osnovna stran, ki ni manjša od 4 KiB), zato 4 KiB ni več obravnavanih kot velikost strani Apple Silicon.
- Zbujanje med nitmi: `MacWake` hrani skupno zastavico budnosti in registriran `EVFILT_USER`; ko ciljna zanka teče, spremeni le zastavico, v jedro pa z `NOTE_TRIGGER` vstopi šele, ko ciljna zanka spi ali naj bi zaspala.
- Namestitev glede na kakovost storitve: `MacTopo` iz `hw.perflevel*` razčleni zmogljivostna in varčna jedra, ob namestitvi nastavi razred kakovosti storitve `pthread` in doda namig afinitete predpomnilnika Mach; zanka dogodkov dobi `QOS_CLASS_USER_INTERACTIVE`, blokirne delavske niti pa lahko prek `background_worker_init` dobijo `QOS_CLASS_UTILITY`; če jedro zahtevo zavrne, ostane le podedovani razred. Razred delavcev diskovnega bazena sam zazna `hio_fsblock`.
- Izbirni diskovni bazen: `hio_fsblock::FsPool` se zažene ob prvi datotečni operaciji, delavske niti pa z `QOS_CLASS_USER_INITIATED` ostanejo na zmogljivostnih jedrih, da sinhroni sunki ne plačujejo zakasnitve prebujanja med gručami; osrednje jedro in delavske niti komunicirajo prek dveh obročev z enim proizvajalcem in enim porabnikom, poravnanih na 128 bajtov, reže obročev pa so omejene na eno vrstico predpomnilnika (`FsOp` ≤ 48 bajtov, `SubJob` in `DoneJob` ≤ 64 bajtov); neuporabljene škatle `OpenPath` in `IovSet` se vračajo v bazen za ponovno uporabo.
- Sinhrono uničevanje: `Drop` za `MacFile` in `MacSock` prek privzete `file_drop` / `sock_drop` sprostijo opisovalce in prijave pripravljenosti neposredno v klični niti, ne dodeljujeta naloge in nista odvisna od izvajanja kroga.
- Neodvisni sklopi značilnosti: `net`, `tcp`, `udp`, `uds` in `fs` so ločeno pogojeni in po potrebi vključijo ustrezne primitive.

## Pogojevanje z značilnostmi

| Ime lastnosti | Hkrati omogoči | Nove zmogljivosti |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Privzete prazne funkcije | Brez       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`         |
| `net`      | Brez       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`, skupna tabela pripravljenosti `hio_reactor`                    |
| `tcp` | `net` | implementacija `TcpDriver`, vzpostavljanje povezav s `connectx`, vektorsko pošiljanje in prejemanje, upravljano prejemanje paketov po namigu `kevent64_s::data` |
| `udp` | `net` | implementacija `UdpDriver`, serijsko pošiljanje in prejemanje po 64 paketov, pošiljanje in prejemanje ECN, preverjanje cilja povezane vtičnice |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomski prenos več ročajev s `SCM_RIGHTS`) |
| `fs`       | Brez       | `MacFile`, `FsOp`/`FsPool` iz `hio_fsblock`, celoten komplet asinhronih datotek ter `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nič | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cevi) in `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Nič | `ShmDriver` in `MacShm` (`shm_open` + `mmap`) |
| `proc` | Nič | `ProcSpawnDriver` (dedovanje po belem seznamu s `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Nič | `TtyDriver` in `MacRawGuard` |
| `signal` | Nič | `SignalDriver` in `MacSignal` (`EVFILT_SIGNAL`) |

Ko sta hkrati omogočeni značilnosti `fs` in `tcp`, `MacDriver` dodatno implementira `SendFileDriver`, ki prek Darwinovega `sendfile` pošilja obseg datoteke v vtičnico.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov, pogojevanje z značilnostmi in javni izvozi v korenu crate-a.
- `src/tune.rs`: čiste, platformsko neodvisne izpeljave: preslikava razredov kakovosti storitve, zaokroževanje časovne omejitve čakanja na korak, zaokroževanje intervalov `io_align` in nadomestna pot zaznavanja; mogoče jih je enotsko testirati na gostiteljih, ki niso Darwin.
- `src/topo.rs`: razčlenjevanje topologije `MacTopo` in namestitev glede na kakovost storitve, zaznavanje osnovne strani in nizke porabe, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: implementacija zbujanja `MacWake` s skupno zastavico budnosti in `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` in zanka dogodkov `kevent64`, skupno stanje pripravljenosti `ReactorInner`; seznam začasno shranjenih sprememb s kazalcem `change_head` in nagrobnimi oznakami odpravi prestavljanje za posamezne vtičnice, registracija pomožnega praznjenja pa ponovno uporablja `hio_posix::aux`.
- `src/watch.rs`: implementacija `WatchDriver` za spremljanje imenikov, izhoda procesov in surovih deskriptorjev; tabela rež ponovno uporablja `hio_slab::GenSlab`, žeton spremljanja pa ohranja oznako watch v visokih bitih.
- `src/net.rs`: implementacije `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` in `ReactorHost` ter posredovanje `NetDriver` / `NetStdDriver` skupnemu motorju.
- `src/tcp.rs`: posredovanje `TcpDriver`, vzpostavljanje povezav s `connectx`, `sendfile` in razpršeno pošiljanje z `writev` za `StreamVecHost`.
- `src/udp.rs`: posredovanje `UdpDriver` ter serijska obdelava `recvmsg_x`/`sendmsg_x` in rezervna obdelava po paketih za `UdpBatchHost`.
- `src/uds.rs`: posredovanje `UdsDriver`; naslove domene Unix, vezavo in čiščenje zastarelih poti zagotavljata skupni motor in `hio_posix::uds`.
- `src/fs.rs`: nepregleden ročaj `MacFile`, vezava `FsBlockHost`, posredovanje `FsDriver` in `SendFileDriver`; `file_alloc` pred predajo diskovnemu bazenu zaokroži interval glede na `io_align`, diskovni bazen in splošne datotečne operacije prihajajo iz `hio_fsblock`, pomožne funkcije za datoteke POSIX pa iz `hio_posix`.
- `src/fs_bulk.rs`: serijsko pregledovanje `getattrlistbulk` in branje podatkov o nosilcu za `FsBulkDirDriver`; serijski medpomnilnik se zaokroži navzgor na osnovno stran.
- `src/mount.rs`: posnetek tabele priklopov `EVFILT_FS` + `getfsstat` in združevanje razlik (ponovna uporaba `hio_trait::diff_mount_li`; spremembi preostale in skupne kapacitete se ne štejeta za ponovni priklop); reže ročajev ponovno uporabljajo `hio_slab::GenSlab`, ob manjkajoči velikosti bloka nosilca pa se uporabi `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: predstavitev zbujanja med nitmi, pomožnega praznjenja, pripravljenih oddaj in povrnitve virov v prostem teku.

## Uporaba in vmesniki

Naslednji popoln primer, ki ga je mogoče zagnati, ustreza datoteki `examples/wake_cancel.rs`:

```rust
//! Prebujanje med nitmi, pomožno praznjenje in začasno shranjene oddaje v eni zanki dogodkov macOS.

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

  /// Čas, koliko dolgo predstavitev dovoli pošiljatelju delovati.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval med pošiljateljevima dvema prebujenjema.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Zgornja meja kratkega čakanja za končanje predstavitve.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Število vnosov, ki jih proizvajalec potisne ob vsakem prebujenju.
  const ITEM_CNT: usize = 3;

  /// Pomožni viri, ki jih zanka izprazni pred vsakim čakanjem in po njem.
  struct DrainHook {
    /// Število vnosov, ki jih je proizvajalec že potisnil, zanka pa jih še ni sprostila.
    pending: Arc<AtomicUsize>,
    /// Število vnosov, ki jih je ta kljuka sprostila v življenjski dobi zanke.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Zaženi predstavitev.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ne more pritrditi ID niti, zato ob namestitvi namesto tega zahteva razred kakovosti storitve izbranega jedra,
    // in ob njem doda namig afinitete predpomnilnika Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Zanka ima le šibke reference, viri pa sami upravljajo svojo življenjsko dobo.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Navadne niti operacijskega sistema ne držijo zanke, zato le povečajo števec prebujenj,
    // in dodajo delo za pomožno praznjenje.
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
    // Prebujenje, ki prispe pred ponastavitvijo zanke v nedejavno stanje, samo spremeni naslednji krog v
    // neblokiran pregled brez dogodkov jedra, zato pošiljatelj vztrajno prebuja, dokler dejansko ne pobere dogodka prebujenja.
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

    // Osnovna izgradnja ne shrani nobenih sprememb jedra, zato izpiranje ne odda ničesar.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Omejeno čakanje se vrne po izteku časovnika, tudi če ni zaključka.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Reklamacija v nedejavnosti sprosti medpomnilnike, ki ostanejo po izpraznjenem sunku.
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

- `MacPlatform` implementira `Platform`, `probe_topo` vrne `MacTopo`, `new_driver` pa ustvari `Rc<MacDriver>`, vezan na trenutno nit, in `MacWake`, ki ga je mogoče prenašati med nitmi, ter po najboljših močeh nastavi trenutno nit na `QOS_CLASS_USER_INTERACTIVE`. Enakovredno je na voljo `MacDriver::new`; `new_with_tick` neposredno sprejme korak čakanja.
- `MacDriver` implementira `IoDriver` in ponuja `flush_submit`, `submit_wait`, `reclaim_idle` ter `local_wake`. `submit_wait(None)` čaka na zaključek, prebujenje ali signal, `Some(d)` pa omeji trajanje čakanja; ko je korak nastavljen, se neničelno čakanje zaokroži navzgor na ta korak, brez koraka ali pri ničelnem čakanju pa se ohrani prvotno trajanje, časovne omejitve nad `i32::MAX` sekund pa se prirežejo.
- `MacDriver` poleg tega ponuja `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` in `register_aux_drain`. Z omogočenim `net` ponuja `ready_live_cnt` in `ready_seg_cnt`; z omogočenim `fs` pa `fs_pool_started` in `fs_pool`.
- `AuxDrain::drain` vrne število vnosov, obdelanih v tem krogu. `submit_wait` registrirane vire izprazni enkrat pred spanjem in enkrat po vrnitvi, zato vnosi, ki jih potisne jedrna nit, ne čakajo na časovnik, vnosi drugih niti pa prispejo skupaj s prebuditvijo.
- `MacWake` implementira `RemoteWake`, `wake` pa je mogoče poklicati iz poljubne niti. Po zaprtju ročaja klic postane prazna operacija; ko ciljna zanka teče, nastavi le skupno zastavico, `EVFILT_USER` pa sproži šele, ko je ciljna zanka v prostem teku.

### Zaznavanje topologije in ura

- `MacTopo` implementira `Topology`, bere `hw.nperflevels` ter `hw.perflevel{level}.logicalcpu` in `hw.perflevel{level}.physicalcpu`, raven nič označi kot zmogljivostna jedra, preostale pa kot učinkovita jedra. Če tega drevesa ni, se vrne na `hw.logicalcpu`, `hw.ncpu` in `hw.physicalcpu`.
- `pin_current` glede na vrsto jedra nastavi `QOS_CLASS_USER_INTERACTIVE` ali `QOS_CLASS_UTILITY` in prek `thread_affinity_policy` vpiše oznako afinitete predpomnilnika; `pin_verify` prebere politiko afinitete, če pa jedro ne podpira poizvedbe, uporabi namig kakovosti storitve trenutne niti.
- `probe_page_byte` prednostno prebere `hw.pagesize`, ob neuspehu se zateče k `hio_buf::page_byte()` in nato k 4 KiB; `probe_low_power` prebere le `HIO_LOW_POWER`, ob odsotnosti ali vrednosti `0` je rezultat `false`, zato neuspeh zaznavanja ne more pomotoma vklopiti zasedenega anketiranja.
- `profile_env` združi osnovno stran, nizko porabo in prednastavitve v `ProfileEnv`; macOS nima NUMA in cgroup, zato obe možnosti ostaneta izklopljeni.
- `background_worker_init` je mogoče neposredno posredovati `hio_exec::BlockingCfg::with_worker_init`; ob ustvarjanju `MacDriver` z isto primitivo nastavi trenutno nit na interaktivni razred. Oba s `pthread_set_qos_class_np` nastavita trenutno nit, ob neuspehu pa ohranjata le podedovani razred.
- `MacClock` implementira `Clock`, `now_ns` in `mono_now_ns` pa oba bereta `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. To uro zagotavlja commpage, vzorčenje ne zahteva sistemskega klica, ura pa ostane monotona skozi celotno življenje procesa.
- Modul `platform` obstaja le v gradnjah za macOS, `IS_NATIVE` pa je vedno resničen.

### Nastavitve, prilagojene strojni opremi

- Velikost strani določa `hw.pagesize`, `io_align` pa je `max(4 KiB, page_byte)`; strani Apple Silicon velikosti 16 KiB zato hkrati omejujejo medpomnilnike neposrednega V/I in intervale predhodne dodelitve.
- Privzeto zanka dogodkov ohrani natančno čakanje klicatelja; če `new_with_tick` dobi neničelen korak, se omejene časovne omejitve zaokrožijo navzgor na ta korak, ničelna časovna omejitev pa še vedno izvede le en neblokiran pregled.
- Jedra P/E določa `hw.perflevel*`, ob njihovi odsotnosti pa se vsa obravnavajo kot zmogljivostna; zanka dogodkov dobi interaktivni razred, blokirne niti pa lahko namestijo razred orodij. Nastavitev lahko med izvajanjem varno ne uspe, niti, že pripete na jedra, pa ohranijo razred svojega jedra.
- Zaganjalnik nizko porabo napove prek `HIO_LOW_POWER` (vklopljena je, če vrednost ni prazna in ni `0`); ko je nastavljena, izvajalno okolje vsili `Interrupt` in onemogoči NAPI, zaledje macOS pa samo ne ugiba o stanju baterije.

### Splošne vtičnice in medpomnilniki

Zahteva omogočeno značilnost `net`.

- `UnboundSock` ovija deskriptor, ki še ne pripada nobeni zanki, implementira `AsRawFd` in `AsFd`, z `domain` in `sock_type` omogoča vpogled v družino protokolov in vrsto, med jedri pa ga je mogoče prenesti po vrednosti.
- `MacSock` je vtičnica, ki jo je prevzela zanka, in ponuja `raw_fd`, `domain`, `sock_type` ter `AsRawFd`. Tega tipa ni mogoče prenašati med nitmi, ob uničenju pa vrne režo pripravljenosti.
- `MacBufPool` in `MacManagedBuf` sta vzdevka tipov za `hio_buf::ManagedBufPool` oziroma `ManagedBuf` in z drugimi zaledji delita isto implementacijo. Bazen ponuja `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` in `mapped_byte_cnt`; medpomnilnik ponuja `len`, `cap`, `is_empty`, `class`, `as_slice` ter implementira `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` in `SetLen`.
- `MacDriver` izpolnjuje `NetDriver` in ponuja `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ter privzeto `sock_drop`. Novi opisovalci so enotno nastavljeni kot neblokajoči, s `FD_CLOEXEC` in `SO_NOSIGPIPE`, ter po `SockCfg` z ponovno uporabo naslova, `TCP_NODELAY`, prejemno-oddajnimi medpomnilniki in `IPV6_V6ONLY`.
- Kodiranje naslovov vpiše `sin_len` ali `sin6_len`; pri dekodiranju najprej preveri, ali je dolžina zadostna za družino naslovov in ustrezno različico, šele nato prebere polja.

### Prenos TCP in pošiljanje datotek

- Po omogočitvi značilnosti `tcp` `MacDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- `tcp_connect_with` prednostno pokliče `connectx` in prvi paket pošlje skupaj s SYN; če jedro ta klic zavrne, se vrne na običajni `connect`, ki mu sledi pošiljanje. Po dokončanju asinhrone vzpostavitve povezave `SO_ERROR` loči uspeh od zavrnitve.
- Vektorsko pošiljanje in prejemanje uporabljata `readv` in `writev`; do vključno 16 elementov `iovec` je na skladu, pri več jih premakne na kopico, velja pa omejitev `IOV_MAX`. `tcp_send_zc` v Darwinu nima poti brez kopiranja in je enak `tcp_send`.
- `tcp_recv_managed` prebere namig o številu bajtov iz dogodka pripravljenosti, ga po potrebi preveri s `FIONREAD` in enim `MSG_PEEK`, nato pa glede nanj izposodi najmanjši ustrezen blok bazena. Če se namig ne uresniči, blok vrne in ponovno zaspi.
- Ko sta hkrati omogočena `fs` in `tcp`, `MacDriver::send_file_fd` in `SendFileDriver::send_file_raw` s `sendfile` prenašata intervale datotek. Jedro tudi ob `EAGAIN` ali prekinitvi s signalom zapiše število že prenešenih bajtov, zanka pa glede na to premakne odmik; zahtevek ničelne dolžine se vrne pred klicem, vtičnica, ki ni tokovna, pa javi `InvalidInput`.

### Serijska obdelava UDP in ECN

Zahteva omogočeno značilnost `udp`.

- `MacDriver` implementira `UdpDriver`, ki vključuje sinhrono konfiguracijo (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhrono pošiljanje in prejemanje posameznih paketov ter serij (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) in neblokirajoče hitre poti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Zgornja meja ene serije je 64 datagramov. `recvmsg_x` in `sendmsg_x` se z `dlsym(RTLD_DEFAULT, ...)` razrešita ob prvi uporabi in predpomnita na ravni procesa; ob manjkajočem simbolu ali vrnitvi `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` se uporabi rezervno obdelovanje po paketih z `recvmsg` in `sendmsg`. V različicah za razhroščevanje nastavitev `HIO_MAC_UDP_NO_MSG_X` vsili rezervno pot, spremenljivka pa se prebere enkrat na proces.
- `udp_send_connected` in `try_send_connected` na povezanih vtičnicah izpustita ciljni naslov, da XNU ne zavrne izrecnega naslova z `EISCONN`.
- `MsghdrX` je deklariran po strukturi `struct msghdr_x` sistema XNU, trditve ob prevajanju pa zagotovijo, da se odmiki vseh polj javnega `msghdr` ter skupna velikost in poravnava ujemajo s to strukturo.
- Prejemna stran prek `IP_RECVTOS` ali `IPV6_RECVTCLASS` prebere razred prometa posameznega paketa, spodnja dva bita pa uporabi kot kodno točko ECN; `set_tos_ecn` piše v `IP_TOS` oziroma `IPV6_TCLASS`.
- Serijsko pošiljanje na povezanih vtičnicah najprej z `getpeername` prebere naslov nasprotne strani in ga primerja z vsakim paketom, ob neujemanju pa sporoči `EISCONN`. Tako prepreči, da bi `sendmsg_x` na hitri poti povezanih vtičnic tiho prezrl naslov cilja.
- `set_gro` sprejme zahtevo, vendar ne izvede združevanja, `gso_max_seg` vrne 1; `udp_send_gso` pa vsak segment posreduje serijskemu klicu kot samostojen datagram.

### Vtičnice domene Unix

Zahteva omogočeno značilnost `uds`.

- `MacDriver` implementira `UdsDriver` in ponuja `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ter `uds_shutdown`.
- Pot mora biti neprazna pot v datotečnem sistemu: zavrnjena so abstraktna imena, katerih prvi bajt je NUL, napako pa povzročijo tudi notranji znaki NUL in dolžine, pri katerih pot z zaključnim znakom NUL ne gre v `sun_path`. Pri kodiranju se vpiše `sun_len`, dolžina pa zajema družino naslovov, pot in zaključni NUL.
- Ko `uds_bind` naleti na `EADDRINUSE`, najprej z datagramsko sondo poskusi vzpostaviti povezavo s to potjo: samo zastarele vnose, ki so še vedno datoteke vtičnic in vrnejo `ECONNREFUSED`, izbriše in nato poskusi znova. Aktivni poslušalci, običajne datoteke, imeniki in simbolne povezave ostanejo nespremenjeni.

### Odloženo sproščanje ročajev spremljanja

- Ročaji za spremljanje imenikov in priklopov, ki se uničijo, medtem ko je stanje zanke izposojeno, izročijo reže in deskriptorje odloženi čakalni vrsti, lokalni za nit, naslednji `submit_wait` pa jih zapre; deskriptor ostane odprt do zaključka `EV_DELETE`, da se ne izbriše novo spremljanje, ki ponovno uporablja isto številko deskriptorja.
- Ko je čakalna vrsta za sprostitev vtičnic prazna, se preskočita prehod na šibke reference in primerjava lastnikov, zato nedejavni krogi nimajo več teh stroškov.

### Datotečne operacije in diskovni bazen

Zahteva omogočeno značilnost `fs`.

- `MacFile` ponuja `raw_fd`, `AsRawFd` in `Debug`. Deskriptor je shranjen kot `Rc<OwnedFd>`, nedokončane operacije hranijo lasten klon, po preklicu objekta future in zavrženju ročaja pa deskriptor zapre zadnji imetnik.
- `hio_fsblock::FsPool` zažene `MacDriver::fs_pool` po potrebi. `submit` vrne `FsFuture`, `submit_batch` pa `Vec<FsFuture<R>>`, razporejen po vrstnem redu vhoda, izhod vseh je `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` in `worker_qos` se uporabljajo za opazovanje.
- `FsOp` ponuja `nop`, `callback` ter nevarna konstruktorja `read_at` in `write_at`, ki zahtevata, da klicatelj zagotovi ohranitev deskriptorja in medpomnilnika. Ob prezgodnji opustitvi objekta future se izvajanje skrajša glede na zastavico preklica reže obroča; zapuščeni tovor ostane ob reži, jedrna nit pa ga sprosti ob praznjenju dokončanih dogodkov.
- Med jedrom in delavskimi nitmi sta dva obroča z enim proizvajalcem in enim potrošnikom ter 256 režami; vsak od obeh indeksov zavzema lastno 128-bajtno vrstico predpomnilnika. Tako delavska nit pred spanjem kot jedrna nit pred sprožitvijo zvonca izvedeta ograjo `SeqCst`, da na ARM64 prerazporejanje shranjevanj in nalaganj ne povzroči izgube prebuditev. Delavske niti ujamejo paniko operacije in objavijo zaključek z napako, da reža obroča ne ostane trajno izgubljena.
- `MacDriver` implementira `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, privzeti `file_drop` ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nima `O_DIRECT`, `Cap::direct_io` je resničen; ob odpiranju `F_NOCACHE` izklopi poenoteni predpomnilnik za ta deskriptor, zavrnitev tega namiga pa povzroči neuspeh odpiranja; `no_cache` le po najboljših močeh poskusi izklopiti predpomnilnik. Običajno branje in pisanje se z `pread` oziroma `pwrite` preneseta na delavske niti, dolžina posamezne operacije pa ne presega `i32::MAX`; ročaji z `O_APPEND` namesto tega uporabljajo `write`, ker XNU pri `pwrite` zavrže semantiko dodajanja.
- Pri `file_sync` `SyncMode::Data` in `SyncMode::Barrier` uporabljata `F_BARRIERFSYNC`, `SyncMode::Full` pa `F_FULLFSYNC`; če nosilec ne podpira ustreznega ukaza, se uporabi `fsync`. `fs_sync_dir` odpre imenik z `O_DIRECTORY` in nato izvede `F_FULLFSYNC`.
- `file_alloc` najprej navzven zaokroži `[off, off + len)` glede na `io_align`, nato pa s `F_PREALLOCATE` in `F_PEOFPOSMODE` rezervira prostor do ciljnega konca, najprej zahteva neprekinjenost, po neuspehu pa jo opusti in poskusi znova; če bi zaokroževanje preseglo `i64::MAX`, ohrani prvotni interval in prepusti odločitev preverjanju obsega, zahtevek, ki je že prvotno zunaj obsega, pa vrne neveljaven vnos, ne da bi prišlo do ovijanja.
- Deskriptorji, odprti s `F_NOCACHE`, zaobidejo poenoteni predpomnilnik, zato morajo medpomnilniki za branje in pisanje ter datotečni intervali ležati na mejah `io_align`; pri medpomnilnikih to zagotavlja `hio_buf::AlignedBuf`, `file_advise` pa s `F_RDAHEAD` vklaplja in izklaplja zaporedno branje vnaprej, `Advise::DontNeed` pa se takoj vrne.

### Navzkrižno grajenje za sisteme, ki niso macOS

Pri ciljih, ki niso macOS, se gonilniški, omrežni in datotečni moduli ne prevedejo, modul `platform` pa ne obstaja; crate obdrži le prazen korenski modul. Nadr aščeni delovni prostor zato lahko v okoljih Linux, Windows in drugih dokonča medplatformsko prevajanje in preverjanje.
