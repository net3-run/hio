[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Общият фундамент на мрежовия стек на hio. Поставя общите за всички трансферни бекендове части в един и същи слой: ин-плейс парсиране на адресни литерали, лениво създаване на пулове от буфери на ядро, конструктор за опции на сокети и линейни сокет-ръкохватки, все още не приети от никакво ядро.

Интерфейсът е проектиран около едноядрен цикъл на събития. `NetCore<D>` държи един драйвер и един пул от буфери; `Unbound<D>` представлява конфигуриран, но нерегистриран сокет; `ToSockAddr` парсира само цифрови адреси, без заявяване на домейни.

## Основни особености

- Парсиране на адреси без алокиране: `to_sock_addr` и `first_sock_addr` на `ToSockAddr` парсират текста ин-плейс в `SocketAddr`, без разясняване на домейни. `SingleAddrIter` съхранява резултата в `Option<SocketAddr>` на стека; `size_hint`, `count` и `ExactSizeIterator::len` се извеждат от това единствено поле. Реализирани са за `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` и `&T`; невалиден текст връща `NetError::InvalidAddr`, празен източник връща `NetError::EmptyAddr`.
- Ленив пул от буфери: `NetBufPool<D>` използва два `OnceCell` – един за пула, управляван от драйвера, и един за локалния arena пул. `NetBufPool::new` и `NetCore::new` създават само празни слотове, без да алокират буфери; `driver_pool` при първо извикване заявява от `NetDriver::buf_pool_new`, при неуспех резултатът не се кешира и следващото извикване се опитва отново; `local_pool` при първо извикване създава пула чрез `BufPool::with_cfg`. `alloc(size)` избира минималния `SizeClass`, който побира `size`; `alloc_class(class)` директно взема посочения размерен клас.
- Хук за събиране на 1 Hz: при създаване на локалния пул, ако вече се намираме в `hio_exec::CoreContext`, той се регистрира като `ReclaimHook` чрез `hio_exec::try_register_reclaim`; секундният tick за събиране на изпълнителя след това извиква `on_reclaim` за освобождаване на свободния arena. `is_reclaim_registered` докладва резултата от регистрацията; когато не се намираме в контекст, пулът остава нерегистриран и може да се създаде преди стартиране на цикъла. `trim_idle_rss(now_ns)` ръчно задейства същия процес на събиране, ако пулът вече съществува; несъздаден пул няма да бъде създаден поради това. При унищожаване на `NetBufPool` хукът се отменя.
- Линейни несвързани ръкохватки: `Unbound<D>` опакова `NetDriver::UnboundSock`, запазва `Domain` и `SockType` и се премества по стойност между потоци. `adopt` консумира ръкохватката и извиква `NetDriver::sock_adopt` в целевото ядро; същият дескриптор така не може да се регистрира два пъти. `SockOpt` е копируем конструктор за `SockCfg`, предлагащ `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` и `with_v6_only`. `NetCore<D>` сподели драйвера и пула чрез два `Rc`; `clone` просто увеличава броя на референциите.
- Ниско съплътно и без поток-синхронизация: crate-ът, освен `thiserror`, разчита само на `hio_trait`, `hio_buf` и `hio_exec` – без зависимости към `hio_sync`, `hio_dns` или протоколен crate. `NetBufPool` използва `PhantomData<*mut ()>`, за да запази `!Send + !Sync`; `NetCore<D>` наследява същото ограничение чрез вътрешния си `Rc<NetBufPool<D>>`. Между потоците се премества само собствеността върху `Unbound<D>`. Състоянието в пула е организирано с `Rc`, `Cell` и `RefCell` – без атомни инструкции и мравки.

## Структура на модулите

- `src/lib.rs`: декларации на модули, crate-ниво документация, глобални lint ограничения и преизвозване от корена на crate.
- `src/error.rs`: провалните варианти на `NetError`, псевдонима `Result<T>` и конверсията към `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` и всички имплементации на адресни източници.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` и `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` и `NetCore<D>`.
- `examples/net_base.rs`: пълна демонстрация на парсиране на адреси, ленив пул от буфери и несвързани сокети.

## Примери за употреба

Следният пълноценен изпълним пример съответства на `examples/net_base.rs`:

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

## Проектиращ контекст

`ToSocketAddrs` от стандартната библиотека предава текста на разясняване на домейни, което може да алокира и да блокира, и свързва числовото парсиране с разясняването на имена в един и същи път. `hio_net` поема само числови адреси: текстът се предава ин-плейс на `SocketAddr::parse`, а домейнните стрингове се оставят на горния слой `hio_dns`. `ToSockAddr` обединява чрез trait текст, `SocketAddr`, tuple-и от адрес и порт, масиви и други източници – протоколният код не е необходимо да разграничава какъв тип е предал извикващият; `SingleAddrIter` позволява и единичен резултат да се върне като итератор, без опаковане или алокиране на `Vec`.

Изборът на пул от буфери зависи от това дали връзката наистина използва управлявано приемане. Програми, които изпращат и получават само през обикновени сокети, не нуждаят драйверен пул; програми, които правят само леко протоколно разясняване, не нуждаят и големи arena блокове. Двата `OnceCell` отлагат създаването до първото ползване; `NetBufPool::new` сам по себе си не генерира heap алокации, а `NetCore::new` алокира единствено един `Rc` за споделенияте ръкохватки; провалият резултат от `driver_pool` не се записва в слота, за да не остане пулът трайно недостъпен поради еднократна грешка. Драйверният пул се алокира от бекенда с фиксиран брой блокове, локалният пул мапира arena по размерни класове – целите са различни, така че единият не задейства другия.

Arena се разширява при пикове на трафика, а след края на пика свободните блокове продължават да заемат мапирани страници. Всяко ядро вече има tick за събиране на изпълнителя – пулът просто се регистрира като `ReclaimHook` и не се нуждае от собствен таймер или фонов поток; гранулярност от една секунда е достатъчна за освобождаване на свободна памет, без да натоварва самото събиране. Събирането е закачено на изпълнителя, а не на пула: определянето на бездействие има единен източник на часовник, пулът не трябва да държи таймер и не трябва да предполага, че е вътре в работащ цикъл.

Сокетният дескриптор може да се регистрира само веднъж; `Unbound` вгражда това ограничение в системата на типовете чрез консумиращ `adopt`: ръкохватката се предава по стойност, а след поемане оригиналната стойност вече не съществува. Състоянието на пула принадлежи на едно ядро; `!Send + !Sync` на `NetBufPool` превръща междупоточково споделяне в компиляционна грешка. Между ядрата се премества само `Unbound`, чийто държан суров дескриптор е `Send`. Така не са нужни атомни броячи или мравки – коректността се гарантира чрез собственост, а не чрез синхронизационни примитиви.
