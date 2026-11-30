[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

A hio futtató macOS backendje, közvetlenül a `kqueue` `kevent64` felületére építve; egyetlen magos futási ciklus számára kínál topológia- és QoS-kezelést, szálak közötti ébresztést, szocket-készültség-gyorsítótárat, TCP-, UDP- és Unix doménes szoketteket, valamint igény szerint indítható fájlkört.

A macOS nem ismeri az `eventfd`-ot, és szokettohöz aszinkron beküldést sem indíthat. A `hio_mac` egyetlen `kqueue` leíróval hordozza a ciklust; a beküldés, a betakarítás és az ébresztés mind ugyanarra az útvonalra konvergálnak. A szokványos fájlokat nem lehet `kqueue`-vel hajtani, ezért egy igény szerint indított fájlkör-szálra bízzák.

## Fő jellemzők

- Egyetlen leírót használó eseményciklus: a beküldés, a befejezések betakarítása és az ébresztés ugyanazt a `kqueue`-t használja; a módosításokat 128 elemű kötegekben adja át a kernelnek, és kiolvassa az `EV_ERROR`-nyugtákat, az eseménykötegek mérete szintén legfeljebb 128.
- Szél-kioldott készenlét: az első átvételkor ideiglenesen tárolva kerülnek az `EVFILT_READ` és `EVFILT_WRITE` (`EV_CLEAR`) szűrők, a következő `submit_wait` körben batch-ben regisztrálva; az állandó állapotú adás-vedésnél már nem küldenek módosítást. Minden szoket közvetlenül egy `Rc<SockReady>` egyetlen magos gyorsítótárhoz kapcsolódik, a kritikus útvonal zárszabadságú.
- Szálközi ébresztés: a `MacWake` egy megosztott ébrenléti jelzőt és egy regisztrált `EVFILT_USER`-eseményt kezel; amíg a célciklus fut, csak a jelzőt módosítja, és csak akkor lép be a kernelbe `NOTE_TRIGGER` segítségével, ha a cél alszik vagy elalvás előtt áll.
- Szolgáltatásminőség-alapú elhelyezés: a `MacTopo` a `hw.perflevel*` alapján azonosítja a teljesítmény- és hatékonysági magokat, elhelyezéskor beállítja a `pthread` szolgáltatásminőségi osztályát, és Mach gyorsítótár-affinitási útmutatást is megad.
- Opcionális lemezpool: a `FsPool` az első fájlműveletnél indul el; a munkaszál `QOS_CLASS_USER_INITIATED` QoS-szal a teljesítményes magokba van kötve, így elkerülhető a szinkron csúcsok közüli cluster-ébresztési késleltetés. A futásmag és a munkaszál két 128 bájtig szinkronizált, egyetlen termelő–egyetlen fogyasztó gyűrűn kommunikálnak; a gyűrű slotjait egyetlen gyorsítótárblokkra korlátozzák (`FsOp` ≤ 48 bájt, `SubJob` és `DoneJob` ≤ 64 bájt), az üres `OpenPath` és `IovSet` dobozok pedig visszakapcsolódnak a poolba újrafelhasználásra.
- Szinkron selejtezés: a `MacFile` és a `MacSock` `Drop`-je közvetlenül az alapértelmezett `file_drop` / `sock_drop`-on keresztül a hívó szálban felszabadítja a leírókat és a készenlét-bejegyzéseket; nem oszt fel feladatot, és nem függ a futó ciklustól.
- Ortogonális funkciószeletek: a `net`, `tcp`, `udp`, `uds` és `fs` külön-külön kapcsolható, és csak szükség esetén vonja be a megfelelő primitíveket.

## Funkciókapcsolás

| Tulajdonság neve | Következményes aktiválás | Új képességek                                                                                     |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Alapértelmezett üres tulajdonság | Nincs | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Nincs | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket-kész táblázat                        |
| `tcp` | `net` | `TcpDriver` megvalósítás, `connectx` kapcsolódás, vektoros küldés/fogadás, `kevent64_s::data` által jelezett menedzselt fogadás |
| `udp` | `net` | `UdpDriver` megvalósítás, 64 csomagos tételküldés/fogadás, ECN küldés/fogadás, csatolt socket célállomás ellenőrzés |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (több leíró atomi átszállítása `SCM_RIGHTS`-sal)                  |
| `fs` | Nincs | `MacFile`, `FsOp`, `FsPool`, teljes aszinkron fájlkezelés és `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nincs | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cső) és `MountWatchDriver` (`EVFILT_FS` + `getfsstat`)   |
| `shm` | Nincs | `ShmDriver` és `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc` | Nincs | `ProcSpawnDriver` (`posix_spawnp` engedélyezett lista öröklés, `Suspend`/`Resume`/`Kill`)             |
| `tty` | Nincs | `TtyDriver` és `MacRawGuard`                                                                           |
| `signal` | Nincs | `SignalDriver` és `MacSignal` (`EVFILT_SIGNAL`)                                                       |

Az `fs` és `tcp` egyidejű bekapcsolásakor a `MacDriver` a `SendFileDriver`-t is megvalósítja, és a Darwin `sendfile` segítségével fájltartományokat juttat socketekbe.

## Fájlszerkezet

- `src/lib.rs`: a modulok szervezése, a funkciókapcsolás és a crate gyökerének nyilvános exportjai.
- `src/error.rs`: a `MacError` és az `io::Error` típussá alakítása.
- `src/topo.rs`: `MacTopo` topológiafeloldás és szolgáltatásminőség-alapú elhelyezés, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: a `MacWake`, a megosztott ébrenléti jelzőn és az `EVFILT_USER`-en alapuló ébresztés megvalósítása.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` és a `kevent64` eseményciklus.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socketcímek kódolása és készültségre várakozás.
- `src/tcp.rs`: `TcpDriver`, kapcsolatfelépítés `connectx`-szel, vektoros küldés és fogadás, felügyelt csomagfogadás és `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, a `recvmsg_x`/`sendmsg_x` kötegelt feldolgozása és csomagonkénti visszaesés.
- `src/uds.rs`: `UdsDriver`, Unix-tartományi címek kódolása és elavult útvonalak eltávolítása.
- `src/fs_pool.rs`: `FsPool`, egy termelő–egy fogyasztó elvű gyűrűk, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` és `SendFileDriver`.
- `examples/wake_cancel.rs`: szálközi ébresztést, kiegészítő ürítést, gyűjtött beküldéseket és üresjárati visszanyerést bemutató példa.

## Használat és felületek

A következő, teljes egészében futtatható példa az `examples/wake_cancel.rs` fájlnak felel meg:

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

### Alapillesztő és szálközi ébresztés

- A `MacPlatform` megvalósítja a `Platform` felületet, a `probe_topo` `MacTopo`-t ad vissza, a `new_driver` pedig az aktuális szálhoz kötött `Rc<MacDriver>`-t és szálak között átadható `MacWake`-t hoz létre. A `MacDriver::new` egyenértékű alternatívaként használható.
- A `MacDriver` megvalósítja az `IoDriver` felületet, és biztosítja a `flush_submit`, `submit_wait`, `reclaim_idle` és `local_wake` műveleteket. A `submit_wait(None)` befejezésre, ébresztésre vagy szignálra vár, a `Some(d)` pedig korlátozza a várakozás időtartamát; az `i32::MAX` másodpercnél hosszabb időkorlátok csonkolódnak.
- A `MacDriver` ezenkívül biztosítja a `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` és `register_aux_drain` műveleteket. A `net` bekapcsolásakor a `ready_live_cnt` és `ready_seg_cnt`, az `fs` bekapcsolásakor pedig az `fs_pool_started` és `fs_pool` is rendelkezésre áll.
- Az `AuxDrain::drain` az adott körben feldolgozott bejegyzések számát adja vissza. A `submit_wait` elalvás előtt és visszatérés után is egyszer kiüríti a regisztrált forrásokat, ezért a mag szála által betett bejegyzésekhez nem kell időzítőre várni, a többi szál által betett bejegyzések pedig az ébresztéssel együtt érkeznek meg.
- A `MacWake` megvalósítja a `RemoteWake` felületet, a `wake` bármelyik szálból meghívható. A leíró lezárása után a hívás üres műveletté válik; ha a célciklus éppen fut, csak a megosztott jelzőt állítja be, és csak akkor váltja ki az `EVFILT_USER`-t, ha a cél üresjáratban van.

### A topológia felderítése és az óra

- A `MacTopo` megvalósítja a `Topology` felületet, beolvassa a `hw.nperflevels`, valamint a `hw.perflevel{level}.logicalcpu` és `hw.perflevel{level}.physicalcpu` értékeket, a nulladik szintet teljesítménymagokként, a többit pedig hatékonysági magokként jelöli meg; a fa hiányában a `hw.logicalcpu`, `hw.ncpu` és `hw.physicalcpu` értékekre áll vissza.
- A `pin_current` a mag típusától függően `QOS_CLASS_USER_INTERACTIVE` vagy `QOS_CLASS_UTILITY` értéket állít be, és a `thread_affinity_policy` segítségével gyorsítótár-affinitási címkét ír; a `pin_verify` visszaolvassa az affinitási szabályzatot, ha pedig a kernel nem támogatja a lekérdezést, az aktuális szál szolgáltatásminőségi útmutatását használja helyette.
- A `MacClock` megvalósítja a `Clock` felületet, a `now_ns` és a `mono_now_ns` is a `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` értékét olvassa. Ezt az órát a commpage biztosítja, a mintavételezés nem igényel rendszerhívást, és az óra a folyamat teljes élettartama alatt monoton marad.
- A `platform` modul csak macOS-re készült buildekben létezik, az `IS_NATIVE` értéke mindig igaz.

### Általános socketek és pufferek

A `net` funkció bekapcsolása szükséges.

- Az `UnboundSock` egy még egyetlen ciklushoz sem rendelt leírót burkol, megvalósítja az `AsRawFd` és `AsFd` felületeket, a `domain` és `sock_type` segítségével lekérdezhető a protokollcsalád és a típus, és érték szerint mozgatható a magok között.
- A `MacSock` egy ciklus által már átvett socket, és biztosítja a `raw_fd`, `domain`, `sock_type` és `AsRawFd` műveleteket. Ez a típus nem vihető át szálak között, destruktora pedig visszaadja a készültségi rekeszt.
- A `MacBufPool` biztosítja a `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` és `mapped_byte_cnt` műveleteket; a `MacManagedBuf` a `len`, `cap`, `is_empty`, `class` és `as_slice` műveleteket, valamint megvalósítja a `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` és `SetLen` felületeket.
- A `MacDriver` a `NetDriver` implementációja; a `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` és az alapértelmezett `sock_drop` funkciókat biztosítja. Az újonnan létrehozott leírók egységesen nem blokkolók, `FD_CLOEXEC`-sel és `SO_NOSIGPIPE`-val vannak beállítva; a `SockCfg` alapján a cím-újrafelhasználás, a `TCP_NODELAY`, az adás-vedés buffer és az `IPV6_V6ONLY` is alkalmazva kerül.
- A címkódolás beírja a `sin_len` vagy `sin6_len` értéket; dekódoláskor először ellenőrzi, hogy a hossz elegendő-e a címcsalád és a megfelelő változat lefedéséhez, és csak ezután olvassa ki a mezőket.

### TCP-átvitel és fájlküldés

- A `tcp` funkció bekapcsolása után a `MacDriver` megvalósítja a `TcpDriver` felületet: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`.
- A `tcp_connect_with` először `connectx`-et hív, és az első csomagot a SYN-nel együtt küldi el; ha a kernel elutasítja ezt a hívást, visszaáll a hagyományos `connect` és külön küldés használatára. Az aszinkron kapcsolatfelépítés befejezése után az `SO_ERROR` különbözteti meg a sikert az elutasítástól.
- A vektoros küldés és fogadás `readv`-t és `writev`-t használ; legfeljebb 16 `iovec` a veremre kerül, efölött a halomra, és az `IOV_MAX` korlátozza a számukat. A `tcp_send_zc` Darwin alatt nem rendelkezik nullmásolásos útvonallal, és megegyezik a `tcp_send` művelettel.
- A `tcp_recv_managed` kiolvassa a készültségi eseményben kapott bájtszám-útmutatást, szükség esetén `FIONREAD`-del és egy `MSG_PEEK` művelettel újra ellenőrzi, majd az útmutatás alapján a lehető legkisebb megfelelő méretű készletblokkot kölcsönzi; ha az útmutatás alapján még sincs fogadható adat, visszaadja a blokkot, és újra alvó állapotba kerül.
- Az `fs` és `tcp` egyidejű bekapcsolásakor a `MacDriver::send_file_fd` és a `SendFileDriver::send_file_raw` a `sendfile` segítségével továbbít fájltartományokat. A kernel `EAGAIN` vagy szignálmegszakítás esetén is visszaadja a már továbbított bájtok számát, a ciklus pedig ennek alapján lépteti az eltolást; a nulla hosszúságú kérések a hívás előtt azonnal visszatérnek.

### UDP-kötegkezelés és ECN

Az `udp` funkció bekapcsolása szükséges.

- A `MacDriver` megvalósítja az `UdpDriver` felületet, amely szinkron konfigurációt (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), egycsomagos és kötegelt aszinkron küldést és fogadást (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), valamint nem blokkoló gyorsútvonalakat (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) biztosít.
- Egy köteg legfeljebb 64 datagramból állhat. A `recvmsg_x` és `sendmsg_x` első használatkor a `dlsym(RTLD_DEFAULT, ...)` segítségével kerül feloldásra, és folyamatszinten gyorsítótárazódik; a szimbólum hiánya, illetve `ENOSYS`, `ENOTSUP` vagy `EOPNOTSUPP` visszaadása esetén csomagonként a `recvmsg` és `sendmsg` használatára áll vissza. Hibakeresési buildben a `HIO_MAC_UDP_NO_MSG_X` beállításával kényszeríthető a visszaesési útvonal használata.
- Az `MsghdrX` az XNU `struct msghdr_x` deklarációját követi, a fordításidejű állítások pedig a nyilvános `msghdr` minden mezőeltolását, valamint a teljes struktúra méretét és igazítását ehhez a struktúrához rögzítik.
- A fogadóoldal az `IP_RECVTOS` vagy `IPV6_RECVTCLASS` segítségével olvassa ki a csomagonkénti forgalomosztályt, és annak alsó két bitjét használja ECN-kódpontként; a `set_tos_ecn` rendre az `IP_TOS` és `IPV6_TCLASS` mezőbe ír.
- A csatlakoztatott socketek kötegelt küldése először `getpeername` segítségével kiolvassa a társcímet, és csomagonként összehasonlítja; eltérés esetén `EISCONN` hibát jelez, így elkerüli, hogy a `sendmsg_x` a csatlakoztatott gyorsútvonalon csendben figyelmen kívül hagyja a célcímet.
- A `set_gro` elfogadja a kérést, de nem végez összevonást, a `gso_max_seg` pedig 1-et ad vissza; az `udp_send_gso` minden szegmenst önálló datagramként ad át a kötegelt hívásnak.

### Unix-tartományi socketek

Az `uds` funkció bekapcsolása szükséges.

- A `MacDriver` megvalósítja az `UdsDriver` felületet, és biztosítja az `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown` műveleteket.
- Az útvonalnak nem üres fájlrendszer-útvonalnak kell lennie: az első bájtja NUL-lal kezdődő absztrakt nevek elutasításra kerülnek; a belső NUL, illetve az olyan hossz is hibát okoz, amely mellett az útvonal a záró NUL-lal együtt nem fér el a `sun_path` mezőben; kódoláskor beírja a `sun_len` értéket, amelynek hossza lefedi a címcsaládot, az útvonalat és a záró NUL-t.
- Az `uds_bind` `EADDRINUSE` esetén először datagramos próbakapcsolatot létesít ezzel az útvonallal: csak azokat az elavult bejegyzéseket törli, majd próbálja újra a műveletet, amelyek továbbra is socketfájlok, és amelyek `ECONNREFUSED` hibát adnak vissza; az aktív figyelőket, a hagyományos fájlokat, a könyvtárakat és a szimbolikus linkeket változatlanul hagyja.

### Fájlműveletek és lemezes szálkészlet

Az `fs` funkció bekapcsolása szükséges.

- A `MacFile` biztosítja a `raw_fd`, `AsRawFd` és `Debug` műveleteket. A leírót `Rc<OwnedFd>` tárolja, a folyamatban lévő műveletek saját klónt tartanak fenn, így a future visszavonása és a fogópont eldobása után is az utolsó tulajdonos zárja le.
- Az `FsPool`-t a `MacDriver::fs_pool` igény szerint indítja el. A `submit` `FsFuture`-t ad vissza, a `submit_batch` pedig a bemeneti sorrendben rendezett `Vec<FsFuture<R>>` értéket, amelyek kimenete minden esetben `(FsOutcome, R)`; a `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` és `worker_qos` megfigyelésre szolgál.
- Az `FsOp` biztosítja a `nop` és `callback` műveleteket, valamint a `read_at` és `write_at` nem biztonságos konstruktorokat, amelyeknél a hívó félnek kell garantálnia a leíró és a pufferek életben maradását. A future korai eldobásakor a művelet a gyűrűrekesz visszavonási jelzője alapján rövidre záródik; az elhagyott hasznos terhek a rekesz mellé kerülnek, és a mag szála szabadítja fel őket a befejezési események kiürítésekor.
- A mag és a munkaszálak között két 256 rekeszes, egy termelő–egy fogyasztó elvű gyűrű található, és a két index mindegyike külön 128 bájtos gyorsítótársort foglal el; a munkaszál elalvás előtt, a mag szála pedig a csengetés előtt `SeqCst` korlátot hajt végre, hogy ARM64-en a tárolások és betöltések átrendeződése ne okozhassa az ébresztés elvesztését. A munkaszál elkapja a műveletek pánikját, és hibás befejezést tesz közzé, így a gyűrűrekeszek nem vesznek el véglegesen.
- A `MacDriver` a `FsDriver` implementációja: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, az alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin alatt nincs `O_DIRECT`, a `direct_supported` igazat ad vissza, megnyitáskor pedig az `F_NOCACHE` kikapcsolja az adott leíró egységesített puffergyorsítótárát; ha a rendszer elutasítja ezt az útmutatást, a megnyitás sikertelen lesz; a `no_cache` csak törekszik a gyorsítótár kikapcsolására. A normál olvasás és írás rendre `pread` és `pwrite` segítségével kerül a munkaszálakhoz, egy művelet hossza legfeljebb `i32::MAX`; az `O_APPEND`-dal rendelkező fogópontok `write`-ra váltanak, mert az XNU a `pwrite` során eldobja a hozzáfűzési szemantikát.
- A `file_sync` `SyncMode::Data` és `SyncMode::Barrier` módja `F_BARRIERFSYNC`-et, a `SyncMode::Full` pedig `F_FULLFSYNC`-et használ; ha a kötet nem támogatja az adott parancsot, `fsync`-re áll vissza. Az `fs_sync_dir` `O_DIRECTORY`-val megnyitja a könyvtárat, majd `F_FULLFSYNC`-et hajt végre.
- A `file_alloc` `F_PREALLOCATE` és `F_PEOFPOSMODE` segítségével a célméret végéig előre lefoglalja a területet, először folytonosságot követel meg, sikertelenség esetén pedig a folytonossági követelmény nélkül próbálja újra; a `file_advise` az `F_RDAHEAD` segítségével kapcsolja be és ki a szekvenciális előreolvasást, az `Advise::DontNeed` pedig azonnal visszatér.

### Nem macOS rendszerre történő keresztfordítás

Nem macOS-célok esetén az illesztőprogram-, hálózati és fájlmodulok nem fordulnak le, csak a `MacError` és a `From<MacError> for io::Error` exportálódik, a `platform` modul sem létezik. A felette álló munkaterület így Linux, Windows és más környezetekben is platformok közötti fordítást és ellenőrzést végezhet.
