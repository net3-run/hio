[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ს DNS გარბენის ფენა. ერთი ბირთვული ასინქრონული რანაიმის შიგნით ახორციელებს დომენის კვალს, აღარ გდის `getaddrinfo`-ის მსგავს სინქრონულ ბლოკირებულ გამოძახებებს თრედი-პულებში. სოკეტი მოდის [hio_net](https://docs.rs/hio_net)-დან, ხოლო ჩასმის/გადაცვლის დრაივერის შეთანხმება [hio_trait](https://docs.rs/hio_trait)-დან.

ზუბდის პაკეტი იწერება ფიქსირებულ სტეკის ბუფერში, პასუხი საწყის პაკეტზე ანალიზდება; შედეგები TTL-ის მიხედვით ბირთვში იკეშებიან, ამიტომ ერთსა და იმავე სახელწოდების პარალელური მოთხოვნები მხოლოდ ერთ მარშუტულ პაკეტს გასცემენ. ორმაგი სტექის დომენი RFC 8305-ის მიხედვით პარალელურად კვავს `A` და `AAAA` ტიპებს, შემდეგ შეხურებულ მისამართთა სიაზე დაკავშირების დარბას ახორციელებს.

## ძირითადი მახასიათებლები

- ჰეპის შეერთების გარეშე კოდირება/დეკოდირება: `encode_query` კითხვას 512 ბაიტიან სტეკის მასივში წერს, `decode_reply` პასუხს ადგილზე ანალიზის. შეკუმშვის საჩვენებლები მხოლოდ მკაცრად უკანა ხტუნვას აკმაყოფილებს; ხტუნვების რაოდენობას, სამიზნის საზღვრებსა და სახელწოდების სიგრძეს აქვს ზღვრები. მავნე ციკლური საჩვენებლები `PointerLoop`-ს ან `MalformedPkt`-ს მიიღებენ.
- სიმკვრივეთი TTL კეში: ფიქსირებული ზღვრის ორმაგი ბმული LRU; ოთახები თავისუფალი ბმულის ჯაჭვიდან იხმარება, კეშის ზღვრის მიაღწევის შემდეგ აღარ იზრდება. თითოეული ჩანაწერი აბსოლუტურ ამოღების წარმუხს ინახავს, 1 Hz რეკლამაციის კრჩქა ამოღებულ ჩანაწერებს წაშლის.
- მიმდინარე მოთხოვნების გაერთიანება: ერთი და იმავე `(დომენი, ტიპი)`-ს პარალელური მოთხოვნები ერთ `Notify`-ს აზიარებენ; მხოლოდ პირველი გამომწერის ხვდება ქსელს, დანარჩენი გამომწერები გამოღვიძების შემდეგ იმავე შედეგს იკითხვენ. ლიდერის გაუქმებისას ასევე გამოიყავს დროის ამოფარცილის შედეგი, მოგვიანებით მობილენები გარდამწყვეტი შეჩერებით აღარ უნდა ჩერდნენ.
- ორმაგი სტექის დარბა: პარალელურად კვავს `AAAA` და `A`; წარმატებული ოჯახი立აღმდეგვევ იყენება. `A`-ს წარმატების შემთხვევაში მეორე ოჯახს 50 მწამ. მიწდომის დრო მიეცემა; ერთი ოჯახის წარუმატებლობის ან ცარილობისას მეორე უწყებს იმსაჯვას მისივე მოთხოვნის დროის ამოფარცილამდე, ერთი ოჯახის წარმატების გამო ადრეულდარბაში არ ხდება. დაკავშირებისას IPv6-ის, IPv4-ის შეხურული თანმიმდევრობით, 250 მწამ. ინტერვალის დაწყებით მცდელობები ხდება; ერთადერთი მიმდინარე მცდელობის წარუმატებლობისას მყისიერად იწყება შემდეგი მისამართი, პირველი წარმატებული კავშირი ყველა გამარხულ ამოცანას გააუქმებს და მათ სოკეტებს დააბრუნებს.
- UDP და TCP — ორი მარშუტი: ჩვეულებრივი პასუხები UDP-ით მიდის; `tcp` თავისებურების ჩართულობის და დრაივერის `TcpDriver`-ის ახორციელების შემთხვევაში, მკვეთრი მონიშნით აღჭურვილი პასუხები ავტომატურად ორბაიტიანი სიგრძის წინაწერით TCP ზუბდებში ბორბალდება.
- სისტემური კონფიგურაცია: `load_system_cfg` კითხულობს `/etc/resolv.conf`-ს და `/etc/hosts`-ს. ფაილების არარსებობისას `127.0.0.1:53`-ზე და ცარიელ მასპინძელთა ცხრილზე მიდის; სანდო (sandbox) და Miri გარემოებებში ქცევა თანმიმდევრობით იგივე რჩება.

## მოდულების სტრუქტურა

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` და შეკუმშვის საჩვენებლების დაცვა.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` და `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU ოთახთა ცხრილი და მიმდინარე მოთხოვნების გაერთიანება.
- `src/resolver.rs`: `Resolver` — პასუხისმგებელი მასპინძელთა ცხრილის, კეშის, UDP ზუბდებისა და TCP უკან დაბრუნებისთვის.
- `src/eyeball.rs`: მისამართთა შეხურება, ორმაგი სტექის გარბენის დარბა და დაკავშირების დარბა.
- `examples/dns_resolve.rs`: სრული დემონსტრაცია — გარბენა, მისამართთა შეხურება და დარბა.

## გამოყენების მაგალითები

შემდეგი სრულად გაშვებადი მაგალითი შეესაბამება `examples/dns_resolve.rs`:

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

## გარბენის ინტერფეისი

`Resolver::resolve` მასპინძელთა ცხრილით, TTL კეშით, მიმდინარე გაერთიანებით, UDP ზუბდებით თანმიმდევრობით იღებს მნიშვნელობას და მოთხოვნის ტიპის მისამართთა სიას დააბრუნებს. დომენის სახელწოდებები ერთიანდება მცირე ასოებად და ბოლო წერტილი მოიშლება; IP ლიტერალები პირდაპირ საკუთარ თავს დააბრუნებენ.

`Resolver::resolve_auto` `tcp` თავისებურების ჩართულობისას ხელმისაწვდომია. პირველ რიგში ივლით იმავე UDP მარშუტს; მკვეთრი მონიშნის მიღების შემდეგ ავტომატურად TCP ზუბდებზე გადის და სრულ შედეგს იმავე კეშიში წერს.

`connect_happy` ასევე `Resolver::resolve_auto`-ს მეშვეობით აკვავებს ორმაგი სტექის მისამართებს, ამიტომ მკვეთრი UDP პასუხები ჯერ TCP-ით დასრულდება, შემდეგ გადავა დაკავშირების დარბაზე.

`Resolver::new` იყენებს სისტემურ საათს და გუბირდებულ კეშს; `Resolver::with_cache` იღებს პირადულ კეშს, ტესტირების ან არსებული შედეგების გაზიარებისთვის.

## კოდირების/დეკოდირების ინტერფეისი

`QType` წარმოადგენს `A` ან `AAAA`-ს. `encode_query` გამომწერის 512 ბაიტიან მასივში ერთ რეკურსიულ ზუბდს წერს და სიგრძეს დააბრუნებს; `decode_reply` ვალიდირებს ტრანზაქციის ნომერს, პასუხის ბიტებს და შეკუმშვის საჩვენებლების, ამოღებს მკვეთრი მონიშნს, მინიმალურ TTL-ს და მისამართთა ჩანაწერებს.

## კონფიგურაციის ინტერფეისი

`DnsCfg` ინახავს სახელწიფოს სერვერების სიას, მასპინძელთა ცხრილს, ერთი მცდელობის დროის ამოფარცილს და გამეორების გადს. გუბირდებული დროის ამოფარცილი 250 მწამ. არის, გორჯული გამეორება.

`parse_resolv_conf` და `parse_host_file` ზუსტ ტექსტურ ანალიზის ფუნქციებია, ფაილური სისტემისკენ არ მიდიან. `load_system_cfg` კითხულობს პლატფორმის ფაილებს და კონფიგურაციაში შეიყვანება; ფაილების არარსებობისას loopback სერვერი და ცარიელი მასპინძელთა ცხრილი ინახება.

## კეშის ინტერფეისი

`DnsCache` `QueryKey`-ს კლავიშად ინახავს მისამართთა სიას. `insert` წამის დონის TTL-ით წერს, `get` კითხულობს და LRU თანმიმდევრობას განაახლებს, `evict_expired` მყისიერად წაშლის ამოღებულ ჩანაწერებს. კეშის შექმნისას, თუ უკვე ბირთვულ კონტექსტშია, ავტომატურად რეგისტრირდება 1 Hz რეკლამაციის კრჩქა.

## დარბის ინტერფეისი

`interleave_addr_li` IPv6-ის, IPv4-ის შეხურული თანმიმდევრობით ქმნის სამიზნე მისამართთა სიას.

`race_resolve` პარალელურად აკვავს ორ ოჯახს; პირველად მიღწეული ოჯახი立აღმდეგვევ იყენება, მეორე ოჯახს 50 მწამ. მიწდომის დრო მიეცემა.

`race_connect` მოცემული ინტერვალის მიხედვით ექი ექიმ დაკავშირების მცდელობას იწყებს; პირველი წარმატებული შედეგის დაბრუნებისას დანარჩენ ამოცანებს გააუქმებს.

`connect_happy` `tcp` თავისებურების ჩართულობისას ხელმისაწვდომია; გარბენას, მისამართთა შეხურებას და დაკავშირების დარბას ერთი გამოძახებით აერთიანებს და გამარჯვებულ ნაკარს და მეზობლის მისამართს დააბრუნებს.
