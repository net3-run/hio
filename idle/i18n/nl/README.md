# hio_idle

De batchmonitoringlaag van hio voor een hoge dichtheid aan inactieve TCP-verbindingen reduceert het inactieve wachten van enorme aantallen langlevende verbindingen van “één asynchrone taak per verbinding” tot één gepagineerde tabel en batchmultiplexing via het besturingssysteem.

Het hot path van `TcpStream` voor normale, drukke verbindingen introduceert geen enkele feature gate of extra byte; pas nadat een inactieve verbinding naar `IdleTcpSet<D, T>` is verplaatst, worden de native socket en optionele inline-metadata `T` paginagewijs compact opgeslagen. Daarnaast worden de fast paths `try_recv` / `try_send` / `rearm` voor korte frames ondersteund, zonder unparken en zonder taaktoewijzingen.

## Vergelijking van gemeten geheugengebruik

Met de suite van afzonderlijke, geïsoleerde processen [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (met globale heapstatistieken via `CountingAlloc` en OS-RSS-steekproeven; alle runs valideren dezelfde XOR-digest van bidirectionele echo's):

Linux x86_64 (`sea` Ubuntu, 20,000 inactieve verbindingen, 8 luisterpoorten):

| Runtime-model | Toename inactieve heap (KiB) | Piektoename heap (KiB) | Heapgebruik per verbinding (B) | Toename inactieve RSS (KiB) | Herwinning van heap na sluiten van alle verbindingen |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (taak per verbinding + buffer van 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (onbebufferde `readable` per verbinding) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (onbebufferde taak per verbinding) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, geen taak per verbinding)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (lokale machine, 2,000 inactieve verbindingen, 8 luisterpoorten):

| Runtime-model | Toename inactieve heap (KiB) | Piektoename heap (KiB) | Heapgebruik per verbinding (B) | Toename inactieve RSS (KiB) | Herwinning van heap na sluiten van alle verbindingen |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Bij 20,000 verbindingen bedraagt de inactieve heap in gebruikersruimte van `hio-idle` slechts 1/305 van die van `tokio-buf` en 1/48 van die van `tokio-readable`. Nadat de piekbelasting is teruggevallen tot statische inactiviteit, is meer dan 98% van het tijdelijke heapgeheugen vrijgegeven.

## Kernontwerp

- Compacte slotopslag: `ParkedUnix<()>` heeft een vaste grootte van 8 bytes en `ParkedWin<()>` is maximaal 40 bytes. Dankzij de discriminant-loze `[MaybeUninit<T>; 64]` van `PagedGenSlab<T>` en hergebruik van gaten via `hole_li` in $O(1)$ blijven na het batchgewijs parkeren van verbindingen geen taakframes of ontvangstbuffers bewaard.
- Linux (`epoll_ctl_mod`): er wordt een ingesloten `epoll`-descriptor gebruikt in combinatie met `EPOLLONESHOT`; `clear_read_ready` veroorzaakt alleen een tweede leegloop wanneer daadwerkelijk een gecachte gereedheidsbit is gewist. De hoofdpaden van `io_uring` en `epoll` voor normale verbindingen blijven ongewijzigd en bevatten geen extra controles.
- macOS (`EV_ONESHOT` met meegegeven heractivering): de ingesloten `kqueue`-registratie is eenmalig en wordt bij een event automatisch door de kernel verwijderd. `rearm`-wijzigingen worden in een batch geplaatst en in één keer meegegeven bij de volgende `kevent64`-ophaling; bij `close` wordt de fd direct gesloten, waardoor de systeemcall `EV_DELETE` overbodig is.
- Windows (op 512 bytes uitgelijnde `WakePage` + livenesscontrole zonder bytes): er wordt gebruikgemaakt van onbebufferde `WSARecv` zonder bytes via IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), zonder de niet-gepagineerde geheugenpool vast te zetten. Elke 64 slots delen één op 512 bytes uitgelijnde `WakePage`; `RawWaker` maskeert met strikte pointerprovenance de onderste 9 bits om rechtstreeks bij de paginabasis uit te komen en controleert de generatie, waardoor hangende `Waker`s en ABA-problemen worden uitgesloten.
- Inline fast paths: `try_recv`, `try_send` en `rearm` voeren niet-blokkerende verzending en ontvangst en heractivering ter plaatse rechtstreeks op het geparkeerde slot uit. Antwoorden op korte verzoeken veroorzaken geen unparken, opnieuw pollen of herregistratie.
- Teruggave op paginaniveau: nadat `close` of `unpark` een volledige pagina heeft leeggemaakt, roept `reclaim_idle()` de allocator aan om volledig lege `Slab`-pagina's en de Windows-`WakePageHandle` synchroon vrij te geven.

## Feature gates

- Standaardbuild: alleen het huidige hostplatform en de ondersteuning voor `PagedGenSlab` worden gecompileerd.
- `mock`: schakelt de deterministische geheugenbackend `MockIdleSet` in voor platformonafhankelijke tests en voorbeelden zonder kernel.

## Bestandsindeling

- `src/lib.rs`: de contracten van `IdleKey`, `IdleEvent` en `IdlePollDriver`, en het uniforme toegangspunt `IdleTcpSet<D, T>`.
- `src/unix.rs`: de 8 bytes grote `ParkedUnix<T>` die door Linux en macOS wordt gedeeld, statusbits en de hoofdlus van `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` op basis van geneste `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` op basis van `EV_ONESHOT` en een batchwachtrij voor meegegeven wijzigingen.
- `src/windows.rs`: op 512B uitgelijnde `WakePage`, de annuleringsbewaker van `ZeroRecvOwner` en `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` onder de feature `mock`.
- `examples/basic.rs`: een volledig uitvoerbaar voorbeeld van parkeren, wachten op gereedheid, unparken en lezen, en paginaherwinning.

## Gebruik en interfaces

Het volgende volledig uitvoerbare voorbeeld komt overeen met `examples/basic.rs`:

```rust
//! Minimaal voorbeeld van het parkeren van inactieve TCP-verbindingen in `IdleTcpSet`.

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
