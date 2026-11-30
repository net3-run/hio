[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Общий фундамент сетевой стек hio. Он объединяет общие для всех транспортных бэкендов компоненты на одном уровне: локальное разложение литералов адресов, ленивое поядерное создание пулов буферов, построитель опций сокетов и линейные дескрипторы сокетов, ещё не перехваченные ни одним ядром.

Интерфейс спроектирован вокруг однопоточного цикла событий. `NetCore<D>` хранит драйвер и пул буферов, `Unbound<D>` описывает настроенный, но не зарегистрированный сокет, `ToSockAddr` разбирает только числовые адреса без доменных запросов.

## Ключевые особенности

- Разбор адресов без аллокаций: `to_sock_addr` и `first_sock_addr` в `ToSockAddr` разбивают текст локально в `SocketAddr`, без разбора доменных имён. `SingleAddrIter` хранит результат в стековом `Option<SocketAddr>`, `size_hint`, `count` и `ExactSizeIterator::len` вычисляются из этого единственного поля. Реализованы для `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` и `&T`; некорректный текст возвращает `NetError::InvalidAddr`, пустой источник — `NetError::EmptyAddr`.
- Ленивые пулы буферов: `NetBufPool<D>` использует два `OnceCell` для хранения управляемого драйвером пула и локального arena-пула соответственно. `NetBufPool::new` и `NetCore::new` лишь создают пустые слоты, не выделяя буферы; `driver_pool` обращается к `NetDriver::buf_pool_new` только при первом вызове, при неудаче результат не кэшируется, следующий вызов повторяет попытку; `local_pool` создаёт пул через `BufPool::with_cfg` только при первом вызове. `alloc(size)` выбирает минимальный `SizeClass`, вмещающий `size`, `alloc_class(class)` извлекает указанный размерный класс напрямую.
- Хук освобождения 1 Hz: если локальный пул создаётся внутри `hio_exec::CoreContext`, он регистрируется как `ReclaimHook` через `hio_exec::try_register_reclaim`, и ежесекундный тик освобождения исполнителя затем вызывает `on_reclaim` для высвобождения свободных arena. `is_reclaim_registered` сообщает результат регистрации; вне контекста пул остаётся незарегистрированным, что позволяет создать пул до запуска цикла. `trim_idle_rss(now_ns)` вручную запускает тот же процесс освобождения, если пул уже существует; несозданный пул не будет создан при этом; деструкция `NetBufPool` отменяет регистрацию хука.
- Линейный несвязанный дескриптор: `Unbound<D>` инкапсулирует `NetDriver::UnboundSock`, хранит `Domain` и `SockType`, передаётся по значению между потоками. `adopt` потребляет дескриптор и вызывает `NetDriver::sock_adopt` на целевом ядре, благодаря чему один и тот же дескриптор нельзя зарегистрировать дважды. `SockOpt` — копируемый билдер для `SockCfg`, предоставляющий `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` и `with_v6_only`. `NetCore<D>` использует два `Rc` для общего доступа к драйверу и пулу, `clone` лишь увеличивает счётчик ссылок.
- Низкая связность и отсутствие синхронизации потоков: crate кроме `thiserror` зависит лишь от `hio_trait`, `hio_buf` и `hio_exec`, не используя `hio_sync`, `hio_dns` или crate'ы протоколов. `NetBufPool` поддерживает `!Send + !Sync` через `PhantomData<*mut ()>`, `NetCore<D>` наследует тот же ограничитель через внутренний `Rc<NetBufPool<D>>`; между потоками перемещается лишь владение `Unbound<D>`. Состояние пула организовано через `Rc`, `Cell` и `RefCell` без атомарных инструкций и блокировок.

## Структура модулей

- `src/lib.rs`: объявления модулей, crate-уровневая документация, глобальные ограничения lint и повторный экспорт из корня crate.
- `src/error.rs`: ветки ошибок `NetError`, алиас `Result<T>` и преобразование в `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` и все реализации источников адресов.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` и `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` и `NetCore<D>`.
- `examples/net_base.rs`: полный пример разбора адресов, ленивых пулов буферов и несвязанных сокетов.

## Примеры использования

Ниже приведён полный пример, соответствующий `examples/net_base.rs`:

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

## Контекст проектирования

Стандартный `ToSocketAddrs` передаёт текст на разбор доменных имён, что может приводить к аллокациям и блокировке, и связывает численное и именованное разложение в одном пути. `hio_net` обрабатывает только числовые адреса: текст передаётся локально в `SocketAddr::parse`, а строки доменных имён остаются на уровне `hio_dns` выше. `ToSockAddr` через trait унифицирует источники — текст, `SocketAddr`, кортежи адрес и порт, массивы и т. д., — так что коду протоколов не нужно различать тип переданного значения; `SingleAddrIter` позволяет вернуть одиночный результат в виде итератора без boxing или аллокации `Vec`.

Выбор пулов буферов зависит от того, действительно ли соединение использует управляемый приём. Программа, работающая только с обычными сокетами, не нуждается в драйверовом пуле; программа с незначительным разбором протоколов не требует крупных arena. Два `OnceCell` откладывают создание до первого использования: `NetBufPool::new` не порождает аллокаций в куче, `NetCore::new` выделяет лишь один `Rc` для общего дескриптора; неудачный результат `driver_pool` не записывается в слот, чтобы единичная ошибка не делала пул постоянно недоступным. Драйверовый пул выделяется бэкендом фиксированным числом блоков, локальный пул маппит arena по размерным классам; их назначения различны, поэтому они не активируют друг друга.

Arena расширяется при всплесках трафика, но после их завершения свободные блоки продолжают занимать отображённые страницы. У каждого ядра уже есть тик освобождения исполнителя, поэтому пулу достаточно зарегистрироваться как `ReclaimHook` — без собственного таймера или фонового потока; секундное разрешение достаточно для освобождения свободной памяти и не превращает сам процесс освобождения в нагрузку. Освобожение привязано к исполнителю, а не к пулу: определение простоя имеет единый источник часов, пул не обязан хранить таймер и не должен предполагать, что находится внутри работающего цикла.

Дескриптор сокета можно зарегистрировать только один раз: `Unbound` через потребляющий `adopt` встраивает это ограничение в систему типов — дескриптор передаётся по значению, после принятия оригинал перестаёт существовать. Состояние пула принадлежит одному ядру: `!Send + !Sync` у `NetBufPool` превращает межпоточное разделение в ошибку компиляции; между ядрами перемещается только `Unbound`, чей исходный дескриптор является `Send`. Это устраняет необходимость в атомарных счётчиках или блокировках — корректность гарантируется владением, а не примитивами синхронизации.
