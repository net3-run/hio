# hio_mac

Backend macOS pre runtime hio, implementovaný priamo na rozhraní `kevent64` z `kqueue`; jednovejaderovému výkonnostnému slučke poskytuje správu topológie a kvality služby, prevláknoové prebúdanie, cache pripravenosti socketov, TCP, UDP, Unix doménové sokety a súborový pool spúšťaný na vyžiadanie.

macOS nepodporuje `eventfd` a nedokáže vykonávať asynchrónne odovzdanie socketom. `hio_mac` nese slučku jedným `kqueue` popisovačom; odovzdávanie, zháňanie aj prebúdanie konvergujú do jedného cesta; bežné súbory nemôže poháňať `kqueue`, preto sa zverujú poolu súborových vlákien spúšťanému na vyžiadanie.

## Hlavné vlastnosti

- Jednoduchý popisovač udalostného cyklu: odovzdávanie, žatva a budenie zdieľajú jeden `kqueue`; zmeny sa odovzdávajú jadrám v šaržiach po 128 a čítajú sa odpočty `EV_ERROR`, limit udalostnej šarže je taktiež 128.
- Hranovo spúšťaná pripravenosť: pri prvej adopcii sa dočasne uložia `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`); registrácia sa odovzdáva hromadne s ďalším `submit_wait`, v stabilnom stave odber aj odosielanie už nekladú do frontu zmeny; obaly popisovačov zdieľajú `hio_reactor::Sock` zdieľaného reaktora, priamo napojené na jednovejaderovú cache `Rc<SockReady>`, kritická cesta je bez zámkov. Po úspešnom odovzdaní sa na základe spotrebovanej predpony priamo zapisuje `set_registered(true)`, už sa nedešifruje `udata` ani nevyhľadáva v tabuľke; označovacie náklady spáreného filtra sú nezávislé od dĺžky zmeny; spotrebovanú predponu posúva kurzor `change_head`, už sa nepresúva chvost. Ak sa predpona preruší v strede páru, daný pár zostáva visieť a odpočíta sa len spotrebovaný počet; uvoľnenie socketu označí len jeho zmeny hrobovou značkou a odstráni príslušnú visúcu položku, chvost sa raz pri ďalšom odovzdaní stlačí, už sa pre každý socket neusporiadavajú zvyšné indexy.
- Rozdelené odložené uvoľnenie: keď sa uzavrie slučka, ktorej popisovač je požičaný, uvoľňovacie položky sa radia do frontu zoskupené podľa vlastníckej slučky; každé kolo odnesie len zoskupenie vlastnej slučky, čakajúce položky iných slučiek sa do skenovania nezarúbia, zoskupenia zmiznutých slučiek uvoľní toto vlákno jednotne pred dokončením jadra.
- Prispôsobenie základnej stránky a zarovnania: hromadný buffer `getattrlistbulk` sa zaokrúhľuje hore podľa `hio_buf::page_byte()`; informácie o svazmi sa pri absencii veľkosti bloku v `statfs` odvolajú na základnú stránku; intervaly `F_PREALLOCATE` sa podľa `hio_buf::io_align()` (základná stránka ≥ 4 KiB) zaokrúhlujú von, už sa 4 KiB nepovažuje za veľkosť stránky Apple Silicon.
- Medzivláknové budenie: `MacWake` drží zdieľanú vlajku bdelosti a registrované `EVFILT_USER`; ak cieľový cyklus beží, zmení sa len vlajka, do jadra vstupuje pomocou `NOTE_TRIGGER` až keď cieľ spí alebo má ísť do spánku.
- Umiestnenie kvality služby: `MacTopo` rozoznáva výkonnostné a efektívne jadra z `hw.perflevel*`; pri umiestňovaní nastavuje triedu kvality služby `pthread` a pripojí mach cache afinitné ukazovatele; slučka udalostí získa `QOS_CLASS_USER_INTERACTIVE`, blokovacie pracovné vlákna môžu cez `background_worker_init` získať `QOS_CLASS_UTILITY`, pri odmietnutí jадrem sa zachová iba dedičená trieda; triedu workera diskového poolu si `hio_fsblock` vyšetruje sám.
- Voliteľný diskový pool: `hio_fsblock::FsPool` sa spustí pri prvej súborovej operácii; pracovné vlákna s `QOS_CLASS_USER_INITIATED` rezídujú na výkonnostných jadriach, čím sa vyhýbajú latencii prebúdzania medzi klastrami pri synchronných záplavách; jadro a pracovné vlákna komunikujú cez dva na 128 bajtov zarovnané jednospolučníkové–jednoslušiteľské prstence; sloty prstencov sú obmedzené na jednu cache riadok (`FsOp` ≤ 48 B, `SubJob` a `DoneJob` ≤ 64 B), nečinné `OpenPath` a `IovSet` krabičky sa vracajú do poolu na opätovné použitie.
- Synchronná deštrukcia: `Drop` pre `MacFile` a `MacSock` priamo uvoľní deskriptory a registrácie pripravenosti cez predvolené `file_drop` / `sock_drop` v volajúcom vlákne, nealokuje úlohu a nezávisí od spúšťania slučky.
- Ortogonálne rezy vlastností: `net`, `tcp`, `udp`, `uds`, `fs` sú oddelene ohradené, príslušné primitívy sa zavádzajú na požiadanie.

