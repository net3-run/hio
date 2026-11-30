[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS backend hio runtime, priamo implementovaný na rozhraní `kevent64` nad `kqueue`; poskytuje jedn jadrovej spúšťacej slučke riadenie topológie a kvality služby, prebúdanie medzi vláknami, cache pripravenosti socketov, TCP, UDP, Unix doménové sockety a súborový pool spúšťaný na vyžiadanie.

macOS nemá `eventfd` a socketom nemožno podať asynchrónny submit. `hio_mac` nese slučku na jednom deskriptore `kqueue`; odoslanie, zbieranie výsledkov aj prebúdanie sa zbiehajú do jedného kanála; bežné súbory nedokáže `kqueue` poháňať, preto sa zverujú vláknu súborového poolu spúšťanému na vyžiadanie.

## Hlavné vlastnosti

- Jednoduchý popisovač udalostného cyklu: odovzdávanie, žatva a budenie zdieľajú jeden `kqueue`; zmeny sa odovzdávajú jadrám v šaržiach po 128 a čítajú sa odpočty `EV_ERROR`, limit udalostnej šarže je taktiež 128.
- Hranovo spúšťaná pripravenosť: pri prvom prevzatí sa dočasne uložia `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`), registrácia sa hromadne podá so ďalším kolenom `submit_wait`; v ustálenom stave sa pre odosielanie a prijímanie už žiadne zmeny nepodávajú; každý socket je priamo pripojený k jedn jadrovej cache `Rc<SockReady>`, horúca cesta je bez zámkov.
- Medzivláknové budenie: `MacWake` drží zdieľanú vlajku bdelosti a registrované `EVFILT_USER`; ak cieľový cyklus beží, zmení sa len vlajka, do jadra vstupuje pomocou `NOTE_TRIGGER` až keď cieľ spí alebo má ísť do spánku.
- Umiestnenie kvality služieb: `MacTopo` parsovaním `hw.perflevel*` rozlíši výkonné jadrá od efekčných, pri umiestnení nastaví triedu kvality služby `pthread` a priloží Mach cache afinitnú hint.
- Voliteľný diskový pool: `FsPool` sa spustí pri prvom súborej operácii; pracovné vlákno rezidentné na výkonnostnom jadre s triedou `QOS_CLASS_USER_INITIATED` tak nedoplatí latenciu prebúdzania medzi klastrami pri synchronných náhlých výskytov; jadro a pracovné vlákno komunikujú cez dva 128-bajtové zarovnané SPSC prstence; sloty prstencov sú obmedzené na jeden cache riadok (`FsOp` ≤ 48 B, `SubJob` a `DoneJob` ≤ 64 B), voľné boxy `OpenPath` a `IovSet` sa vracajú do poolu na opätovné použitie.
- Synchronná deštrukcia: `Drop` pre `MacFile` a `MacSock` priamo uvoľní deskriptory a registrácie pripravenosti cez predvolené `file_drop` / `sock_drop` v volajúcom vlákne, nealokuje úlohu a nezávisí od spúšťania slučky.
- Ortogonálne rezy vlastností: `net`, `tcp`, `udp`, `uds`, `fs` sú oddelene ohradené, príslušné primitívy sa zavádzajú na požiadanie.

## Ohradzovanie vlastností

| Názov funkcie | Súčasne zapína | Nové možnosti |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Predvolená prázdna funkcia | Žiadna | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | Žiadna | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`, tabuľka pripravenosti soketov |
| `tcp` | `net` | Implementácia `TcpDriver`, vytváranie spojení cez `connectx`, vektorové odosielanie a prijímanie, spravovaný príjem paketov podľa indikácie `kevent64_s::data` |
| `udp` | `net` | Implementácia `UdpDriver`, dávkové odosielanie a prijímanie 64 paketov, odosielanie a prijímanie ECN, overovanie cieľa pripojených soketov |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomické odovzdávanie viacerých popisovačov cez `SCM_RIGHTS`) |
| `fs` | Žiadna | `MacFile`, `FsOp`, `FsPool`, kompletná asynchrónna práca so súbormi a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Žiadna | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rúry) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Žiadna | `ShmDriver` a `MacShm` (`shm_open` + `mmap`) |
| `proc` | Žiadna | `ProcSpawnDriver` (dedenie bielej listiny pri `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Žiadna | `TtyDriver` a `MacRawGuard` |
| `signal` | Žiadna | `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`) |

