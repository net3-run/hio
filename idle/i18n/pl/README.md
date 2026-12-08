# hio_idle

Warstwa masowego nasłuchiwania o wysokiej gęstości dla nieaktywnych połączeń TCP w hio, która redukuje oczekiwanie w bezczynności masowej liczby długich połączeń z modelu „jedno zadanie asynchroniczne na połączenie" do pojedynczego zestawu tablic stronicowych i masowego multiplexingu w systemie operacyjnym.

Ścieżka gorąca `TcpStream` dla normalnie aktywnych połączeń nie wprowadza żadnych feature-gate ani dodatkowych bajtów; dopiero po przeniesieniu cichych połączeń do `IdleTcpSet<D, T>` gniazda natywne i opcjonalne metadane inline `T` są pakowane per strona, z obsługą krótkich ramek przez szybkie ścieżki `try_recv` / `try_send` / `rearm` bez rozparkowania i przy zerowej alokacji zadań.

## Pomiar porównawczy zużycia pamięci

Za pomocą izolowanego zestawu procesów [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (z globalną statystyką heapu `CountingAlloc` i próbkowaniem RSS systemu operacyjnego, z weryfikacją identycznych podsumowań XOR dwukierunkowego echa podczas wykonania):

Linux x86_64 (`sea` Ubuntu, 20 000 nieaktywnych połączeń, 8 portów nasłuchujących):

| Model runtime | Przyrost heapu w spoczynku (KiB) | Szczytowy przyrost heapu (KiB) | Zajęcie heapu na połączenie (B) | Przyrost RSS w spoczynku (KiB) | Odzysk heapu po zamknięciu wszystkich |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (zadanie na połączenie + bufor 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (bez bufora, `readable` na połączenie) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (zadanie bez bufora na połączenie) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, bez zadań na połączenie)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (maszyna lokalna, 2000 nieaktywnych połączeń, 8 portów nasłuchujących):

| Model runtime | Przyrost heapu w spoczynku (KiB) | Szczytowy przyrost heapu (KiB) | Zajęcie heapu na połączenie (B) | Przyrost RSS w spoczynku (KiB) | Odzysk heapu po zamknięciu wszystkich |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Przy skali 20 000 połączeń użytkowniczy przyrost heapu w spoczynku dla `hio-idle` wynosi zaledwie 1/305 wartości `tokio-buf` i 1/48 wartości `tokio-readable`; po powrocie ze szczytowego obciążenia do statycznego spoczynku zwolniono ponad 98% przejściowej pamięci heapu.

## Kluczowe elementy projektu

- Kompaktowe przechowywanie slotów: `ParkedUnix<()>` zajmuje stałe 8 bajtów, `ParkedWin<()>` nie przekracza 40 bajtów; dzięki `PagedGenSlab<T>` z bezdyskryminacyjnym `[MaybeUninit<T>; 64]` i ponownym użyciem dołów `hole_li` w $O(1)$, po masowym zaparkowaniu połączeń nie są utrzymywane ramki zadań ani buffery odbioru.
- Linux (`epoll_ctl_mod`): osadzone deskryptory `epoll` w połączeniu z `EPOLLONESHOT`; `clear_read_ready` wywołuje podwójne opróżnienie wyłącznie wtedy, gdy faktycznie usunięto buforowane bity gotowości; główne ścieżki `io_uring` i `epoll` dla normalnych połączeń pozostają bez zmian i bez dodatkowych gałęzi decyzyjnych.
- macOS (ponowna instalacja `EV_ONESHOT` metodą piggyback): osadzone `kqueue` zarejestrowane jako jednorazowe wyzwanie – po wyzwoleniu zdarzenia jądro automatycznie je usuwa; zmiany `rearm` są kolejkowane i składane jednorazowo metodą piggyback podczas kolejnego wywołania `kevent64`; przy `close` gniazdo fd jest zamykane bezpośrednio, pomijając wywołanie systemowe `EV_DELETE`.
- Windows (strona `WakePage` wyśrodkowana do 512 B + sondowanie zero-bajtowe): wykorzystanie niebuforowanego zero-bajtowego `WSARecv` w IOCP (`ZeroRecvArm` / `ZeroRecvOwner`) bez blokowania puli pamięci niestronicowanej; co 64 slotów współdzieli jedną stronę `WakePage` wyśrodkowaną do 512 B, `RawWaker` maskuje dolne 9 bitów wskaźnika, aby bezpośrednio uzyskać bazę strony i zweryfikować generację, eliminując wiszące `Waker` i problem ABA.
- Szybkie ścieżki inline: `try_recv`, `try_send` i `rearm` wykonują nieblokującą komunikację oraz reinstalację in place bezpośrednio na zaparkowanych slotach; krótkie pakiety odpowiedzi nie wywołują rozparkowania, ponownego pobierania ani ponownej rejestracji.
- Zwrot na poziomie strony: po `close` lub `unpark` puste stronie wywołuje się `reclaim_idle()`, która synchronicznie zwraca całkowicie puste strony `Slab` oraz `WakePageHandle` w Windowsie do alokatora.

## Bramkowanie cech

- Domyślny build: kompilacja wyłącznie dla bieżącej platformy hosta oraz wsparcia `PagedGenSlab`.
- `mock`: włącza deterministyczny backend pamięci `MockIdleSet` do testów międzyplatformowych bez jądra i do przykładów.

## Układ plików

- `src/lib.rs`: kontrakty `IdleKey`, `IdleEvent`, `IdlePollDriver` oraz jednolity punkt wejścia `IdleTcpSet<D, T>`.
- `src/unix.rs`: współdzielony przez Linux i macOS 8-bajtowy `ParkedUnix<T>`, bity stanu i główna pętla `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` oparty na osadzonym `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` oparty na `EV_ONESHOT` i kolejkowym mechanizmie piggyback.
- `src/windows.rs`: strona `WakePage` wyśrodkowana do 512 B, strażnik odwołania `ZeroRecvOwner` i `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` pod cechą `mock`.
- `examples/basic.rs`: kompletny, działający przykład parkowania, oczekiwania na gotowość, odczytu po rozparkowaniu i zwrotu stron.

## Użycie i interfejs

Poniższy kompletny, działający przykład odpowiada `examples/basic.rs`:

```rust
//! Minimalny przykład zaparkowania nieaktywnych połączeń TCP w `IdleTcpSet`.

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
