[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Шар розв'язання DNS для hio. Виконує запити доменів у одноядерному асинхронному рантаймі, більше не передає синхронні блокуючі виклики, наприклад `getaddrinfo`, у пул потоків. Сокети надходять з [hio_net](https://docs.rs/hio_net), контракт драйвера обміну — з [hio_trait](https://docs.rs/hio_trait).

Запитні пакети записуються у фіксований стек-буфер, відповідь розкодується поверх того ж пакета; результат розв'язання кешується в ядрі за TTL, а паралельні запити з однаковою назвою надсилають лише один мережевий пакет. Двосімейні домени розв'язуються паралельно `A` та `AAAA` відповідно до RFC 8305, а потім — з чергуванням адрес для гонки підключення.

## Основні особливості

- Кодування та розкодування без конкатенації у кучі: `encode_query` записує запит у масив на стеку розміром 512 байтів, `decode_reply` читає відповідь на місці. Стислі вказівники дозволяють лише суворі зворотні стрибки; кількість стрибків, межі цілі та довжина імен обмежені; злі циклічні вказівники призведуть до `PointerLoop` або `MalformedPkt`.
- Компактний кеш TTL: двоспр'яжений LRU з фіксованим лімітом; слоти перевидаються зі вільного зв'язкового списку, після досягнення межі кеш більше не розширюється. Кожен запис зберігає абсолютний час завершення дії, гачок прибирання сміття з частотою 1 Гц очищує простречені записи.
- Об'єднання запиту в дорозі: паралельні запити з тим самим `(домен, тип)` спільно користуються одним `Notify`; лише перший викликач звертається до мережі, решта після прокидання читають той самий результат. Якщо лідера скасовано, публікується результат таймауту, а запізнилі виклики не зависають безстроково.
- Гонка двосімейного розв'язання: спочатку одночасно запитується `AAAA` та `A`; успішна сім'я використовується негайно. Якщо `A` успішна за раніше, інша сім'я отримує 50 мс на доголку; якщо одна сім'я не вдалася або пуста, інша чекає до власного таймауту запиту, не зречуючись достроково через невдачу однієї сім'ї. Під підключенням адреси чергуються у порядку IPv6, IPv4; спроби запущаються з інтервалом 250 мс. Якщо єдина спроба в дорозі не вдалася, негайно запускається наступна адреса; перше успішне з'єднання скасовує всі програшні завдання та звільняє їхні сокети.
- Два шляхи — UDP і TCP: звичайні відповіді йдуть через UDP; якщо ввімкнено функцію `tcp` і драйвер реалізує `TcpDriver`, відповіді з прапорцем обрізання автоматично перетворюються на TCP-запит із двобайтовим префіксом довжини.
- Системне налаштування: `load_system_cfg` читає `/etc/resolv.conf` та `/etc/hosts`. При відсутності файлів використовується запасний варіант `127.0.0.1:53` і порожня таблиця хостів; поведінка в пісочниці та в Miri лишається однаковою.

## Структура модулів

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` та захист від стислених вказівників.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` та `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, таблиця слотів LRU та об'єднання запиту в дорозі.
- `src/resolver.rs`: `Resolver` — відповідає за таблицю хостів, кеш, UDP-запити та відступ на TCP.
- `src/eyeball.rs`: чергування адрес, гони двосімейного розв'язання та гони підключення.
- `examples/dns_resolve.rs`: повна демонстрація розв'язання, чергування адрес і гон.

## Приклад використання

Нижче наведено повний робочий приклад, що відповідає `examples/dns_resolve.rs`:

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

## Інтерфейс розв'язання

`Resolver::resolve` отримує значення у послідовності: таблиця хостів, кеш TTL, об'єднання в дорозі, UDP-запит; повертає список адрес запитуваного типу. Домен уніфіковано переводиться в нижній регістр, хвостова крапка прибирається; IP-літерал повертає себе безпосередньо.

`Resolver::resolve_auto` доступне, якщо ввімкнено функцію `tcp`. Спочатку воно йде тим самим UDP-шляхом; отримавши прапорець обрізання, автоматично перемкнується на TCP-запит і записує повний результат у той самий кеш.

`connect_happy` також розв'язує двосімейні адреси через `Resolver::resolve_auto`, тому обрізані UDP-відповіді спочатку доповнюються через TCP, а потім входить у гони підключення.

`Resolver::new` використовує системний годинник і типовий кеш; `Resolver::with_cache` приймає власний кеш, що полегшує тестування або спільне використання наявних результатів.

## Інтерфейс кодування/розкодування

`QType` позначає `A` або `AAAA`. `encode_query` записує рекурсивний запит у масив на 512 байтів викликаючого і повертає довжину; `decode_reply` перевіряє номер транзакції, біти відповіді та стислі вказівники, виділяє прапорець обрізання, мінімальний TTL і записи адрес.

## Інтерфейс налаштування

`DnsCfg` зберігає список іменних серверів, таблицю хостів, таймаут на один запит і кількість раундів повторних спроб. Типовий таймаут — 250 мс, повторних раундів — два.

`parse_resolv_conf` та `parse_host_file` — це функції чистого текстового розбору, які не звертаються до файлової системи. `load_system_cfg` читає платформи файли і заповнює налаштування; якщо файлів немає, зберігається зворотний сервер і порожня таблиця хостів.

## Інтерфейс кешу

`DnsCache` зберігає списки адрес за ключем `QueryKey`. `insert` записує з TTL у секундах, `get` читає і оновлює порядок LRU, `evict_expired` негайно прибирає простречені записи. Якщо кеш створено вже в контексті ядра, автоматично реєструється гачок прибирання з частотою 1 Гц.

## Інтерфейс гон

`interleave_addr_li` генерує список цільових адрес у порядку чергування IPv6, IPv4.

`race_resolve` паралельно розв'язує обидві сім'ї адрес; перша, що приходить, використовується негайно, інша отримує 50 мс на доголку.

`race_connect` запускає спроби підключення по одному з зазначеним інтервалом; після повернення першого успішного результату скасовує решту завдань.

`connect_happy` доступне, якщо ввімкнено функцію `tcp`; об'єднує розв'язання, чергування адрес і гони підключення в один виклик, повертає виграшний потік та адресу протилежного кінця.