Keď sú zároveň zapnuté `fs` a `tcp`, `MacDriver` dodatočne implementuje `SendFileDriver` a cez Darwin `sendfile` odosiela súborové úseky do soketu.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov, ohradzovanie vlastností a verejné exporty koreňa crate.
- `src/error.rs`: `MacError` a konverzia na `io::Error`.
- `src/topo.rs`: `MacTopo` – parsovanie topológie a umiestnenie kvality služby, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: zdieľaná vlajka bdelosti a implementácia budenia `EVFILT_USER` – `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` a udalostný cyklus `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, enkódovanie soketových adries a čakanie na pripravenosť.
- `src/tcp.rs`: `TcpDriver`, spájanie cez `connectx`, vektorové odosielanie/prijímanie, riadené prijímanie a `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, šaržové `recvmsg_x`/`sendmsg_x` a po paketovú rezerváciu.
- `src/uds.rs`: `UdsDriver`, enkódovanie Unix doménovej adresy a uvoľnenie zastaraných ciest.
- `src/fs_pool.rs`: `FsPool`, jednosmerové SPSC prstence, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` a `SendFileDriver`.
- `examples/wake_cancel.rs`: ukážka medzivláknového budenia, dodatočného vyprázdnenia, stohovaného odovzdávania a uvoľňovania voľného času.

## Použitie a rozhranie

Nasledujúci úplne funkčný príklad zodpovedá `examples/wake_cancel.rs`:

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

### Základný riadič a medzivláknové budenie

- `MacPlatform` implementuje `Platform`, `probe_topo` vracia `MacTopo`, `new_driver` vytvorí viazané `Rc<MacDriver>` pre aktuálne vlákno a `MacWake`, ktorý sa dá prenášať medzi vláknami. `MacDriver::new` je ekvivalentne použiteľné.
- `MacDriver` implementuje `IoDriver` a poskytuje `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. `submit_wait(None)` čaká na dokončenie, budenie alebo signál, `Some(d)` obmedzí dĺžku čakania; časový limit presahujúci `i32::MAX` sekúnd sa oseká.
- `MacDriver` má tiež `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Po zapnutí `net` poskytuje `ready_live_cnt`, `ready_seg_cnt`; po zapnutí `fs` poskytuje `fs_pool_started` a `fs_pool`.
- `AuxDrain::drain` vráti počet položiek spracovaných v tomto kole. `submit_wait` pred spánkom a po návrate vyprázdni jeden raz registrované zdroje, takže položky odovzdané jadrovým vláknom netreba čakať na časovač, položky odovzdané inými vláknami prídu spolu s budením.
- `MacWake` implementuje `RemoteWake`, `wake` sa dá vyvolať z ľubovoľného vlákna. Po zavretí úchytu sa volanie stane prázdna operácia; ak cieľový cyklus beží, nastaví sa len zdieľaná vlajka, `EVFILT_USER` sa spustí až keď cieľ je voľný.

### Topologický prieskum a hodiny

- `MacTopo` implementuje `Topology`, číta `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, označí úroveň nula ako výkonné jadrá a zvyšné ako efekčné; pri chýbajúcom strome skomplikuje na `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`.
- `pin_current` podľa typu jadra nastaví `QOS_CLASS_USER_INTERACTIVE` alebo `QOS_CLASS_UTILITY` a zapíše cache afinitnú etiketu pomocou `thread_affinity_policy`; `pin_verify` načíta späť afinitnú politiku, keď jadro nepodporuje dopyt, pouije sa vlastné kvalitatívne služby tohto vlákna.
- `MacClock` implementuje `Clock`, `now_ns` aj `mono_now_ns` čítajú `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Hodiny poskytuje commpage, vzorkovanie nevstupuje do systémového volania a počas životnosti procesu zostáva monotónne.
- Modul `platform` existuje len pri macOS buildoch, `IS_NATIVE` je vždy pravda.

### Všeobecné sokety a buffery

Vyžaduje zapnutú vlastnosť `net`.

- `UnboundSock` zabalený popisovač ešte nepriradený k žiadnemu cyklu, implementuje `AsRawFd` a `AsFd`, možno pozerať protokolovú rodinu a typ pomocou `domain`, `sock_type`, a migrovať medzi jadrami hodnotou.
- `MacSock` je soket osvojený cyklusom, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ sa nedá prenášať medzi vláknami, pri deštruktore sa vráti slot pripravenosti.
- `MacBufPool` poskytuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; `MacManagedBuf` poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- `MacDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a predvolené `sock_drop`. Nové deskriptory sa jednotne nastavujú na neblokovanie, `FD_CLOEXEC` a `SO_NOSIGPIPE` a podľa `SockCfg` sa aplikuje opakované použitie adresy, `TCP_NODELAY`, buffery pre odosielanie a prijímanie a `IPV6_V6ONLY`.
- Enkódovanie adries zapisuje do `sin_len` alebo `sin6_len`; pri dekode sa najprv overí, že dĺžka postačuje na pokrytie adresnej rodiny a príslušnej varianty, až potom sa prečítajú polia.

