[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Nền tảng chung cho ngăn xếp mạng hio. Tầng này gom chung các phần dùng chung giữa các backend truyền tải: giải tích tại chỗ các hằng số địa chỉ, pool bộ đệm được tạo lười theo từng lõi, trình xây dựng tùy chọn socket, và các handle socket tuyến tính chưa được lõi nào tiếp quản.

Giao diện được thiết kế quanh vòng lặp sự kiện lõi đơn. `NetCore<D>` giữ một driver và một pool bộ đệm, `Unbound<D>` đại diện cho socket đã cấu hình nhưng chưa đăng ký, `ToSockAddr` chỉ giải tích địa chỉ số, không tra cứu tên miền.

## Đặc điểm cốt lõi

- Giải tích địa chỉ không phân bổ: `to_sock_addr` và `first_sock_addr` của `ToSockAddr` giải tích văn bản tại chỗ thành `SocketAddr`, không thực hiện phân giải tên miền. `SingleAddrIter` lưu kết quả trong `Option<SocketAddr>` trên stack, `size_hint`, `count` và `ExactSizeIterator::len` đều suy ra từ duy nhất một trường này. Đã triển khai `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` và `&T`; văn bản không hợp lệ trả về `NetError::InvalidAddr`, nguồn rỗng trả về `NetError::EmptyAddr`.
- Pool bộ đệm lười: `NetBufPool<D>` dùng hai `OnceCell` lần lượt lưu pool do driver quản lý và pool arena cục bộ. `NetBufPool::new` và `NetCore::new` chỉ tạo các ô trống, không phân bổ bộ đệm; `driver_pool` chỉ yêu cầu `NetDriver::buf_pool_new` khi được gọi lần đầu, thất bại không cache, lần gọi tiếp theo thử lại; `local_pool` chỉ dùng `BufPool::with_cfg` để tạo pool khi được gọi lần đầu. `alloc(size)` chọn `SizeClass` nhỏ nhất chứa vừa `size`, `alloc_class(class)` lấy trực tiếp lớp kích cỡ đã chỉ định.
- Hook thu hồi 1 Hz: pool cục bộ khi được tạo nếu đã bước vào `hio_exec::CoreContext` sẽ được đăng ký thông qua `hio_exec::try_register_reclaim` với dạng `ReclaimHook`, tick thu hồi mỗi giây của executor sau đó gọi `on_reclaim` để giải phóng arena nhàn rỗi. `is_reclaim_registered` báo cáo kết quả đăng ký; khi chưa bước vào ngữ cảnh, pool giữ trạng thái chưa đăng ký, có thể tạo pool trước khi khởi động vòng lặp. `trim_idle_rss(now_ns)` kích hoạt thủ công cùng quy trình thu hồi khi pool đã tồn tại, pool chưa được tạo sẽ không vì thế mà được tạo; `NetBufPool` hủy đăng ký hook khi bị hủy.
- Handle chưa ràng buộc tuyến tính: `Unbound<D>` bao bọc `NetDriver::UnboundSock`, lưu `Domain` và `SockType`, di chuyển qua thread theo giá trị. `adopt` tiêu thụ handle và gọi `NetDriver::sock_adopt` trên lõi đích, do đó cùng một descriptor không thể được đăng ký hai lần. `SockOpt` là builder copy được của `SockCfg`, cung cấp `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` và `with_v6_only`. `NetCore<D>` dùng hai `Rc` để chia sẻ driver và pool, `clone` chỉ tăng bộ đếm tham chiếu.
- Thấp phụ thuộc và không đồng bộ thread: crate ngoài `thiserror` chỉ phụ thuộc `hio_trait`, `hio_buf` và `hio_exec`, không phụ thuộc `hio_sync`, `hio_dns` hay crate giao thức. `NetBufPool` dùng `PhantomData<*mut ()>` để giữ `!Send + !Sync`, `NetCore<D>` kế thừa ràng buộc cùng đó thông qua `Rc<NetBufPool<D>>` bên trong; giữa các thread chỉ di chuyển quyền sở hữu của `Unbound<D>`. Trạng thái bên trong pool được tổ chức bằng `Rc`, `Cell` và `RefCell`, không có lệnh nguyên tử và lock.

## Cấu trúc module

- `src/lib.rs`: khai báo module, tài liệu cấp crate, ràng buộc lint toàn cục và tái xuất tại gốc crate.
- `src/error.rs`: các nhánh lỗi của `NetError`, alias `Result<T>` và chuyển đổi sang `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` và toàn bộ triển khai nguồn địa chỉ.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` và `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` và `NetCore<D>`.
- `examples/net_base.rs`: demo hoàn chỉnh về giải tích địa chỉ, pool bộ đệm lười và socket chưa ràng buộc.

## Ví dụ sử dụng

Ví dụ hoàn chỉnh có thể chạy dưới đây tương ứng với `examples/net_base.rs`:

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

## Bối cảnh thiết kế

`ToSocketAddrs` của stdlib đưa văn bản vào phân giải tên miền, có thể phân bổ, có thể chặn, và ràng buộc cả phân tích số với phân tích tên vào cùng một đường dẫn. `hio_net` chỉ đảm nhận địa chỉ số: văn bản được đưa tại chỗ vào `SocketAddr::parse`, chuỗi tên miền để cho `hio_dns` ở tầng trên. `ToSockAddr` dùng trait thống nhất các nguồn như văn bản, `SocketAddr`, tuple địa chỉ và cổng cùng mảng; mã giao thức không cần phân biệt phía gọi đưa loại nào. `SingleAddrIter` cho phép kết quả đơn lẻ cũng được trả về dưới dạng iterator, không cần boxing hay phân bổ `Vec`.

Việc chọn pool bộ đệm phụ thuộc vào việc kết nối có thực sự sử dụng nhận được quản lý hay không. Chương trình chỉ gửi nhận qua socket thường không cần driver pool, chương trình chỉ thực hiện phân tích giao thức hạn chế cũng không cần arena lớn. Hai `OnceCell` trì hoãn thời điểm tạo đến lần borrow đầu tiên, `NetBufPool::new` bản thân không tạo phân bổ heap, `NetCore::new` chỉ phân bổ một `Rc` cho handle chia sẻ; kết quả thất bại của `driver_pool` không được ghi vào ô, tránh để một lỗi nhất thời khiến pool vĩnh viễn không dùng được. Driver pool do backend phân bổ theo số khối cố định, pool cục bộ ánh xạ arena theo lớp kích cỡ, hai loại này khác nhau về công dụng, do đó không kích hoạt lẫn nhau.

arena mở rộng khi lưu lượng bùng phát, sau khi bùng phát kết thúc các khối nhàn rỗi vẫn chiếm các trang ánh xạ. Mỗi lõi đã có tick thu hồi của executor, pool chỉ cần đăng ký dạng `ReclaimHook`, không cần tự mang timer hay thread nền; độ phân giải một giây đủ để thu hồi bộ nhớ nhàn rỗi mà không khiến chính việc thu hồi thành gánh nặng. Thu hồi gắn vào executor chứ không phải pool: xác định nhàn rỗi có nguồn đồng hồ thống nhất, bản thân pool không cần giữ timer, cũng không cần giả định mình đang ở trong một vòng lặp đang chạy.

Descriptor socket chỉ có thể đăng ký một lần, `Unbound` dùng `adopt` dạng tiêu thụ để đưa ràng buộc này vào hệ thống kiểu: handle được truyền theo giá trị, sau khi tiếp quản giá trị gốc không còn tồn tại. Trạng thái pool thuộc về lõi đơn, `!Send + !Sync` của `NetBufPool` biến việc chia sẻ qua thread thành lỗi biên dịch; giữa các lõi chỉ di chuyển `Unbound`, handle gốc mà nó giữ là `Send`. Như vậy không cần bộ đếm nguyên tử hay lock, tính đúng đắn được đảm bảo bởi quyền sở hữu chứ không phải primitive đồng bộ.
