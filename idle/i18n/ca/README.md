# hio_idle

Capa de supervisió massiva de connexions TCP inactives d'alta densitat de hio, que redueix l'espera inactiva de milers de connexions de llarga durada des d'"una tasca asíncrona per connexió" a una única taula de pàgines i multiplexació massiva del SO.

El camí crític de connexions normals i ocupades amb `TcpStream` no introdueix cap control de funcionalitats ni cap byte extra; només en transferir les connexions silencioses a `IdleTcpSet<D, T>` s'empaqueten per pàgina els socket nadius i les metadades inline opcionals `T`, i es proporcionen camins ràpids de trams curts de `try_recv` / `try_send` / `rearm` sense desaparcament ni assignació de tasques.

## Comparativa de memòria real

S'usa el suite aïllat de procés independent [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (amb `CountingAlloc` per a estadístiques de pila global i mostratge de RSS del SO, amb validació de totes les execucions mitjançant el mateix resum XOR d'eco bidireccional):

Linux x86_64 (`sea` Ubuntu, 20.000 connexions inactives, 8 ports d'escucha):

| Model d'execució | Increment de pila inactiva (KiB) | Punt màxim d'increment de pila (KiB) | Ocupació de pila per connexió (B) | Increment de RSS inactiu (KiB) | Recuperació de pila en tancar-ho tot |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (tasca per connexió + búfer de 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` sense búfer per connexió) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (tasca sense búfer per connexió) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, sense tasca per connexió)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (màquina local, 2.000 connexions inactives, 8 ports d'escucha):

| Model d'execució | Increment de pila inactiva (KiB) | Punt màxim d'increment de pila (KiB) | Ocupació de pila per connexió (B) | Increment de RSS inactiu (KiB) | Recuperació de pila en tancar-ho tot |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

A escala de 20.000 connexions, la pila inactiva d'usuari de `hio-idle` és només 1/305 de la de `tokio-buf` i 1/48 de la de `tokio-readable`; en retrocedir del pic de màxima intensitat a la inactivitat estàtica, es va alliberar més del 98 % de la memòria de pila efímera.

## Disseny central

- Emmagatzematge de ranures compactes: `ParkedUnix<()>` fix de 8 bytes i `ParkedWin<()>` no més de 40 bytes; mitjançant el `[MaybeUninit<T>; 64]` sense discriminant de `PagedGenSlab<T>` i la reutilització $O(1)$ de forats de `hole_li`, després d'un aparcament massiu de connexions no es conserva cap marc de tasca ni búfer de rebuda.
- Linux (`epoll_ctl_mod`): s'usa un descriptor `epoll` integrat amb `EPOLLONESHOT`; `clear_read_ready` només dispara un buidat secundari quan realment es neteja un bit de llest en memòria cau; el camí principal de `io_uring` i `epoll` per a connexions normals no pateix cap canvi ni cap condicional.
- macOS (rearme per transport de `EV_ONESHOT`): el `kqueue` integrat es registra com a activació única; quan es desencadena un esdeveniment, el nucli el retira automàticament; els canvis de `rearm` s'encuaen en lots i es presenten en un únic transport a la següent ronda d'extracció de `kevent64`; en tancar, es tanca el fd directament, evitant la cridada al sistema `EV_DELETE`.
- Windows (`WakePage` alineat a 512 bytes + detecció de vida de zero bytes): aprofita `WSARecv` sense búfer de zero bytes d'IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), sense bloquejar el pool de memòria no paginada; cada 64 ranures comparteixen una `WakePage` alineada a 512 bytes; `RawWaker` segueix un rastreig estricte de punteros per emmascarar els 9 bits de la dreta i arribar directament a la base de la pàgina i verificar la generació, eliminant `Waker` pendent i ABA.
- Camins ràpids inline: `try_recv`, `try_send` i `rearm` executen directament sobre les ranures aparcades rebudes i enviades no bloquejants i rearme in situ; les respostes curtes no activen desaparcament, reextracció ni reregistre.
- Retorn per pàgina: en quedar una pàgina sencera lliure per `close` o `unpark`, es crida `reclaim_idle()` per alliberar de forma síncrona les pàgines `Slab` completament buides i els `WakePageHandle` de Windows a l'assignador.

## Control de funcionalitats

- Compilació per defecte: només es compila per a la plataforma amfitriona actual i el suport de `PagedGenSlab`.
- `mock`: activa el backend de memòria determinista `MockIdleSet` per a proves i exemples multiplataforma sense nucli.

## Disposició de fitxers

- `src/lib.rs`: contractes de `IdleKey`, `IdleEvent`, `IdlePollDriver` i punt d'entrada unificat `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` de 8 bytes compartit entre Linux i macOS, bits d'estat i bucle principal de `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` basat en `epoll` imbricat.
- `src/macos.rs`: `MacIdleSet<T>` basat en `EV_ONESHOT` i cua de transport massiu.
- `src/windows.rs`: `WakePage` alineat a 512 B, guarda de cancel·lació de `ZeroRecvOwner` i `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` sota el control de funcionalitats `mock`.
- `examples/basic.rs`: exemple complet i executable d'aparcament, espera de llest, desaparcament amb lectura i recuperació de pàgines.

## Ús i interfície

L'exemple complet i executable següent correspon a `examples/basic.rs`:

```rust
//! Exemple mínim per aparcar connexions TCP inactives a `IdleTcpSet`.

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
