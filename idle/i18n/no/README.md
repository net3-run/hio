# hio_idle

hios tetthetslagte overvåkingslag for inaktive TCP-forbindelser, konsoliderer inaktivt vent for enorme mengder langvarige forbindelser fra «én asynkron oppgave per forbindelse» til ett enkelt paginert tabellsett og OS-massemultiplexing.

Den normale travle `TcpStream`-hetveien introduserer ingen egenskapsport eller ekstra byte; først når stille forbindelser flyttes inn i `IdleTcpSet<D, T>`, pakkes opprinnelige sokler og valgfri innlinjet metadata `T` per side, med støtte for `try_recv` / `try_send` / `rearm` kortramme-veier uten uparkering og null oppgaveallokering.

## Målt minne-jevnforligning

Bruker den isolerte prosesssuiten [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (med `CountingAlloc` global haug-statistikk og OS RSS-prøver, alle ved kørling validerer identiske toveis-ekko XOR-resymmer):

Linux x86_64 (`sea` Ubuntu, 20 000 inaktive forbindelser, 8 lytteporter):

| Runtidmodell | Inaktiv haugøking (KiB) | Topp haugøking (KiB) | Haugbruk per forbindelse (B) | Inaktiv RSS-øking (KiB) | Haugvinnving ved full stenging |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (oppgave per forbindelse + 4 KiB buffer) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99 % |
| `tokio-readable` (oppgave per forbindelse uten buffer, `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99 % |
| `hio-readable` (oppgave per forbindelse uten buffer) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93 % |
| **`hio-idle` (`IdleTcpSet`, ingen oppgave per forbindelse)** | **311.2** | **21904.9** | **15** | **32464.0** | **78 %** |

macOS aarch64 (maskin, 2 000 inaktive forbindelser, 8 lytteporter):

| Runtidmodell | Inaktiv haugøking (KiB) | Topp haugøking (KiB) | Haugbruk per forbindelse (B) | Inaktiv RSS-øking (KiB) | Haugvinnving ved full stenging |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Ved 20 000 forbindelser er den brukerside-inaktive haugen for `hio-idle` bare 1/305 av `tokio-buf` og 1/48 av `tokio-readable`; toppflomen frigjør over 98 % av den øyeblikkelige haugminnet når den avflates til statisk inaktivitet.

## Kjernedesign

- Kompakt slot-lagring: `ParkedUnix<()>` fast 8 byte, `ParkedWin<()>` ikke over 40 byte; basert på `PagedGenSlab<T>`s diskriminingsfrie `[MaybeUninit<T>; 64]` og `hole_li` $O(1)$ hulrom-tilbakebruk, etter samlet parkering av forbindelser beholdes ingen oppgaveramme eller mottaksbuffer.
- Linux (`epoll_ctl_mod`): Bruker innebygde `epoll`-beskrivelser med `EPOLLONESHOT`; `clear_read_ready` utløser kun sekundær uttoming når mellomlagrede klarbiter faktisk er ryddet; hovedveiene for `io_uring` og `epoll` for normale forbindelser har null endringer og null tilllegg.
- macOS (`EV_ONESHOT` medtakning): Innebygd `kqueue` registreres som ett-utløser; ved hendelsesutløsning fjernes automatisk i kjernen; `rearm`-endringer settes i kø og sendes samlet ved neste `kevent64`-henting; ved `close` stengtes fd direkte, unngår `EV_DELETE` systemkall.
- Windows (512 byte alignert `WakePage` + null-byte pulskontroll): Utnytter IOCPs ubufret null-byte `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`), låser ikke ikke-paginert minnepool; hver 64 slot deler en 512 byte alignert `WakePage`, `RawWaker` bruker streng pekeropprør til å maske laveste 9 biter for å nå sidebasen og verifisere generasjon, utrydder `Waker`-hengende og ABA.
- Innlinje-veier: `try_recv`, `try_send`, `rearm` utføres direkte på parkerte slot med ikke-blokkerende send/mottak og på-plass-omregistrering; korte forespørsels-responser utløser ikke uparkering, omprøving eller omregistrering.
- Side-tilbakelevering: Når `close` eller `unpark` tømrer en helt side, kalles `reclaim_idle()` for å synkront frittgi helt tomme `Slab`-sides og Windows `WakePageHandle` tilbake til allokatoren.

## Egenskapsporter

- Standard-build: kompilerer kun for gjeldende vertplattform og `PagedGenSlab`-støtte.
- `mock`: aktiverer deterministisk minne-bakende `MockIdleSet`, for krossplattformskjærning uten kjernetester og eksempler.

## Filsamling

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver`-kontrakter og felles inngang `IdleTcpSet<D, T>`.
- `src/unix.rs`: 8 byte `ParkedUnix<T>`, statusbiter og `UnixPoller` hovedløkke felles for Linux og macOS.
- `src/linux.rs`: `LinuxIdleSet<T>` basert på inngjengde `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` basert på `EV_ONESHOT` og samlet medtakningskø.
- `src/windows.rs`: 512B alignert `WakePage`, `ZeroRecvOwner` avbrytelsesvakt og `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` under `mock`-egenskapen.
- `examples/basic.rs`: Fullt kjørbart eksempel med parkering, vent for klar, uparkering-lesning og side-vinnving.

## Bruk og grensesnitt

Følgende fullt kjørbare svarer til `examples/basic.rs`:

```rust
//! Minste eksempel for å parkere inaktive TCP-forbindelser i `IdleTcpSet`.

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
