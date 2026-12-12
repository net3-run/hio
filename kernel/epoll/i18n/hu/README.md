# hio_epoll

A hio futtatókörnyezet Linux készenlét-alapú backendje. Egyetlen `epoll` leíróval hordozza a magonkénti eseménykörfutást, és biztosít processzenkeresztüli ébresztést, topológia- és óraműkezelést, socket-készenlét-kezelést, TCP-t, UDP-t, Unix domain socket-eket, fájl-műveleteket, szignálfigyelést és `sendfile`-küldést.

A [hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) közvetlenül használja ezt a crate-t, illetve automatikus módban, ha a mag nem támogatja az `io_uring`-t (pl. 5.1-nél alacsonyabb verzió), vagy a konténerjogosultságok korlátozottak, ebben a crate-ben jut vissza. Mindkettő ugyanazokat a nyilvános típusokat és az [hio_trait](https://docs.rs/hio_trait) hajtómű-szerződést osztja meg; a felső szintű protokolloknak nincs szükségük arra, hogy tudjanak a tényleges backendről.

Az `epoll` nem hajtóképes szokványos fájlokat; a lemeget érintő hívásokat egy igény szerint indított közös lemezpool-szálra bízza, a befejező események ébresztéssel térnek vissza az eseménykörfutásba.

## Főbb jellemzők

- Egyesített leíró-alapú eseménykörfutás: az `epoll_create1` hozza létre a körfutást, az `epoll_pwait2` nanosekundumos időtúllépéssel szedi a készenléteket (régebbi magoknál felkerekített milliszekundumos `epoll_wait`-ra esik vissza), egy körfutáskörben legfeljebb 128 esemény, inaktív helyvonzás után 32 slotot tart.
- Él-kioldású működés: socket-átvételkor egyszer regisztrálja az `EPOLLIN | EPOLLET | EPOLLRDHUP` olvasási érdeklődést, az olvasási él csak valós állapotváltásokat jelent; `HIO_EPOLL_ET=0` esetén a körfutás létrehozásakor vissza lehet kerülni szint-kioldású módra. Az `EPOLLOUT` szint-kioldású marad, és csak akkor áll felszerelésre, amikor az író megáll, hogy elkerülje az szinte mindig igaz írható állapotot, amely megakadályozná a körfutás alvását. Minden socketnél rögzíti a mag által regisztrált érdeklődési mintát, és csak a minta változásakor küld `EPOLL_CTL_MOD`-ot; a módosítás hiba esetén törli a gyorsítótárazott készenléti jeleket, és a következő várakozásnak adja át a hibát, soha nem tekint készenlétként.
- Olvasási oldal készenlét-gyorsítótárazott kapuzás: ha egy olvasás a puffer kapacitásánál rövidebb, az bizonyítja, hogy a socket kiürült, azonnal törli a `RD_READY` / `RD_ASSUMED` jeleket, a következő befogadás megáll az `epoll_pwait2`-n; a teljes ablak kitöltése esetén megőrzi a gyorsítótárazott jeleket, az él-kioldású mag nem ismétli meg ugyanazt az olvasható állapotot, a gyorsítótárazott jelek a következő befogadást közvetlenül a magba engednek, nem állnak meg tartósan. Nulla byte eredmény (társ fél félzár) esetén is megőrzi a gyorsítótárazott jeleket, a következő olvasások továbbra is közvetlenül 0-t adnak vissza. A modul dokumentációja rögzíti ezt a „kiürítés `EAGAIN`-ig vagy teljes ablak megőrzése" invariánsát.
- Készenlét-gyorsítótár és generációs ellenőrzés: a fogantyú a közös motor [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`-ját csomagolja, közvetlenül `Rc<SockReady>`-t tart, a forró úton a gyorsítótárazott jeleket olvassa, nem kölcsönöz hajtóművet, nem keres táblázaton; a `SockReadyTable` minden slotnál ellenőrzi a `ReadyKey` generációját, a késlekedő mag-események nem találnak szabadított vagy újrahasznált slotot.
- Félzár és lejárthiba szeparáció: az `EPOLLRDHUP`-t `RD_EOF`-ként rögzíti, ami csak azt jelzi, hogy a társ fél lezárta az írás oldalt, nem ébreszti az írásvárakozót; `WouldBlock` esetén törli a gyorsítótárazott jeleket és a lejárt `RD_ERR`-t, a még fennálló hibát a következő `EPOLLERR` jelenti.
- Szignálküldés nélküli: a `send` úton egységesen `MSG_NOSIGNAL`-t visel, a társ resetje hibaként jön vissza, nem `SIGPIPE`-t generál.
- Socket-busy polling: ha a `DriverCfg.net_busy_poll_us` nem nulla, a socket-átvétel (beleértve a `sock_from_std_tcp` / `sock_from_std_udp`-t) egyszerre beállítja a `SO_BUSY_POLL`-t, és a hívó szál aktuális magja szerint beállítja a `SO_INCOMING_CPU`-t, hogy a hálózati réteg a socket bejövő csomagjainak lágy megszakítását ugyanazon magon tartsa. Ha a mag bármelyik opciót nem támogat vagy elutasít, csak az alapértelmezett megszakítási úton marad, az átvétel továbbra is sikeres.
- Processzenkeresztüli ébresztés: az `EpollWake` egy `eventfd`-ből és egy megosztott `AwakeFlag`-ból áll. A céls kör futás közben csak a jelet állítja, csak akkor írja a számlálót, amikor a cél épp elalvás előtt van; a kör bezárása utáni ébresztés üres művelet.
- Tiszta kör nulla kölcsönzés: a szignál-felszerelési állapotot az `EpollDriver`-n gyorsítótárazzák, nincs figyelemnél az egész kör kihagyja a szignál-állapot kölcsönzését; a négy szál-helyi késleltetett felszabadítási sor előbb ürességet vizsgálat, üres kör nem végez gyenge utalás lefokozást és nem veszi a sor kolcsonzését.
- Generációs slot-tábla újrafelhasználása: a könyvtár / folyamat / nyers leíró figyelők és a mount figyelők slotjait a [hio_slab](https://docs.rs/hio_slab) `GenSlab`-ja karbantartja, index és generáció szerint O(1) helyben; a késlekedő mag-események nem találnak szabadított vagy újrahasznált slotot.
- Közös alap újrafelhasználása: a [hio_posix](https://docs.rs/hio_posix) fájl-szálpoolt és socket-segédet biztosít, a [hio_linux_sys](https://docs.rs/hio_linux_sys) topológiát, óraműveket, szignál-motort, tömbkönyvtár-olvasást, folyamat szülemítést, megosztott memóriát, fájlfigyelést és nyers leíró poll-t; a két Linux backend ugyanannak a megvalósításnak a közös hasznosítása.
- Magon belüli nulla-átmásolás: ha egyszerre `fs` és `tcp` van bekapcsolva, `SendFileDriver`-t implementál, `libc::sendfile`-lel küld fájl-intervallumokat áramlós socketbe, egyszer legfeljebb 1 MiB, a küldőpuffer megtelése esetén az írható készenlétre áll meg és onnan folytatja.
- Szinkron tisztítás: az `EpollSock` `Drop`-ja a hívó szálban megszakításbiztosan leirattatja az érdeklődést, visszaadja a slotot, bezárja a leírást és ébreszti az álló feladatot; az `EpollFile` `Rc<OwnedFd>`-vel osztja meg a leírást, a futó műveletek mindegyike egy klónt tart, az utolsó birtokos zárja be. A felső szint az alapértelmezett `sock_drop` / `file_drop`-pal közvetlenül eldobja a fogantyút, a felszabadítás nem generál feladatot.
- Ortogonális feature-szeletek: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – egyenként kapuzva, a megfelelő primitívak igény szerinti bevonásával; nem Linux célrendszeren is fordítható.

## Funkciókapuzás

| Funkciónév     | Kapcsolt bekapcsolás | Új képességek |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Alapértelmezett üres funkció | Nincs | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, a szoket-készenléti állapotok és a `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` implementáció, vektoros adás-vétel, adaptív méretosztály szerinti bérlelt, kezelt fogadói csomagok |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` implementáció, 64 csomagos batch adás-vétel, ECN adás-vétel és szegmentált küldés |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` implementáció, útvonal- és absztrakt névtér-szoketek |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, a közös [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) motor |
| `ktls`     | `hio_linux_sys/ktls` | A `tcp` egyidejű engedélyezése esetén az `EpollSock` `AsKtlsFd` megvalósítása: `ktls_supported` jelenti a felderítési eredményt, `install_ktls` az `install_ktls_stream` révén telepíti az adás-vétel kulcsokat |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, a jel-kezelők a hio_linux_sys `LinuxSignal`-ei |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` és `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` és `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` és `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, könyvtármegfigyelés, folyamat-lezárás-várakozás, nyers leíró várakozás és mount-tábla-figyelés `EpollMountWatch` |

Ha egyszerre `fs` és `tcp` van bekapcsolva, az `EpollDriver` extra `SendFileDriver`-t is implementál.

## Forrásfájlok elrendezése

- `src/lib.rs`: modul-szerkezet, funkciókapuzás és crate gyökér nyilvános exportálás.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` eseménykör, közös készenléti állapot `ReactorInner`, segéd-drain és `hio_slab::DeferQueue` halogató sor (írásérdeklődés-változás, szoket/monitor felszabadítás).
- `src/wake.rs`: `eventfd` és `AwakeFlag`-ból álló `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` megvalósítás, `NetDriver` / `NetStdDriver` a közös motorba való továbbítás, valamint olvasási oldal készenlét-gyorsítótárazott kapuzás (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` továbbítás és `StreamVecHost` `MSG_NOSIGNAL`-los szétosztó küldése.
- `src/udp.rs`: `UdpDriver` továbbítás és `UdpBatchHost` csomagonkénti visszatérés.
- `src/uds.rs`: `UdsDriver` továbbítás; útvonal- és absztrakt névtér a közös motor kódolja.
- `src/fs.rs`: átláthatatlan `EpollFile` fogantyú, `FsBlockHost` kötés és `FsDriver` továbbítás; általános műveleteket a `hio_fsblock::op` biztosít.
- `src/fs_ext.rs`: `FsExtDriver`, szóródott-gyűjtő olvasás-írás, intervallum-zár, link és időbélyeg.
- `src/fs_bulk.rs`: a hio_linux_sys tömbkönyvtár-olvasását és kötetinformatot a lemezpoolra bízza.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys processzus-szintű szignálregisztráció kapcsolata.
- `src/watch.rs`: `WatchDriver` és `GenSlab`-alapú token-slot-tábla; könyvtár, folyamat leállás és nyers leíró várakozás.
- `src/mount.rs`: mount tábla figyelés `EpollMountWatch` és `GenSlab`-alapú várakozási slot-tábla.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys folyamat-szülemítési megvalósítás kötye.
- `src/shm.rs`: `ShmDriver` és `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile`-lel mozgat fájl-intervallumokat.
- `src/net_ext.rs`: `NetExtDriver` socket-hangolása és natív fogantyú exportálás.
- `src/uds_pass.rs`: több leíró átvitel, `MAX_PASS_FD` és fogadás-küldés segéd a közös motortól.
- `src/tty.rs`: terminál nyers mód és méret olvasás-írás.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` és `epoll.rs` lefedik a készenléti kapuzást, a slot-táblát és a halogató sort; az integrációs tesztek a `tests/` gyökérkönyvtárban találhatók.
- Topológia és óramű a hio_linux_sys biztosítja, ez a crate nem ismétli meg az exportálást.

## Használat és interfész

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Egyéb szál a `EpollWake`-ot klónozva hívhatja a `wake`-et.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Alaphajtómű és processzenkeresztüli ébresztés

- Az `EpollPlatform` implementálja a `Platform`-t: `probe_topo` a hio_linux_sys `LinuxTopo`-ját adja vissza, `new_driver` az aktuális szálhoz kötött `Rc<EpollDriver>`-t és processzenkeresztüli klónozható `EpollWake`-et hoz létre. `EpollDriver::new` privát, a konstrukció mindig ezen a bejáraton keresztül történik.
- Az `EpollDriver` implementálja az `IoDriver`-t: `flush_submit` (készenlét-alapú modellnél nincs beküldési sor, a jelenlegi körben zárolt szignál-kiutalások számát adja vissza), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` leírást ad vissza) és `local_wake`.
- `EpollDriver::cfg()` a konstrukció idején keletkezett `DriverCfg`-t adja vissza; `register_aux_drain` gyenge utalású segédkiürítés hook-ot regisztrál; `fs` bekapcsolása után `fs_pool_started` és `fs_pool` a jelenlegi kör lemezpooljának jelentését és indítását végzi.
- Az `EpollWake` implementálja a `RemoteWake`-et, `wake` bármely szálból hívható. A fogantyút a `new_driver` generálja, a klónok ugyanazt az `eventfd`-ot osztják; a kör bezárása utáni hívás üres művelet.
- A `hio_posix::aux::AuxDrain::drain` a jelenlegi körben feldolgozott elemek számát adja vissza. A `submit_wait` elalvás előtt és visszatérés után is leüriti a regisztrált forrásokat, a mag-szálba tolva elemeknek nem kell időzítőre várni.

### Topológia és óramű

- A hio_linux_sys `LinuxTopo` implementálja a `Topology`-t, a használható logikai CPU-kat olvassa és `pin_current`, `pin_verify` magköthetést biztosít.
- A hio_linux_sys `LinuxClock` implementálja a `Clock`-ot, `now_ns` a monoton óraműt olvassa; `mono_now_ns` ugyanannak az óraműnek a nanosekunderbeli időbélyegét adja vissza.
- A `platform::IS_NATIVE` jelzi, hogy a jelenlegi build Linux platformra céloz-e.

### Socket-ek és pufferok

A `net` funkció bekapcsolása szükséges.

- Az `UnboundSock` egy olyan leírót csomagol, amely még nem tartozik semmilyen körfutáshoz, implementálja az `AsRawFd`-t és az `AsFd`-t, a `domain` és `sock_type`-tel a protokollcsalád és típus megtekinthető, és a cél magra értékszerint áthelyezhető.
- Az `EpollSock` egy a kör által átvett socket, biztosítja `raw_fd`, `domain`, `sock_type` és `AsRawFd`. A típus nem processzenkeresztüli; bezárás után `raw_fd` -1-et ad vissza.
- Az `EpollBufPool` és `EpollManagedBuf` a [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` és `ManagedBuf` típus-aliasai, más backendekkel is közös megvalósítás.
- Az `EpollDriver` implementálja a `NetDriver`-t: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` és alapértelmezett `sock_drop`; emellett implementálja a `NetStdDriver`-t is, `sock_from_std_tcp` és `sock_from_std_udp`-val.
- Az újonnan létrehozott leírók egységesen nem blokkolós és `FD_CLOEXEC` állapotba kerülnek, és a `SockCfg` szerint alkalmazza az cím újrafelhasználást, fogadó-küldő buffert és `IPV6_V6ONLY`-t.

### TCP és fájl küldése

A `tcp` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja a `TcpDriver`-t: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`.
- A `tcp_connect_with` először befejezi a szokványos kapcsolatot, majd elküldi az első csomagot; az aszinkron kapcsolatot az írható készenlét jelzi, és `SO_ERROR`-val különbözteti meg a sikert elutasítástól.
- `tcp_recv_managed` csak a mag által áthelyezett olvasási készenlétet fogad, socketonként 3 bites adaptív méretosztály (K1/K2/K4/K16/K64, kezdeti K4) szerint bérel pool-csomagokat: ha a csomag kapacitásának teljesét kiolvasa, egy osztállyal felfelé lépcsőz, folyamatos rövid olvasások után egy osztállyal lefelé, `EAGAIN`-nél az osztályt megtartja. A forró úton már nem hívja `FIONREAD`-t, és nem szükséges `MSG_PEEK`-lel átvizsgálni elavult él-kioldásokat; a `FIONREAD` csak a `NetExtDriver::sock_fionread` nyilvános képességi lekérdező interfészként maradt meg.
- Vektoros fogadás `readv`, vektoros küldés `MSG_NOSIGNAL`-los `sendmsg`, 16 darabnál kevesebb `iovec`-t a stacken tart, többet a heapre helyez és `UIO_MAXIOV` korlátra támaszkodik. `tcp_send_zc` az `epoll`-on nincs nulla-átmásolási úton, megegyezik a `tcp_send`-dal.
- Ha egyszerre `fs` és `tcp` van bekapcsolva, a `SendFileDriver::send_file_raw` `sendfile`-lel mozgat fájl-intervallumokat; ha az eltolás az `i64` kifejezhető tartományát meghaladja, hibát jelez, a hossz a maradá kifejezhető tartományra vágódik, nullahosszú kérés közvetlenül visszaad.
- A `ktls` engedélyezése esetén az `EpollSock` `AsKtlsFd` megvalósítása a `ktls_supported`-tel jelenti a `probe_kernel_tls` gyorsítótárazott eredményét, az `install_ktls` az `install_ktls_stream` révén elutasítja a nem stream-alapú leírókat, majd telepíti az adás-vétel kulcsokat; a feature nélkül az `AsKtlsFd` üres megvalósítás, a képességbitt hamis.

### UDP átvitel

A `udp` funkció bekapcsolása szükséges.

- `EpollDriver` implementálja a `UdpDriver`-t: szinkron konfiguráció `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; aszinkron adás-vétel `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nem blokkoló gyorsút `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Egy tömb felső korlátja 64 datagram. Tömbös fogadás-küldés egy `recvmmsg` vagy `sendmmsg`-gal fejezi ki a teljes tömbszerint, ha a mag nem valósítja meg, csomagonkénti `recvmsg`, `sendmsg`-re esik vissza.
- `set_gro` a `UDP_GRO`-t állítja; `gso_max_seg` egy próbalevel beállítással felderíti a `UDP_SEGMENT` támogatását, címcsalád szerint adja vissza a terhelési felső korlátot (IPv4 65507, IPv6 65487), felderítés vagy nullázási hiba esetén 1-et ad vissza; `udp_send_gso` legfeljebb 64 szegmense egyetlen `UDP_SEGMENT`-es `sendmsg`-be egyesíti.
- Kapcsolt socketnél a célcímet az átvétel és `udp_connect` gyorsítótárazott társa ellenőrzi, tömbös küldésnél nem minden tömbönként hív `getpeername`-t; ha a célcím nem egyezik meg, továbbra is `EISCONN`-nal utasítja el.

### Unix domain socket

A `uds` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja az `UdsDriver`-t: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown`, fájlrendszer-útvonalakat és NUL-kezdő absztrakt nevek támogat.
- `uds_bind` `EADDRINUSE` esetén először az útvonalat felderíti; csak akkor törli az elavult bejegyzést ha továbbra is socket-fájl és elutasítja a kapcsolatot, aktív figyelők és szokványos fájlok érintetlenek maradnak.

### Fájl-műveletek

A `fs` funkció bekapcsolása szükséges.

- Az `EpollFile` biztosítja `raw_fd`, `AsRawFd` és `Debug`. Bezárás után `raw_fd` -1-et ad vissza.
- Az `EpollDriver` implementálja a `FsDriver`-t: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` támogatja a `O_DIRECT`-et és a gyorsítótár-letilasztó hint-je; eltolásos olvasás-írás `pread` és `pwrite`, nem mozgatja a megosztott fájlkurzort; `file_sync` `SyncMode::Data` és `Barrier` `fdatasync`-on, `Full` `fsync`-on működik.
- Az `EpollDriver` implementálja a `FsExtDriver`-t: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` és `fs_set_time`.

### Szignálok

A `signal` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja a `SignalDriver`-t, `Cap::signal` `POSIX_SUPPORTED`, biztosítja `signal_open`, `signal_next` és `signal_close`; a szignál-fogantyú maga a `hio_linux_sys::signal::LinuxSignal`, az `io_uring` backenddel is közös processzus-szintű szignál-regisztráció és kezelő.
- A felszerelési állapotot a hajtóműven gyorsítótárazzák, `signal_open` igazra állítja, `signal_close` és a kör bezárásakor a valós állapot szerint frissíti; figyelő nélküli kör nem kölcsönzi a szignál-állapotot.

### Platformok közti fordítás

Nem-Linux cél esetén a crate törzse üres, hajtómű, hálózat, fájl és szignál típusok nem léteznek. A felső szintű munkaterület emiatt macOS, Windows és más környezetben is platformok közti fordítást és ellenőrzést végezhet.
