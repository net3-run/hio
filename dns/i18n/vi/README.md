[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Lớp phân giải DNS của hio. Nó thực hiện truy vấn tên miền trong runtime bất đồng bộ đơn nhân, không còn đẩy các lời gọi chặn đồng bộ như `getaddrinfo` vào nhóm luồng. Socket được cung cấp bởi [hio_net](https://docs.rs/hio_net), còn hợp đồng driver thu/phát được cung cấp bởi [hio_trait](https://docs.rs/hio_trait).

Gói truy vấn được ghi vào bộ đệm ngăn xếp cố định, gói phản hồi được phân tích ngay trên gói tin gốc; kết quả phân tích được lưu đệm trong core theo TTL, các truy vấn đồng thời cùng tên chỉ gửi một gói mạng. Tên miền dual-stack được phân giải song song `A` và `AAAA` theo RFC 8305, rồi dùng danh sách địa chỉ xen kẽ để chạy đua thiết lập kết nối.

## Đặc điểm cốt lõi

- Mã hóa/giải mã không cần ghép nối trên heap: `encode_query` ghi phần câu hỏi vào mảng ngăn xếp 512 byte, `decode_reply` đọc phản hồi tại chỗ. Con trỏ nén chỉ được phép nhảy về các vị trí trước đó; số lần nhảy, ranh giới đích và độ dài tên đều bị giới hạn, các con trỏ vòng lặp độc hại sẽ dẫn đến lỗi `PointerLoop` hoặc `MalformedPkt`.
- Bộ đệm TTL gọn nhẹ: LRU dùng danh sách liên kết đôi và có giới hạn cố định, các slot được tái sử dụng từ danh sách rảnh, bộ đệm không tăng thêm sau khi đạt giới hạn. Mỗi mục ghi lại thời điểm hết hạn tuyệt đối, hook thu dọn 1 Hz sẽ xóa các mục đã hết hạn.
- Hợp nhất truy vấn đang thực hiện: các truy vấn đồng thời có cùng `(tên miền, loại)` chia sẻ một `Notify`, chỉ người gọi đầu tiên truy cập mạng, những người gọi còn lại đọc cùng kết quả sau khi được đánh thức. Khi bên dẫn đầu bị hủy, kết quả hết thởi gian chờ cũng được công bố, nên những ngườI gọi đến sau sẽ không bị treo vĩnh viễn.
- Chạy đua dual-stack: trước tiên truy vấn đồng thởi `AAAA` và `A`, họ địa chỉ nào thành công sẽ được dùng ngay; nếu `A` thành công trước, họ còn lại được cho 50 mili giây để bắt kịp; nếu một họ thất bại hoặc trả về rỗng, họ kia vẫn tiếp tục chờ cho đến khi truy vấn của chính nó hết thởi gian chờ, không từ bỏ sớm chỉ vì một họ thất bại. Khi thiết lập kết nối, địa chỉ được sắp xếp xen kẽ IPv6, IPv4 và các lần thử được khởi động cách nhau 250 mili giây; nếu lần thử duy nhất đang diễn ra thất bại, lần thử cho địa chỉ tiếp theo sẽ được khởi động ngay; kết nối thành công đầu tiên sẽ hủy toàn bộ các tác vụ thua cuộc và thu hồi socket của chúng.
- Hai đường xử lý UDP và TCP: phản hồi thông thường đi qua UDP; khi bật tính năng `tcp` và driver triển khai `TcpDriver`, phản hồi có cờ cắt cụt sẽ tự động được thay bằng truy vấn TCP dùng tiền tố độ dài hai byte.
- Cấu hình hệ thống: `load_system_cfg` đọc `/etc/resolv.conf` và `/etc/hosts`. Khi thiếu tệp, cấu hình sẽ quay về `127.0.0.1:53` và bảng host rỗng; hành vi trong môi trường sandbox và Miri vẫn nhất quán.

## Cấu trúc mô-đun

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` và các biện pháp bảo vệ đối với con trỏ nén.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` và `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, bảng slot LRU và cơ chế hợp nhất truy vấn đang thực hiện.
- `src/resolver.rs`: `Resolver`, chịu trách nhiệm bảng host, bộ đệm, truy vấn UDP và chuyển dự phòng sang TCP.
- `src/eyeball.rs`: xen kẽ địa chỉ, chạy đua phân giải dual-stack và chạy đua thiết lập kết nối.
- `examples/dns_resolve.rs`: minh họa đầy đủ việc phân giải, xen kẽ địa chỉ và chạy đua.

## Ví dụ sử dụng

Ví dụ hoàn chỉnh và có thể chạy được dưới đây tương ứng với `examples/dns_resolve.rs`:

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

## API phân giải

`Resolver::resolve` tra cứu lần lượt qua bảng host, bộ đệm TTL, cơ chế hợp nhất truy vấn đang thực hiện và truy vấn UDP, rồi trả về danh sách địa chỉ của loại yêu cầu. Tên miền sẽ được chuyển thống nhất thành chữ thường và loại bỏ dấu chấm ở cuối; địa chỉ IP dạng literal sẽ được trả về nguyên vẹn.

`Resolver::resolve_auto` khả dụng khi bật tính năng `tcp`. Nó trước tiên đi qua cùng đường UDP, sau khi nhận cờ cắt cụt sẽ tự động chuyển sang truy vấn TCP và ghi kết quả đầy đủ vào cùng một bộ đệm.

`connect_happy` cũng phân giải địa chỉ dual-stack thông qua `Resolver::resolve_auto`, vì vậy phản hồi UDP bị cắt cụt sẽ được truy vấn bổ sung qua TCP trước, sau đó mới bước vào chạy đua thiết lập kết nối.

`Resolver::new` dùng đồng hồ hệ thống và bộ đệm mặc định; `Resolver::with_cache` nhận bộ đệm tùy chỉnh, thuận tiện cho kiểm thử hoặc chia sẻ kết quả sẵn có.

## API mã hóa/giải mã

`QType` biểu thị `A` hoặc `AAAA`. `encode_query` ghi một truy vấn đệ quy vào mảng 512 byte của ngườI gọi và trả về độ dài; `decode_reply` kiểm tra mã giao dịch, bit phản hồi và con trỏ nén, đồng thởi trích xuất cờ cắt cụt, TTL nhỏ nhất và bản ghi địa chỉ.

## API cấu hình

`DnsCfg` lưu danh sách máy chủ tên, bảng host, thởi gian chờ cho mỗi lần truy vấn và số vòng thử lại. Thởi gian chờ mặc định là 250 mili giây, thử lại hai vòng.

`parse_resolv_conf` và `parse_host_file` là các hàm phân tích văn bản thuần túy, không truy cập hệ thống tệp. `load_system_cfg` đọc các tệp của nền tảng và điền vào cấu hình; khi tệp không tồn tại, máy chủ loopback và bảng host rỗng vẫn được giữ lại.

## API bộ đệm

`DnsCache` lưu danh sách địa chỉ với `QueryKey` làm khóa. `insert` ghi với TTL tính bằng giây, `get` đọc và cập nhật thứ tự LRU, `evict_expired` ngay lập tức dọn các mục hết hạn. Khi tạo bộ đệm, nếu đã ở trong ngữ cảnh core, hook thu dọn 1 Hz sẽ tự động được đăng ký.

## API chạy đua

`interleave_addr_li` tạo danh sách địa chỉ đích theo thứ tự xen kẽ IPv6, IPv4.

`race_resolve` phân giải song song địa chỉ của hai họ, họ nào có kết quả trước sẽ được dùng ngay, họ còn lại được cho 50 mili giây để bắt kịp.

`race_connect` khởi động lần lượt các lần thử kết nối theo khoảng thởi gian đã cho, và hủy các tác vụ còn lại sau khi kết quả thành công đầu tiên được trả về.

`connect_happy` khả dụng khi bật tính năng `tcp`, kết hợp phân giải, xen kẽ địa chỉ và chạy đua thiết lập kết nối trong một lờI gọi, trả về stream thắng cuộc và địa chỉ phía đối tác.
