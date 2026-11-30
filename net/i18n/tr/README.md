[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ağı yığınının ortak altyapısıdır. Farklı taşıma arka uçları tarafından ortak kullanılan bileşenleri tek bir seviyede toplar: adres sözcüklerinin yerinde ayrıştırılması, çekirdek bazında tembel oluşturulmuş tampon havuzları, soket seçenek oluşturucuları ve henüz hiçbir çekirdek tarafından devralınmamış doğrusal soket tanımları.

Arayüz, tek çekirdekli olay döngüsü etrafında tasarlanmıştır. `NetCore<D>` bir sürücü ve bir tampon havuzu tutar; `Unbound<D>`, yapılandırılmış ancak kaydedilmemiş bir soketi temsil eder; `ToSockAddr` yalnızca sayısal adresleri ayrıştırır, alan adı sorgulaması yapmaz.

## Temel Özellikler

- Sıfır atamalı adres ayrıştırması: `ToSockAddr`'ın `to_sock_addr` ve `first_sock_addr` yöntemleri metni yerinde `SocketAddr` türüne dönüştürür, alan adı çözümlemesi yapmaz. `SingleAddrIter`, sonucu yığın üzerindeki bir `Option<SocketAddr>` alanında saklar; `size_hint`, `count` ve `ExactSizeIterator::len` tamamıyla bu tek alan tarafından türetilir. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ve `&T` türleri için uygulanmıştır; metin geçersizse `NetError::InvalidAddr`, kaynak boşsa `NetError::EmptyAddr` döndürülür.
- Tembel tampon havuzları: `NetBufPool<D>`, sürücüye ait havuzu ve yerel arena havuzunu ayrı ayrı iki `OnceCell` ile saklar. `NetBufPool::new` ve `NetCore::new` yalnızca boş yuvaları oluşturur, tampon ataması yapmaz; `driver_pool` ilk çağrıda `NetDriver::buf_pool_new` üzerinden havuz ister, başarısızsa önbelleğe almaz ve bir sonraki çağrıda yeniden dener; `local_pool` ilk çağrıda `BufPool::with_cfg` ile havuz oluşturur. `alloc(size)`, `size` değerini alabilecek en küçük `SizeClass`'ı seçer; `alloc_class(class)` doğrudan belirtilen boyut sınıfından alır.
- 1 Hz geri toplama kancası: Yerel havuz, oluşturma anında zaten bir `hio_exec::CoreContext` içindeyse, `hio_exec::try_register_reclaim` üzerinden `ReclaimHook` olarak kaydedilir; çalıştırıcının her saniyedeki geri toplama tik'i `on_reclaim`'i çağırarak boşta olan arena'ları serbest bırakır. `is_reclaim_registered`, kayıt sonucunu raporlar; bağlama girmedikçe havuz kayıtsız kalır ve çalışma döngüsü başlatılmadan önce havuz oluşturulabilir. `trim_idle_rss(now_ns)`, havuz zaten varken aynı geri toplama akışını manuel olarak tetikler; henüz oluşturulmamış bir havuz bu yolla oluşturulmaz. `NetBufPool` çözümlendiğinde kanca silinir.
- Doğrusal bağlı olmayan tanımlar: `Unbound<D>`, `NetDriver::UnboundSock`'u sarmalar, `Domain` ve `SockType`'i saklar, değer olarak iş parçacıkları arasında taşınır. `adopt`, tanımı tüketir ve hedef çekirdekte `NetDriver::sock_adopt`'u çağırır; aynı tanımı bu nedenle iki kez kaydedilemez. `SockOpt`, `SockCfg`'ın kopyalanabilir oluşturucusudur; `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ve `with_v6_only` sağlar. `NetCore<D>`, sürücü ve havuzu iki `Rc` ile paylaşır; `clone` yalnızca başvuru sayacını artırır.
- Düşük bağlama ve iş parçacığı senkronizasyonu yok: crate, `thiserror` dışında yalnızca `hio_trait`, `hio_buf` ve `hio_exec`'e bağımlıdır; `hio_sync`, `hio_dns` veya protokol crate'lerine bağımlı değildir. `NetBufPool`, `PhantomData<*mut ()>` ile `!Send + !Sync` kalır; `NetCore<D>`, içindeki `Rc<NetBufPool<D>>` üzerinden aynı kısıtı devralır. İş parçacıkları arasında yalnızca `Unbound<D>` sahipliği taşınır. Havuz içi durum `Rc`, `Cell` ve `RefCell` ile yönetilir; atomik talimat ya da kilit bulunmaz.

## Modül Yapısı

- `src/lib.rs`: Modül bildirimleri, crate düzeyinde belgeler, genel lint kısıtları ve crate kök yeniden dışa aktarmaları.
- `src/error.rs`: `NetError` başarısız dalları, `Result<T>` takma adı ve `std::io::Error`'e dönüştürücü.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ve tüm adres kaynak uygulamaları.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ve `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ve `NetCore<D>`.
- `examples/net_base.rs`: Adres ayrıştırma, tembel tampon havuzu ve bağlı olmayan soketler için eksiksiz örnek.

## Kullanım Örneği

Aşağıdaki eksiksiz, çalıştırılabilir örnek `examples/net_base.rs` ile eşleşir:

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

## Tasarım Bağlamı

Standart kütüphanedeki `ToSocketAddrs`, metni alan adı çözümlemesine verir; bellek ataması yapabilir, engelleyici olabilir ve sayısal ayrıştırma ile ad çözümlemesini aynı yola bağlar. `hio_net` yalnızca sayısal adreslerden sorumludur: metin yerinde `SocketAddr::parse`'a bırakılır, alan adı dizgileri üst katmandaki `hio_dns`'a aittir. `ToSockAddr`, trait yoluyla metin, `SocketAddr`, adres-port demetleri ve diziler gibi kaynakları birleştirir; protokol kodu, çağırıcının ne verdiğini ayırt etmek zorunda kalmaz. `SingleAddrIter`, tek bir sonucun da iteratör biçiminde dönmesini sağlar; kutulama ya da `Vec` ataması gerekmez.

Tampon havuzu seçimi, bağlantının gerçekten sürücüye ait kabulü kullanıp kullanmadığına bağlıdır. Sadece sıradan soket alıp gönderen uygulamalar sürücü havuzuna ihtiyaç duymaz; yalnızca az miktarda protokol ayrıştırması yapan uygulamalar da büyük arena'lara ihtiyaç duymaz. İki `OnceCell`, oluşturma zamanını ilk borç almaya erteler; `NetBufPool::new` kendi başına yığın ataması yapmaz, `NetCore::new` yalnızca paylaşılan tanım için bir `Rc` atar; `driver_pool` başarısızlık sonucu yuvaya yazılmaz, böylece tek bir geçici hata havuzu kalıcı olarak kullanılamaz hale getirmez. Sürücü havuzu arka uç tarafından sabit blok sayısıyla atanır, yerel havuz boyut sınıflarına göre arena'ya eşlenir; ikisi farklı amaçlara hizmet eder, dolayısıyla biri diğerini tetiklemez.

Arena, trafik patlamasında genişler; patlama bittikten sonra boşta kalan bloklar hâlâ eşlemeli sayfaları işgal eder. Her çekirdeğin çalıştırıcısının geri toplama tik'i zaten vardır; havuz yalnızca `ReclaimHook` olarak kaydolur, kendi zamanlayıcısını ya da arka plan iş parçacığını taşımak zorunda değildir. Bir saniyelik tane, boşta belleği geri toplamak için yeterlidir ve toplamanın kendisi yük oluşturmaz. Geri toplama havuzun yerine çalıştırıcıya bağlıdır: boşluk belirleme için ortak bir saat kaynağı vardır, havuzun kendi zamanlayıcısını tutmasına gerek yoktur, kendini çalışan bir döngü içinde olduğunu varsaymak zorunda değildir.

Soket tanımı yalnızca bir kez kaydedilebilir; `Unbound`, tüketim tabanlı `adopt` ile bu kısıtı tip sistemine işler: tanım değer olarak geçirilir, devralındıktan sonra orijinal değer ortadan kalkar. Havuz durumu tek çekirdeğe aittir; `NetBufPool`'ün `!Send + !Sync` kısıtı, iş parçacıkları arası paylaşımı derleme hatasına çevirir. Çekirdekler arası yalnızca `Unbound` taşınır ve bu tanımın tuttuğu ham tanım `Send`'dir. Böylece atomik sayaç ya da kilit gerekmez; doğruluk, senkronizasyon primitifleri yerine sahiplik tarafından garanti edilir.