## Ohradzovanie vlastností

| Názov funkcie | Súčasne zapína | Nové možnosti |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Štandardná prázdna vlastnosť | žiadna | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain` |
| `net` | žiadna | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, zdieľaná tabuľka pripravenosti `hio_reactor` |
| `tcp` | `net` | Implementácia `TcpDriver`, vytváranie spojení cez `connectx`, vektorové odosielanie a prijímanie, spravovaný príjem paketov podľa indikácie `kevent64_s::data` |
| `udp` | `net` | Implementácia `UdpDriver`, dávkové odosielanie a prijímanie 64 paketov, odosielanie a prijímanie ECN, overovanie cieľa pripojených soketov |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomické odovzdávanie viacerých popisovačov cez `SCM_RIGHTS`) |
| `fs` | žiadna | `MacFile`, `FsOp`/`FsPool` z `hio_fsblock`, celý asynchrónny súbor a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Žiadna | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rúry) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Žiadna | `ShmDriver` a `MacShm` (`shm_open` + `mmap`) |
| `proc` | Žiadna | `ProcSpawnDriver` (dedenie bielej listiny pri `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Žiadna | `TtyDriver` a `MacRawGuard` |
| `signal` | Žiadna | `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`) |

Keď sú zároveň zapnuté `fs` a `tcp`, `MacDriver` dodatočne implementuje `SendFileDriver` a cez Darwin `sendfile` odosiela súborové úseky do soketu.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov, ohradzovanie vlastností a verejné exporty koreňa crate.
- `src/tune.rs`: platformne nezávislé čisté odvodenie: mapovanie tried kvality služby, zaokrúhľovanie čakacích časov podľa úsekov, zaokrúhľovanie intervalov `io_align` a náhradné odvolanie pri vyšetrení; testovateľné na ne-Darwin hostiteľoch.
- `src/topo.rs`: analýza topológie a umiestnenie kvality služby `MacTopo`, vyšetrenie základnej stránky a nízkeho príkonu, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: zdieľaná vlajka bdelosti a implementácia budenia `EVFILT_USER` – `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` a slučka udalostí `kevent64`, zdieľaný stav pripravenosti `ReactorInner`; dočasný zoznam používa kurzor `change_head` a hrobové značky na elimináciu posúvania po jednotlivých soketoch, registrácia pomocného vyprázdňovania opäť využíva `hio_posix::aux`.
- `src/watch.rs`: implementácia `WatchDriver` pre dohľad nad adresármi, ukončenie procesu a holými popisovačmi; tabuľka slotov opäť využíva `hio_slab::GenSlab`, dohľadové jetóny uchovávajú vysokobitovú dohľadovú značku.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implementácia `ReactorHost` a predávanie `NetDriver` / `NetStdDriver` do zdieľaného reaktora.
- `src/tcp.rs`: predávanie `TcpDriver`, prepojenie `connectx`, `sendfile` a roztrúsené odosielanie `writev` cez `StreamVecHost`.
- `src/udp.rs`: predávanie `UdpDriver` a hromadný spracovanie `recvmsg_x`/`sendmsg_x` cez `UdpBatchHost` s postupným spätným padom po paketoch.
- `src/uds.rs`: predávanie `UdsDriver`; Unix doménové adresy, viazanie a úprata zastaraných ciest sú zabezpečené zdieľaným reaktorom a `hio_posix::uds`.
- `src/fs.rs`: nepreľadný popisovač `MacFile`, viazanie `FsBlockHost`, predávanie `FsDriver` a `SendFileDriver`; `file_alloc` pred odovzdaním diskovému poolu zaokrúhli interval podľa `io_align`, diskový pool a bežné súborové operácie pochádzajú z `hio_fsblock`, POSIX súborové pomôcky z `hio_posix`.
- `src/fs_bulk.rs`: hromadné skenovanie `getattrlistbulk` a čítanie informácií o svazmi cez `FsBulkDirDriver`; hromadný buffer sa zaokrúhľuje hore na základnú stránku.
- `src/mount.rs`: snímkovanie a rozdielové zlučovanie tabuľky pripojení cez `EVFILT_FS` + `getfsstat` (opäť využíva `hio_trait::diff_mount_li`; zmeny zostávajúcej aj celkovej kapacity sa nepočítajú ako opätovné pripojenie); sloty popisovačov opäť využívajú `hio_slab::GenSlab`, pri chýbajúcej veľkosti bloku svazmu sa odvolá na `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: ukážka medzivláknového budenia, dodatočného vyprázdnenia, stohovaného odovzdávania a uvoľňovania voľného času.

## Použitie a rozhranie

Nasledujúci úplne funkčný príklad zodpovedá `examples/wake_cancel.rs`:

```rust
//! Prevláknoové prebúdanie, pomocné vyprázdňovanie a dočasné odovzdanie na jednej macOS slučke udalostí.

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

  /// Čas, počas ktorého môže odosielateľ bežať.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval medzi dvomi prebudeniami odosielateľa.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Krátky horný limit čakania na ukončenie ukázky.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Počet položiek, ktoré výrobca pri každom prebudení vloží.
  const ITEM_CNT: usize = 3;

  /// Zdroje pomocného vyprázdňovania, ktoré slučka vyprázdni pred a po každom čakaní.
  struct DrainHook {
    /// Počet položiek vložených výrobcom, ale ešte slučkou neuvoľnených.
    pending: Arc<AtomicUsize>,
    /// Počet položiek uvoľnených týmto hákom počas životnosti slučky.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Spustí ukážku.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nedokáže fixovať ID vlákna; pri umiestňovaní sa preto požiadava trieda kvality služby pre vybrané jadro,
    // a navyše pripojí mach cache afinitné ukazovatele.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Slučka drží len slabé odkazy; zdroje si samy riadia svoju životnosť.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Bežné OS vlákna slučku nedržia, preto len zvýšia počet prebúdzaní,
    // a vložia prácu pre pomocné vyprázdňovanie.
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
    // Prebudenia, ktoré prídu pred resetom slučky do nečinnosti, urobia len ďalšie kolo neblokujúcim skenovaním
    // bez udalostí jadra, preto odosielateľ neustále prebúdza, kým sa nezaháňa skutočná udalosť prebudenia.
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

    // Základná zostava neustavuje žiadne zmeny jadra, preto vyprázdňovanie nič neodovzdáva.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Obmedzené čakanie vráti odozvu aj bez dokončenia, keď časovač vyprší.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Úprata v nečinnosti uvoľní buffre, ktoré ostali po vyprázdnených záplavách.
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

### Základný riadič a medzivláknové budenie

- `MacPlatform` implementuje `Platform`, `probe_topo` vráti `MacTopo`, `new_driver` vytvorí viazané na aktuálne vlákno `Rc<MacDriver>` a prevláknoovo prenositeľné `MacWake` a snaží sa nastaviť aktuálne vlákno na `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` je ekvivalentné; `new_with_tick` priamo prijíma čakacie úseky.
- `MacDriver` implementuje `IoDriver` a poskytuje `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. `submit_wait(None)` čaká na dokončenie, prebudenie alebo signál; `Some(d)` obmedzí dĺžku čakania; po inštalácii úseku sa nenulové čakanie zaokrúhľuje hore na ten úsek, neinštalovaný úsek alebo nulové čakanie ponecháva pôvodnú dĺžku, časový limit presahujúci `i32::MAX` sekúnd sa preruší.
- `MacDriver` navyše ponúka `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Po zapnutí `net` sú k dispozícii `ready_live_cnt`, `ready_seg_cnt`; po zapnutí `fs` sú k dispozícii `fs_pool_started` a `fs_pool`.
- `AuxDrain::drain` vráti počet položiek spracovaných v tomto kole. `submit_wait` pred spánkom a po návrate vyprázdni jeden raz registrované zdroje, takže položky odovzdané jadrovým vláknom netreba čakať na časovač, položky odovzdané inými vláknami prídu spolu s budením.
- `MacWake` implementuje `RemoteWake`, `wake` sa dá vyvolať z ľubovoľného vlákna. Po zavretí úchytu sa volanie stane prázdna operácia; ak cieľový cyklus beží, nastaví sa len zdieľaná vlajka, `EVFILT_USER` sa spustí až keď cieľ je voľný.

### Topologický prieskum a hodiny

- `MacTopo` implementuje `Topology`, číta `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, označí úroveň nula ako výkonné jadrá a zvyšné ako efekčné; pri chýbajúcom strome skomplikuje na `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`.
- `pin_current` podľa typu jadra nastaví `QOS_CLASS_USER_INTERACTIVE` alebo `QOS_CLASS_UTILITY` a zapíše cache afinitnú etiketu pomocou `thread_affinity_policy`; `pin_verify` načíta späť afinitnú politiku, keď jadro nepodporuje dopyt, pouije sa vlastné kvalitatívne služby tohto vlákna.
- `probe_page_byte` uprednostňuje `hw.pagesize`, pri zlyhaní sa odvolá na `hio_buf::page_byte()`, ďalej na 4 KiB; `probe_low_power` číta len `HIO_LOW_POWER`, chýbajúca hodnota alebo `0` znamená `false`, pri zlyhaní vyšetrenia sa neprezleže zapne aktívne opytovanie.
- `profile_env` spojí základnú stránku, nízky príkon a predvolbu do `ProfileEnv`; macOS nemá NUMA ani cgroup, obe zostávajú vypnuté.
- `background_worker_init` sa dá priamo odovdať `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` pri vytvorení používa rovnaký pramec na nastavenie aktuálneho vlákna do interaktívnej triedy. Oba používajú `pthread_set_qos_class_np` na nastavenie aktuálneho vlákna, pri zlyhaní sa zachová len dedičená trieda.
- `MacClock` implementuje `Clock`, `now_ns` aj `mono_now_ns` čítajú `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Hodiny poskytuje commpage, vzorkovanie nevstupuje do systémového volania a počas životnosti procesu zostáva monotónne.
- Modul `platform` existuje len pri macOS buildoch, `IS_NATIVE` je vždy pravda.

### Hardvérové prispôsobované úrovně

- Veľkosť stránky sa riadi podľa `hw.pagesize`, `io_align` je `max(4 KiB, page_byte)`; 16 KiB stránka Apple Silicon tak obmedzuje zároveň priame I/O buffre aj intervaly predalokácie.
- Slučka udalostí predvolene používa presné čakanie volajúceho; s nenulovým úsekom z `new_with_tick` sa obmedzený časový limit zaokrúhľuje hore na ten úsek, nulový časový limit stále vykoná len jedno neblokujúce skenovanie.
- P/E jadra sa určujú podľa `hw.perflevel*`, pri chýbaní sa všetky odvolajú na výkonnostné jadro; slučka udalostí získa interaktívnu triedu, blokovacie vlákna môžu nainštalovať utilitnú triedu, nastavenie môže v prevádzke bezpečne zlyhať, už viazané vlákna si udrží triedu jadra.
- Nízky príkon deklarujú spúšťajúci prostredníctvom `HIO_LOW_POWER` (neprázdne a nie `0` znamená zapnuté); po nastavení runtime núti `Interrupt` a vypne NAPI, macOS backend stav batérie sám neusúdzuje.

### Všeobecné sokety a buffery

Vyžaduje zapnutú vlastnosť `net`.

- `UnboundSock` zabalený popisovač ešte nepriradený k žiadnemu cyklu, implementuje `AsRawFd` a `AsFd`, možno pozerať protokolovú rodinu a typ pomocou `domain`, `sock_type`, a migrovať medzi jadrami hodnotou.
- `MacSock` je soket osvojený cyklusom, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ sa nedá prenášať medzi vláknami, pri deštruktore sa vráti slot pripravenosti.
- `MacBufPool` a `MacManagedBuf` sú typové aliasy pre `hio_buf::ManagedBufPool` a `ManagedBuf`, zdieľajúci rovnakú implementáciu s inými backendmi. Pool poskytuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; buffer poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- `MacDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a predvolené `sock_drop`. Nové deskriptory sa jednotne nastavujú na neblokovanie, `FD_CLOEXEC` a `SO_NOSIGPIPE` a podľa `SockCfg` sa aplikuje opakované použitie adresy, `TCP_NODELAY`, buffery pre odosielanie a prijímanie a `IPV6_V6ONLY`.
- Enkódovanie adries zapisuje do `sin_len` alebo `sin6_len`; pri dekode sa najprv overí, že dĺžka postačuje na pokrytie adresnej rodiny a príslušnej varianty, až potom sa prečítajú polia.

### TCP prenos a odosielanie súborov

- Po zapnutí vlastnosti `tcp` implementuje `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` prioritne volá `connectx` a odosiela prvý balík so SYN; keď jadro zamietne toto volanie, skomplikuje sa bežné `connect` plus odoslanie. Po asynchrónnom dokončení sa `SO_ERROR` rozlíši úspech od odmietnutia.
- Vektorové odosielanie/prijímanie používa `readv` a `writev`; do 16 `iovec` sa umiestnia na stosi, nad tento limit sa presunú na kopa a sú obmedzené `IOV_MAX`. `tcp_send_zc` na Darwin nemá cestu bez kopírovania, je to isté čo `tcp_send`.
- `tcp_recv_managed` číta bajtovú hodnotu priloženú k udalosti pripravenosti, pri potrebe preverí `FIONREAD` a jedným `MSG_PEEK`, potom požičia najmenší možné poolový blok; keď hodnota nepadne, vráti poolový blok a opäť zaspí.
- Pri zapnutom `fs` aj `tcp` používajú `MacDriver::send_file_fd` a `SendFileDriver::send_file_raw` `sendfile` na prenos súborových intervalov. Jadro pri `EAGAIN` alebo prerušení signálom napíše aj prenesené bajty, slučka podľa toho posunie ofs; nulová dĺžka požiadavky vráti pred volaním, nestreamovací socket hlási `InvalidInput`.

### UDP šaržovanie a ECN

Vyžaduje zapnutú vlastnosť `udp`.

- `MacDriver` implementuje `UdpDriver`, zahŕňa synchronnú konfiguráciu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrónne jednotbalíkové aj šaržové odosielanie/prijímanie (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokovú rýchlu cestu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit jednej série je 64 datagramov. `recvmsg_x` a `sendmsg_x` sa pri prvom použití rozoznajú cez `dlsym(RTLD_DEFAULT, ...)` a napichnú sa do cache na proces; chýbajúci symbol alebo návrat `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` spustí postupný spätný pad na `recvmsg` a `sendmsg`. Ladiaca zostava môže nastaviť `HIO_MAC_UDP_NO_MSG_X` na vynútenie spätného padu, premenná sa číta raz na proces.
- `udp_send_connected` a `try_send_connected` vynechávajú cieľovú adresu na pripojených soketoch, čím sa vyhýbajú zamietnutiu explicitnej adresy XNU pomocou `EISCONN`.
- `MsghdrX` je deklarová podľa XNU `struct msghdr_x`, kompilačné asserty zviažu offset každého poľa verejného `msghdr` a celkovú veľkosť a zarovnanie k tejto štruktúre.
- Prijímajúca strana číta traffic triedu každého balíka pomocou `IP_RECVTOS` alebo `IPV6_RECVTCLASS`, zoberie spodné dva bity ako ECN code point; `set_tos_ecn` zapíše do `IP_TOS` a `IPV6_TCLASS`.
- Šaržové odoslanie pre spojené sokety najprv prečíta protistranu cez `getpeername` a porovná po balíku, pri nezhode raportuje `EISCONN`, aby sa predišlo `sendmsg_x` ticho ignorovať cieľovú adresu na spojenej rýchlej ceste.
- `set_gro` prijme požiadavku, ale nerealizuje zlúčovanie, `gso_max_seg` vracia 1; `udp_send_gso` odosieta každý segment ako samostatný datagram cez šaržové volanie.

### Unix doménové sokety

Vyžaduje zapnutú vlastnosť `uds`.

- `MacDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí byť netrázda súborová cesta na FS: abstraktné mena začínajúca NUL sa odmieta, vnútorné NUL a cesta vrátane záverečného NUL, ktorá sa nezmestí do dĺžky `sun_path`, tiež vyvolá chybu; pri enkódovaní sa zapisuje `sun_len`, dĺžka pokrýva adresnú rodinu, cestu a záverečné NUL.
- `uds_bind` pri `EADDRINUSE` najprv prepojí danú cestu datagramovou sondou: len zastarané položky, ktoré sú stále soketové súbory a vrátia `ECONNREFUSED`, sa odstránia a skúsi sa znova, aktívny poslúchateľ, bežný súbor, adresár a symbolický odkaz zostanú nezmenené.

### Odložené uvoľnenie dohľadových popisovačov

- Popisovače dohľadov adresárov a pripojení, ktoré sa zničia počas požičania stavu slučky, odložia slot a popisovač do vlákno-lokálnej odloženej fronty, zavrie sa pri ďalšom `submit_wait`; popisovač zostáva otvorený, kým `EV_DELETE` nedokončí, čím sa zabráni novému dohľadu, ktorý by počas mazania opätovne použil rovnaký symbol popisovača.
- Ak je front uvoľňovania socketov prázdny, preskočí sa degradácia slabého odkazu a porovnanie vlastníka, nečinné kola už nenesú tento náklad.

### Súborové operácie a diskový pool

Vyžaduje zapnutú vlastnosť `fs`.

- `MacFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Popisovač sa udržiava ako `Rc<OwnedFd>`, bežné operácie držia vlastnú kópiu, po zrušení future a zahodení úchytu sa zavrie posledným držiteľom.
- `hio_fsblock::FsPool` spúšťa `MacDriver::fs_pool` na vyžiadanie. `submit` vráti `FsFuture`, `submit_batch` vráti podľa vstupu zoradené `Vec<FsFuture<R>>`, všetky výstupy sú `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` slúžia na pozorovanie.
- `FsOp` poskytuje `nop`, `callback` a nebezpečné konštrukčné funkcie `read_at`, `write_at`, ktoré vyžadujú, aby volajúci garantoval životnosť popisovača a buffera. Keď sa future vopred zahodí, skráti sa podľa zrušeniacieho príznamku prstencového slotu, zanechané zaťaženie čaká pri sloti, jadrové vlákno ho uvoľní pri vyprázdňovaní dokončovacích udalostí.
- Medzi jadrovým a pracujúcim vláknom sú dva 256-slotové jednosmerové SPSC prstence, každý index obsadzuje jeden 128-byte cache riadok; pred spánkom pracujúceho vlákna a pred zazvonením dverí jadrového vlákna sa vykoná `SeqCst` bariera, aby sa predišlo reorganizácii zapisovania a načítania na ARM64, ktorá by stratila budenie. Pracujúce vlákno zachytí panic operácie a zverejní chybové dokončenie, aby sa prstencový slot neušiel navždy.
- `MacDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, predvolené `file_drop` a ďalej `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nemá `O_DIRECT`, `Cap::direct_io` je pravdivé; pri otvorení sa `F_NOCACHE` vypne zjednotená cache bufrov pre daný popisovač, zamietnutie tejto pomôcky spôsobí zlyhanie otvorenia; `no_cache` cache len usilovne vypne. Bežné čítanie a zápis sa `pread` a `pwrite` zverujú pracovným vláknam, jednorazová dĺžka ≤ `i32::MAX`; popisovače s `O_APPEND` prepnú na `write`, pretože XNU na `pwrite` zahadzuje sémantiku pridávania.
- `file_sync` – `SyncMode::Data` a `SyncMode::Barrier` idú cez `F_BARRIERFSYNC`, `SyncMode::Full` cez `F_FULLFSYNC`; keď zväzok nepodporuje príslušné príkazy, skomplikuje sa na `fsync`. `fs_sync_dir` otvorí adresár s `O_DIRECTORY` a spustí `F_FULLFSYNC`.
- `file_alloc` najprv zaokrúhli `[off, off + len)` von podľa `io_align`, potom cez `F_PREALLOCATE` s `F_PEOFPOSMODE` predalokuje do cieľového konca, najprv vyžaduje spojitý úsek, pri zlyhaní odmieta spojitú a opäť skúsi; zaokrúhlenie, ktoré by prekračilo `i64::MAX`, ponechá pôvodný interval na rozhodnutie hranicovou kontrolou, pôvodne mimo hranice požiadavky vráti neplatný vstup, bez obiehania.
- Popisovače otvorené cez `F_NOCACHE` obchádzajú zjednotenú cache; buffre čítania/zapisu a súborové intervaly by mali ležať na hraniciach `io_align`; buffrovú stranu zabezpečuje `hio_buf::AlignedBuf`, `file_advise` prepína postupné predčítanie cez `F_RDAHEAD`, `Advise::DontNeed` vráti priamo.

### Krížové buildy ne-macOS

V ne-macOS cieľoch sa nekompilujú moduly riadiaceho, siete ani súborov, modul `platform` neexistuje; crate ponechá len prázdny koreňový modul. Hlavná pracovná oblasť tak dokáže dokončiť prekřížovú kompiláciu a kontrolu v prostrediach Linux, Windows a iných.
