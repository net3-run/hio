# hio_idle

Stratul de supraveghere în lot a conexiunilor TCP idle cu densitate ridicată din hio, care converg așteptarea în stare de idle a unui număr masiv de conexiuni pe termen lung de la „o sarcină asincronă per conexiune" la un singur set de tabele paginate și multiplexare în lot la nivel de OS.

Calea fierbinte a `TcpStream` pentru conexiunile ocupate normal nu introduce niciun gating pe funcții sau byte suplimentar; abia după mutarea conexiunilor tăcute în `IdleTcpSet<D, T>`, socketele native și metadatele opționale inline `T` sunt stocate impactate pe pagini, cu suport pentru calea rapidă a cadrurilor scurte `try_recv` / `try_send` / `rearm` fără deparchare și cu alocare zero de sarcini.

## Comparație a măsurătorilor de memorie

Se utilizează suita de procese izolate independent [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (inclusiv statistici globale de stivă `CountingAlloc` și eșantionare RSS de OS, toate rulările validând rezumatul XOR identic al ecoului bidirecțional):

Linux x86_64 (`sea` Ubuntu, 20 000 de conexiuni idle, 8 porturi de ascultare):

| Model de runtime | Increment heap idle (KiB) | Increment heap vârf (KiB) | Ocupare heap per conexiune (B) | Increment RSS idle (KiB) | Recuperare heap la închidere totală |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (sarcină per conexiune + 4 KiB buffer) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` fără buffer per conexiune) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (sarcină fără buffer per conexiune) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, fără sarcină per conexiune)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (local, 2 000 de conexiuni idle, 8 porturi de ascultare):

| Model de runtime | Increment heap idle (KiB) | Increment heap vârf (KiB) | Ocupare heap per conexiune (B) | Increment RSS idle (KiB) | Recuperare heap la închidere totală |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

La scară de 20 000 de conexiuni, heap-ul idle în spațiul de utilizator pentru `hio-idle` este de 1/305 din `tokio-buf` și de 1/48 din `tokio-readable`; după revenirea vârfurilor la idle static, s-au eliberat peste 98% din memoria heap tranzitorie.

## Design central

- Stocare compactă a sloturilor: `ParkedUnix<()>` are 8 byte fix, `ParkedWin<()>` nu depășește 40 byte; bazat pe `[MaybeUninit<T>; 64]` fără discriminant din `PagedGenSlab<T>` și pe reutilizarea $O(1)$ a golurilor din `hole_li`, după parcare în lot a conexiunilor nu se păstrează cadre de sarcină sau buffere de primire.
- Linux (`epoll_ctl_mod`): folosește un descriptor `epoll` încorporat împreună cu `EPOLLONESHOT`; `clear_read_ready` declanșează o a doua golire numai când bitul de gata-lectare din cache este efectiv șters; calea principală `io_uring` și `epoll` pentru conexiuni normale are zero modificări și zero verificări.
- macOS (`EV_ONESHOT` reîncărcare în coada de așteptare): înregistrarea încorporată a `kqueue` este de o singură declanșare; la declanșarea evenimentului, nucleul îl elimină automat; modificările `rearm` sunt grupate într-un lot și trimise o singură dată la următoarea extragere `kevent64`; la `close`, descriptorul de fișier este închis direct, evitând apelul de sistem `EV_DELETE`.
- Windows (aliniere `WakePage` la 512 byte + sondați zero byte): utilizează `WSARecv` zero byte fără buffer pe IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), fără blocarea pool-ului de memorie nepaginată; fiecare 64 de sloturi împart o pagină `WakePage` aliniată la 512 byte; `RawWaker` folosește trasare strictă a pointerului, maschează cei 9 biți inferiori pentru a ajunge direct la adresa de bază a paginii și verifică generația, eliminând `Waker` suspendat și problemele ABA.
- Calea rapidă inline: `try_recv`, `try_send`, `rearm` execută primire/trimitere neblocantă și reîncărcare in-place direct pe slotul parcat; răspunsurile la cereri scurte nu declanșează deparchare, re-eșantionare sau reînregistrare.
- Restituire la nivel de pagină: după ce `close` sau `unpark` golește întreaga pagină, se invocă `reclaim_idle()` pentru a elibera sincron paginile `Slab` complet goale și `WakePageHandle` Windows înapoi la alocator.

## Gating pe funcții

- Build implicit: compilează doar platforma gazdă curentă și suportul `PagedGenSlab`.
- `mock`: activează backend-ul de memorie deterministic `MockIdleSet`, pentru teste și exemple fără nucleu, cross-platform.

## Structura fișierelor

- `src/lib.rs`: contractele `IdleKey`, `IdleEvent`, `IdlePollDriver` și intrarea unificată `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` de 8 byte partajat de Linux și macOS, biți de stare și bucla principală `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` bazat pe `epoll` imbricat.
- `src/macos.rs`: `MacIdleSet<T>` bazat pe `EV_ONESHOT` și coadă de lot pentru reîncărcare.
- `src/windows.rs`: `WakePage` aliniat la 512B, gardă de anulare `ZeroRecvOwner` și `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` sub funcția `mock`.
- `examples/basic.rs`: exemplu complet executabil cu parcare, așteptare gata-lectare, deparchare cu citire și recuperare a paginilor.

## Utilizare și interfață

Următorul exemplu complet executabil corespunde cu `examples/basic.rs`:

```rust
//! Exemplu minim pentru parcare a conexiunilor TCP idle în `IdleTcpSet`.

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
