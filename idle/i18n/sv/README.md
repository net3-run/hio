# hio_idle

hio:s batchlyssningslager för hög densitet av inaktiva TCP-anslutningar, som konvergerar den inaktiva väntan för massor av långvariga anslutningar från "en asynkron uppgift per anslutning" till en uppsättning paginerade tabeller och OS-batchmplexering.

Normala, upptagna anslutningars `TcpStream` hot-path introducerar inga feature gates eller extra byte alls; först när tysta anslutningar parkeras i `IdleTcpSet<D, T>` lagras native socketar och valfri inlinjad metadata `T` packade per sida, vilket stödjer korta snabba vägar för `try_recv` / `try_send` / `rearm` utan utparkning eller uppgiftstilldelning.

## Minnesmätning – jämförelse

En isolerad process-suite [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (med `CountingAlloc` global heap-statistik och OS-RSS-urval, samt verifiering av identisk dubbelriktad ekot XOR-abstract vid körtid):

Linux x86_64 (`sea` Ubuntu, 20 000 inaktiva anslutningar, 8 lyssnande portar):

| Runtime-modell | Inaktiv heap-tillökning (KiB) | Topp heap-tillökning (KiB) | Heap-utnyttjande per anslutning (B) | Inaktiv RSS-tillökning (KiB) | Heap-återvinning vid stängning |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (uppgift per anslutning + 4 KiB buffert) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (uppgift per anslutning utan buffert `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (uppgift per anslutning utan buffert) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, ingen uppgift per anslutning)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (lokal maskin, 2 000 inaktiva anslutningar, 8 lyssnande portar):

| Runtime-modell | Inaktiv heap-tillökning (KiB) | Topp heap-tillökning (KiB) | Heap-utnyttjande per anslutning (B) | Inaktiv RSS-tillökning (KiB) | Heap-återvinning vid stängning |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Vid 20 000 anslutningar är `hio-idle` användarläges inaktiva heap endast 1/305 av `tokio-buf` respektive 1/48 av `tokio-readable`; efter att toppen har fallit till statisk inaktivitet frigörs över 98% av det tillfälliga heap-minnet.

## Kernudesign

- Kompakt slot-lagring: `ParkedUnix<()>` fixt 8 byte, `ParkedWin<()>` max 40 byte; baserad på `PagedGenSlab<T>` utan diskriminator, `[MaybeUninit<T>; 64]` och `hole_li` $O(1)$ hål-återanvändning – efter batch-parkering behålls varken uppgiftsramar eller mottagningsbuffertar.
- Linux (`epoll_ctl_mod`): använder inbäddad `epoll`-beskrivare tillsammans med `EPOLLONESHOT`; `clear_read_ready` utlöser en sekundär tömning endast när en cachelagrad ready-flagga faktiskt rensas; normala anslutningars `io_uring`- och `epoll`-huvudvägen är oförändrad, inga bedömningar.
- macOS (`EV_ONESHOT` medföljande omregistrering): inbäddad `kqueue` registrerad som en-gångstrigger, vid händelseutlösning tas den automatiskt bort i kärnan; `rearm`-ändringar batchas och skickas med nästa `kevent64`-hämtning, och `close` stänger fd direkt och sparar `EV_DELETE`-systemkallen.
- Windows (512 byte-alignerad `WakePage` + noll byte livecheck): använder IOCP:s icke-buffrade noll byte `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) utan att låsa icke-paginerat minnespool; var 64:e slot delar en 512 byte-alignerad `WakePage`, `RawWaker` maskerar de 9 lägre bitarna via strikt pekartalsporring för att nå sidbasen och verifierar generation, vilket eliminerar `Waker`-dangling och ABA.
- Inlinjad snabbväg: `try_recv`, `try_send` och `rearm` utför icke-blockerande sänd/mottag och in-situ omregistrering direkt på parkerade slot; korta svar utlöser ingen utparkning, omhämtning eller omregistrering.
- Sid-nivå återlämning: när `close` eller `unpark` tömt en helt sida anropas `reclaim_idle()` för att synkront frigöra helt tomma `Slab`-sidor och Windows `WakePageHandle` till allocatorn.

## Feature gates

- Standardbyggnad: kompilera endast för aktuell värdplattform och `PagedGenSlab`-stöd.
- `mock`: aktiverar deterministisk minnesbackend `MockIdleSet` för tvärsplatforms kernel-fria tester och exempel.

## Filstruktur

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver`-kontrakt och enhetlig ingång `IdleTcpSet<D, T>`.
- `src/unix.rs`: Linux och macOS gemensamt 8 byte `ParkedUnix<T>`, statusflaggor och `UnixPoller` huvudloop.
- `src/linux.rs`: `LinuxIdleSet<T>` baserad på nested `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` baserad på `EV_ONESHOT` och batch medföljande kö.
- `src/windows.rs`: 512B-alignerad `WakePage`, `ZeroRecvOwner`-avbokningsgard och `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` under `mock`-feature.
- `examples/basic.rs`: fullt körbart exempel med parkering, väntan på ready, utparkning/läsning och sid-återvinning.

## Användning och gränssnitt

Nedan, fullt körbart exempel som motsvarar `examples/basic.rs`:

```rust
//! Minimalexempel på att parkera inaktiva TCP-anslutningar i `IdleTcpSet`.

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
