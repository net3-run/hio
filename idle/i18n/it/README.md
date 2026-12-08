# hio_idle

La camada di ascolto batch per connessioni TCP inattive ad alta densità di hio, che riduce l'attesa inattiva di un volume enorme di connessioni long-running da "un task asincrono per connessione" a una singola tabella paginata e al multiplexing batch a livello OS.

Il percorso caldo di `TcpStream` per le connessioni normali affollate non introduce alcun feature gate né byte aggiuntivi; solo dopo aver spostato una connessione silenziosa in `IdleTcpSet<D, T>` si confeziona per pagina lo storage dei socket nativi e dei metadati inline opzionali `T`, supportando i fast path per frame brevi di `try_recv` / `try_send` / `rearm` senza unpark e senza alcuna assegnazione di task.

## Confronto misurato della memoria

Sulla suite di processi isolati [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (con statistiche globali dell'heap `CountingAlloc` e campionamento RSS del SO; tutte le runtime verificano lo stesso abstracto XOR di echo bidirezionale):

Linux x86_64 (`sea` Ubuntu, 20.000 connessioni inattive, 8 porte di ascolto):

| Modello di runtime | Aumento heap inattivo (KiB) | Aumento heap di picco (KiB) | Occupazione heap per connessione (B) | Aumento RSS inattivo (KiB) | Liberação heap a tutto chiuso |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (task per connessione + buffer 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (per connessione `readable` senza buffer) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (task per connessione senza buffer) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, nessun task per connessione)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (locale, 2.000 connessioni inattive, 8 porte di ascolto):

| Modello di runtime | Aumento heap inattivo (KiB) | Aumento heap di picco (KiB) | Occupazione heap per connessione (B) | Aumento RSS inattivo (KiB) | Liberação heap a tutto chiuso |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

A scala di 20.000 connessioni, l'heap utente inattivo di `hio-idle` è solo 1/305 di `tokio-buf` e 1/48 di `tokio-readable`; una volta rientrato il picco allo stato inattivo statico, oltre il 98% della memoria heap transitoria è stato rilasciato.

## Progettazione di base

- Storage a slot compatto: `ParkedUnix<()>` fisso a 8 byte, `ParkedWin<()>` entro 40 byte; grazie a `PagedGenSlab<T>` senza discriminant, con `[MaybeUninit<T>; 64]` e riuso $O(1)$ delle buche tramite `hole_li`, dopo il parcheggio batch delle connessioni non si conservano né frame di task né buffer di ricezione.
- Linux (`epoll_ctl_mod`): si usano descrittori `epoll` annidati con `EPOLLONESHOT`; `clear_read_ready` innesca un secondo drain solo se ha effettivamente azzerato bit di ready cached; i percorsi principali di `io_uring` ed `epoll` per le connessioni normali restano invariati, zero modifiche, zero branch.
- macOS (riarmamento piggyback con `EV_ONESHOT`): la registrazione `kqueue` annidata è in trigger-once; l'evento, una volta scattato, viene rimosso automaticamente dal kernel; le modifiche `rearm` sono accodate in batch e spediti in un colpo solo alla successiva chiamata `kevent64`; alla `close` si chiude direttamente il fd, evitando la system call `EV_DELETE`.
- Windows (`WakePage` allineata a 512 byte + probe a zero byte): si sfrutta `WSARecv` zero-byte senza buffer su IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), senza lockare la memoria non paginata; ogni 64 slot condividono una `WakePage` allineata a 512 byte; `RawWaker` usa tracciamento puntatore rigoroso per mascherare i 9 bit meno significativi e raggiungere la base di pagina, verificando la generazione, per eliminare Waker dangling e problema ABA.
- Fast path inline: `try_recv`, `try_send`, `rearm` eseguono ricezione e invio non bloccanti e riarmamento in-place direttamente sul slot parcheggiato; le risposte brevi non innescano unpark, riesplorazione né reregistrazione.
- Rilascio a livello di pagina: `close` o `unpark`, una volta vuotata l'intera pagina, chiamano `reclaim_idle()` per liberare in modo sincrono le pagine `Slab` vuote e i `WakePageHandle` di Windows all'allocator.

## Feature gate

- Build predefinita: compila solo la piattaforma host corrente e il supporto `PagedGenSlab`.
- `mock`: abilita il backend di memoria deterministico `MockIdleSet`, per test cross-platform senza kernel ed esempi.

## Layout dei file

- `src/lib.rs`: contratto `IdleKey`, `IdleEvent`, `IdlePollDriver` e punto di ingresso unificato `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` di 8 byte condiviso tra Linux e macOS, bit di stato e ciclo principale di `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` basato su `epoll` annidato.
- `src/macos.rs`: `MacIdleSet<T>` basato su `EV_ONESHOT` e coda batch di piggyback.
- `src/windows.rs`: `WakePage` allineata a 512B, guardia di cancellazione `ZeroRecvOwner` e `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` sotto il feature `mock`.
- `examples/basic.rs`: esempio completo ed eseguibile: parcheggio, attesa ready, unpark per lettura e recycling di pagina.

## Uso e interfaccia

Il seguente esempio completo ed eseguibile corrisponde a `examples/basic.rs`:

```rust
//! Esempio minimo per parcheggiare connessioni TCP inattive in `IdleTcpSet`.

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
