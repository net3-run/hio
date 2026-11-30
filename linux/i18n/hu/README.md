[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

A hio futtatókörnyezet Linux backend-je, közvetlenül az `io_uring` nyers kernel-API-ra építve, egyetlen magos végrehajtási ciklus számára biztosítva topológiai felderítést, vegyes ébresztést, rögzített fájlslotokat, TCP-t, kernel TLS-t, UDP batch-műveleteket és segment-aggregációt, Unix domain socket-eket és fájl-aszinkron primíveket.

A teljesítési alapú kernel-kérések a visszatérésig folyamatosan foglaltan tartják a puffereket és a leíró állapotot, az általános rendszerfolyamatok viszont egyetlen gyűrűhöz sem tartoznak. A `hio_linux` egyetlen munkamaghoz rögzíti a gyűrűpéldányt, a futó slotokat és a buffer-poolt, csupán egy szálközöti megosztott ébresztési fogantyút, a `LinuxWake`-t biztosítva; az ébresztés elsődlegesen a megosztott atomi ébredési zászlón keresztül történik, ugyanazon folyamatban a munkamag közvetlenül üzenetgyűrűn keresztül juttathat el teljesítési eseményeket.

## Fő jellemzők

- Burkolat nélküli kernel-API: a beküldési sor elemek, a teljesítési sor elemek és a megosztott gyűrűfej kernel-ABI szerint bájt-bájt szinten leképeződik, fordítási korabeli méret- és eltolás-assertíókkal ellenőrizve, harmadik féltől származó burkolatolókönyvtár nélkül.
- Fokozatos funkciómegegyeztetés: a gyűrű inicializálása kernel-verzió szerinti támogatottság szerint `EINVAL` zászlóra esik vissza, a műveletkód-felderítés és a gyűrűleíró-regisztráció mind best-effort alapú, hiány esetén általános útra tér vissza.
- Vegyes magközti ébresztés: a `LinuxWake` ébredési zászlót, `eventfd`-t és célgyűrűleírót tartalmaz; ha a célmag nem alvó állapotban van, nem generál rendszerhívást, munkamagok között elsődlegesen `IORING_OP_MSG_RING` null fogantyús továbbítást használ, általános szálak esetén `eventfd`-re esik vissza.
- Aszinkron cancelálás és árvák visszanyerése: az `OpFuture` futó állapotban eldobva átadja a buffer-tulajdonjogot a slot-kontextusnak és aszinkron cancelálást soroz be, kernel késleltetett visszatérése után pedig felszabadítja a buffert, buffer-gyűrű kölcsönzött blokkot vagy új fogadó leírót.
- Várakozás egyetlen beküldéssel: az ébresztés lekérdezése és az előkészített beküldés ugyanazzal a `submit_and_wait(1, ...)` hívással kerül a kernelbe, így a várakozási körökben a beküldés már nem igényel külön rendszerhívást.
- Átmeneti pufferek újrafelhasználása: a rövid elérési utat használó megnyitások és a kisméretű scatter–gather műveletek közösen használják az illesztőprogramban lévő `ScratchPool`-t; az elérésiút-pufferek és az `iovec`-táblák ciklusonként újrahasznosulnak, tétlen állapotban pedig a visszanyerésük a megtartási felső korlátnak megfelelően, szabályozottan történik.
- Egyetlen rekeszkeresés: a befejezési események egyetlen `get_checked_mut` hívással egyszerre ellenőrzik a generációt és szerzik meg a rekeszt; a már felszabadított vagy lejárt befejezéseket a rendszer azonnal eldobja, ismételt táblakeresés nélkül.
- Szinkron destrukció: a `LinuxFile` és a `LinuxSock` egy közös, egymagos `Rc<OwnedFd>`-t használ, a folyamatban lévő műveletek pedig egy-egy klónt birtokolnak; a `Drop` az alapértelmezett `file_drop` / `sock_drop` útján a hívó szálon, megszakításbiztosan végzi a felszabadítást, feladatok várólistára helyezése nélkül.
- Feltételes erőforrás-visszanyerés tétlen állapotban: a `has_dirty_reclaim` csak akkor kap igaz értéket, ha a slabben visszanyerhető lapok jelennek meg, visszanyerési horog van regisztrálva, vagy az átmeneti puffer meghaladja a megtartási felső korlátot; így a tétlen ciklus korlátlan ideig blokkolhat aktív várakozás nélkül.
- Orthogonális funkció-vágatok: a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` mind függetlenül, feature-gate-elt fordítás; nem Linux célpontok is hibátlanul fordíthatók, kizárólag a `LinuxError` kerül exportálásra.

## Feature-gate

| Funkció              | Kapcsolódó feature                               | Új képesség                                                                                                                   |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Alapértelmezett üres | Nincs                                            | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                          |
| `net`                | Nincs                                            | Ritka rögzített fájlslot-táblázat, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                              |
| `tcp`                | `net`                                            | `TcpDriver` implementáció, buffer-gyűrűt kezelő fogadás (az `ENOBUFS` pótlással) és `SEND_ZC` null buffer másolású visszaesés |
| `ktls`               | Nincs (a `tcp` egyidejű engedélyezése szükséges) | `SOL_TLS` / `TCP_ULP` kulcsbeállítás és `AsKtlsFd`                                                                            |
| `udp`                | `net`                                            | `UdpDriver` implementáció, 64 csomag batch küldés-fogadás, GSO/GRO segment-aggregáció és nem blokkolós burst gyorsút          |
| `uds`                | `net`                                            | `UdsDriver` implementáció, `AF_UNIX` útvonal és absztrakt socket aszinkron kapcsolódás-küldés-fogadás                         |
| `fs`                 | Nincs                                            | `LinuxFile`, `FsDriver` célzott olvasás-írás, `O_DIRECT`, `fsync`/`fdatasync`, előreszabás és könyvtárkezelés                 |

A `fs` és `tcp` egyidejű engedélyezése esetén a `LinuxDriver` további `SendFileDriver` implementációt biztosít, csőpoolon keresztül `splice` segítségével fájl-to-socket null buffer másolású átvitelt valósítva meg.

## Fájl-elrendezés

- `src/lib.rs`: modul-szerkezet, feature-gate és crate gyök exportálások.
- `src/error.rs`: `LinuxError` és `io::Error`-ra való konverzió.
- `src/topo.rs`: `LinuxTopo` topológia-kiértelmezés (cgroup/cpuset kvóták tiszteletben tartásával) és `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel-szerkezetek, konstansok, `op_code` és rendszerhívás burkolatok.
- `src/uring/ring.rs`: gyűrű memória-mappálás, beküldési és teljesítési kurzorok előrehaladása.
- `src/uring/mod.rs`: `LinuxPlatform` és `LinuxDriver` eseményciklus implementáció.
- `src/wake.rs`: atomi ébredési zászló, `eventfd` és üzenetgyűrűs ébresztés implementációja, `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` cancelálás-visszanyerés állapotgépe és timeout primívek.
- `src/net.rs`: ritka rögzített fájlslotok, `LinuxSock`, `UnboundSock`, `LinuxBufPool` és `NetDriver`.
- `src/bufring.rs`: kernel-regisztrált buffer-gyűrű `PbufRing` és slot-visszanyerés.
- `src/tcp.rs`: `TcpDriver`, vektoros küldés-fogadás és `MSG_FASTOPEN` kapcsolódás.
- `src/tcp_zc.rs`: kezelte fogadás, buffer-gyűrű `ENOBUFS` önmozgás és `SEND_ZC` null buffer másolású küldés.
- `src/ktls.rs`: `SOL_TLS` kulcs-szerkezetek és `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO irányítóüzenet-kódolás-dekódolás és nem elérhető kernel automatikus visszaesése.
- `src/uds.rs`: `UdsDriver` és árvák kapcsolat fogadó leíró visszanyerése.
- `src/fs.rs`: `LinuxFile` és `FsDriver` teljes aszinkron fájl-, könyvtár- és szinkron primívek.
- `src/splice.rs`: csőpool-kezelés és `SendFileDriver`.
- `examples/wake_cancel.rs`: szálközti ébresztés, aszinkron NOP és timeout buffer-visszadás demó.

## Használat és interfész

Az alábbi teljesen futtatható példa a `examples/wake_cancel.rs`-t követi:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Alapvető driver és magközti ébresztés

- A `LinuxPlatform` implementálja a `Platform`-t, a `new_driver` segítségével létrehoz egy a jelenlegi szálhoz köthető `Rc<LinuxDriver>`-t és szálközöti továbbítható `LinuxWake`-t.
- A `LinuxDriver` megvalósítja az `IoDriver` felületet (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), továbbá biztosítja a `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` metódusokat, valamint az állapotfigyelő metódusokat (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- A `LinuxWake` implementálja a `RemoteWake`-t, a `wake` általános szálak számára, a `wake_from_core` a hívó szál driver-birtoklásakor elsődlegesen üzenetgyűrűs egyenes továbbítást használ.
- Az `op_code` a belső felderítés által használt `io_uring` műveletkód konstansokat adja.

### Topológiai felderítés és óra

- A `LinuxTopo` implementálja a `Topology`-t, olvassa a rendszer CPU-ját, NUMA csomópontokat, hyperthreading csoportokat és cpuset/cgroup korlátokat, biztosítva mag-afinitás köthetést.
- A `LinuxClock` implementálja a `Clock`-ot, a `mono_now_ns` monoton nanoszekundumos időbélyget ad vissza.
- A `platform::IS_NATIVE` azt jelzi, hogy az aktuális build Linux platformra céloz-e.

### Umum socket és rögzített fájltáblázat

A `net` feature engedélyezése szükséges.

- Az `UnboundSock` egy konkrét `io_uring` gyűrűhöz nem kötött alapszintű socket leírót takar (implementálja az `AsRawFd` és `AsFd`-t, a `domain` / `sock_type` a protokollcsaládot és típust adja), a `sock_adopt` segítségével átmenable a célmaghoz.
- A `LinuxSock` opcionális rögzített fájlslot indexet tartalmaz (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), tulajdonjog szétrongyázásakor automatikusan lejegyzik a slotot és lezárja a leírót.
- A `LinuxBufPool` és a `LinuxManagedBuf` oldaltérkezelés alapú fogadóbuffereket biztosít; kernel buffer-gyűrű regisztrációra is képes (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- A `LinuxDriver` megvalósítja a `NetDriver` felületet (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, az alapértelmezett `sock_drop`), továbbá állapotmegfigyelési és lekérdezési felületeket biztosít a rögzített fájlleíró-táblához (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Az `fs` funkció engedélyezésekor a `LinuxFile` (`raw_fd` és `AsRawFd`) is exportálásra kerül, a `LinuxDriver` pedig megvalósítja az `FsDriver` felületet; biztosítja a `direct_supported` képességellenőrzést, a `file_open`, `file_read_at`, `file_write_at`, `file_sync` (a `SyncMode::Data` és a `SyncMode::Barrier` esetében az `IORING_FSYNC_DATASYNC` használatával), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` metódusokat, az alapértelmezett `file_drop` metódust, valamint az `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` metódusokat.
- A `fs` és `tcp` egyidejű engedélyezése esetén a `LinuxDriver` implementálja a `SendFileDriver::send_file_raw`-t, magon belüli párosított csövet cache-el és `splice` segítségével aszinkron módon mozgat fájlintervallumokat stream socket-be.

### Nem Linux cross-build

Nem Linux célpontokon a driver-, hálózat- és fájltípusok nem kerülnek exportálásra, csupán a `LinuxError` és a `From<LinuxError> for io::Error` maradvány, így a felső szintű workspace macOS, Windows és hasonló környezetekben is cross-platform fordításra és ellenőrzésre alkalmas.
