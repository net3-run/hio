[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Слой DNS-разрешения hio. Он выполняет доменные запросы в одноядерном асинхронном рантайме, больше не перекладывая синхронные блокирующие вызовы вроде `getaddrinfo` в пул потоков. Сокеты поставляются из [hio_net](https://docs.rs/hio_net), контракты драйверов ввода-вывода — из [hio_trait](https://docs.rs/hio_trait).

Пакеты запросов записываются в фиксированный стековый буфер, ответы разбираются на исходном пакете; результаты кэшируются в ядре по TTL, конкурентные запросы одного имени отправляют только один сетевой пакет. Домены двойного стека разрешаются параллельно для `A` и `AAAA` согласно RFC 8305, затем списки адресов чередуются для гонки при установлении соединения.

## Основные особенности

- Кодеки без выделений в куче: `encode_query` записывает вопрос в стековый массив на 512 байт, `decode_reply` считывает ответ на месте. Сжатые указатели допускают только строго задний прыжок; количество прыжков, граница цели и длина имени ограничены, злонамеренный циклический указатель приведёт к `PointerLoop` или `MalformedPkt`.
- Компактный кэш TTL: двунаправленный связный LRU с фиксированным пределом, слоты переиспользуются из свободного списка, после достижения предела кэш не растёт. Каждая запись хранит абсолютное время истечения, хук освобождения с частотой 1 Гц удаляет просроченные записи.
- Объединение запросов в полёте: конкурентные запросы одного `(домен, тип)` разделяют один `Notify`; к сети обращается только первый вызывающий, остальные после пробуждения читают тот же результат. При отмене лидера публикуется результат по таймауту, чтобы поздние вызывающие не зависали навсегда.
- Гонка двойного стека: сначала одновременно запрашиваются `AAAA` и `A`; успешная семья адресов используется сразу. Если `A` успешна раньше, вторая семья получает 50 мс на догон; при провале или пустом результате одной семьи вторая продолжает ждать до собственного таймаута запроса — преждевременный отказ из-за провала одной семьи не происходит. При установлении соединения адреса сортируются с чередованием IPv6 и IPv4, попытки запускаются с интервалом 250 мс; при неудаче единственной попытки в полёте сразу запускается следующий адрес, первое успешное соединение отменяет все проигравшие задачи и освобождает их сокеты.
- Два пути — UDP и TCP: обычные ответы идут по UDP; при включённом фиче `tcp` и реализации драйвером `TcpDriver` ответы с флагом усечения автоматически переключаются на TCP-запрос с двухбайтовым префиксом длины.
- Системная конфигурация: `load_system_cfg` читает `/etc/resolv.conf` и `/etc/hosts`. При отсутствии файлов используется значение по умолчанию `127.0.0.1:53` и пустая таблица хостов; поведение в песочнице и среде Miri остаётся одинаковым.

## Структура модулей

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` и защита от сжатых указателей.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` и `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, таблица слотов LRU и объединение запросов в полёте.
- `src/resolver.rs`: `Resolver`, отвечающий за таблицу хостов, кэш, UDP-запросы и переход на TCP.
- `src/eyeball.rs`: чередование адресов, гонка разрешения двойного стека и гонка при подключении.
- `examples/dns_resolve.rs`: полный пример разрешения, чередования адресов и гонки.

## Пример использования

Ниже приведён полностью исполняемый пример, соответствующий `examples/dns_resolve.rs`:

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

## Интерфейс разрешения

`Resolver::resolve` получает значение по порядку: таблица хостов → кэш TTL → объединение в полёте → UDP-запрос, возвращая список адресов запрошенного типа. Домен приводится к нижнему регистру, хвостовая точка удаляется; IP-литерал возвращается как есть.

`Resolver::resolve_auto` доступен при включённой фиче `tcp`. Сначала идёт тот же UDP-путь; получив флаг усечения, метод автоматически переключается на TCP-запрос и записывает полный результат в тот же кэш.

`connect_happy` также использует `Resolver::resolve_auto` для разрешения адресов двойного стека, поэтому усечённый UDP-ответ сначала допрашивается по TCP, затем начинается гонка при подключении.

`Resolver::new` использует системные часы и кэш по умолчанию; `Resolver::with_cache` принимает пользовательский кэш — удобно для тестов или переиспользования имеющихся результатов.

## Интерфейс кодека

`QType` обозначает `A` или `AAAA`. `encode_query` записывает рекурсивный запрос в 512-байтовый массив вызывающего и возвращает длину; `decode_reply` проверяет номер транзакции, бит ответа и сжатые указатели, извлекает флаг усечения, минимальный TTL и записи адресов.

## Интерфейс конфигурации

`DnsCfg` хранит список серверов имён, таблицу хостов, таймаут одного запроса и число попыток. Таймаут по умолчанию — 250 мс, две попытки.

`parse_resolv_conf` и `parse_host_file` — чистые функции парсинга текста без обращения к файловой системе. `load_system_cfg` читает системные файлы и заполняет конфигурацию; при отсутствии файлов сохраняются сервер на loopback и пустая таблица хостов.

## Интерфейс кэша

`DnsCache` хранит списки адресов с ключом `QueryKey`. `insert` записывает с TTL в секундах, `get` читает и обновляет порядок LRU, `evict_expired` немедленно очищает просроченные записи. При создании кэша, если уже в контексте ядра, автоматически регистрируется хук освобождения с частотой 1 Гц.

## Интерфейс гонки

`interleave_addr_li` формирует список целевых адресов с чередованием IPv6 и IPv4.

`race_resolve` параллельно разрешает адреса двух семей; прибывшая первой семья используется сразу, вторая получает 50 мс на догон.

`race_connect` последовательно запускает попытки соединения с заданным интервалом; после получения первого успешного результата остальные задачи отменяются.

`connect_happy` доступен при включённой фиче `tcp`; объединяет разрешение, чередование адресов и гонку при подключении в один вызов, возвращая победивший поток и адрес удалённого узла.
