[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ның DNS шешу қабаты. Ол домендік сұрауларды бірөзекті асинхронды орындау ортасында орындайды, `getaddrinfo` сияқты синхронды блоктаушы шақыруларды енді ағындар пулына жібермейді. Сокеттер [hio_net](https://docs.rs/hio_net) арқылы, ал жіберу-қабылдау драйверлерінің келісімі [hio_trait](https://docs.rs/hio_trait) арқылы беріледі.

Сұрау хабарламасы бекітілген стек буферіне жазылады, жауап түпнұсқа хабарламаның өзінде талданады; талдау нәтижелері TTL мерзімімен өзек ішінде кэштеледі, бір атауға параллель жасалған сұрауларда желіге тек бір хабарлама жіберіледі. Қос стекті домендер RFC 8305 бойынша `A` мен `AAAA` арқылы параллель шешіледі, содан кейін алма-кезек орналасқан мекенжайлар тізімі бойынша қосылу жарысы жүргізіледі.

## Негізгі ерекшеліктер

- Үйме жадына жүгінбейтін кодтау және декодтау: `encode_query` сұрауды 512 байттық стек массивіне жазады, `decode_reply` жауапты сол жерде оқиды. Сығу көрсеткіштеріне тек қатаң артқа секіруге рұқсат етіледі, секірулер санына, нысана шектеріне және атау ұзындығына шектеу қойылған; зиянды циклдік көрсеткіштер `PointerLoop` немесе `MalformedPkt` нәтижесін береді.
- Ықшам TTL кэші: шегі бекітілген екі байланысты LRU, слоттар бос тізімнен қайта қолданылады, кэш шегіне жеткеннен кейін өспейді. Әр жазбада мерзімі өтетін нақты уақыт сақталады, 1 Hz жинау ілгегі мерзімі өткен жазбаларды тазартады.
- Орындалып жатқан сұрауларды біріктіру: бірдей `(домен, түрі)` үшін параллель сұраулар бір `Notify` объектісін бөліседі, желіге тек бірінші шақырушы шығады, қалғандары оятылғаннан кейін бір нәтижені оқиды. Жетекші жойылған кезде де уақыт аяқталу нәтижесі жарияланады, сондықтан кейін келгендер мәңгілікке ілініп қалмайды.
- Қос стек бойынша жарыс: алдымен `AAAA` мен `A` сұраулары бір мезгілде жіберіледі, сәтті аяқталған мекенжай отбасы дереу қолданылады; `A` бірінші сәтті болса, екінші отбасыға қуып жетуге 50 миллисекунд беріледі, бір отбасы сәтсіз болса немесе бос нәтиже қайтарса, екіншісі өз сұрауының уақыты біткенше күтуін жалғастырады, бір отбасының сәтсіздігіне байланысты мерзімінен бұрын бас тартылмайды. Қосылу кезінде IPv6 және IPv4 мекенжайлары алма-кезек реттеледі, әрекеттер 250 миллисекунд аралықпен басталады; жалғыз орындалып жатқан әрекет сәтсіз аяқталса, келесі мекенжайға қосылу дереу басталады, ал алғашқы сәтті қосылым ұтылған тапсырмалардың бәрін тоқтатып, олардың сокеттерін босатады.
- UDP және TCP жолдары: қалыпты жауаптар UDP арқылы өңделеді; `tcp` мүмкіндігі қосылып, драйвер `TcpDriver` іске асырғанда, кесілу белгісі бар жауап алынса, сұрау автоматты түрде екі байттық ұзындық префиксі бар TCP сұрауына ауыстырылады.
- Жүйелік конфигурация: `load_system_cfg` `/etc/resolv.conf` және `/etc/hosts` файлдарын оқиды. Файлдар болмаса, әдепкі ретінде `127.0.0.1:53` мекенжайы мен бос хосттар кестесі қолданылады, құмсалқыш пен Miri орталарында да әрекет бірдей сақталады.

## Модуль құрылымы

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` және сығу көрсеткіштеріне қатысты қорғаныс.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` және `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU слоттар кестесі және орындалып жатқан сұрауларды біріктіру.
- `src/resolver.rs`: `Resolver`, хосттар кестесіне, кэшке, UDP сұрауларына және TCP-ге ауысуға жауап береді.
- `src/eyeball.rs`: мекенжайларды алма-кезек орналастыру, қос стекті шешу жарысы және қосылу жарысы.
- `examples/dns_resolve.rs`: шешуді, мекенжайларды алма-кезек орналастыруды және жарысты толық көрсетеді.

## Пайдалану мысалы

Төмендегі толық жұмыс істейтін мысал `examples/dns_resolve.rs` файлына сәйкес келеді:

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

## Шешу интерфейсі

`Resolver::resolve` мәндерді хосттар кестесі, TTL кэші, орындалып жатқан сұрауларды біріктіру, UDP сұрауы ретімен іздейді және сұралған түрдегі мекенжайлар тізімін қайтарады. Домен атаулары кіші әріптерге айналдырылып, соңындағы нүкте алынып тасталады; IP литералдары өз қалпында қайтарылады.

`Resolver::resolve_auto` `tcp` мүмкіндігі қосылғанда қол жетімді. Ол алдымен сол UDP жолынан өтеді, кесілу белгісін алғаннан кейін автоматты түрде TCP сұрауына ауысады және толық нәтижені сол кэшке жазады.

`connect_happy` де қос стекті мекенжайларды `Resolver::resolve_auto` арқылы шешеді, сондықтан кесілген UDP жауабы алынса, алдымен TCP арқылы толық нәтиже алынады, содан кейін ғана қосылу жарысына өтіледі.

`Resolver::new` жүйелік сағат пен әдепкі кэшті қолданады; `Resolver::with_cache` тестілеуге немесе бар нәтижелерді бөлісуге ыңғайлы арнайы кэшті қабылдайды.

## Кодтау және декодтау интерфейсі

`QType` `A` немесе `AAAA` мәнін білдіреді. `encode_query` шақырушының 512 байттық массивіне рекурсивті сұрау жазып, оның ұзындығын қайтарады; `decode_reply` транзакция нөмірін, жауап битін және сығу көрсеткіштерін тексеріп, кесілу белгісін, ең кіші TTL мәнін және мекенжай жазбаларын шығарады.

## Конфигурация интерфейсі

`DnsCfg` атау серверлерінің тізімін, хосттар кестесін, жеке сұраудың күту уақыты шегін және қайталау айналымдарының санын сақтайды. Әдепкі уақыт шегі 250 миллисекунд, қайталау екі айналымнан тұрады.

`parse_resolv_conf` мен `parse_host_file` — файл жүйесіне жүгінбейтін, тек мәтінді талдайтын функциялар. `load_system_cfg` платформа файлдарын оқып, конфигурацияны толтырады; файлдар болмаса, loopback сервері мен бос хосттар кестесі сақталады.

## Кэш интерфейсі

`DnsCache` мекенжай тізімдерін `QueryKey` кілті бойынша сақтайды. `insert` секундпен берілген TTL арқылы жазады, `get` оқып, LRU ретін жаңартады, `evict_expired` мерзімі өткен жазбаларды дереу тазартады. Кэш өзек контекстінде құрылса, 1 Hz жинау ілгегі автоматты түрде тіркеледі.

## Жарыс интерфейсі

`interleave_addr_li` IPv6 және IPv4 мекенжайларын алма-кезек орналастырып, мақсатты мекенжайлар тізімін құрады.

`race_resolve` екі отбасының мекенжайларын параллель шешеді, бірінші дайын болған отбасы дереу қолданылады, екіншісіне қуып жетуге 50 миллисекунд беріледі.

`race_connect` берілген аралықпен қосылу әрекеттерін бір-бірден бастайды, алғашқы сәтті нәтиже қайтарылғаннан кейін қалған тапсырмаларды тоқтатады.

`connect_happy` `tcp` мүмкіндігі қосылғанда қол жетімді, шешуді, мекенжайларды алма-кезек орналастыруды және қосылу жарысын бір шақыруға біріктіріп, жеңімпаз ағын мен қарсы жақтың мекенжайын қайтарады.
