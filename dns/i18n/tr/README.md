[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio'nun DNS çözümleme katmanı. Tek çekirdekli asenkron çalışma zamanında alan adı sorgularını tamamlar; `getaddrinfo` gibi senkron blok edici çağrıları artık iş parçacığı havuzuna taşımaz. Socket'ler [hio_net](https://docs.rs/hio_net) üzerinden, gönderim/algılama sürücü sözleşmesi [hio_trait](https://docs.rs/hio_trait) üzerinden sağlanır.

Sorgu paketleri sabit bir yığın tamponuna yazılır; yanıtlar orijinal paket üzerinde ayrıştırılır. Ayrıştırma sonuçları çekirdek içinde TTL'ye göre önbelleğe alınır; aynı adlı eşzamanlı sorgular yalnızca bir kez ağ paketi gönderir. Çift yığın alan adları RFC 8305'e göre `A` ve `AAAA` paralel olarak çözülür, ardından iç içe geçmiş adres listeleriyle bağlantı kurma yarışması yapılır.

## Temel Özellikler

- Yığın birleştirmesi olmayan kodlama/çözümleme: `encode_query` sorguyu 512 baytlık yığın dizisine yazar, `decode_reply` yanıtı yerinde okur. Sıkıştırılmış işaretçiler yalnızca katı geriye dönme atlamalarına izin verir; atlama sayısı, hedef sınırı ve ad uzunluğu üst sınıra sahiptir; kötü niyetli döngü işaretçileri `PointerLoop` veya `MalformedPkt` döndürür.
- Kompakt TTL önbelleği: sabit üst sınırlı çifte bağlı LRU; slotlar boş bağlantılı listeden yeniden kullanılır, önbellek sınırı aşıldıktan sonra büyümeyi durdurur. Her kayıt mutlak son kullanma zamanını kaydeder; 1 Hz geri toplama kancası son kullanımı geçmiş kayıtları temizler.
- Sürmekte olan sorgu birleştirme: aynı `(alan_adı, tip)` için eşzamanlı sorgular tek bir `Notify` paylaşır; yalnızca ilk çağıran ağa erişir, diğer çağıranlar uyandırıldıktan sonra aynı sonucu okur. Lider iptal edildiğinde zaman aşımı sonucu da yayımlanır; sonradan gelenler kalıcı olarak askıda kalmaz.
- Çift yığın yarışması: önce `AAAA` ve `A` eşzamanlı olarak sorgulanır; başarılı aile derhal kullanılır. `A` önce başarılı olursa diğer aile 50 milisaniyelik yakalama süresi kazanır; bir aile başarısız veya boşsa diğer aile kendi sorgu zaman aşımına kadar beklemeye devam eder, tek aile başarısızlığı nedeniyle erken vazgeçmez. Bağlantı kurulurken IPv6, IPv4 sırasıyla iç içe sıralanır; denemeler 250 milisaniyelik aralıklarla başlatılır. Tek sürmekte olan deneme başarısız olduğunda bir sonraki adres derhal başlatılır; ilk başarılı bağlantı tüm kaybeden görevleri iptal eder ve socket'lerini toplar.
- UDP ve TCP yolları: normal yanıtlar UDP üzerinden gider; `tcp` özelliği etkinleştirildiğinde ve sürücü `TcpDriver` uyguladığında, kesme işareti taşıyan yanıtlar iki baytlık uzunluk öneki olan TCP sorgusuna otomatik olarak dönüştürülür.
- Sistem yapılandırması: `load_system_cfg` `/etc/resolv.conf` ve `/etc/hosts` dosyalarını okur. Dosyalar eksik olduğunda `127.0.0.1:53` ve boş ana bilgisayar tablosuna düşülür; kum sandığı ve Miri ortamlarında davranış tutarlı kalır.

## Modül Yapısı

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ve sıkıştırılmış işaretçi koruması.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ve `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slot tablosu ve sürmekte olan sorgu birleştirme.
- `src/resolver.rs`: `Resolver`; ana bilgisayar tablosu, önbellek, UDP sorgusu ve TCP geri düşüşten sorumlu.
- `src/eyeball.rs`: adres iç içeleştirme, çift yığın çözümleme yarışması ve bağlantı kurma yarışması.
- `examples/dns_resolve.rs`: çözümleme, adres iç içeleştirme ve yarışmanın tam bir demosu.

## Kullanım Örnekleri

Aşağıdaki tamamen çalıştırılabilir örnek `examples/dns_resolve.rs` ile eşleşir:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Çözümleme Arayüzü

`Resolver::resolve` ana bilgisayar tablosu, TTL önbelleği, sürmekte olan birleştirme ve UDP sorgusu sırasıyla değer alır; istenen tipin adres listesini döndürür. Alan adları küçük harfe çevrilir ve sondaki nokta kaldırılır; IP sözdizimsel değerleri doğrudan kendilerini döndürür.

`Resolver::resolve_auto` `tcp` özelliği etkinleştirildiğinde kullanılabilir. Önce aynı UDP yolunu izler, kesme işareti alındığında otomatik olarak TCP sorgusuna geçer ve tam sonucu aynı önbelleğe yazar.

`connect_happy` da `Resolver::resolve_auto` aracılığıyla çift yığın adreslerini çözer; bu nedenle kesik UDP yanıtları önce TCP ile tamamlanır, ardından bağlantı kurma yarışmasına girilir.

`Resolver::new` sistem saatini ve varsayılan önbelleği kullanır; `Resolver::with_cache` özel önbellek kabul eder, test için veya mevcut sonuçların paylaşımı için uygundur.

## Kodlama/Çözümleme Arayüzü

`QType` `A` veya `AAAA` tipini temsil eder. `encode_query` çağıranın 512 baytlık dizisine bir özyinelemeli sorgu yazar ve uzunluğu döndürür; `decode_reply` işlem numarasını, yanıt bitlerini ve sıkıştırılmış işaretçileri doğrular; kesme işaretini, minimum TTL'yi ve adres kayıtlarını çıkarır.

## Yapılandırma Arayüzü

`DnsCfg` ad sunucusu listesini, ana bilgisayar tablosunu, tek seferlik zaman aşımını ve yeniden deneme tur sayısını saklar. Varsayılan zaman aşımı 250 milisaniye, iki yeniden deneme turu.

`parse_resolv_conf` ve `parse_host_file` saf metin ayrıştırma işlevleridir; dosya sistemine erişmez. `load_system_cfg` platform dosyalarını okuyarak yapılandırmayı doldurur; dosya bulunamazsa döngüsel sunucu ve boş ana bilgisayar tablosu korunur.

## Önbellek Arayüzü

`DnsCache` anahtarı olarak `QueryKey` kullanır ve adres listelerini saklar. `insert` saniye tabanlı TTL ile yazar, `get` okur ve LRU sırasını yeniler, `evict_expired` son kullanımı geçmiş kayıtları derhal temizler. Önbellek oluşturulduğunda çekirdek bağlamına zaten girilmişse 1 Hz geri toplama kancası otomatik olarak kaydedilir.

## Yarışma Arayüzü

`interleave_addr_li` hedef adres listesini IPv6, IPv4 sırasıyla iç içe geçiren şekilde oluşturur.

`race_resolve` iki ailenin adreslerini paralel olarak çözer; önce ulaşan aile derhal kullanılır, diğer aile 50 milisaniyelik yakalama süresi kazanır.

`race_connect` verilen aralıkla bağlantı denemelerini tek tek başlatır; ilk başarılı sonuç döndükten sonra diğer görevleri iptal eder.

`connect_happy` `tcp` özelliği etkinleştirildiğinde kullanılabilir; çözümleme, adres iç içeleştirme ve bağlantı kurma yarışmasını tek çağrıda birleştirir; kazanan akışı ve karşı taraf adresini döndürür.
