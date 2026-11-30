[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Агульны фундамент сеткавага стаска hio. Ён размяшчае часткі, агульныя для ўсіх бэкендаў перадачы, на адным узроўні: разбор літаралаў адрасаў на месцы, пул буфераў з азыячым стварэннем па ядрах, буднік опцыяў сыкетаў, а таксама лінейныя дзяркавцы сыкетаў, яшчэ не перайнятыя ніводным ядром.

Інтэрфейс прызначаны для цыкла падзей аднага ядра. `NetCore<D>` трымае адзін драйвер і адзін пул буфераў, `Unbound<D>` абазначае сконфігураваны, але не зарэгістраваны сыкет, `ToSockAddr` разбірае толькі лікавыя адрасы, без даменнага запиту.

## Асноўныя асаблівасці

- Разбор адрасаў без размеркавання: `to_sock_addr` і `first_sock_addr` у `ToSockAddr` разбіраюць тэкст на месцы ў `SocketAddr`, без даменнага разбору. `SingleAddrIter` захоўвае вынік у `Option<SocketAddr>` на стосе, `size_hint`, `count` і `ExactSizeIterator::len` выводзяцца з гэтага аднаго поля. Рэалізаваны для `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` і `&T`; нясправільны тэкст вяртае `NetError::InvalidAddr`, пустая крыніца вяртае `NetError::EmptyAddr`.
- Азыячы пул буфераў: `NetBufPool<D>` выкарыстоўвае два `OnceCell`, каб асобна захоўваць кіраваны пул драйвера і лакальны пул арэн. `NetBufPool::new` і `NetCore::new` ствараюць толькі пустыя слоты, не размеркаўваючы буферы; `driver_pool` пры першым выкліку робіць запыт да `NetDriver::buf_pool_new`, памылка не кэшуецца, наступны выклік паўтарае спробу; `local_pool` пры першым выкліку стварае пул праз `BufPool::with_cfg`. `alloc(size)` выбірае найменшы `SizeClass`, які змясціць `size`, `alloc_class(class)` бярэ прызначаны клас памера непасрэдна.
- Хук выбяркі з частатой 1 Гц: пры стварэнні лакальны пул, калі ўжо знаходзіцца ў `hio_exec::CoreContext`, рэгіструецца праз `hio_exec::try_register_reclaim` як `ReclaimHook`; штосекундны такт выбяркі выканальніка потым выклікае `on_reclaim` для вызвалення свабодных арэн. `is_reclaim_registered` паведамляе вынік рэгістрацыі; калі кантэксту няма, пул застаецца незарэгістраваным, яго можна стварыць перад пачаткам цыкла. `trim_idle_rss(now_ns)` пры наяўнасці пула ўручную заўзначае той жа працэс выбяркі; непасаджаны пул не ствараецца праз гэта; пры разбурэнні `NetBufPool` хук аддзяляецца.
- Лінейныя непрывязаныя дзяркавцы: `Unbound<D>` абжывае `NetDriver::UnboundSock`, захоўвае `Domain` і `SockType`, перадаецца па значэнні паміж нітлямі. `adopt` спажывае дзяркавец і на мэтавым ядры выклікае `NetDriver::sock_adopt`, таму адзін і той жа дэскрыптар не можа быць зарэгістраваны двойчы. `SockOpt` — копіруемы буднік `SockCfg`, які прапануе `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` і `with_v6_only`. `NetCore<D>` выкарыстоўвае два `Rc` для сумеснага доступу да драйвера і пула, `clone` павялічвае толькі лік адносаў.
- Нізкае супранязанне і без нітлевага сінхраніравання: crate акрамя `thiserror` залежыць толькі ад `hio_trait`, `hio_buf` і `hio_exec`, не залежыць ад `hio_sync`, `hio_dns` ці пратакальных crate. `NetBufPool` падтрымлівае `!Send + !Sync` праз `PhantomData<*mut ()>`, `NetCore<D>` наследуе тое ж абмежаванне праз `Rc<NetBufPool<D>>` унутры; паміж нітлямі перадаецца толькі ўласнасць `Unbound<D>`. Стан у пуле арганізаваны праз `Rc`, `Cell` і `RefCell`, без атамаўных інструкцый і замкаў.

## Структура модуляў

- `src/lib.rs`: дэкларацыі модуляў, дакументацыя на ўзроўні crate, глабальныя абмежаванні lint і паўторны экспарт з кораня crate.
- `src/error.rs`: галіны памылак `NetError`, псеўданім `Result<T>` і ператварэнне ў `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` і рэалізацыя ўсіх крыніц адрасаў.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` і `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` і `NetCore<D>`.
- `examples/net_base.rs`: поўная демонстрацыя разбору адрасаў, азыячага пула буфераў і непрывязаных сыкетаў.

## Прыклады выкарыстання

Ніжэй прыводзіцца поўны выконны прыклад, які адпавядае `examples/net_base.rs`:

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

## Кантэкст праектавання

У стандартнай бібліятэцы `ToSocketAddrs` перадае тэкст у даменны разбор, можа размеркаўваць памяць і блакаваць, і звязвае лікавы разбор з імемным разбортраваннем на адным шляху. `hio_net` адказвае толькі за лікавыя адрасы: тэкст перадаецца на месцы ў `SocketAddr::parse`, даменныя радкі пакідаюцца для `hio_dns` на вышэйшым узроўні. `ToSockAddr` праз трэйт аднолькава прымае тэкст, `SocketAddr`, труплы адрасу і парту, а таксама масівы як крыніцы, каб пратакальны код не меў патрэбы адрозніваць, якая крыніца дадзена клікентам; `SingleAddrIter` дазваляе вяртаць адзін вынік у выглядзе ітэратара, без упакіроўкі або размеркавання `Vec`.

Выбар пула буфераў залежыць ад таго, ці сапраўды злучэнне выкарыстоўвае кіраванае атрымванне. Праграмы, якія толькі адпраўляюць і атрымліюць звычайныя сыкеты, не патрабуюць пула драйвера; праграмы, якія робяць толькі нямнога пратакальнага разбору, не патрабуюць вялікіх арэн. Два `OnceCell` пераносіць момант стварэння на першае выкарыстанне, сам `NetBufPool::new` не выклікае размеркавання ў купе, `NetCore::new` размеркаўвае толькі адзін `Rc` для сумеснага дзяркавца; вынік памылкі `driver_pool` не запісваецца ў слот, каб адна мімаходная памылка не зрабіла пул пастаянна недаступным. Пул драйвера размяркоўваецца бэкендам па фіксаванай колькасці блокаў, лакальны пул мапуе арэны па класах памераў, іх прызначэнне адрозніваецца, таму яны не выклікаюць адзін аднаго.

Арэны пашыраюцца пры выбуху трафіку, але пасля заканчэння выбуху свабодныя блоки засталіся занятымі старонкі мапавання. У кожным ядры ўжо ёст такт выбяркі выканальніка, таму пулу дастаткова зарэгістраваць сябе як `ReclaimHook`, без уласнага таймера або фонувага нітля; секунднае дзяленне дастатковае для выбяркі свабоднай памяці і не робіць выбярку цяжарам. Выбярка прывязана да выканальніка, а не да пула: ацэнка нядзейнасці мае адзінае крыніца гадзіны, пул не трымает таймер і не мяркуе, што знаходзіцца ў якимось цыкле.

Дэскрыптар сыкета можа быць зарэгістраваны толькі адзін раз, `Unbound` праз спажывальны `adopt` запісвае гэтае абмежаванне ў сістэму тыпаў: дзяркавец перадаецца па значэнні, пасля пераняцця першапачатковае значэнне больш не існуе. Стан пула належыць аднаму ядру, `!Send + !Sync` у `NetBufPool` рабіць паміжнітлевую сумеснасць памылкай кампіляцыі; паміж ядрамі перадаецца толькі `Unbound`, яго сыры дзяркавец з'яўляецца `Send`. Гэта не патрабуе атамаўных лічыльнікаў або замкаў, правільнасць забяспечваецца ўласнасцю, а не сінхразіруемымі прымітыўамі.
