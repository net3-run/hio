[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio сеттик стектин жалпы негизи. Ал транспорттук аркалардын орток бөлүктөрүн бир деңгээлге койт: даректин жеринде чечмелениши, ядро боюнча ачыктык менен түзүлгөн буфер пулдары, сокет опциялары куруучусу, жана азырынча эч бир ядро тараптан кабыл алынбаган сызыктуу сокет колдоочулары.

Интерфейс бир ядролуу окуя циклине байланыштуу долбоорлонгон. `NetCore<D>` бир драйвер менен бир буфер пулу тутат, `Unbound<D>` жасалган, бирок катталбаган сокетти билдирет, `ToSockAddr` сандык даректерди гана чечмелейт, домен издөөсүн жасабайт.

## Негизги өзгөчөлөр

- Нөл бөлүштүрүү дарек чечмелөө: `ToSockAddr` дин `to_sock_addr` жана `first_sock_addr` текстти жеринде `SocketAddr` түрүнө чечмелейт, домен чечмелөөсүн жасабайт. `SingleAddrIter` жыйынтыкты стактагы `Option<SocketAddr>` де сактайт, `size_hint`, `count` жана `ExactSizeIterator::len` ушул бир талаадан чыгарылат. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` жана `&T` үчүн иштелип чыккан; текст туура эмес болсо `NetError::InvalidAddr` кайтартат, булак бош болсо `NetError::EmptyAddr` кайтартат.
- Ачыктык буфер пулу: `NetBufPool<D>` эки `OnceCell` аркылуу драйвер жетектеген пулду жана жергиликтүү арена пулууну бөлүп сактайт. `NetBufPool::new` жана `NetCore::new` болот бош талааларды гана түзөт, буфер бөлүштүрбөйт; `driver_pool` биринчи чакырышта гана `NetDriver::buf_pool_new` дан суранып берет, ийгиликсиз болгондо кэшкелебейт, кийинки чакырыкта кайра аракет кылат; `local_pool` биринчи чакырышта `BufPool::with_cfg` менен пул түзөт. `alloc(size)` `size` сыйгы келген эң кичине `SizeClass` тандайт, `alloc_class(class)` түз көрсөтүлгөн чоңдук классын алат.
- 1 Гц кайра жыйноо хуугу: жергиликтүү пул түзүлгөндө `hio_exec::CoreContext` кирген болсо, `hio_exec::try_register_reclaim` аркылуу `ReclaimHook` катары катталат, аткаруучунун секундасына бир кайра жыйноо тикагы кийин `on_reclaim` дун чакырып бош арена бошотот. `is_reclaim_registered` каттоо жыйынтыгын билдирет; контекстке кирбегенде пул катталбаган бойдон калат, ийрим циклден мурун пул түзүүгө болот. `trim_idle_rss(now_ns)` пул бар болсо эле ошол эле кайра жыйноо процессин кол менен чакырат, түзүлбөгөн пул ага байланыштуу түзүлбөйт; `NetBufPool` жок болгондо хуугу алынат.
- Сызыктуу байланбаган колдоочу: `Unbound<D>` `NetDriver::UnboundSock` дуп иреттөөт, `Domain` жана `SockType` сактайт, мааниси боюнча сызыктар аркылуу жылдырылат. `adopt` колдоочуну жеп максет ядродо `NetDriver::sock_adopt` дун чакырат, ошондуктан бир эле тасма эки жолу катталбайт. `SockOpt` — `SockCfg` үчүн көчүрмөлөнүүчү куруучу, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` жана `with_v6_only` берет. `NetCore<D>` эки `Rc` менен драйвер жана пулду бөлүштүрөт, `clone` гана каттоо санын көбөйтөт.
- Төмөн байланыштыруу жана сызык синхронизациясы жок: crate `thiserror` дон башкача болгондо `hio_trait`, `hio_buf` жана `hio_exec` тейин гана байланышты, `hio_sync`, `hio_dns` же протокол crate терге байланышпайт. `NetBufPool` `PhantomData<*mut ()>` менен `!Send + !Sync` болуп сакталат, `NetCore<D>` ичиндеги `Rc<NetBufPool<D>>` аркылуу ошол эле чектөөнү улантат; сызыктар аралык `Unbound<D>` нын ээлиги гана жылдырылат. Пул ичиндеги абал `Rc`, `Cell` жана `RefCell` менен уюштурулган, атомдук команда жана жабуу жок.

## Модул түзүлүшү

- `src/lib.rs`: модул аныктоолору, crate деңгээл документациясы, глобалдык lint чектөөлөрү жана crate тамырынан кайра чыгаруу.
- `src/error.rs`: `NetError` дун ийгиликсиз тармактары, `Result<T>` алиаси жана `std::io::Error` ккондо айландыруу.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` жана бардык дарек булак иштелип чыгуулары.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` жана `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` жана `NetCore<D>`.
- `examples/net_base.rs`: дарек чечмелөө, ачыктык буфер пулу жана байланбаган сокеттердин толук демонстрациясы.

## Колдонуу мисалы

Төмөндөгү толук иштөөчү мисал `examples/net_base.rs` га туура келет:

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

## Долбоорлостуу контексти

Стандарт китепкана тин `ToSocketAddrs` текстти домен чечмелөөгө берет, бөлүштүрүшү мүмкүн, блоктошу мүмкүн, жана сандык чечмелөө менен ат чечмелөөнү бир жолго байланыштырат. `hio_net` гана сандык даректерди алат: текст жеринде `SocketAddr::parse` ге өткөрүлөт, домен тизмектери жогорку деңгээлдин `hio_dns` уна калтырылат. `ToSockAddr` trait аркылуу текст, `SocketAddr`, дарек жана порт тууплдары, массивдер сыяктуу булактарды бириктирет, протокол коду чакыруучу кандай бергенин ажыратууга муктаждыгы жок; `SingleAddrIter` жекел жыйынтыкты да итератор түрүндө кайтарууга мүмкүндүк берет, кутулоо же `Vec` бөлүштүрүүсүз.

Буфер пулу тандоо байланыш чындыгында жетектелген кабыл алууну колдонуп жатканына жараша аныкталат. Адептүү сокеттер менен гана иш кылуу программа драйвер пулуна муктаждыгы жок, аз гана протокол чечмелөө кылуу программа чоң аренага да муктаждыгы жок. Эки `OnceCell` түзүүнү биринчи колдонууга чейин кечирет, `NetBufPool::new` өзү жип бөлүштүрбөйт, `NetCore::new` гана бөлүштүрүүчү колдоочу үчүн бир `Rc` бөлүштүрөт; `driver_pool` дун ийгиликсиз жыйынтыгы талаага жазылбайт, бир учурдагы ката пулду түбөлүк жеткиликсиз калтырбоосу үчүн. Драйвер пулу арка тараптан туруктуу блок саны менен бөлүштүрүлөт, жергиликтүү пул чоңдук классы боюнча арена салынат, экиси ар кандай максатта, ошондуктан бири-бирин чакырбайт.

Арена трафик жарылуусунда кеңейет, жарылуу аяктагандан кийин бош блоктор тизимделген беттерди дагы ээлейт. Ар бир ядродо аткаруучунун кайра жыйноо тикагы бар, пул болот `ReclaimHook` катары катталса жетиштүү, өз таймер же аркадагы сызык зарыл эмес; секунданын гранулү бош эсепти кайра жыйноо үчүн жетиштүү, кайра жыйноо өзү жүк болбоосу үчүн. Кайра жыйноо пулга эмес аткаруучуга байланышкан: бош аныктоо бирдиктүү саат булагына ээ, пул өзү таймер тутпайт, өзү иштеп жаткан циклде экенин элестетпейт.

Сокет тасмасы бир гана жолу катталуусу мүмкүн, `Unbound` жеп чакыруу `adopt` менен бул чектөөнү тип системасына жазат: колдоочу мааниси боюнча өткөрүлөт, кабыл алгандан кийин баштапкы маани калбайт. Пул абалы бир ядрого таандык, `NetBufPool` дун `!Send + !Sync` сызыктар аралык бөлүштүрүүнү компиляция катасына айландырат; ядролор аралык `Unbound` гана жылдырылат, анын жөнөкөй колдоочусу `Send`. Атомдук санагычтар же жабуу зарыл эмес, тууралык ээлик менен синхронизация примитивдери менен эмес камсыздалат.
