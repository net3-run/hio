[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Спільний фундамент мережевого стеку hio. Він збирає частини, спільні для всіх транспортних бекендів, в один шар: безпосереднє розпізнавання адресних літералів, пули буферів, що створюються ліниво на ядро, конструктор параметрів сокетів та лінійні дескриптори сокетів, які ще не успадковано жодним ядром.

Інтерфейси спроєктовано навколо подієвого циклу одного ядра. `NetCore<D>` утримує один драйвер і один пул буферів, `Unbound<D>` позначає налаштований, але ще не зареєстрований сокет, `ToSockAddr` розпізнає лише числові адреси, без запиту доменних імен.

## Основні особливості

- Безалокативне розпізнавання адрес: методи `to_sock_addr` та `first_sock_addr` інтерфейсу `ToSockAddr` розпізнають текст безпосередньо в `SocketAddr`, без доменного розв'язування. `SingleAddrIter` зберігає результат у стековому полі `Option<SocketAddr>`; `size_hint`, `count` та `ExactSizeIterator::len` виводяться саме з цього поля. Реалізовано для `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` та `&T`; некоректний текст повертає `NetError::InvalidAddr`, порожнє джерело — `NetError::EmptyAddr`.
- Лінивий пул буферів: `NetBufPool<D>` використовує два `OnceCell` — для пулу під керуванням драйвера та для локального arena-пулу. `NetBufPool::new` та `NetCore::new` лише ініціалізують порожні слоти, не виділяючи буферів; `driver_pool` звертається до `NetDriver::buf_pool_new` лише за першим викликом, за відмовою не кешує — наступний виклик повторює спробу; `local_pool` створює пул через `BufPool::with_cfg` також лише за першим викликом. `alloc(size)` обирає найменший `SizeClass`, що вміщує `size`, а `alloc_class(class)` безпосередньо повертає вказаний клас розміру.
- Гачок збирання 1 Гц: якщо локальний пул створюється всередині `hio_exec::CoreContext`, він реєструється як `ReclaimHook` через `hio_exec::try_register_reclaim`; подальший щосекундний tick збирання виконавця викликає `on_reclaim`, вивільняючи вільні arena-блоки. `is_reclaim_registered` повідомляє результат реєстрації; якщо контексту немає, пул залишається незареєстрованим, і його можна створити до запуску циклу. `trim_idle_rss(now_ns)` вручну ініціює той самий процес збирання, якщо пул уже існує; нестворений пул не виникне від цього виклику; при знищенні `NetBufPool` гачок скасовується.
- Лінійний незареєстрований дескриптор: `Unbound<D>` інкапсулює `NetDriver::UnboundSock`, зберігаючи `Domain` та `SockType`, і переміщується за значенням між потоками. `adopt` споживає дескриптор і викликає `NetDriver::sock_adopt` на цільовому ядрі, тому той самий дескриптор неможливо зареєструвати двічі. `SockOpt` — копіюваний конструктор для `SockCfg`, який надає `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` та `with_v6_only`. `NetCore<D>` використовує два `Rc` для спільного доступу до драйвера та пулу; `clone` лише збільшує лічильник посилань.
- Низька зв'язність і без синхронізації потоків: крім `thiserror`, crate залежить лише від `hio_trait`, `hio_buf` та `hio_exec`, без `hio_sync`, `hio_dns` або протокольних crate. `NetBufPool` через `PhantomData<*mut ()>` лишається `!Send + !Sync`, а `NetCore<D>` успадковує це обмеження через `Rc<NetBufPool<D>>`; між потоками передається лише власність над `Unbound<D>`. Стан пулу організовано через `Rc`, `Cell` та `RefCell` — без атомарних інструкцій і замків.

## Структура модулів

- `src/lib.rs`: оголошення модулів, документація рівня crate, глобальні обмеження lint та перевидання з кореня crate.
- `src/error.rs`: галузі помилок `NetError`, псевдонім `Result<T>` та перетворення на `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` та реалізації для всіх джерел адрес.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` та `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` та `NetCore<D>`.
- `examples/net_base.rs`: повна демонстрація розпізнавання адрес, лінивого пулу буферів та незареєстрованих сокетів.

## Приклад використання

Нижче наведено повний робочий приклад, що відповідає `examples/net_base.rs`:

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

## Контекст проєктування

Стандартний `ToSocketAddrs` передає текст для доменного розв'язування, що може вимагати виділення пам'яті та блокування, а також пов'язує числове розпізнавання й доменне розв'язування в один шлях. `hio_net` відповідає лише за числові адреси: текст безпосередньо передається `SocketAddr::parse`, доменні рядки залишаються на рівні `hio_dns` вище. `ToSockAddr` через trait уніфікує текст, `SocketAddr`, кортежі адрес і портів та масиви, тож протокольному коду не треба розрізняти, що саме передав викликувач; `SingleAddrIter` дозволяє повертати єдиний результат як ітератор, без укладання в коробку чи виділення `Vec`.

Вибір пулу буферів залежить від того, чи з'єднання дійсно використовує кероване отримання. Програми, що лише надсилають і отримують через звичайні сокети, не потребують пулу драйвера; програми, що роблять лише невелику частину протокольного розбору, не потребують великих arena. Два `OnceCell` відкладають момент створення до першого запозичення; сам `NetBufPool::new` не виділяє пам'ять на стосі, а `NetCore::new` виділяє лише один `Rc` для спільного дескриптора; результат невдачі `driver_pool` не записується в слот, щоб одноразова тимчасова помилка не робила пул нездатним назавжди. Пул драйвера бекенд розподіляє фіксованою кількістю блоків, локальний пул відображає розмірні класи на arena — вони мають різне призначення, тому не активують одна одну.

arena розширюється під час стрибка трафіку, але після стрибка вільні блоки все ще займають змапновані сторінки. Оскільки кожне ядро вже має tick збирання виконавця, пулу достатньо зареєструватись як `ReclaimHook` — без власного таймера чи фонового потоку; секундне розмежування достатнє для звільнення вільної пам'яті, і саме збирання не стає навантаженням. Збирання прив'язано до виконавця, а не до пулу: єдине джерело таймера для визначення вільного стану, пулу не потрібно утримувати таймер і не обов'язково передумувати, що він перебуває в якомусі активному циклі.

Дескриптор сокета можна зареєструвати лише один раз; `Unbound` через споживний `adopt` вбудовує це обмеження в систему типів: дескриптор передається за значенням, і після успадкування початкове значення більше не існує. Стан пулу належить одному ядру; `!Send + !Sync` у `NetBufPool` перетворює спільний доступ між потоками на помилку компіляції; між ядрами переміщується лише `Unbound`, і його вбудований дескриптор є `Send`. Таким чином, не потрібні атомарні лічильники чи замки — коректність гарантується власністю, а не синхронними примітивами.
