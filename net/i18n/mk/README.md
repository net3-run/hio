[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Заедничка основа на мрежниот стек на hio. Ги поставува деловите заеднички за сите транспортни бекендови на иста слој: in-place парсење на адресни литерали, лебно креирани пулови на буфер по јадро, конструктор за опции на сокет и линеарни сокет-раки што сè уште не се преземани од ниту едно јадро.

Интерфејсот е дизајниран околу единечен јадарен циклус на настани. `NetCore<D>` држи еден погон и еден пул на буфер, `Unbound<D>` претставува конфигуриран но не регистриран сокет, а `ToSockAddr` ги парсира само нумерички адреси, без домен-претрага.

## Клучни карактеристики

- Нула-алокација парсење на адреси: `to_sock_addr` и `first_sock_addr` на `ToSockAddr` го парсираат текстот in-place во `SocketAddr`, без домен-решавање. `SingleAddrIter` го чува резултатот во `Option<SocketAddr>` на stack, а `size_hint`, `count` и `ExactSizeIterator::len` се изведуваат од овој еден пол. Реализирани за `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` и `&T`; невалиден текст враќа `NetError::InvalidAddr`, празен извор враќа `NetError::EmptyAddr`.
- Лебен пул на буфер: `NetBufPool<D>` користи два `OnceCell` за погонски пул и локален arena пул. `NetBufPool::new` и `NetCore::new` само создаваат празни слотови, без алокација на буфери; `driver_pool` при прв повик бара од `NetDriver::buf_pool_new`, неуспехот не се кешира, следниот повик повторно пробува; `local_pool` при прв повик креира пул со `BufPool::with_cfg`. `alloc(size)` го бира минималниот `SizeClass` што ќе го смести `size`, `alloc_class(class)` директно зема наведен клас на големина.
- 1 Hz хук за поврат: локалниот пул, при креирање ако веќе е во `hio_exec::CoreContext`, се регистрира преку `hio_exec::try_register_reclaim` како `ReclaimHook`, и секундниот tick за поврат на извршувачот повикува `on_reclaim` за ослободување на слободен arena. `is_reclaim_registered` ги јавува резултатите од регистрација; кога нема контекст, пулот останува нерегистриран, може да се креира пул пред стартот на циклусот. `trim_idle_rss(now_ns)` рачно го активира истот процес на поврат кога пулот веќе постои; некреиран пул не се создава од тоа; `NetBufPool` го одјавува хукот при деструкција.
- Линеарни незавршени рачи: `Unbound<D>` заобичолува `NetDriver::UnboundSock`, чува `Domain` и `SockType`, се движи по вредност меѓу нитки. `adopt` ја конзумира раката и повикува `NetDriver::sock_adopt` на целното јадро, истиот дескриптор не може да се регистрира двојно. `SockOpt` е копирлив конструктор на `SockCfg`, нуди `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` и `with_v6_only`. `NetCore<D>` користи два `Rc` за споделување на погон и пул, `clone` само го зголемува бројачот на референци.
- Ниска споеност и без нитковна синхронизација: крејтот освен `thiserror` зависи само од `hio_trait`, `hio_buf` и `hio_exec`, не зависи од `hio_sync`, `hio_dns` ниту крејт на протоколи. `NetBufPool` користи `PhantomData<*mut ()>` за да го задржи `!Send + !Sync`, `NetCore<D>` ги наследува истите ограничувања преку вградениот `Rc<NetBufPool<D>>`; меѓу нитки се движи само сопственоста на `Unbound<D>`. Состојбата во пулот е организирана со `Rc`, `Cell` и `RefCell`, без атомски инструкции и заклучоци.

## Структура на модулите

- `src/lib.rs`: декларации на модули, crate-документација, глобални lint ограничувања и crate-корен преизворни.
- `src/error.rs`: гранки на `NetError`, `Result<T>` алис и конверзија кон `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` и сите имплементации на адресни извори.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` и `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` и `NetCore<D>`.
- `examples/net_base.rs`: целосна демонстрација на парсење на адреси, лебен пул на буфер и незавршени сокети.

## Примери за употреба

Поднесениот целосно изврлив пример одговара на `examples/net_base.rs`:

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

## Дизајнерска позадина

Стандардната библиотека `ToSocketAddrs` го предава текстот на домен-решавање, може да алокира, може да блокира, и врзува нумеричко парсење со име-решавање на иста патека. `hio_net` презема само нумерички адреси: текстот in-place се предава на `SocketAddr::parse`, домен-стрингови се оставаат на горниот слој `hio_dns`. `ToSockAddr` со trait ги унифицира текстот, `SocketAddr`, тупли од адреса и порт и низи; кодот на протоколот не треба да ги разликува изворите. `SingleAddrIter` овозможува единечен резултат да се врати во форма на итератор, без пакување или алокација на `Vec`.

Изборот на пул на буфер зависи од тоа дали поврзката навистина користи управувани приеми. Програма што само испраќа/прима на обични сокети не треба погонски пул, програма што врши малку протокол-парсење не треба големи arena. Два `OnceCell` го одлагаат креирањето до прв позајмички, `NetBufPool::new` сам не произведува heap-алокација, `NetCore::new` само алокира еден `Rc` за споделен рака; неуспехот на `driver_pool` не се пишува во слотот, за привремена грешка да не го направи пулот трајно недостапен. Погонскиот пул се алокира со фиксен број на блокови, локалниот пул ги мапира големински класови кон arena, двата имаат различна намена, затоа едниот не го активира другиот.

Arena се проширува при пикови на сообракај, по пикот слободните блокови сè уште заземаат мапирани страни. Секоја јадро веќе има tick за поврат на извршувачот, пулот само треба да се регистрира како `ReclaimHook`, без сопствена временска мерка или позадинска нитка; секундна грануларност е доволна за поврат на слободна меморија, без самиот поврат да стане товар. Повратот е закачен на извршувачот наместо на пулот: детекцијата на слободност има единствено извор на временска мерка, пулот сам не држи временска мерка и не претпоставува дека е во тековен циклус.

Сокет-дескриптор може да се регистрира само еднаш, `Unbound` со консумптивен `adopt` ја вградува оваа ограничување во системот на типови: раката се предава по вредност, по преземањето оригиналната вредност не постои. Состојбата на пулот припаѓа на едно јадро, `!Send + !Sync` на `NetBufPool` го прави споделувањето меѓу нитки компиљациона грешка; меѓу јадра се движи само `Unbound`, чиј оригинален дескриптор е `Send`. Така нема потреба од атомски броеачи или заклучоци, точност се гарантира со сопственост наместо синхронизација.
