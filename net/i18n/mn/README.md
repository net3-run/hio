[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio сүлжээний stack-ийн нийтлэг суурь. Үүнийгээр олон хиллэгч backend-үүд хамтын хэрэглэдэг хэсгийг нэг давхартад байрлуулсан: хаягийн literal-ийн орон дээр зааглах, kernel-ээр lazy үүсгэх буферийн пул, socket option-ийн бүтээгч, мөн ямар ч kernel-ээр эзлэгдээгүй linear socket handle.

Интерфейс нэг kernel-ийн event loop-д суурилсан. `NetCore<D>` нэг driver болон нэг буферийн пул хадгалдаг, `Unbound<D>` тохиргоо хийсэн ч бүртгэлгүй socket-ийг илэрхийлдэг, `ToSockAddr` зөвхөн тоон хаягийг зааглах бөгөөд domain хайлт хийхгүй.

## Үндсэн онцлогууд

- Нууц аллагагүй хаяг зааглах: `ToSockAddr`-ийн `to_sock_addr` болон `first_sock_addr` текстийг орон дээр `SocketAddr` руу зааглаж, domain зааглахгүй. `SingleAddrIter` үр дүнг stack- дээрх `Option<SocketAddr>`-д хадгалж, `size_hint`, `count` болон `ExactSizeIterator::len` эдгээр нэг хэсгээр л тодорхойлогдох. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` болон `&T`-д хэрэгжүүлсэн; текст буруу бол `NetError::InvalidAddr`, эх сурвалж хоосон бол `NetError::EmptyAddr` буцаана.
- Lazy буферийн пул: `NetBufPool<D>` хоёр `OnceCell`-ээр driver-ийн захиалсан пул болон орон нутгийн arena пулыг тус тусад нь хадгалдаг. `NetBufPool::new` болон `NetCore::new` зөвхөн хоосон слотыг байгуулж, буфер хуваарилахгүй; `driver_pool` анх удаа дуудагдсанаар `NetDriver::buf_pool_new`-д хаягт хандана, алдаа гарвал cache-лэхгүй, дараагийн удаа дахин оролдох; `local_pool` анх удаа дуудагдсанаар `BufPool::with_cfg`-ээр пул үүсгэнэ. `alloc(size)` нь `size`-ийг багтаах хамгийн жижиг `SizeClass`-ийг сонгон, `alloc_class(class)` тодорхой хэмжээний классыг шууд авах.
- 1 Hz reclaim hook: Орон нутгийн пул үүсэх үед хэрэв `hio_exec::CoreContext`-д орсон бол `hio_exec::try_register_reclaim`-ээр `ReclaimHook`-д бүртгүүлж, executor-ийн секунд тутмын reclaim tick дараа нь `on_reclaim`-ийг дуудаж чөлөөт arena-г чөлөөлнө. `is_reclaim_registered` бүртгэлийн үр дүнг мэдэгдэнэ; контекстэд ороогүй үед пул бүртгэлгүй үлдэхээр, эхлүүлэлтийн loop-ын өмнө пул үүсгэх боломжтой. `trim_idle_rss(now_ns)` пул аль хэдийн байгаа үед ижил reclaim үйл явцыг гараар эхлүүлнэ, үүсгээгүй пул иймээс үүсэхгүй; `NetBufPool` хаягдах үед hook-ыг бүртгэлээс хасна.
- Linear бүртгэлгүй handle: `Unbound<D>` нь `NetDriver::UnboundSock`-ийг хамарч, `Domain` болон `SockType`-ийг хадгалж, утгаар thread-үүдийн хооронд шилжүүлнэ. `adopt` handle-ийг хэрэглэж зорилтот kernel-д `NetDriver::sock_adopt`-ийг дуудана, ижил descriptor хоёр дахь удаа бүртгэгдэхгүй. `SockOpt` нь `SockCfg`-ийн copy- хийж болох бүтээгч, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` болон `with_v6_only`-ийг олгоно. `NetCore<D>` нь хоёр `Rc`-ээр driver болон пулыг хуваана, `clone` зөвхөн reference тоог нэмнэ.
- Баг зөрүүтэй, thread синхрончлолгүй: crate нь `thiserror`-ийн гадна зөвхөн `hio_trait`, `hio_buf` болон `hio_exec`-д хамаарч, `hio_sync`, `hio_dns` эсвэл protocol crate-д хамаарахгүй. `NetBufPool` нь `PhantomData<*mut ()>`-ээр `!Send + !Sync`-ийг хадгална, `NetCore<D>` доторх `Rc<NetBufPool<D>>`-ээр ижил хязгаарлалтыг өвчлөхнө; thread-үүдийн хооронд зөвхөн `Unbound<D>`-ийн эзлэлтийг шилжүүлнэ. Пулын дотоод төлөв `Rc`, `Cell` болон `RefCell`-ээр зохион байгуулагддаг, atomic instruction эсвэл lock-гүй.

## Модулийн бүтэц

- `src/lib.rs`: модулийн заалт, crate түвшний баримтлал, глобал lint хязгаарлалт болон crate root-ын дахин экспорт.
- `src/error.rs`: `NetError`-ийн алдаагийн салбар, `Result<T>` alias болон `std::io::Error` рүү хувиргалт.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` болон бүх хаягийн эх сурвалжийн хэрэгжилт.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` болон `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` болон `NetCore<D>`.
- `examples/net_base.rs`: хаяг зааглах, lazy буферийн пул болон бүртгэлгүй socket-ийн бүрэн демо.

## Хэрэглээний жишээ

Дараах бүрэн ажиллагаатай жишээ `examples/net_base.rs`-тэй тохирно:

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

## Захиалгын үндэслэл

Стандарт библиотекийн `ToSocketAddrs` текстийг domain зааглахад өгч, memory хуваарилах эсвэл blocking болох, тоон зааглах болон нэр зааглахыг нэг замад холбосон. `hio_net` зөвхөн тоон хаяг хариуцдаг: текст орон дээр `SocketAddr::parse`-д өгч, domain нэрийг дээд давхаргын `hio_dns`-д үлдээнэ. `ToSockAddr` нь trait-ээр текст, `SocketAddr`, хаяг болон порт-ийн tuple мөн array гэх мэт эх сурвалгийг нэгтгэнэ, protocol код дуудагч ямар нэрийг өгснийг ялгах шаардлагагүй; `SingleAddrIter` нэг үр дүнг iterator хэлбэрээр буцаах боломжийг олгож, boxing эсвэл `Vec` хуваарилахгүй.

Буферийн пулын сонголт холболт үнэхээр managed receive-ийг хэрэглэж эсэхээс хамаардаг. Зүгхөн хэвтнэл socket-ийг илгээж авах программ driver пул шаардахгүй, бага зэрэг protocol зааглах программ том arena мөн шаардахгүй. Хоёр `OnceCell` үүсгэх цагийг анхны хэрэглэ рүү хуваарна, `NetBufPool::new` өөрөө heap allocation үүсгэхгүй, `NetCore::new` зөвхөн shared handle-д нэг `Rc` хуваарна; `driver_pool`-ийн алдаа үр дүн слотод бичигдэхгүй, нэг удаагийн түрэлт алдаа пулыг түрмэ болгохоос сэргийлнэ. Driver пул backend нь тогтмол block тоогоор хуваардаг, орон нутгийн пул size class-ээр arena-д хэлбэлж, хоёр нь зорилгоороо ялгаатай, тиймээс бие биенээ эхлүүлэхгүй.

Arena болон traffic-ын дундаас өсөх, дараагаар чөлөөт блок mapping page эзэлсээр байна. Үүнийгээр нэг kernel-д алдагдсан reclaim tick байгаа, пул зөвхөн `ReclaimHook`-д бүртгүүлэхэд хангахаар, өөрөө таймер эсвэл background thread шаардахгүй; секундэн зэрэгцээ чөлөөт memory-г залгихад хангалттай, reclaim өөрөө ачаалал болгохгүй. Reclaim пул дээр биш executor дээр хангасан: чөлөөт тодорхойлолтын нэг цогц цаг хугацааны эх сурвалжтай, пул өөрөө таймер хадгалахгүй, ямар нэгэн execution loop-д байгааг хүлээхгүй.

Socket descriptor зөвхөн нэг удаа бүртгэгдэж, `Unbound` нь consumption-ээ `adopt`-ээр ийм хязгаарлалтыг төлөв системд бичнэ: handle утгаар дамжуулдаг, эзлэгдснөөр эхний утга олддохгүй. Пулын төлөв нэг kernel-ийнх, `NetBufPool`-ийн `!Send + !Sync` нь thread-үүдийн хооронд shared-ыг компил үед алдаа болгож; kernel-үүдийн хооронд зөвхөн `Unbound`-ийг шилжүүлнэ, түүний хадгалж буй raw handle нь `Send`. Иймээс atomic counter эсвэл lock-гүй, зөв байдлыг синхрончлох хэрэгсэл биш эзлэлтийн дарааллаар баталгаажуулна.