### TCP prenos a odosielanie súborov

- Po zapnutí vlastnosti `tcp` implementuje `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` prioritne volá `connectx` a odosiela prvý balík so SYN; keď jadro zamietne toto volanie, skomplikuje sa bežné `connect` plus odoslanie. Po asynchrónnom dokončení sa `SO_ERROR` rozlíši úspech od odmietnutia.
- Vektorové odosielanie/prijímanie používa `readv` a `writev`; do 16 `iovec` sa umiestnia na stosi, nad tento limit sa presunú na kopa a sú obmedzené `IOV_MAX`. `tcp_send_zc` na Darwin nemá cestu bez kopírovania, je to isté čo `tcp_send`.
- `tcp_recv_managed` číta bajtovú hodnotu priloženú k udalosti pripravenosti, pri potrebe preverí `FIONREAD` a jedným `MSG_PEEK`, potom požičia najmenší možné poolový blok; keď hodnota nepadne, vráti poolový blok a opäť zaspí.
- Keď sú zároveň zapnuté `fs` a `tcp`, `MacDriver::send_file_fd` a `SendFileDriver::send_file_raw` používajú `sendfile` na prenos súborových úsekov. Jadro pri `EAGAIN` alebo prerušení signálom tiež odosleje už posunuté bajty, cyklus podľa toho posunie offset; nulodĺžkové požiadavky sa pred volaním okamžite vracajú.

### UDP šaržovanie a ECN

Vyžaduje zapnutú vlastnosť `udp`.

