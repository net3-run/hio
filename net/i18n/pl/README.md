[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Publiczny fundament stosu sieciowego hio. Umieszcza on wspólne dla wszystkich backendów transportowych elementy w jednej warstwie: in-place parsowanie dosłownie adresów, leniwie tworzone per-rdzeń pula buforów, builder opcji gniazd oraz liniowe deskryptory gniazd nie przejęte jeszcze przez żaden rdzeń.

Interfejs zaprojektowany jest wokół pętli zdarzeń pojedynczego rdzenia. `NetCore<D>` trzyma jeden sterownik i jedną pulę buforów; `Unbound<D>` oznacza skonfigurowane, ale niezarejestrowane gniazdo; `ToSockAddr` parsuje wyłącznie adresy numeryczne i nie wykonuje zapytań DNS.

## Główne cechy

- Parsowanie adresów bez alokacji: `to_sock_addr` i `first_sock_addr` z `ToSockAddr` parsują tekst in-place do `SocketAddr` bez rozwiązywania nazw domen. `SingleAddrIter` przechowuje wynik w przydzielonej na stosie wartości `Option<SocketAddr>`; `size_hint`, `count` oraz `ExactSizeIterator::len` są wywodzone z tego jednego pola. Zaimplementowano dla: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` oraz `&T`; nieprawidłowy tekst zwraca `NetError::InvalidAddr`, puste źródło zwraca `NetError::EmptyAddr`.
- Leniwa pula buforów: `NetBufPool<D>` używa dwóch `OnceCell` – oddzielnie dla puli zarządzanej przez sterownik i lokalnej puli arena. `NetBufPool::new` oraz `NetCore::new` tworzą jedynie puste sloty, nie alokując buforów; `driver_pool` prosi `NetDriver::buf_pool_new` dopiero przy pierwszym wywołaniu – porażka nie jest buforowana, a następne wywołanie ponawia próbę; `local_pool` tworzy pulę przez `BufPool::with_cfg` dopiero przy pierwszym wywołaniu. `alloc(size)` wybiera najmniejszy `SizeClass` pomieszczający `size`; `alloc_class(class)` pobiera bezpośrednio podaną klasę rozmiaru.
- Hook odzysku z częstotliwością 1 Hz: jeśli lokalna pula jest tworzona wewnątrz `hio_exec::CoreContext`, rejestruje się jako `ReclaimHook` przez `hio_exec::try_register_reclaim`; co sekunda tick odzyskiwania wykonawcy wywołuje `on_reclaim`, uwalniając niezajęte areny. `is_reclaim_registered` zgłasza wynik rejestracji; poza kontekstem pula pozostaje niezarejestrowana i można ją utworzyć przed startem pętli zdarzeń. `trim_idle_rss(now_ns)` ręcznie wywołuje ten sam proces odzysku, gdy pula już istnieje; pula, która nie została utworzona, nie zostanie utworzona w wyniku tej operacji. Hook jest odrejestrowany przy destrukcji `NetBufPool`.
- Liniowe niezarejestrowane deskryptory: `Unbound<D>` encapsuluje `NetDriver::UnboundSock`, przechowuje `Domain` i `SockType` oraz jest przenoszone między wątkami by value. `adopt` konsumuje deskryptor i wywołuje `NetDriver::sock_adopt` na docelowym rdzeniu, dzięki czemu ten sam deskryptor nie może zostać zarejestrowany dwukrotnie. `SockOpt` jest kopiowalnym builderem dla `SockCfg`, oferującym `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` oraz `with_v6_only`. `NetCore<D>` udostępnia sterownik i pulę przez dwa `Rc`; `clone` jedynie zwiększa licznik odniesień.
- Niska spiętrzenie i brak synchronizacji wątków: poza `thiserror` crate zależy wyłącznie od `hio_trait`, `hio_buf` i `hio_exec`; nie zależy od `hio_sync`, `hio_dns` ani żadnych crate'ów protokółowych. `NetBufPool` stosuje `PhantomData<*mut ()>`, aby wymusić `!Send + !Sync`; `NetCore<D>` dziedziczy to samo ograniczenie przez wewnętrzne `Rc<NetBufPool<D>>`. Między wątkami przenoszona jest wyłącznie własność `Unbound<D>`. Stan wewnętrzny puli organizują `Rc`, `Cell` i `RefCell` – brak poleceń atomowych i blokad.

## Struktura modułów

- `src/lib.rs`: deklaracje modułów, dokumentacja poziomu crate, globalne ograniczenia lint oraz ponowne eksporty na korzeniu crate.
- `src/error.rs`: warianty porażki `NetError`, alias `Result<T>` oraz konwersja do `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` oraz wszystkie implementacje źródeł adresów.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` oraz `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` oraz `NetCore<D>`.
- `examples/net_base.rs`: kompletna demonstracja parsowania adresów, leniwych pul buforów i niezarejestrowanych gniazd.

## Przykład użycia

Następujący w pełni uruchamialny przykład odpowiada `examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Kontekst projektowy

`ToSocketAddrs` ze standardowej biblioteki przekazuje tekst do rozwiązywania nazw domen, co może wymagać alokacji i blokowania oraz wiąże parsowanie numeryczne z rozwiązywaniem nazw w jednej ścieżce. `hio_net` obsługuje wyłącznie adresy numeryczne: tekst jest parsowany in-place przez `SocketAddr::parse`, a ciągi znaków z nazwami domen zostają przekazane do wyższej warstwy `hio_dns`. `ToSockAddr` unifikuje za pomocą traitu teksty, `SocketAddr`, krotki adres-port, tablice i inne źródła, dzięki czemu kod protokołowy nie musi rozróżniać formy podanej przez wywołującego; `SingleAddrIter` pozwala zwrócić pojedynczy wynik jako iterator bez boxowania ani alokacji `Vec`.

Wybór puli buforów zależy od tego, czy połączenie faktycznie korzysta z zarządzanego odbierania. Programy pracujące wyłącznie na zwykłych gniazdach nie potrzebują puli sterownika; programy wykonujące tylko niewielkie ilości parsowania protokołu nie potrzebują dużych aren. Dwa `OnceCell` zwlekają z tworzeniem do pierwszego wypożyczenia; samo `NetBufPool::new` nie generuje alokacji na stercie, a `NetCore::new` alokuje jedynie jedno `Rc` dla wspólnego deskryptora. Porażka `driver_pool` nie jest zapisywana do slotu, co zapobiega trwałemu zablokowaniu puli przez jednorazowy błąd przejściowy. Pula sterownika jest alokowana przez backend w stałej liczbie bloków, a pula lokalna mapuje areny według klas rozmiaru – obie służą innym celom, więc nie wyzwalają się wzajemnie.

Areny rosną w trakcie piku ruchu; po zakończeniu piku wolne bloki nadal zajmują zmappowane strony. Każdy rdzeń ma już tick odzyskiwania wykonawcy, więc pula musi jedynie zarejestrować się jako `ReclaimHook` – nie potrzebuje własnego timera ani wątku w tle. Rozdzielczość sekundy jest wystarczająca, by odzyskać wolną pamięć, nie czyniąc samego odzyskiwania obciążeniem. Odzyskowanie jest przypięte do wykonawcy, nie do puli: determinowanie stanu wolnego ma znormalizowane źródło zegara, a sama pula nie musi przechowywać timera ani zakładać, że znajduje się wewnątrz działającej pętli.

Deskryptor gniazda może zostać zarejestrowany tylko raz. `Unbound` zakoduje to ograniczenie w systemie typów przez konsumentowy `adopt`: deskryptor jest przekazywany by value, a po przejęciu oryginał przestaje istnieć. Stan puli należy do pojedynczego rdzenia; `!Send + !Sync` na `NetBufPool` czyni współdzielenie między wątkami błędem kompilacji. Między rdzeniami przenoszony jest wyłącznie `Unbound`, a jego podstawowy deskryptor jest `Send`. Dzięki temu nie są potrzebne atomowe liczniki ani blokada – poprawność gwarantuje własność, a nie prymitywy synchronizacji.
