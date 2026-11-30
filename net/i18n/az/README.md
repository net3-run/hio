[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio şəbəkə stekinin ümumi əsas təbəqəsidir. O, müxtəlif ötürmə arxasındakı ortaq hissələri eyni səviyyədə toplayır: ünvan literalının yerindəcə təhlili, çekirəyə görə tənbəl yaradılmış bufer havuzu, soket seçici qurucusu və heç bir çekirək tərəfindən hələ qəbul edilməmiş xətti soket idarəçisi.

İnterfeys tək çekirəkli hadisə döngəsi ətrafında dizayn olunub. `NetCore<D>` bir sürücü və bir bufer havuzu saxlayır, `Unbound<D>` konfiqurasiyası aparılmış, lakin qeydiyyatdan keçməmiş soketi ifadə edir, `ToSockAddr` yalnız rəqəmi ünvanları təhlil edir, domain adı sorğusu aparmır.

## Əsas xüsusiyyətlər

- Sıfır aloqasiyalı ünvan təhlili: `ToSockAddr`-in `to_sock_addr` və `first_sock_addr` metodları mətni yerindəcə `SocketAddr`-ə təhlil edir, domain adı təhlili aparmır. `SingleAddrIter` nəticəni stekdəki `Option<SocketAddr>` sahəsində saxlayır, `size_hint`, `count` və `ExactSizeIterator::len` bu tək sahədən çıxarılır. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` və `&T` üçün reallaşdırılıb; qeyri-düzgün mətn `NetError::InvalidAddr` qaytarır, boş mənbə `NetError::EmptyAddr` qaytarır.
- Tənbəl bufer havuzu: `NetBufPool<D>` iki `OnceCell` istifadə edərək sürücünün idarə etdiyi havuzu və yerli arena havuzunu ayrı-ayrılıqda saxlayır. `NetBufPool::new` və `NetCore::new` yalnız boş yeri yaradır, bufer aloqasiya etmir; `driver_pool` ilk çağırışda `NetDriver::buf_pool_new`-dən soruşur, uğursuzluq keşdə saxlanmır, növbəti çağırışda yenidən cəh olunur; `local_pool` ilk çağırışda `BufPool::with_cfg` ilə havuz yaradır. `alloc(size)` `size`-i siyahıya ala bilən ən kiçik `SizeClass`-ı seçir, `alloc_class(class)` birbaşa verilmiş ölçü sinfini götürür.
- 1 Hz azad edilmə xətəyi: yerli havuz yaradılarkən artıq `hio_exec::CoreContext`-ə daxil olubsa, `hio_exec::try_register_reclaim` vasitəsilə `ReclaimHook` kimi qeydiyyatdan keçir, icracının hər saniyəlik azad edilmə tick-i sonra `on_reclaim`-i çağıraraq boş arena-nı azad edir. `is_reclaim_registered` qeydiyyat nəticəsini bildirir; kontekstə daxil olunmamışdırsa havuz qeydə alınmamış qalır, başlanğıc döngəsindən əvvəl havuz qura bilər. `trim_idle_rss(now_ns)` havuz mövcud olduqda eyni azad edilmə axınını əl ilə qoşur, yaradılmamış havuz buna görə yaradılmır; `NetBufPool` təxrib edildikdə xətək ləğv olunur.
- Xətti qeyd bağlı olmayan idarəçi: `Unbound<D>` `NetDriver::UnboundSock`-ü sarğalayır, `Domain` və `SockType` saxlayır, dəyər üzrə thread-lər arasına köçürülür. `adopt` idarəçini istehlak edir və hədəf çekirəkdə `NetDriver::sock_adopt`-u çağırır, eyni deskriptor belə iki dəfə qeydiyyatdan keçə bilməz. `SockOpt` `SockCfg`-in kopyalana bilən qurucusudur, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` və `with_v6_only` təqdim edir. `NetCore<D>` iki `Rc` vasitəsilə sürücünü və havuzu paylaşır, `clone` yalnız referans sayını artırır.
- Aşağı birləşmə və threadsiz sinxronizasiya: crate `thiserror`-dan başqa yalnız `hio_trait`, `hio_buf` və `hio_exec`-ə asılıdır, `hio_sync`-ə, `hio_dns`-ə və protokol crate-lərinə asılı deyil. `NetBufPool` `PhantomData<*mut ()>` vasitəsilə `!Send + !Sync` saxlayır, `NetCore<D>` daxilindəki `Rc<NetBufPool<D>>` vasitəsilə eyni məhdudiyyəti irs edir; thread-lər arasına yalnız `Unbound<D>`-in sahibliyini köçürür. Havuz daxilindəki vəziyyət `Rc`, `Cell` və `RefCell` ilə təşkil olunur, atomik əmrlər və qoncalar yoxdur.

## Modul strukturu

- `src/lib.rs`: modul bəyannamələri, crate səviyyəli sənədləşmə, qlobal lint məhdudiyyətləri və crate kökündən yenidən ixrac.
- `src/error.rs`: `NetError`-in uğursuzluq budaqları, `Result<T>` aliası və `std::io::Error`-ə çevirmə.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` və bütün ünvan mənbəyi reallaşdırmaları.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` və `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` və `NetCore<D>`.
- `examples/net_base.rs`: ünvan təhlili, tənbəl bufer havuzu və qeyd bağlı olmayan soketin tam demosu.

## İstifadə nümunəsi

Aşağıdakı tam icra oluna bilən nümunə `examples/net_base.rs`-ə uyğundur:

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

## Dizayn fonu

Standart kitabxananın `ToSocketAddrs`-i mətni domain adı təhlilinə verir, aloqasiya edə bilər, bloklana bilər, ədədi təhlili və ad təhlilini eyni yola bağlayır. `hio_net` yalnız ədədi ünvanları üzlənir: mətn yerindəcə `SocketAddr::parse`-ə əhatə olunur, domain ad mətni yuxarıdakı `hio_dns`-ə buraxılır. `ToSockAddr` trait vasitəsilə mətn, `SocketAddr`, ünvan və port tərtibi və düzülülər kimi mənbələri bəhz edir, protokol kodu çağırıcının hansını verdiyini fərqləndirməli deyil; `SingleAddrIter` tək nəticənin də iterator formasında qaytarılmasına imkan verir, qutulamadan və `Vec` aloqasiyası etmədən.

Bufer havuzunun seçimi bağlantının həqiqətən idarə olunan qəbülü istifadə edib-etməməsindən asılıdır. Yalnız adi soketlərlə göndəriş/qəbəl əməliyyatı aparan proqramlar sürücü havuzuna ehtiyac duymur, cəmi az miqdarda protokol təhlili aparan proqramlar da böyük arena bloklarına ehtiyac duymur. İki `OnceCell` yaradılma vaxtını ilk istifadəyə təxirə salır, `NetBufPool::new` özündə yığma aloqasiyası yaratmır, `NetCore::new` yalnız ortaq idarəçi üçün bir `Rc` aloqasiya edir; `driver_pool`-in uğursuzluq nəticəsi yerə yazılmır, bir anlıq xətanın havuzu davamlı qeyri-mütləq etməməsi üçün. Sürücü havuzu arxaca tərəfindən sabit blok sayı ilə aloqasiya edilir, yerli havuz ölçü sinfinə görə arena xəritəli olunur, ikisinin məqsədləri fərqli olduğundan, biri o birini qoşmur.

Arena trafik sıçrayışı zamanı genişlənir, sıçrayış bitdikdən sonra boş bloklar hələ də xəritə olunmuş səhifələri tutur. Hər çekirəkdə icracının azad edilmə tick-i artıq mövcuddur, havuzun `ReclaimHook` kimi qeydiyyatdan keçməsi kifayət edir, özündə zamanlayıcı və ya fon thread-ləri saxlamaq tələb olunmur; bir saniyəlik dənəlik boş xatirənin azad edilməsi üçün kifayətdir, azad edilmənin özünü isə yük halına gətirmir. Azad edilmə havuz yox, icracıya asılıdır: boşluq müəyyənləşdirməsində bəhrə olunmuş saat mənbəyi var, havuz özündə zamanlayıcı saxlamalı deyil, işləyən bir döngənin daxilində olduğunu fərz etməli deyil.

Soket deskriptoru yalnız bir dəfə qeydiyyatdan keçə bilər, `Unbound` istehlakçı `adopt` vasitəsilə bu məhdudiyyəti tiplər sisteminə yazır: idarəçi dəyər üzrə ötürülür, qəbul edildikdən sonra ilkin dəyər mövcud deyil. Havuz vəziyyəti tək çekirəyə aiddir, `NetBufPool`-in `!Send + !Sync`-i thread-lər arasındakı ortaq istifadəni kompilator xətasına çevirir; çekişlər arasında yalnız `Unbound` köçürülür, onun saxladığı ilkin idarəçi `Send`-dir. Beləliklə atomik sayğıcı və ya qoncalar tələb olunmur, doğruluq sinxronizasiya primitivləri yox, sahibliklə təmin olunur.
