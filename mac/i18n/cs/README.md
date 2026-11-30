[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS backend běhového prostředí hio, přímo implementovaný na rozhraní `kevent64` knihovny `kqueue`, poskytující topologii a řízení kvality služeb, probuzení napříč vlákny, cacheování připravenosti soketů, TCP, UDP, Unix doménové sokety a souborový pool spouštěný na požadání.

macOS nemá `eventfd` a nelze na soketech podávat asynchronní požadavky. `hio_mac` hostí smyčku v jednom deskriptoru `kqueue`; odesílání, sklízení i probuzení konvergují do jedné cesty. Běžné soubory nelze řídit pomocí `kqueue`, ošetřují je pracovní vlákna souborového poolu spouštěného na požadání.

## Klíčové vlastnosti

- Smyčka s jedním deskriptorem: odesílání, sběr a probuzení využívají jeden `kqueue`; změny se podávají jádru v dávkách po 128 a čtou se potvrzení `EV_ERROR`, maximální velikost dávky událostí je stejně 128.
- Připravenost s okrajovou výrazností: při prvním zařazení se dočasně uloží `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`), registrace se hromadně podají v následujícím kole `submit_wait`; v ustáleném stavu se již žádné změny nepodávají. Každý soket je přímo propojen s jednorychlovou cache `Rc<SockReady>`, kritická cesta je bez zámků.
- Probuzení napříč vlákny: `MacWake` drží sdílenou značku bdělosti a zaregistrovaný `EVFILT_USER`; když cílová smyčka běží, mění se jen značka; do jádra se `NOTE_TRIGGER` vstupuje pouze tehdy, je-li cíl v spánku nebo se do něj chystá.
- Umístování podle třídy služeb: `MacTopo` z `hw.perflevel*` určuje výkonová a efektivní jádra, při umístování nastaví třídu služby `pthread` a připojí Mach afinitní nápovědy pro cache.
- Volitelný diskový pool: `FsPool` se spustí při první souborové operaci, pracovní vlákna s prioritou `QOS_CLASS_USER_INITIATED` bydlí na výkonnostních jádrech, čímž se vyhne platbě latence probuzení napříč klasterem při synchronních špičkách. Jádro a pracovní vlákna komunikují přes dvě 128bajtové zarovnané jednoprovodní-jednokonsumní prstence; sloty prstence jsou omezeny na jednu cache řádku (`FsOp` ≤ 48 B, `SubJob` a `DoneJob` ≤ 64 B), nevyužité objekty `OpenPath` a `IovSet` se vrací do poolu na opětovné využití.
- Synchronní destrukce: `Drop` u `MacFile` a `MacSock` uvolní deskriptory i registrace připravenosti přímo na volajícím vlákně prostřednictvím výchozí `file_drop` / `sock_drop`, nealokuje žádné úlohy a nezávisí na běhu smyčky.
- Ortogonální řezy funkcemi: `net`, `tcp`, `udp`, `uds`, `fs` – každý má vlastní přepínač a podle potřeby se importují příslušné prymitivy.

## Přepínání funkcí

