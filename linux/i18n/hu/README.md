# hio_linux

A hio futtató Linux-hátszíne, amely egyidejűleg `io_uring` befejezésalapú és `epoll` készenlétalapú eseménytörlőt biztosít, az egyetlen magos végrehajtási ciklushoz kínálva topológia-felmérést, szál-átmeneti ébresztést, fix fájlslotokat, TCP-t, kernel TLS-t, UDP tömegkezelést és szegmensen aggregálást, Unix-domén socketeket, valamint fájl aszinkron primitíveket.

Egy release a futtatókörnyezet alapján automatikusan választ hátszínt: az újabb kernel az `io_uring`-t használja, a régebbi kernel vagy korlátozott konténer pedig az `epoll`-ra esik vissza. Mindkét törlő ugyanazt a nyilvános típuskészletet osztja; a `LinuxDriver` és az egyes fogantyúk fordítási idejű hátszín-enumerációk, így a protokollrétegnek nem kell ismernie a tényleges implementációt.

A befejezésalapú kernelkérések visszatérésükig folyamatosan tartják a puffert és a leíró állapotát, a rendszerszálak pedig nem tartoznak egyetlen gyűrűhöz sem. Az `hio_linux` egyetlen munkamághoz rögzíti a gyűrű példányt, a futó slotokat és a puffertárat, kizárólag a szál-átmeneti ébresztési fogantyút, a `LinuxWake`-t oszthatja meg; az ébresztés először a megosztott atomi éberségi jelet használja, azonos processzben lévő munkamag közvetlenül az üzenetgyűrűn keresztül juttatja el a befejezési eseményt.

## Fő jellemzők