- `MacDriver` implementuje `UdpDriver`, zahŕňa synchronnú konfiguráciu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrónne jednotbalíkové aj šaržové odosielanie/prijímanie (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokovú rýchlu cestu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit jednej šarže je 64 datagramov. `recvmsg_x` a `sendmsg_x` sa pri prvom použití rozbalia cez `dlsym(RTLD_DEFAULT, ...)` a cache na úrovni procesu; chýbajúci symbol alebo návrat `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` vyvolá po paketovú rezerváciu `recvmsg` a `sendmsg`. V odlaďovacom buildi sa `HIO_MAC_UDP_NO_MSG_X` nastaví na vynútenie rezervačnej cesty.
- `MsghdrX` je deklarová podľa XNU `struct msghdr_x`, kompilačné asserty zviažu offset každého poľa verejného `msghdr` a celkovú veľkosť a zarovnanie k tejto štruktúre.
- Prijímajúca strana číta traffic triedu každého balíka pomocou `IP_RECVTOS` alebo `IPV6_RECVTCLASS`, zoberie spodné dva bity ako ECN code point; `set_tos_ecn` zapíše do `IP_TOS` a `IPV6_TCLASS`.
- Šaržové odoslanie pre spojené sokety najprv prečíta protistranu cez `getpeername` a porovná po balíku, pri nezhode raportuje `EISCONN`, aby sa predišlo `sendmsg_x` ticho ignorovať cieľovú adresu na spojenej rýchlej ceste.
- `set_gro` prijme požiadavku, ale nerealizuje zlúčovanie, `gso_max_seg` vracia 1; `udp_send_gso` odosieta každý segment ako samostatný datagram cez šaržové volanie.

### Unix doménové sokety

Vyžaduje zapnutú vlastnosť `uds`.

- `MacDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí byť netrázda súborová cesta na FS: abstraktné mena začínajúca NUL sa odmieta, vnútorné NUL a cesta vrátane záverečného NUL, ktorá sa nezmestí do dĺžky `sun_path`, tiež vyvolá chybu; pri enkódovaní sa zapisuje `sun_len`, dĺžka pokrýva adresnú rodinu, cestu a záverečné NUL.
- `uds_bind` pri `EADDRINUSE` najprv prepojí danú cestu datagramovou sondou: len zastarané položky, ktoré sú stále soketové súbory a vrátia `ECONNREFUSED`, sa odstránia a skúsi sa znova, aktívny poslúchateľ, bežný súbor, adresár a symbolický odkaz zostanú nezmenené.

### Súborové operácie a diskový pool

Vyžaduje zapnutú vlastnosť `fs`.

- `MacFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Popisovač sa udržiava ako `Rc<OwnedFd>`, bežné operácie držia vlastnú kópiu, po zrušení future a zahodení úchytu sa zavrie posledným držiteľom.
- `FsPool` sa spustí na požiadanie cez `MacDriver::fs_pool`. `submit` vracia `FsFuture`, `submit_batch` vracia `Vec<FsFuture<R>>` v poradí vstupu, ich výstupy sú vždy `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` slúžia na monitorovanie.
- `FsOp` poskytuje `nop`, `callback` a nebezpečné konštrukčné funkcie `read_at`, `write_at`, ktoré vyžadujú, aby volajúci garantoval životnosť popisovača a buffera. Keď sa future vopred zahodí, skráti sa podľa zrušeniacieho príznamku prstencového slotu, zanechané zaťaženie čaká pri sloti, jadrové vlákno ho uvoľní pri vyprázdňovaní dokončovacích udalostí.
- Medzi jadrovým a pracujúcim vláknom sú dva 256-slotové jednosmerové SPSC prstence, každý index obsadzuje jeden 128-byte cache riadok; pred spánkom pracujúceho vlákna a pred zazvonením dverí jadrového vlákna sa vykoná `SeqCst` bariera, aby sa predišlo reorganizácii zapisovania a načítania na ARM64, ktorá by stratila budenie. Pracujúce vlákno zachytí panic operácie a zverejní chybové dokončenie, aby sa prstencový slot neušiel navždy.
- `MacDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, predvolené `file_drop` a okrem iného `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nemá `O_DIRECT`, `direct_supported` vracia pravdu, pri otvorení sa popisovač vypne unified buffer cache cez `F_NOCACHE`, odmietnutie tohto hintu spôsobí zlyhanie otvorenia; `no_cache` len usilovne vypne cache. Bežné čítanie a zapisovanie sa odovzdajú pracujúcemu vláknu cez `pread` a `pwrite`, s jednorazovou dĺžkou do `i32::MAX`; handles s `O_APPEND` sa odosielajú cez `write`, lebo XNU v `pwrite` zahodí sémantiku dohadenia.
- `file_sync` – `SyncMode::Data` a `SyncMode::Barrier` idú cez `F_BARRIERFSYNC`, `SyncMode::Full` cez `F_FULLFSYNC`; keď zväzok nepodporuje príslušné príkazy, skomplikuje sa na `fsync`. `fs_sync_dir` otvorí adresár s `O_DIRECTORY` a spustí `F_FULLFSYNC`.
- `file_alloc` rezervuje do cieľového konca pomocou `F_PREALLOCATE` a `F_PEOFPOSMODE`, najprv požaduje súvislosť, po zlyhaní skúsi bez súvislosti; `file_advise` prepína sériové predčítanie pomocou `F_RDAHEAD`, `Advise::DontNeed` sa okamžite vráti.

### Krížové buildy ne-macOS

Pre ne-macOS cieľov sa riadič, sietové a súborové moduly nekompilujú, exportujú sa len `MacError` a `From<MacError> for io::Error`, modul `platform` tiež neexistuje. Horná úroveň workspacie tak môže dokončiť cross-platform kompiláciu a kontrolu v prostrediach ako Linux, Windows atď.