| Název funkce | Současně aktivováno | Přidané funkce                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Výchozí prázdná funkce | Žádné | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Žádné    | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabulka připravenosti socketů               |
| `tcp`      | `net`    | Implementace `TcpDriver`, navazování spojení `connectx`, vektorové odesílání a přijímání, správné přijímání paketů dle `kevent64_s::data` |
| `udp`      | `net`    | Implementace `UdpDriver`, dávkové odesílání a přijímání 64 paketů, ECN, ověření cíle u připojených socketů |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomické předání více popisovačů pomocí `SCM_RIGHTS`)            |
| `fs`       | Žádné    | `MacFile`, `FsOp`, `FsPool`, kompletní asynchronní soubory a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Žádné    | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/roura) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Žádné    | `ShmDriver` a `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc`     | Žádné    | `ProcSpawnDriver` (dědění bílého seznamu `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                  |
| `tty`      | Žádné    | `TtyDriver` a `MacRawGuard`                                                                          |
| `signal`   | Žádné    | `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`)                                                       |

Jsou-li současně aktivní `fs` i `tcp`, `MacDriver` navíc implementuje `SendFileDriver`, který přes Darwin funkci `sendfile` přenáší souborové rozestupy do socketu.

## Rozvržení souborů

- `src/lib.rs`: organizace modulů, přepínání funkcí a veřejná exportace na kořeni crate.
- `src/error.rs`: `MacError` a převod na `io::Error`.
- `src/topo.rs`: `MacTopo` – analýza topologie a umístování podle třídy služby, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: sdílená značka bdělosti a implementace probuzení přes `EVFILT_USER` – `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` a smyčka událostí `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodování adres socketů a čekání na připravenost.
- `src/tcp.rs`: `TcpDriver`, navázání spojení přes `connectx`, vektorové I/O, správné přijímání dat a `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, zásobování `recvmsg_x`/`sendmsg_x` a postratový režim datagram po datagramu.
- `src/uds.rs`: `UdsDriver`, kodování adres v Unix doméně a recyklace zastaralých cest.
- `src/fs_pool.rs`: `FsPool`, kruh jednovýrobce-jednospotřebitele, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` a `SendFileDriver`.
- `examples/wake_cancel.rs`: ukázka probuzení napříč vlákny, pomocného vyprazdňování, odloženého odeslání a úklidu nečinnosti.

## Použití a rozhraní

Následující úplný spustitelný příklad odpovídá souboru `examples/wake_cancel.rs`:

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

### Základní ovladač a probuzení napříč vlákny

- `MacPlatform` implementuje `Platform`; `probe_topo` vrací `MacTopo`; `new_driver` vytvoří `Rc<MacDriver>` vázané na aktuální vlákno a `MacWake` předávatelné napříč vlákny. Ekvalentně lze použít `MacDriver::new`.
- `MacDriver` implementuje `IoDriver` a nabízí `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. `submit_wait(None)` čeká na dokončení, probuzení nebo signál; `Some(d)` omezuje délku čekání; časový limit přesahující `i32::MAX` sekund se ořízne.
- `MacDriver` navíc poskytuje `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Po zapnutí `net` jsou k dispozici `ready_live_cnt` a `ready_seg_cnt`; po zapnutí `fs` jsou k dispozici `fs_pool_started` a `fs_pool`.
- `AuxDrain::drain` vrací počet položek zpracovaných v tomto kole. `submit_wait` před usnutím i po návratu jednou vyprazdňuje zaregistrované zdroje, takže položky vložené jádrovým vlákem nepotřebují čekat na časovač; položky z ostatních vláken dorazí spolu s probuzením.
- `MacWake` implementuje `RemoteWake`; `wake` lze zavolat z libovolného vlákna. Po uzavření úchytu se volání stává prázdnou operací; když cílová smyčka běží, nastaví se jen sdílená značka; `EVFILT_USER` se spustí pouze tehdy, je-li cíl v nečinnosti.

### Detekce topologie a hodiny

- `MacTopo` implementuje `Topology`, čte `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; úroveň nula označí jako výkonová jádra, zbývající jako efektivní; při chybě stromu se stáhne na `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`.
- `pin_current` podle typu jádra nastaví `QOS_CLASS_USER_INTERACTIVE` nebo `QOS_CLASS_UTILITY` a přes `thread_affinity_policy` zapíše afinitní značku cache; `pin_verify` přečte zpět afinitní politiku – když jádro nepodporuje dotaz, použije se nápověda o třídě služby tohoto vlákna.
- `MacClock` implementuje `Clock`; `now_ns` i `mono_now_ns` čtou `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tato hodina je poskytovaná commpage, vzorkování neprojde systémovým voláním a v životním cyklu procesu zůstává monotónní.
- Modul `platform` existuje pouze v macOS sestaveních; `IS_NATIVE` je vždy pravda.

### Univerzální sokety a buffery

Vyžaduje zapnutí funkce `net`.

- `UnboundSock` zabalí deskriptor, který zatím nepatří žádné smyčce; implementuje `AsRawFd` a `AsFd`, přes `domain` a `sock_type` lze zjišťovat protokolovou rodinu a typ, a mezi jádry se přenáší jako hodnota.
- `MacSock` je soket adoptovaný smyčkou; nabízí `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Typ nelze předat napříč vlákny; při destrukci se vrací místo připravenosti.
- `MacBufPool` nabízí `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; `MacManagedBuf` nabízí `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- `MacDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a výchozí `sock_drop`. Nové deskriptory se jednotně nastaví jako neblokující, s `FD_CLOEXEC` a `SO_NOSIGPIPE`, a dle `SockCfg` se aplikuje opětovné použití adresy, `TCP_NODELAY`, buffery pro příjem i odesílání a `IPV6_V6ONLY`.
- Kodování adresy zapisuje do `sin_len` nebo `sin6_len`; při dekódování se nejdřív ověří, zda délka stačí na rodinu adres a odpovídající variantu, teprve pak se čtou pole.

### TCP přenos a odesílání souborů

- Po zapnutí funkce `tcp` implementuje `MacDriver` rozhraní `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` nejdřív zkouší `connectx` a první datagram pošle s SYN; když jádro volání zamítne, stáhne se na běžné `connect` plus odeslání. Po dokončení asynchronního navázání se `SO_ERROR` rozlišuje úspěch a zamítnutí.
- Vektorové I/O používá `readv` a `writev`; do 16 `iovec` se drží na zásobníku, víc se přesouvá na hromadu s omezením `IOV_MAX`. `tcp_send_zc` v Darwinu nemá cestu bez kopírování – chová se stejně jako `tcp_send`.
- `tcp_recv_managed` přečte nápovědu o počtu bajtů z události připravenosti; při potřebě ji ověří přes `FIONREAD` a jeden `MSG_PEEK`, pak požádá pool o blok minimální velikosti dle nápovědy. Když nápověda nezajistí data, blok se vrátí a smyčka usne znovu.
- Jsou-li současně aktivní `fs` i `tcp`, `MacDriver::send_file_fd` a `SendFileDriver::send_file_raw` přenášejí souborové rozestupy přes `sendfile`. Jádro při `EAGAIN` nebo přerušení signálem stejně napíše počet zpracovaných bajtů, smyčka podle toho posune ofs; požadavek nulové délky se vrátí dřív, než se volání provede.

### UDP zásobování a ECN

Vyžaduje zapnutí funkce `udp`.

- `MacDriver` implementuje `UdpDriver` a zahrnuje synchronní konfiguraci (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronní příjem a odeslání jednotlivých i zásobních datagramů (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokující rychlé cesty (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maximální velikost jedné dávky je 64 datagramů. `recvmsg_x` a `sendmsg_x` se při prvním použití vyřeší přes `dlsym(RTLD_DEFAULT, ...)` a cacheují se na procesní úrovni; chybí-li symbol nebo vráti `ENOSYS`, `ENOTSUP` či `EOPNOTSUPP`, stáhne se na postupný `recvmsg` a `sendmsg`. V debug sestavení lze nastavením `HIO_MAC_UDP_NO_MSG_X` donutit postratovou cestu.
- `MsghdrX` je deklarován podle `struct msghdr_x` v XNU; kompoziční asercce ukotví offset každého pole veřejného `msghdr` i celkovou velikost a zarovnání na danou strukturu.
- Příjemná strana čte třídu toku pro každý datagram přes `IP_RECVTOS` nebo `IPV6_RECVTCLASS` a bere nízké dva bity jako ECN kód; `set_tos_ecn` zapisuje do `IP_TOS` a `IPV6_TCLASS`.
- Při zásobním odesílání přes připojený soket se nejdřív `getpeername` vyčte protistrana a s každým datagramem se porovná; neshoda se nahlásí jako `EISCONN`, aby `sendmsg_x` na připojené rychlé cestě nemlčky ignoroval cílovou adresu.
- `set_gro` požadavek přijme, ale sličování nevykoná; `gso_max_seg` vrací 1. `udp_send_gso` předá každý segment jako samostatný datagram zásobnímu volání.

### Sokety v Unix doméně

Vyžaduje zapnutí funkce `uds`.

- `MacDriver` implementuje `UdsDriver` a nabízí `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí být neprázdná souborová: abstraktní jméno začínající NUL se zamítá, vnitřní NUL i cesta, která s koncovým NUL nevměstná do `sun_path`, vyvolá chybu. Při kodování se zapíše `sun_len`, jehož rozsah pokrývá rodinu adresy, cestu a koncové NUL.
- Při `EADDRINUSE` na `uds_bind` se do cesty pošle datagramový sonda: odstraní se a zkouší znovu pouze zastaralý záznam, který je stále soubor socketu a vrací `ECONNREFUSED`. Aktivní posluchače, běžné soubory, adresáře i symbolické odkazy se nedotknou.

### Souborové operace a diskový pool

Vyžaduje zapnutí funkce `fs`.

- `MacFile` nabízí `raw_fd`, `AsRawFd` a `Debug`. Deskriptor se uchovává jako `Rc<OwnedFd>`; běhavé operace drží vlastní klon, po zrušení future a ohození úchytu ho zavře ten, kdo ho drží naposledy.
- `FsPool` se spustí na vyžádání přes `MacDriver::fs_pool`. `submit` vrací `FsFuture`; `submit_batch` vrací `Vec<FsFuture<R>>` seřazené podle pořadí vstupů, výstupem je vždy `(FsOutcome, R)`. K observabilitě slouží `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos`.
- `FsOp` nabízí `nop`, `callback` a nebezpečné konstruktory `read_at`, `write_at`, které předpokládají, že volající zajistí přežití deskriptoru a buffru. Když se future předčasně zahodí, zkratuje se podle zrušovací značky v kruhu; opustěné zatížení se zastaví vedle slotu a jádrové vlákno ho uvolní při vyprazdňování dokoncích událostí.
- Mezi jádrem a pracovním vláknem běží dva kruhy jednovýrobce-jednospotřebitele s 256 sloty; každý z indexů zabírá jednu 128bajtovou cache řádku. Před usnutím pracovního vlákna i před zazvoněním jádrovým vláknom se provede `SeqCst` plot, aby se na ARM64 nepřeskupil zápis a čtení a nestratil se probuzení. Pracovní vlákno odchytí panic operace a zveřejní chybové dokončení, aby se sloty v kruhu nestrnuly navěky.
- `MacDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop` oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nemá `O_DIRECT`; `direct_supported` vrací pravdu, při otevírání se deskriptoru přes `F_NOCACHE` vypne sjednocený buffer cache – odmítnutí této nápovědy by otevření selhání. `no_cache` cache jen v maximální míře vypíná. Běžné čtení a zápis se přes `pread` resp. `pwrite` svěřují pracovnímu vláknu; jedna operace nepřekročí `i32::MAX`. Pro sady s `O_APPEND` se místo `pwrite` použije `write`, protože XNU u `pwrite` ztrácí sémantiku připojování.
- U `file_sync` režimy `SyncMode::Data` a `SyncMode::Barrier` používají `F_BARRIERFSYNC`, `SyncMode::Full` pak `F_FULLFSYNC`; nepodporuje-li datový svazek příslušný příkaz, stáhne se na `fsync`. `fs_sync_dir` adresář otevře s `O_DIRECTORY` a provede `F_FULLFSYNC`.
- `file_alloc` rezervuje prostor do cílového konce přes `F_PREALLOCATE` s `F_PEOFPOSMODE`; nejdřív vyžaduje spojitost, při selhání ji odejde a zkouší znovu. `file_advise` přes `F_RDAHEAD` přepíná postupné předčtení; `Advise::DontNeed` se vrací rovnou.

### Křížová kompilace pro platformy jiné než macOS

Na nesmacOS cílech se ovladače, sítě i souborové moduly nekompilují; exportují se pouze `MacError` a `From<MacError> for io::Error`, modul `platform` neexistuje. Horní vrstva workspace tak dokáže dokončit křížovou kompilaci a kontrolu v Linuxu, Windows aj.
