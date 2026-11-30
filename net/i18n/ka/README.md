[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ქსელური სტეკის საერთო საფუძველი. ის ყველა გადაცემის ბექენდის საერთო ნაწილებს ერთსა და იმავე ფენაზე ათავსებს: მისამართ-ლიტერალების ადგილზე განმარტვა, ბირთვზე ლაზიურად ქმნილი მემუარის პული, სოკეტის პარამეტრების ბუილდერი და ისტრფიული სოკეტის ხელწერები, რომლებსაც კიდევ არანაირმა ბირთვმა არ ადმოიღო.

ინტერფეისი ერთი ბირთვის მომხდრები ციკლის ირგვლივ არის დამუზგებული. `NetCore<D>` ერთ დრაივერსა და ერთ მემუარის პულს ეყრდნობა, `Unbound<D>` კონფიგურირებულ, მაგრამ არარეგისტრირებულ სოკეტს აღნიშნავს, `ToSockAddr` კი მხოლოდ რიცხვით მისამართებს განმარტავს და დომენის მოძიებას არ ახდენს.

## ძირითადი მახასიათებლები

- ნულოვანი გამოყოფის მისამართ-განმარტვა: `ToSockAddr`-ის `to_sock_addr` და `first_sock_addr` ტექსტს ადგილზე `SocketAddr`-ად გარდაქმნის, დომენის განმარტვას არ ახდენს. `SingleAddrIter` შედეგს სტეკზე მყოფ `Option<SocketAddr>`-ში ინახავს, `size_hint`, `count` და `ExactSizeIterator::len` კი ამ ერთივე ვილიდან გამოიყვანება. უზრმავდება `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` და `&T`; არასწორი ტექსტი `NetError::InvalidAddr`-ს სცდება, ცარიელი წყარო კი `NetError::EmptyAddr`-ს.
- ლაზიური მემუარის პული: `NetBufPool<D>` ორი `OnceCell`-ით ცალ-ცალკე ინახავს დრაივერით მიღწევი პულს და ადგილობრივ არენას. `NetBufPool::new` და `NetCore::new` მხოლოდ ცარიელ ლოკებს ქმნიან, მემუარებს არ ავსებენ; `driver_pool` პირველი გამოწვევისას ზემოდ `NetDriver::buf_pool_new`-ს მოუთხოვს, წარუმახერსებლობას არ იხსენებს, შემდეგ გამოწვევა კი თავიდან ცდილობს; `local_pool` პირველი გამოწვევისას `BufPool::with_cfg`-ით ქმნის პულს. `alloc(size)` ირჩევს უმცირეს `SizeClass`-ს, რომელიც `size`-ს ითვალისწინებს, `alloc_class(class)` კი პირდაპირ მითითებულ ზოგად კლასს იღებს.
- 1 Hz მოგროვების ხუკი: ადგილობრივი პული შექმნისას, თუ უკვე `hio_exec::CoreContext`-შია, `hio_exec::try_register_reclaim`-ით `ReclaimHook`-ად რეგისტრირდება, აღმსრულებლის ყოველწამიანი მოგროვების ტიკი კი შემდეგ `on_reclaim`-ს იწვევს და თავისუფალ არენას ათავისუფლებს. `is_reclaim_registered` რეგისტრაციის შედეგს აცხადებს; კონტექსტში შესვლამდე პული რეგისტრირებულობს და სტარტის ციკლამდე პირველ რიგში შეიძლება პულის შექმნა. `trim_idle_rss(now_ns)` უკვე არსებულ პულს სახსრულად იწვევს იმავე მოგროვების პროცესს, შეუქმნილი პული კი ამიტომ არ იქმნება; `NetBufPool`-ის განადგურებისას ხუკი გათიშება.
- წრფიული, დამოუკიდებელი ხელწერა: `Unbound<D>` აბადებს `NetDriver::UnboundSock`-ს, ინახავს `Domain`-სა და `SockType`-ს და მნიშვნელობით სხვადასხვა მონაკლადში გადაეშვება. `adopt` ხელწერას აქვს და მიზნის ბირთვში `NetDriver::sock_adopt`-ს იწვევს, ამიტომ იმავე დესკრიპტორი ორჯერ ვერ რეგისტრირდება. `SockOpt` არის `SockCfg`-ის ასაკვადი ბუილდერი, რომელიც აძლევს `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` და `with_v6_only`. `NetCore<D>` ორი `Rc`-ით ლავს დრაივერსა და პულს, `clone` კი მხოლოდ მიცემების რაოდენობას ზრდის.
- დაბალი შემატება და მონაკლადური სინქრონიზაცია გარეშე: კრეტი `thiserror`-ის გარდა მხოლოდ `hio_trait`-ს, `hio_buf`-ს და `hio_exec`-ს ეყრდნობა, `hio_sync`-ს, `hio_dns`-ს ან პროტოკოლის კრეტს კი არ ეყრდნობა. `NetBufPool` `PhantomData<*mut ()>`-ით `!Send + !Sync`-ს ინარჩუნებს, `NetCore<D>` კი მის `Rc<NetBufPool<D>>`-ით იმავე შეზღუდვას იღებს; სხვადასხვა მონაკლადში მხოლოდ `Unbound<D>`-ის მფარველობა გადაეშვება. პულის შიდა მდგომარეობა `Rc`, `Cell` და `RefCell`-ითაა ორგანიზებული, ატომური ინსტრუქციები და გაკვრაები კი არ არის.

## მოდულის სტრუქტურა

- `src/lib.rs`: მოდულის დეკლარაციები, კრეტის დონის დოკუმენტაცია, გლობალური ლინტის შეზღუდვები და კრეტის ფესვთან ხელმეორედ გაყვანები.
- `src/error.rs`: `NetError`-ის წარუმახერსებლობის რტები, `Result<T>`-ის ალიასი და `std::io::Error`-ზე გარდაქმნა.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` და ყველა მისამართ-წყაროს განმახორციელებელი.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` და `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` და `NetCore<D>`.
- `examples/net_base.rs`: მისამართ-განმარტვის, ლაზიური მემუარის პულისა და დამოუკიდებელი სოკეტის სრული დემონსტრაცია.

## გამოყენების მაგალითი

ქვემო სრულად გაშვებადი მაგალითი `examples/net_base.rs`-ს შეესაბამება:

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

## დიზაინის ფონი

სტანდარტული ბიბლიოთეკის `ToSocketAddrs` ტექსტს დომენის განმარტვას აბეჯინებს, რაც შესაძლებელია გამოყოფა, შესაძლებელია ბლოკირება, და რიცხვითი განმარტებასა და სახელების განმარტებას ერთ დასაქმებაზე აკავშირებს. `hio_net` მხოლოდ რიცხვით მისამართებს იღებს: ტექსტი ადგილზე `SocketAddr::parse`-ს გადაეცემა, დომენის სტრიქონები კი ზემო ფენის `hio_dns`-ს ზოგდება. `ToSockAddr` ტრეით აერთიანებს ტექსტს, `SocketAddr`-ს, მისამართ-პორტის მეტებს და მასივებს, რათა პროტოკოლის კოდმა არ უნდა განასხვავებდეს რომელი წყარო მიიღო; `SingleAddrIter` კი ერთ შედეგსაც იტერატორის ფორმითაა დაბრუნებული, განაწვივის ან `Vec`-ის გამოყოფის გარეშე.

მემუარის პულის მორჩევა იმაზეა დამოკიდებული, თუკი კავშირი რეალურად მართვით მიღებას იყენებს თუ არა. ჩვეულებრივი სოკეტების მხოლოდ გზავნა-მიღების პროგრამას დრაივერის პული არ სჭირდება, მხოლოდ მცირე პროტოკოლის განმარტვის პროგრამასაც დიდი არენა არ სჭირდება. ორი `OnceCell` შექმნის დროს პირველ მიღებამდე ადუქებს, `NetBufPool::new` მადამზე გამოყოფას არ ქმნის, `NetCore::new` კი მხოლოდ ლავი ხელწერისთვის ერთ `Rc`-ს ავსებს; `driver_pool`-ის წარუმახერსებლობა ლოკში არ იწერება, რათა ერთი ხანგრძლივი შეცდომა პულს სამუდამოდ გამოყავიდან გადარტოს. დრაივერის პულს ბექენდი ფიქსირებული ბლოკის რაოდენობით ავსებს, ადგილობრივი პული კი ზოგად კლასზე არენას ასახავს — ორივე სხვადასხვა დანიშნულებისაა, ამიტომ ერთმანეთს არ იწვევს.

არენა ტრაფიკის აფეთქებისას ფართოვდება, აფეთქების შემდეგ კი თავისუფალი ბლოკები მაინც მონიშნულ გვერდებს იჭრის. თითო ბირთვს აღმსრულებლის მოგროვების ტიკი უკვე აქვს, პულს მხოლოდ `ReclaimHook`-ად რეგისტრირებაა საჭირო, საკუთარი ტაიმერი ან ფონური მონაკლადი კი არა; ერთი წამის მერტი თავისუფალი მემუარის მოგროვებისთვის საკმარისია და მოგროვებასივე საკისრი არ ხდება. მოგროვება აღმსრულებელზეა დაკიდებული, პულზე არა: თავისუფალი მდგომარეობის განსაზღვრა ერთიანი საათის წყაროშია, პულს საკუთარი ტაიმერი არ სჭირდება და არ უნდა ვარაუდობდეს, რომ რეალურად მიმდინარე ციკლშია.

სოკეტის დესკრიპტორი მხოლოდ ერთხელ რეგისტრირდება, `Unbound` მოხმარების `adopt`-ით ეს შეზღუდვა ტიპების სისტემაში ჩაწერს: ხელწერა მნიშვნელობით გადაეშვება, გადამცემის შემდეგ კი საწყისი მნიშვნელობა არსებობას წყვეტს. პულის მდგომარეობა ერთ ბირთვს ეკუთვნის, `NetBufPool`-ის `!Send + !Sync` სხვადასხვა მონაკლადში გაზიარებას კომპილაციის შეცდომას აქცევს; ბირთვებს შორის მხოლოდ `Unbound` იძლება, რომელიც უზრმავს საწყისი ხელწერა კი `Send`-ია. ამით ატომური რიცხვები ან გაკვრაები არ სჭირდება — სწორება მფარველობითაა დარწმუნებული, სინქრონიზაციის პრიმიტივებით არა.