- Két hátszín automatikus illeszkedése: a `LinuxBackend` három módot különböztet meg – automatikus, kényszeres `io_uring` és kényszeres `epoll`; az automatikus mód a felderítés eredményét processzszintű háromállapotú gyorsítótárazásba (ismeretlen, elérhető, nem elérhető) tárolja. Ismeretlen állapotnál először az `io_uring_disabled`-t ellenőrzi, majd ténylegesen létrehozza a gyűrűt; siker esetén elérhetőnek, képességi elutasítás esetén nem elérhetőnek jelöli; elérhetőnél közvetlenül létrehozza a gyűrűt, futásidőben történő letiltás esetén pedig átjelöli nem elérhetőre; nem elérhetőségnél közvetlenül `epoll`-ra vált. Az ideiglenes erőforrás-hiány csak visszaköt, a gyorsítótárat nem módosítja.
- Sikertelenség esetén azonnali visszakötés: ha az `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` vagy `EINVAL`-t ad vissza, akkor tartósan nem elérhetőnek jelöli, és `epoll`-ra vált; `io_uring_disabled=2` esetén a rendszer nem felderít. Az ideiglenes hiányon kívüli további hibákat változtatatlanul továbbítja a felső rétegnek, és nem tárolja őket.
- Fogantyúk hátszín-átmenete azonnali hiba: ha egy `epoll` törlő socketjét vagy fájlját `io_uring` hajtóművel próbáljuk használni, `InvalidInput` hibát kapunk, és nem érintjük meg az adott törlőhöz nem tartozó leírókat.
- Burkolat nélküli kernel-API: a beküldési sor elemek, a teljesítési sor elemek és a megosztott gyűrűfej kernel-ABI szerint bájt-bájt szinten leképeződik, fordítási korabeli méret- és eltolás-assertíókkal ellenőrizve, harmadik féltől származó burkolatolókönyvtár nélkül.
- Fokozatos funkciómegegyeztetés: a gyűrű inicializálása kernel-verzió szerinti támogatottság szerint `EINVAL` zászlóra esik vissza, a műveletkód-felderítés és a gyűrűleíró-regisztráció mind best-effort alapú, hiány esetén általános útra tér vissza.
- Vegyes magközti ébresztés: a `LinuxWake` ébredési zászlót, `eventfd`-t és célgyűrűleírót tartalmaz; ha a célmag nem alvó állapotban van, nem generál rendszerhívást, munkamagok között elsődlegesen `IORING_OP_MSG_RING` null fogantyús továbbítást használ, általános szálak esetén `eventfd`-re esik vissza.
- Aszinkron cancelálás és árvák visszanyerése: az `OpFuture` futó állapotban eldobva átadja a buffer-tulajdonjogot a slot-kontextusnak és aszinkron cancelálást soroz be, kernel késleltetett visszatérése után pedig felszabadítja a buffert, buffer-gyűrű kölcsönzött blokkot vagy új fogadó leírót.
- Várakozás egyetlen beküldéssel: az ébresztés lekérdezése és az előkészített beküldés ugyanazzal a `submit_and_wait(1, ...)` hívással kerül a kernelbe, így a várakozási körökben a beküldés már nem igényel külön rendszerhívást.
- Átmeneti pufferek újrafelhasználása: a rövid elérési utat használó megnyitások és a kisméretű scatter–gather műveletek közösen használják az illesztőprogramban lévő `ScratchPool`-t; az elérésiút-pufferek és az `iovec`-táblák ciklusonként újrahasznosulnak, tétlen állapotban pedig a visszanyerésük a megtartási felső korlátnak megfelelően, szabályozottan történik.
- Egyetlen rekeszkeresés: a befejezési események egyetlen `get_checked_mut` hívással egyszerre ellenőrzik a generációt és szerzik meg a rekeszt; a már felszabadított vagy lejárt befejezéseket a rendszer azonnal eldobja, ismételt táblakeresés nélkül.
- Szinkron destrukció: a `LinuxFile` és a `LinuxSock` egy közös, egymagos `Rc<OwnedFd>`-t használ, a folyamatban lévő műveletek pedig egy-egy klónt birtokolnak; a `Drop` az alapértelmezett `file_drop` / `sock_drop` útján a hívó szálon, megszakításbiztosan végzi a felszabadítást, feladatok várólistára helyezése nélkül.
- Feltételes erőforrás-visszanyerés tétlen állapotban: a `has_dirty_reclaim` csak akkor kap igaz értéket, ha a slabben visszanyerhető lapok jelennek meg, visszanyerési horog van regisztrálva, vagy az átmeneti puffer meghaladja a megtartási felső korlátot; így a tétlen ciklus korlátlan ideig blokkolhat aktív várakozás nélkül.
- Ortogonális funkció-szeletek: az `uring`, `poll` és a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` mind önállóan kapcsolt fordítást kap; nem Linux célnál üres könyvtárként fordul, így a felsőrétegű munkaterületek teljesíthetik a platformok közti ellenőrzést.
- Hardver- és környezeti felderítés: a `tune` modul a `topology/core_type` és `cpu_capacity` alapján különíti meg a Perf/Eff magokat (hiányzó fájl vagy ismeretlen érték esetén mind Perf-nek tekinti), az adott folyamat cgroup v2 `cpu.max` (vagy v1 `cpu,cpuacct` csatolás alatti `cpu.cfs_quota_us`) őslánca mentén állapítja meg a CPU-kvótát, az ACPI platform-szint vagy az akkumulátor-állapot alapján pedig az alacsony fogyasztású módot; a `profile_env` az eredményt `ProfileEnv`-be szervezi. A `probe_eff_cpu_li` ugyanabban a felderítésben adja a hatékony magok listáját, a `confine_eff_cpu` a blokkoló workerokat korlátozza erre a halmadatra, a `bind_local_numa` az első engedélyezett mag NUMA-csomópontjához állít be `MPOL_PREFERRED`-t, a már topológiával rendelkező hívó pedig a `bind_local_numa_node`-on keresztül közvetlenül jelölheti meg a csomópontot; ha a kernel nem támogatja, nincs elég jogosultság, vagy a csomópont határokon kívül esik, `false`-t ad vissza hiba nélkül.
- Közös Linux primitívek: a topológia, óra, jel-motor, tömeges könyvtárszkennelés, folyamat-levezetés, megosztott memória, fájl-figyelés és kernel TLS központosan a [hio_linux_sys](https://docs.rs/hio_linux_sys) implementálja; ez a crate csak szerződés-kötést és továbbexportálást végez.

## Feature-gate

| Funkciónév   | Együtt engedélyezve              | Új képesség                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Alapértelmezett funkció | `uring`, `poll`       | Mindkét hátszín kiválasztható                                                                                   |
| `uring`  | Nincs                    | `io_uring` befejezésalapú törlő, nyers gyűrű-utasitasok `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` készenlétalapú törlő                                                                             |
| `net`    | Nincs                    | Mindkét hátszín által megosztott `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fix fájlslot-táblázat |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` puffergyűrű-kezelésű fogadás (tartalmaz `ENOBUFS`-ra újratöltést) és `SEND_ZC`, `epoll` készenlétalapú küldés-fogadás   |
| `ktls`   | Nincs                    | `SOL_TLS` / `TCP_ULP` kulcs-beállítás; ha `tcp` is engedélyezve van, a `LinuxSock` implementálja az `AsKtlsFd`-t                      |
| `udp`    | `net`                 | `UdpDriver`, 64 csomag tömegküldés-fogadás és nemblokkolós burst gyorsút; `io_uring` emellett GSO/GRO szegmens-aggregáció is                   |
| `uds`    | `net`                 | `UdsDriver` implementáció, `AF_UNIX` útvonalas és absztrakt socket aszinkron kapcsolat-építés, küldés-fogadás                                       |
| `fs`     | Nincs                    | `LinuxFile`, `FsDriver` pozicionált olvasás-írás, `O_DIRECT`, `fsync`/`fdatasync`, előzetes foglalás és könyvtárkezelés            |
| `signal` | Nincs                    | `SignalDriver`, `LinuxSignal`; mindkét hátszín által megosztott `sigaction` kezelő és ébresztési leíró-slot                   |
| `shm`    | Nincs                    | `ShmDriver` és `LinuxShm`                                                                      |
| `proc`   | Nincs                    | `ProcSpawnDriver`, `proc_spawn` és `proc_kill`                                                  |
| `tty`    | Nincs                    | `TtyDriver` és `LinuxRawGuard`                                                                 |
| `watch`  | Nincs                    | `WatchDriver`, könyvtár-figyelés, folyamat-befejezésre várás és nyers leíró várása                                           |

Legalább az `uring` vagy a `poll` egyikének bekapcsolása szükséges, egyébként a Linux cél fordítása sikertelen lesz. Ha az `fs` és a `tcp` egyszerre engedélyezve van, a `LinuxDriver` emellett `SendFileDriver`-t is implementál: `io_uring` esetben a cső-pool `splice`-jét használja, `epoll` esetben pedig `sendfile`-t.

## Fájl-elrendezés

Ez a crate csak a hátszín-választást és a hordozható fogantyú-réteget tartja, a két eseménytörlő implementációja a saját hátszín crate-ekben található.

- `src/lib.rs`: modul-szerkezet, feature-gate és crate gyök exportálások.
- `src/tune.rs`: P/E magtípusok és hatékony maglista, cgroup CPU-kvóta, alacsony fogyasztású állapot és NUMA helyi kötési felderítés.
- `src/select/mod.rs`: `LinuxBackend` választás, egyszeri felderítés, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` és az egyes fogantyú-enumerációk szerződés-átirányítása.
- `src/select/net.rs`: mindkét hátszín által megosztott `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, valamint a `LinuxSock` `AsKtlsFd`-jának kulcs-alapú beállítása.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: az egyes hajtómű-szerződések jelenlegi hátszín szerinti átirányítása `io_uring`-ra vagy `epoll`-ra.
- A topológia, óra, jel-motor, tömeges könyvtárszkennelés, folyamat-levezetés, megosztott memória, fájl-figyelés és kernel TLS a hio_linux_sys implementálja; a crate gyökere csak továbbexportálja a `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` és a kTLS interfészeket.
- A `io_uring` befejezésalapú implementáció (kernel ABI, gyűrű, lemondás, ébresztés, socketek, puffergyűrű és fájlprimitívek) itt található: [hio_uring](https://docs.rs/hio_uring).
- Az `epoll` készenlétalapú implementáció itt található: [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: szálközti ébresztés, aszinkron NOP és timeout buffer-visszadás demó.

## Használat és interfész

Az alábbi teljesen futtatható példa a `examples/wake_cancel.rs`-t követi:

```rust
//! Egyszeres Linux eseménytörlőn történő kevert ébresztés, aszinkron noop és időtúllépéses puffer-visszaadás.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Futtatási demó.
  pub fn run() -> io::Result<()> {
    // A nyers noop és az időtúllépéses slotok csak befejezésalapú hátszínen léteznek.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // A rendszerszálak nem birtokolnak gyűrűt, ezért csak esemény-számlálót tudnak növelni.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Az aszinkron noop ugyanabban a törlőben fejeződik be.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Az időtúllépés életben tartja a puffert, lejárata után változatlanul adja vissza.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Hátszín-választás

- A `LinuxBackend::Auto` alapértelmezetten automatikus felderítést végez: elsőként a `HIO_LINUX_BACKEND` környezeti változót használja, majd beolvassa a `/proc/sys/kernel/io_uring_disabled` fájlt, végül egy valódi `io_uring_setup`-pal ellenőrzi; a sikeresen létrehozott gyűrűt azonnal üzembe helyezik, nem hoznak létre extra felderítő gyűrűt.
- A `HIO_LINUX_BACKEND` elfogadja az `auto`, `uring`, `io_uring`, `epoll` és `poll` értékeket; más érték esetén `InvalidInput`-t ad.
- A `LinuxDriver::with_backend` explicit módon kényszeríthet hátszínt; ha a kért hátszín nem fordítódott be, `Unsupported`-t ad.
- A `LinuxDriver::backend` a ténylegesen használt `IoUring`-t vagy `Epoll`-t adja vissza.
- A `LinuxPlatform::new_driver` a `LinuxDriver::new`-val ekvivalens, automatikus módot használ.

### Alapvető driver és magközti ébresztés

- A `LinuxPlatform` implementálja a `Platform`-t, a `new_driver` segítségével létrehoz egy a jelenlegi szálhoz köthető `Rc<LinuxDriver>`-t és szálközöti továbbítható `LinuxWake`-t.
- A `LinuxDriver` implementálja az `IoDriver`-t (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), és biztosítja a `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` és az állapot-figyelő metódusokat (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Az `epoll` hátszínben nincs nyers gyűrű-slot, ezért ezek a figyelő metódusok nullát vagy `false`-t adnak, a beküldési metódusok pedig `Unsupported`-t.
- A `LinuxWake` implementálja a `RemoteWake`-t; a `wake` rendszerszálak számára érhető el, a `wake_from_core` pedig akkor, ha a hívó szál hajtóművel rendelkezik és mindkét vége `io_uring`, először az üzenetgyűrű közvetlen eljuttatását használja, egyébként `eventfd`-re esik vissza.
- Az `op_code` a belső felderítés által használt `io_uring` műveletkód konstansokat adja.

### Topológiai felderítés és óra

- A `LinuxTopo` implementálja a `Topology`-t, olvassa a rendszer CPU-ját, NUMA csomópontokat, hyperthreading csoportokat és cpuset/cgroup korlátokat, biztosítva mag-afinitás köthetést.
- A `LinuxClock` implementálja a `Clock`-ot, a `mono_now_ns` monoton nanoszekundumos időbélyget ad vissza.
- A `platform::IS_NATIVE` azt jelzi, hogy az aktuális build Linux platformra céloz-e.

### Umum socket és rögzített fájltáblázat

A `net` feature engedélyezése szükséges.

- Az `UnboundSock` egy konkrét eseménytörlőhöz még nem kötött alacsony szintű socket leírást takar (implementálja az `AsRawFd`-t és az `AsFd`-t; a `domain` / `sock_type` a protokollcsoportot és a típust mutatja), és a `sock_adopt`-on keresztül áthelyezhető a célmagra.
- A `LinuxSock` `io_uring` vagy `epoll` változatból áll; biztosítja a `raw_fd`, `domain`, `sock_type` és `detach_fd`-t; az `io_uring` változatban fix fájlslot-index is van, a `fixed_idx`, amely a tulajdonlás felszabadításakor automatikusan lejegyzékeli a slotot és lezárja a leíró.
- A `LinuxBufPool` és a `LinuxManagedBuf` lap-arena-alapú fogadási puffer-kezelést biztosít; figyellik a `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` értékeket; az `io_uring` változatban emellett `pbuf_active`, `enobuf_cnt` és közvetlen `alloc` is van, az `epoll` változatban pedig a kernel byte-hintája alapján igény szerint bérel.
- A `LinuxDriver` mindkét hátszíne implementálja a `NetDriver`-t (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, az alapértelmezett `sock_drop`); a fix fájltábla figyelése (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` alatt nullát ad.

### TCP transzfer és kernel-kriptó

- A `tcp` feature engedélyezése után a `LinuxDriver` implementálja a `TcpDriver`-t, lefedve a `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO kapcsolódással), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown` metódusokat.
- A `tcp` és `ktls` egyidejű engedélyezése esetén exportálva kerül a `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstansok és `TlsCryptoInfo` szerkezetek, a `LinuxSock` elérhető `AsKtlsFd` implementációval kernelbe juttatja a küldési-fogadási kulcsokat.

### UDP batch-műveletek és segment-aggregáció

A `udp` feature engedélyezése szükséges.

- A `LinuxDriver` implementálja a `UdpDriver`-t, szinkron konfigurációval (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), aszinkron egyes- és batch küldés-fogadással (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) és nem blokkolós gyorsúttal (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Egy batch maximum 64 datagramot tartalmazhat, a GSO egyes csomag terhelési maximuma protokollcsaládonként IPv4: 65507 bájt / natív IPv6: 65487 bájt (a `gso_max_seg` felderítés sikertelensége vagy degradáció esetén 1-et ad vissza); kernel `UDP_SEGMENT` nem támogatása vagy túllépési hiba esetén automatikusan szétvágás vagy `sendmmsg` útra váltás történik.

### Unix domain socket

A `uds` feature engedélyezése szükséges.

- A `LinuxDriver` implementálja a `UdsDriver`-t, biztosítva a `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown` metódusokat, útvonalas és absztrakt névtér socket-ekkel.

### Fájlműveletek és null buffer másolású küldés

- Az `fs` funkció engedélyezése esetén exportálódik a `LinuxFile` (`raw_fd` és `AsRawFd`), a `LinuxDriver` implementálja a `FsDriver`-t; `Cap::direct_io` igaz, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` alatt `SyncMode::Data` és `SyncMode::Barrier` az `IORING_FSYNC_DATASYNC`-t, `epoll` alatt a `fdatasync`-t, `SyncMode::Full` pedig a `fsync`-t használja), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, az alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ha az `fs` és a `tcp` egyszerre engedélyezve van, a `LinuxDriver` implementálja a `SendFileDriver::send_file_raw`-t: `io_uring` esetén a magon belüli párosított csőket gyorsítótárazza, és `splice`-sal aszinkron módon juttat el fájl-intervallumokat stream socket-re, `epoll` esetén pedig `sendfile(2)`-val hajtja végre a szintén nullamásolásos küldést.
- Az `io_uring` fix puffert támogat: a `register_buf_li` `IoSliceRaw` listával regisztrál `IORING_REGISTER_BUFFERS`-re, a `file_read_fixed_at` és a `file_write_fixed_at` slot-index alapján `READ_FIXED` / `WRITE_FIXED` utasításokat ad ki, elkerülve minden transzfernél a lapzárási költséget; a `unregister_buf_li` lejegyzékezi, a hajtómű felszabadításakor a gyűrű bezárása előtt automatikusan lejegyzékezi.
- A `register_buf_li` `unsafe` metódus: a regisztráció ideje alatt a puffer címe és hossza érvényben marad, nem szabad felszabadítani vagy újrafoglalni. Az `epoll` hátszínben nincs fix puffer-tábla, a regisztráció `Unsupported`-t ad, a lejegyzékelés üres művelet.

### Nem Linux cross-build

Nem Linux céloknál nem exportálódik hajtómű-, hálózat- és fájltípus; a crate törzse üres, így a felsőrétegű munkaterületek macOS, Windows és más környezetben is elvégezhetik a platformok közti fordítást és ellenőrzést.
