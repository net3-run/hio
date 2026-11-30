[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

ຊັ້ນການແກ້ໄຂ DNS ຂອງ hio. ໃນ runtime ແອັສແຊັນໄຊຄູກໍ້ດຽວ, ມັນສຳເລັດການສອບຖາມໂດເມັນໂດຍບໍ່ສົ່ງການເອີ້ນແບບ blocking ສິງກຣີວ ເຊັ່ນ `getaddrinfo` ເຂົ້າໄປໃນ thread pool. socket ມາຈາກ [hio_net](https://docs.rs/hio_net), ສັນຍາ driver ການຮັບ-ສົ່ງມາຈາກ [hio_trait](https://docs.rs/hio_trait).

ພວກເຊັນ query ຖືກຂຽນລົງໃນ stack buffer ເກາະ, response ຖືກ parse ໃນພວກເຊັນເດີມ; ຜົນການແກ້ໄຂຖືກຖ້ວຍໄວ້ໃນ cache ຕາມ TTL ຢູ່ໃນ core, query ແບບ concurrent ທີ່ມີຊື່ດຽວກັນຈະສົ່ງພວກເຊັນເຄືອຂ່າຍພຽງຄັ້ງດຽວ. ໂດເມັນ dual-stack ຖືກ parse ແບບ parallel ຕາມ RFC 8305 ຕັ້ງ `A` ກັບ `AAAA`, ຈາກນັ້ນໃຊ້ລາຍການ address ແບບຂ້າມກັນເພື່ອແຂ່ງເສັມ connection.

## ຂໍ້ເອກະລັກຫຼັກ

- ການ encode/decode ທີ່ບໍ່ໃຊ້ heap: `encode_query` ຂຽນ question ລົງໃນ stack array ຂະໜາດ 512 byte, `decode_reply` ຕັດສອບ response ໃນທີ່ດຽວ. compression pointer ກຳນົດໃຫ້ກະແດງພຽງທາງຫຼັງພໍດີ, ຈຳນວນຄ້າງ, ຂອບເຂດເປົ້າໝາຍ ແລະ ຄວາມຍາວຊື່ມີ ceiling ຕັ້ງ, pointer loop ທີ່ມີພາດຈະໄດ້ຮັບ `PointerLoop` ຫຼື `MalformedPkt`.
- TTL cache ສະໜິດ: doubly-linked LRU ທີ່ມີ ceiling ເກາະ, slot ຖືກຖອນໃຊ້ຈາກ free list, ຫຼັງຈາກຮອດ ceiling ຈະບໍ່ຂະຫຍາຍຕໍ່. ລາຍການແຕ່ລະຕົວບອກໄລຍະ expire ເກນ, 1 Hz eviction hook ຈະລ້າລາຍການທີ່ໝົດອາຍຸ.
- ການຮວບຮວມ query ທີ່ກຳລັງດຳເນີນ: query ແບບ concurrent ທີ່ມີ `(ໂດເມັນ, ປະເພດ)` ເດີມກັນຈະແບ່ງຫຼາຍ `Notify` ດຽວ, ຜູ້ເອີ້ນທຳອິດເທົ່ານັ້ນຈະເຂົ້າເຖິງເຄືອຂ່າຍ, ຜູ້ເອີ້ນອື່ນຈະອ່ານຜົນດຽວກັນຫຼັງຈາກຖືກ wake. ເມື່ອ leader ຖືກ cancel, ຜົນ timeout ຈະຖືກ publish ເຊັ່ນດຽວກັນ, ຜູ້ມາຫຼັງຈະບໍ່ hang ຄົງ.
- ການແຂ່ງ dual-stack: ສອບຖາມ `AAAA` ແລະ `A` ທັງສອງຖ້ວມກັນກ່ອນ, ແກນທີ່ສຳເລັດຈະຖືກໃຊ້ທັນທີ; ເມື່ອ `A` ສຳເລັດກ່ອນ, ແກນອື່ນຈະໄດ້ຮັບ 50 millisecond ເພື່ອຂັບຕໍ່, ເມື່ອແກນດຽວລົ້ມ ຫຼື ໜ້າວ່າ, ແກນອື່ນຈະຕໍ່ສູງຮອດ timeout ຂອງ query ຂອງມັນເອງ, ບໍ່ຍອມພາຍໃນເຫດການລົ້ມຂອງແກນດຽວ. ເມື່ອເສັມ connection, ລາຍການ address ຖືກວາງຮຽງແບບ IPv6, IPv4 ຂ້າມກັນ, ເລີ່ມລອງແຕ່ລະຕົວດ້ວຍ interval 250 millisecond; ເມື່ອ in-flight attempt ດຽວລົ້ມ, ຈະເລີ່ມ address ຕໍ່ໄປທັນທີ, ຜົນສຳເລັດທຳອິດຈະ cancel ທຸກໆຕົວທີ່ຍາບ ແລະ ຖອນ socket ຂອງມັນ.
- ເສັ້ນທາງ UDP ແລະ TCP ສອງແບບ: response ເລື້ອຍໆໄປທາງ UDP; ເມື່ອ active feature `tcp` ແລະ driver ຕັ້ງ `TcpDriver`, response ທີ່ມີ truncated flag ຈະປ່ຽນເປັນ TCP query ທີ່ມີ two-byte length prefix ອັດຕະໂນມັດ.
- ການຕັ້ງຄວາມລະບົບ: `load_system_cfg` ຕັດສອບ `/etc/resolv.conf` ແລະ `/etc/hosts`. ເມື່ອໄຟລ໌ບໍ່ມີ, ຈະ fallback ເປັນ `127.0.0.1:53` ແລະ ຕາຕະລາງ host ໜ້າ, ໃນ sandbox ແລະ Miri ສະພາບການຈະເປັນດຽວກັນ.

## ໂຄງສ້າງ module

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ແລະ ການປ້ອງກັນ compression pointer.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ແລະ `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slot table ແລະ ການຮວບຮວມ query ທີ່ກຳລັງດຳເນີນ.
- `src/resolver.rs`: `Resolver`, ຫ້າງດູແລຕາຕະລາງ host, cache, UDP query ແລະ TCP fallback.
- `src/eyeball.rs`: ລາຍການ address ແບບຂ້າມກັນ, ການແຂ່ງ parse dual-stack ແລະ ການແຂ່ງເສັມ connection.
- `examples/dns_resolve.rs`: ຕົວຢ່າງຄົບຖ້ວນສະແດງການແກ້ໄຂ, ລາຍການ address ແບບຂ້າມກັນ ແລະ ການແຂ່ງ.

## ຕົວຢ່າງການໃຊ້

ຕົວຢ່າງຄົບຖ້ວນທີ່ run ໄດ້ຕໍ່ໄປນີ້ເຊື່ອມກັບ `examples/dns_resolve.rs`:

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

## API ການແກ້ໄຂ

`Resolver::resolve` ຕາມລຳດັບຕາຕະລາງ host, TTL cache, ການຮວບຮວມ in-flight, UDP query, ກັບຄືນລາຍການ address ທີ່ຕ້ອງການປະເພດ. ໂດເມັນຈະຖືກປ່ຽນເປັນ lowercase ແລະ ຫານຈຸດທ້າຍ; IP literal ຈະກັບຄືນຕົວມັນເອງ.

`Resolver::resolve_auto` ໃຊ້ໄດ້ເມື່ອ active feature `tcp`. ມັນໄປເສັ້ນ UDP ດຽວກ່ອນ, ເມື່ອຮັບ truncated flag ຈະປ່ຽນໃຊ້ TCP query ອັດຕະໂນມັດ, ແລະ ຂຽນຜົນຄົບໃສ່ cache ດຽວກັນ.

`connect_happy` ກໍ່ຜ່ານ `Resolver::resolve_auto` ເພື່ອແກ້ໄຂ address dual-stack, ດັ່ງນັ້ນ truncated UDP response ຈະໄປ TCP ກ່ອນ, ຈາກນັ້ນຈຶ່ງເຂົ້າການແຂ່ງເສັມ connection.

`Resolver::new` ໃຊ້ system clock ແລະ cache ແບບ default; `Resolver::with_cache` ຮັບ cache ຂອງຕົນເອງ, ລາບສຳລັບການ test ຫຼື ແບ່ງຫຼາຍຜົນທີ່ມີແລ້ວ.

## API encode/decode

`QType` ສະແດງ `A` ຫຼື `AAAA`. `encode_query` ຂຽນ recursive query ຕົວໃນ 512 byte array ຂອງ caller ແລະ ກັບຄືນຄວາມຍາວ; `decode_reply` ຕັກສອບ transaction ID, response bit ແລະ compression pointer, ຕັດເອົາ truncated flag, minimum TTL ແລະ address records.

## API ການຕັ້ງຄວາມ

`DnsCfg` ຖ້ວຍ name server list, ຕາຕະລາງ host, timeout ຕໍ່ໂຕ ແລະ ຈຳນວນ retry rounds. Default timeout 250 millisecond, retry ສອງຮອບ.

`parse_resolv_conf` ແລະ `parse_host_file` ເປັນ text parsing ຟັງຊັນເທົ່ານັ້ນ, ບໍ່ເຂົ້າເຖິງ filesystem. `load_system_cfg` ຕັດສອບໄຟລ໌ platform ແລະ ໃສ່ຄວາມຕັ້ງ; ເມື່ອໄຟລ໌ບໍ່ມີ, ຈະຮັກສາ loopback server ແລະ ຕາຕະລາງ host ໜ້າ.

## API cache

`DnsCache` ໃຊ້ `QueryKey` ເປັນ key ສຳລັບຖ້ວຍ address list. `insert` ຂຽນຕາມ TTL ຕໍ່ວິນາທີ, `get` ຕັດສອບ ແລະ refresh ລຳດັບ LRU, `evict_expired` ລ້າລາຍການທີ່ໝົດອາຍຸທັນທີ. ເມື່ອ cache ຖືກສ້າງຢູ່ໃນ core context, ຈະ auto-register 1 Hz eviction hook.

## API ແຂ່ງເກນ

`interleave_addr_li` ສ້າງ target address list ແບບຂ້າມກັນລະຫວ່າງ IPv6 ກັບ IPv4.

`race_resolve` ແກ້ໄຂ address ສອງແກນແບບ parallel, ແກນທີ່ເຖິງກ່ອນຈະຖືກໃຊ້ທັນທີ, ແກນອື່ນຈະໄດ້ຮັບ 50 millisecond ເພື່ອຂັບຕໍ່.

`race_connect` ເລີ່ມ connection attempt ແຕ່ລະຕົວຕາມ interval ທີ່ກຳນົດ, ເມື່ອຜົນສຳເລັດທຳອິດກັບຄືນ, ຈະ cancel ທຸກໆຕົວທີ່ເຫຼືອ.

`connect_happy` ໃຊ້ໄດ້ເມື່ອ active feature `tcp`, ສັງຄັບການແກ້ໄຂ, ລາຍການ address ແບບຂ້າມກັນ ແລະ ການແຂ່ງເສັມ connection ເປັນການເອີ້ນດຽວ, ກັບຄືນ stream ທີ່ຊະນຳ ແລະ address ຂອງ peer.
