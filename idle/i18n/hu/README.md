# hio_idle

hio magas sűrűségű inaktív TCP-kapcsolat-kötelezettségű figyelő rétege, amely a nagy mennyiségű hosszú kapcsolat inaktív várakozását „kapcsolatonként egy aszinkron feladat” modellről egyetlen lapozott táblára és az OS kötelezettségű multiplexelésére konvergálja.

A normál forgalmas kapcsolatok `TcpStream` meleg útvonala teljesen funkciókapcsoló- és extra bájtok-mentes marad; csak az inaktív (csendes) kapcsolatok `IdleTcpSet<D, T>`-be áthelyezése után tárol lapok szerinti csomagolásban a natív socket-eket és a fakultatív inline metaadatot `T`, és támogatja az unpark-mentes, nulla feladat-allocációs `try_recv` / `try_send` / `rearm` rövid keret gyors útvonalait.

## Emlékezet mérési összehasonlítás

Független, izolált folyamat-szett [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (tartalmazza a `CountingAlloc` globális heap-számítást és az OS RSS-mintavételeket, mindegyik futásidejű egyezősímtő kétirányú echo XOR-összegzést):

Linux x86_64 (`sea` Ubuntu, 20 000 inaktív kapcsolat, 8 figyelő port):

| Runtime modell | Inaktív heap-növekedés (KiB) | Csúcs heap-növekedés (KiB) | Kapcsolatonkénti heap-használat (B) | Inaktív RSS-növekedés (KiB) | Teljes lezárás heap-visszanyerése |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (kapcsolatonkénti feladat + 4 KiB buffer) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (kapcsolatonkénti buffer-mentes `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (kapcsolatonkénti buffer-mentes feladat) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, kapcsolatonkénti feladat nélkül)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (helyi gép, 2 000 inaktív kapcsolat, 8 figyelő port):

| Runtime modell | Inaktív heap-növekedés (KiB) | Csúcs heap-növekedés (KiB) | Kapcsolatonkénti heap-használat (B) | Inaktív RSS-növekedés (KiB) | Teljes lezárás heap-visszanyerése |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20 000 kapcsolatos méretnél az `hio-idle` user-space inaktív heap-je csupán a `tokio-buf` 1/305-öde és a `tokio-readable` 1/48-a; a csúcshullám statikus inaktív állapotba való visszatérésekor a pillanati heap-memória több mint 98%-át felszabadítja.

## Alapvető tervezés

- Kompakt slot-tárolás: `ParkedUnix<()>` fix 8 bájt, `ParkedWin<()>` nem haladja meg a 40 bájtot; a `PagedGenSlab<T>` diszkriminálos-mentes `[MaybeUninit<T>; 64]`-ére és a `hole_li` $O(1)$ lyuk-újrahasználatára támaszkodik, a kötelezettes parkolás után nem marad feladat-keret vagy fogadó buffer.
- Linux (`epoll_ctl_mod`): beágyazott `epoll` leíróval `EPOLLONESHOT`-tal; a `clear_read_ready` csak akkor indukál második leürítést, ha valóban törli a gyorsított készenlét bitet; a normál kapcsolatok `io_uring` és `epoll` fő útvonala módosítás- és döntés-mentes.
- macOS (`EV_ONESHOT` mellékes újraszerelés): a beágyazott `kqueue` regisztráció egyszeri kiváltású, az esemény aktiváláskor a kernel automatikusan eltávolítja; a `rearm` módosítások batch-be kerülnek, és a következő `kevent64` pull-kor egyszerre mellékesen beküldve szólnak, a `close`-nál közvetlenül bezárja az fd-t, így elkerülve az `EV_DELETE` rendszerhívást.
- Windows (512 bájtra igazított `WakePage` + nulla bájtos életjelzés): kihasználja az IOCP buffer-mentes nulla bájtos `WSARecv`-ét (`ZeroRecvArm` / `ZeroRecvOwner`), nem zárolja a nem page-ázható memória-poolt; minden 64 slot egy 512 bájtra igazított `WakePage`-et oszt meg, a `RawWaker` szigorú pointer-nyomkövetéssel a legalacsonyabb 9 bitet elmaszkolja a lap-alapcím eléréséhez és generációs ellenőrzést végez, kiküszöbölve a `Waker` függő hivatkozást és az ABA hibát.
- Inline gyors útvonal: a `try_recv`, `try_send` és `rearm` közvetlenül a parkolt slot-on fut nem-blokkolós adás-vétellel és helyben újraszereléssel; rövid kérés-válasz nem indukál unpark-ot, újraindítást és újrajegyzést.
- Lap-szintű visszaadás: a `close` vagy `unpark` egyetlen teljes lapot üresítve a `reclaim_idle()` szinkronban adja vissza az üres `Slab` lapokat és a Windows `WakePageHandle`-t az allocatorba.

## Funkciókapcsolók

- Alapértelmezett build: csak az aktuális host platformot és a `PagedGenSlab` támogatást fordítja.
- `mock`: aktiválja a determinisztikus memória-hátvégi `MockIdleSet`-et, cross-platform kernel-mentes tesztek és példák számára.

## Fájl-elrendezés

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` szerződések és a `IdleTcpSet<D, T>` egységes belépési pont.
- `src/unix.rs`: Linux és macOS közösen használt 8 bájtos `ParkedUnix<T>`, állapot-bit-ek és a `UnixPoller` fő ciklus.
- `src/linux.rs`: beágyazott `epoll` alapú `LinuxIdleSet<T>`.
- `src/macos.rs`: `EV_ONESHOT` és kötelezettségű mellékes sorozat alapú `MacIdleSet<T>`.
- `src/windows.rs`: 512 B-re igazított `WakePage`, `ZeroRecvOwner` lemondási őr és `WinIdleSet<T>`.
- `src/mock.rs`: a `mock` funkció alatti `MockIdleSet<T>`.
- `examples/basic.rs`: parkolás, készenlét várakozása, unpark-olás és lap-visszanyomás teljes futtatható példáája.

## Használat és interfész

Az alábbi teljes futtatható példa az `examples/basic.rs`-nak felel meg:

```rust
//! Inaktív TCP-kapcsolat `IdleTcpSet`-re parkolásának minimális példáája.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
