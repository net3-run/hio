[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-nun DNS həll qatı. O, tək nüvəli assinxron işləmə mühitində domen adları sorğularını həyata keçirir, daha artıq `getaddrinfo` kimi sinxron bloklu çağırışları iş parçacığı havuzuna tapşırılmır. Soketlər [hio_net](https://docs.rs/hio_net) kitabxanasından, göndərmə/alan sürücü müqaviləsi isə [hio_trait](https://docs.rs/hio_trait) kitabxanasından gəlir.

Sorğu paketləri sabit stek buferinə yazılır, cavablar orijinal paket üzərində təhlil olunur; təhlil nəticələri TTL-ə görə nüvə daxili keşdə saxlanılır, eyni adlı paralel sorğular yalnız bir şəbəkə paketi göndərir. Çift protokol stekli domen adları RFC 8305-ə uyğun paralel şəkildə `A` və `AAAA` sorğuları həyata keçirilir, daha sonra növbəli ünvan siyahısı ilə yarışıqlı bağlantı qurulur.

## Əsas xüsusiyyətlər

- Keçidlə birləşdirmədən kodlaşdırma/dekodlaşdırma: `encode_query` sorğunu 512 baytlı stek massivinə yazır, `decode_reply` cavabı yerində oxuyur. Kompress edilmiş kursör yalnız qatı şəkildə arxaya irəliləməyə icazə olunur; sıçrayış sayı, hədəf sərhədi və ad uzunluğu sərhədlərə malikdir, zərərli dövrü kursör `PointerLoop` və ya `MalformedPkt` xətasi verir.
- Kompakt TTL keşi: sabit limitli ikiqat zəncirli LRU, slotlar boş zəncirdən təkrar istifadə olunur, keş həddə çatdıqda artıq böyümür. Hər bir qeyd mütləq qərar günü vaxtını qeyd edir, 1 Hz azad etmə xutu qərar günü keçmiş qeydləri təmizləyir.
- Yolüstə sorğu birləşdirməsi: eyni `(domen, növ)` üçün paralel sorğular bir `Notify`-ni ortaq istifadə edir, yalnız ilk çağıran şəxs şəbəkəyə müraciət edir, digər çağırışlar oyanandan sonra eyni nəticəni oxuyur. Lider ləğv edildikdə qərar günü nəticəsi də yayımlanır, daha sonra gələn şəxslər sonsuz gözləmədə qalmır.
- Çift protokol stekli yarış: əvvəlcə `AAAA` və `A` sorğuları eyni zamanda göndərilir, uğurlu olan qrup dərhal istifadə olunur; `A` əvvəl uğurlu olduqda digər qrupa 50 millisekund təqib vaxtı verilir, bir qrup uğursuz olduqda və ya boş olduqda digər qrup öz sorğu qərar gününə qədər gözləməyə davam edir, tək qrup uğursuzluğu səbəbindən əvvəlcədən tərk etmir. Bağlantı qurduqda IPv6, IPv4 növbəli sıralanır, 250 millisekund aralıqla cəhdlər başlatılır; yeganə yolüstə cəhd uğursuz olduqda dərhal növbəti ünvan başlatılır, ilk uğurlu bağlantı bütün uduzmuş tapşırıqları ləğv edir və onların soketlərini qaytarır.
- UDP və TCP iki yol: adi cavablar UDP ilə ötürülür; `tcp` xüsusiyyəti aktivdir və sürücü `TcpDriver`-ı həyata keçirirsə, kəsik flagı olan cavablar avtomatik olaraq iki baytlı uzunluq prefiksi ilə TCP sorğusuna çevrilir.
- Sistem konfiqurasiyası: `load_system_cfg` `/etc/resolv.conf` və `/etc/hosts` fayllarını oxuyur. Fayllar mövcud olmadıqda `127.0.0.1:53` və boş host cədvəlinə qaytarılır, qum qutusu və Miri mühitlərində davranış eyni qalır.

## Modul quruluşu

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` və kompress edilmiş kursör qorunması.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` və `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slot cədvəli və yolüstə sorğu birləşdirməsi.
- `src/resolver.rs`: `Resolver` — host cədvəli, keş, UDP sorğuları və TCP geriyaxtalanmasını idarə edir.
- `src/eyeball.rs`: ünvan növbələməsi, çift protokol stekli həll yarışı və bağlantı yarışı.
- `examples/dns_resolve.rs`: həll, ünvan növbələməsi və yarışın tam nümayişi.

## İstifadə nümunələri

Aşağıdakı tam işlək nümunə `examples/dns_resolve.rs` faylına uyğundur:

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

## Həll interfeysi

`Resolver::resolve` host cədvəli, TTL keşi, yolüstə birləşdirmə, UDP sorğu sırası ilə dəyər əldə edir, istənilən növün ünvan siyahısını qaytarır. Domen adları birmənalı kiçik hərflərə çevrilir və sonunda nöqtə silinir; IP litirallı özü qaytarılır.

`Resolver::resolve_auto` `tcp` xüsusiyyəti aktiv olduqda mövcuddur. Əvvəlcə eyni UDP yolundan keçir, kəsik flagı aldıqdan sonra avtomatik olaraq TCP sorğusuna keçir və tam nəticəni eyni keşə yazır.

`connect_happy` eyni şəkildə `Resolver::resolve_auto` vasitəsilə çift protokol stekli ünvanları həll edir, ona görə kəsik UDP cavabı əvvəlcə TCP ilə tamamlandıqdan sonra bağlantı yarışına daxil olur.

`Resolver::new` sistem saatı və standart keşdən istifadə edir; `Resolver::with_cache` müəyyən keşi qəbul edir, testlərdə və mövcud nəticələri ortaq istifadə üçün əlverişlidir.

## Kodlaşdırma/dekodlaşdırma interfeysi

`QType` `A` və ya `AAAA`-nı ifadə edir. `encode_query` çağırıcının 512 baytlı massivində rekursiv sorğu yazır və uzunluğu qaytarır; `decode_reply` məsələ nömrəsini, cavab bitini və kompress edilmiş kursörü yoxlayır, kəsik flagını, minimum TTL-i və ünvan qeydlərini çıxarır.

## Konfiqurasiya interfeysi

`DnsCfg` ad serverlərinin siyahısını, host cədvəlini, tək qərar gününü və təkrarlanma dövrü sayını saxlayır. Standart qərar günü 250 millisekund, təkrarlanma iki dövr.

`parse_resolv_conf` və `parse_host_file` təmiz mətn təhlili funksiyalarıdır, fayl sisteminə müraciət etmir. `load_system_cfg` platforma fayllarını oxuyub konfiqurasiyaya doldurur; fayl mövcud olmadıqda loopback server və boş host cədvəli saxlanılır.

## Keş interfeysi

`DnsCache` `QueryKey` əsas kimi ünvan siyahılarını saxlayır. `insert` saniyə səviyyəli TTL ilə yazır, `get` oxuyub LRU ardıcıllığını təzələyir, `evict_expired` qərar günü keçmiş qeydləri dərhal təmizləyir. Keş yaradıldıqda artıq nüvə kontekstindədirlərsə, 1 Hz azad etmə xutu avtomatik qeyd olunur.

## Yarış interfeysi

`interleave_addr_li` IPv6, IPv4 növbəli şəkildə hədəf ünvan siyahısı yaradır.

`race_resolve` iki qrup ünvanını paralel həll edir, əvvəlcə gələn qrup dərhal istifadə olunur, digər qrupa 50 millisekund təqib vaxtı verilir.

`race_connect` verilmiş aralıqla bağlantı cəhdlərini ardıcıl başlatır, ilk uğurlu nəticə qaytarıldıqdan sonra qalan tapşırıqlar ləğv olunur.

`connect_happy` `tcp` xüsusiyyəti aktiv olduqda mövcuddur, həll, ünvan növbələməsi və bağlantı yarışı bir çağırışda birləşdirir, qalib axını və qarşı ünvanı qaytarır.
