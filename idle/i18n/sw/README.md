# hio_idle

Tabaka la kufuatilia kwa kundi la muunganisho wa TCP tulivu wenye msongamano wa hio, linalokusanya matarajio ya tulivu ya muunganisho mirefu mingi sana kutoka "kazi asenkhroni moja kwa kila muunganisho" kwenye seti moja ya vitabu vya kurasa na mzunguko wa kundi wa OS.

Njia ya moto ya `TcpStream` ya muunganisho wa kawaida wenye shughuli-kubwa haina mlango wa sifa wala ubaiti zaidi chochote; ndiyo muunganisho asili anapomudhiwa kwenye `IdleTcpSet<D, T>`, soketi asili na data ya chaguo ya `T` huwekwa kwa kurasa, na njia ya haraka ya fremu fupi ya `try_recv` / `try_send` / `rearm` inasaidiwa bila kutengwa na bila usambazaji wa kazi.

## Ulinganisho wa ukumbusho kwa kipimo halisi

Kwa kutumia seti ya michakato ya kujitegemea [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (ikiwa na `CountingAlloc` ya takwimu za gundi ya kimataifa na sampuli za RSS za OS, na uhakiki wa muda wa mtaala wa mshikiliaji wa XOR kwa pande mbili kwa vifungo sawa):

Linux x86_64 (`sea` Ubuntu, muunganisho 20,000 tulivu, vichwa vya kufuatilia 8):

| Muundo wa muda | ongezeko la gundi tulivu (KiB) | kilele cha gundi (KiB) | gundi kwa muunganisho (B) | ongezeko la RSS tulivu (KiB) | kurejesha gundi kwa ufunuo wote |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (kazi kwa kila muunganisho + kumbusho 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` bila kumbusho kwa kila muunganisho) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (kazi bila kumbusho kwa kila muunganisho) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, bila kazi kwa kila muunganisho)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (kiungo hiki, muunganisho 2,000 tulivu, vichwa vya kufuatilia 8):

| Muundo wa muda | ongezeko la gundi tulivu (KiB) | kilele cha gundi (KiB) | gundi kwa muunganisho (B) | ongezeko la RSS tulivu (KiB) | kurejesha gundi kwa ufunuo wote |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Kipimo cha muunganisho 20,000, gundi ya mtumiaji tulivu ya `hio-idle` ni 1/305 ya `tokio-buf` na 1/48 ya `tokio-readable`; baada ya kioo cha wastani kurejea kwenye tulivu thabiti, zaidi ya 98% ya ukumbusho wa muda wa gundi hurejeshwa.

## Muundo mkuu

- Hifadhi ya nafasi ndefu: `ParkedUnix<()>` ni ubaiti 8 kwa kila mstari, `ParkedWin<()>` haifiki ubaiti 40; inaoshikilia `PagedGenSlab<T>` ya `[MaybeUninit<T>; 64]` bila alama na `hole_li` $O(1)$ ya kurejesha nafasi, baada ya muunganisho kundi kutengwa hakuna fremu ya kazi wala kumbusho ya kupokea anayobaki.
- Linux (`epoll_ctl_mod`): inatumia `epoll` ya ndani pamoja na `EPOLLONESHOT`; `clear_read_ready` inasamishi tu inapokataa nafasi ya tayari ya kumbusho; njia kuu ya `io_uring` na `epoll` ya muunganisho wa kawaida bila mabadiliko na bila maamuzi.
- macOS (`EV_ONESHOT` ya kurejesha ndani): `kqueue` ya ndani imeandikwa kwa kutokea mara moja, tukio linapotokea linatenwa na kiini; mabadiliko ya `rearm` hupangwa kwenye kundi na kutumwa mara moja wakati wa kufuta `kevent64` kwenye zunguko lijalo; wakati wa `close`, fd hufungwa moja kwa moja na kuondoa kitambulisho cha `EV_DELETE`.
- Windows (512 ubaiti kwa `WakePage` + ukaguzi wa sifuri ubaiti): inatumia IOCP bila kumbusho ya ubaiti sifuri `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`), haisimami kumbusho isiyoipagani; kila nafasi 64 zinaendeshwa pamoja na `WakePage` ya ubaiti 512, `RawWaker` inafuta taratibu 9 za chini na kuelekea msingi wa ukurasa na kutathmini zamu, na kuzuia `Waker` ya kudhorwika na ABA.
- Njia ya haraka ya ndani: `try_recv`, `try_send`, `rearm` hufanya kupokea na kutuma kwa haraka kwenye nafasi tulivu na kurejesha mahali pamoja; majibu mafupi ya ombi hayasukuti kutengwa, upya na kuandika upya.
- Kurejesha kwa kiwango cha kurasa: inapofunga kurasa nzima `close` au `unpark`, `reclaim_idle()` haitwa kwa mtaala kutoa ukurasa wa `Slab` wa tupu na `WakePageHandle` ya Windows kwenye msambazaji.

## Milango ya sifa

- Ujenzi wa chaguo-msingi: huichanisha tu jimbe la kihamisho na `PagedGenSlab`.
- `mock`: inawasha kumbukisho la kinamati `MockIdleSet`, kwa vito cha upya bila kiini kwa majaribio na mifano ya jumla.

## Mpangilio wa faili

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` na vifungo vya kiingizo moja `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` ya ubaiti 8 kwa Linux na macOS, nafasi za hali na zunguko kuu la `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` inayopitiliana `epoll` ya ndani.
- `src/macos.rs`: `MacIdleSet<T>` inayopitiliana `EV_ONESHOT` na mstari wa kundi la kutuma ndani.
- `src/windows.rs`: `WakePage` ya ubaiti 512, `ZeroRecvOwner` ya kizuizili cha kutafulia na `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` chini ya sifa ya `mock`.
- `examples/basic.rs`: mfano kamili inayoweza kufanyika ya kutenga, kusubiri tayari, kusoma kutoka tulivu na kurejesha kurasa.

## Matumizi na kifungo

Mfano kamili inayoweza kufanyika iliyo chini inalingana na `examples/basic.rs`:

```rust
//! Mfano dogo wa kutenga muunganisho wa TCP tulivu kwenye `IdleTcpSet`.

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
