[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio tarmoq stekining umumiy poydevori. U har bir transport backendi tomonidan birga ishlatiladigan qismlarni bir xil qatlamga joylashtiradi: manzil literalining joyida tahlili, yadro asosida kechiktirilgan tuziladigan bufer puillari, soket opsiyalarini quriluvchisi va hali hech bir yadro tomonidan olinmagan chiziqli soket qoʻllanmalari.

Interfeys bir yadroli hodisalar sikli atrofida qurilgan. `NetCore<D>` bitta driverni va bitta bufer pulini ushlab turadi, `Unbound<D>` sozlangan, lekin roʻyxatdan oʻtmagan soketni bildiradi, `ToSockAddr` faqat raqamli manzillarni tahlil qiladi va domen nomlari boʻyicha izlanishni amalga oshirmaydi.

## Asosiy xususiyatlar

- Nol ajratish bilan manzil tahlili: `ToSockAddr` ning `to_sock_addr` va `first_sock_addr` matnni joyida `SocketAddr` ga tahlil qiladi, domen tahlili qilmaydi. `SingleAddrIter` natijani stackdagi `Option<SocketAddr>` da saqlaydi, `size_hint`, `count` va `ExactSizeIterator::len` barchasi shu bitta maydon hisobga olinadi. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` va `&T` uchun amalga oshirilgan; matn notoʻgʻri boʻlsa `NetError::InvalidAddr` qaytariladi, manba boʻsh boʻlsa `NetError::EmptyAddr` qaytariladi.
- Kechiktirilgan bufer puli: `NetBufPool<D>` ikkita `OnceCell` dan foydalanib, driverning boshqaruvidagi pul va mahalliy arena pulini saqlaydi. `NetBufPool::new` va `NetCore::new` faqat boʻsh maydonlarni tuzadi, bufer ajratmaydi; `driver_pool` birinchi chaqiruvda `NetDriver::buf_pool_new` ga soʻrov yuboradi, muvaffaqiyatsizlikda keshga yozilmaydi, keyingi chaqiruvda qayta uriniladi; `local_pool` birinchi chaqiruvda `BufPool::with_cfg` orqali pul tuzadi. `alloc(size)` `size` ni sigʻdira oladigan eng kichik `SizeClass` ni tanlaydi, `alloc_class(class)` toʻgʻridan-toʻgʻri koʻrsatilgan oʻlcham sinfini oladi.
- 1 Hz qayta tiklash xuki: mahalliy pul tuzilganda, agar allaqachon `hio_exec::CoreContext` ichiga kirilgan boʻlsa, `hio_exec::try_register_reclaim` orqali `ReclaimHook` sifatida roʻyxatdan oʻtkaziladi, ishlovchining har soniyalik qayta tiklash tiki keyin `on_reclaim` ni chaqirib boʻsh arena ni ozod etadi. `is_reclaim_registered` roʻyxatdan oʻtish natijasini hisobot qiladi; kontekstga kirilmagan boʻlsa pul roʻyxatdan oʻtmasdan qoladi va ishga tushirish sikli oldin pulni tuzish mumkin. `trim_idle_rss(now_ns)` pul mavjud boʻlganda qoʻlda xuddi shu qayta tiklash jarayonini boshlaydi, yaratilmagan pul shu sababdan yaratilmaydi; `NetBufPool` qisqarishida xuk roʻyxatdan oʻchiriladi.
- Chiziqli bogʻlanmagan qoʻllanma: `Unbound<D>` `NetDriver::UnboundSock` ni oʻrashadi, `Domain` va `SockType` ni saqlaydi, qiymat orqali threadlar orasida koʻchiriladi. `adopt` qoʻllamani iste'mol qilib maqsad yadrosida `NetDriver::sock_adopt` ni chaqiradi, shu bir deskriptor ikki marta roʻyxatdan oʻtkazib boʻlmaydi. `SockOpt` `SockCfg` ning nusxalanadigan quriluvchisi boʻlib, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` va `with_v6_only` ni taqdim etadi. `NetCore<D>` ikkita `Rc` orqali driver va pulni umumlashtiradi, `clone` faqat referent hisobini oshiradi.
- Past bogʻlanish va thread sinxronizatsiyasiz: crate `thiserror` dan tashqari faqat `hio_trait`, `hio_buf` va `hio_exec` ga bogʻliq, `hio_sync`, `hio_dns` yoki protokoll crate lariga bogʻliq emas. `NetBufPool` `PhantomData<*mut ()>` dan foydalanib `!Send + !Sync` ni saqlaydi, `NetCore<D>` undagi `Rc<NetBufPool<D>>` orqali xuddi shu cheklovni meros qiladi; thread orasida faqat `Unbound<D>` ning egasini koʻchiriladi. Pul ichki holati `Rc`, `Cell` va `RefCell` bilan tashkil etilgan, atomli buyruqlar va qulflar yoʻq.

## Modul tuzilmasi

- `src/lib.rs`: modul deklaratsiyasi, crate darajasidagi hujjatlashtirish, global lint cheklovlari va crate ildiz qayta eksporti.
- `src/error.rs`: `NetError` ning muvaffaqiyatsizlik tarmoqlari, `Result<T>` aliasi va `std::io::Error` ga konversiya.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` va barcha manzil manbalarining implementatsiyasi.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` va `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` va `NetCore<D>`.
- `examples/net_base.rs`: manzil tahlili, kechiktirilgan bufer puli va bogʻlanmagan soketlar uchun toʻliq demonstratsiya.

## Ishlatish namunalari

Quyidagi toʻliq ishlaydigan misol `examples/net_base.rs` ga mos keladi:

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

## Dizayn konteksti

Standart kutubxonadagi `ToSocketAddrs` matnni domen nomlari tahliliga topshiradi, ajratish yoki blok boʻlishi mumkin, shuningdek, raqamli tahlil va nom tahlilini bir xil yoʻlga bogʻlaydi. `hio_net` faqat raqamli manzillarni olib boradi: matn joyida `SocketAddr::parse` ga topshiriladi, domen nomli tarmoqlar yuqori qatlamdagi `hio_dns` ga qoldiriladi. `ToSockAddr` trait orqali matn, `SocketAddr`, manzil va port tiplelari va massivlar kabi manbalarni birlashtiradi, protokoll kodi chaqiruvchi qaysi manbaning berilishini farq qilmasdan ishlaydi; `SingleAddrIter` bitta natija ham iterator shaklida qaytarilishini ta'minlaydi, quti yoki `Vec` ajratilmasdan.

Bufer pulining tanlovi bogʻlanish haqiqatan ham boshqariladigan qabulni ishlatadimi, shunga bogʻliq. Faqat oddiy soketlarni yuborib qabul qiluvchi dasturlar driverning puliga ehtiyoj qilmaydi, faqat kam protokoll tahlili qiladigan dasturlar ham katta arena ga muhtoj emas. Ikkita `OnceCell` yaratish vaqtini birinchi qarzga kechiktiradi, `NetBufPool::new` oʻzi heap ajratmaydi, `NetCore::new` faqat umumiy qoʻllanma uchun bitta `Rc` ajratadi; `driver_pool` ning muvaffaqiyatsiz natijasi maydonga yozilmaydi, bir muddatli xato pulni butunlay ishlamasligini oldini oladi. Driver puili backend tomonidan barqaror blok soni asosida ajratiladi, mahalliy pul oʻlcham sinflari asosida arena ga xaritalanadi, ikkalasining maqsadi har xil, shuning uchun biri birisini boshlamaydi.

Arena trafik portlashida kengayadi, portlash tugagach boʻsh bloklar hali ham xarita sahifalarini band etib turadi. Har bir yadro allaqachon ishlovchining qayta tiklash tiki bor, pul faqat `ReclaimHook` sifatida roʻyxatdan oʻtkazish yetarli, oʻzi taymer yoki fon thread ega boʻlmasa ham; bir soniyalik aniqlik boʻsh xotirani qayta tiklashga yetarli va qayta tiklashning oʻzi yuk boʻlmasligini ta'minlaydi. Qayta tiklash ishlovchiga, pulga emas: boʻshlikni aniqlash uchun birlamli soat manbasi bor, pul oʻzi taymer ushlab turmasa ham, oʻzining ishlayotgan sikl ichida ekanini faraz qilmasa ham.

Soket deskriptori faqat bir marta roʻyxatdan oʻtkazilishi mumkin, `Unbound` iste'moldan foydalanuvchi `adopt` orqali shu cheklovni tizim tilmiga yozadi: qoʻllanma qiymat orqali uzatiladi, qabul qilingandan soʻng asl qiymat mavjud boʻlmaydi. Pul holati bir yadro uchun, `NetBufPool` ning `!Send + !Sync` thread orasida umumlashtirishni kompilyatsiya xatogiga aylantiradi; yadro orasida faqat `Unbound` koʻchiriladi, uning ushlab turgan xom qoʻllanma `Send` boʻlgani uchun. Shu tarzda atomli hisoblash yoki qulf talab qilinmaydi, toʻgʻrilik egallik, sinxronizatsiya primitivlari emas, ta'minlanadi.
