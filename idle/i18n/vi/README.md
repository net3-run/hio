# hio_idle

Tầng lắng nghe hàng loạt kết nối TCP nhàn rỗi mật độ cao của hio, thu hẹp việc chờ nhàn rỗi của hàng loạt kết nối dài từ "mỗi kết nối một tác vụ bất đồng bộ" xuống một bộ bảng phân trang duy nhất cùng đa dụng hàng loạt của hệ điều hành.

Đường nóng `TcpStream` cho kết nối bận bình thường hoàn toàn không đưa vào bất kỳ cổng tính năng hay byte nào thêm; chỉ khi chuyển kết nối im lặng vào `IdleTcpSet<D, T>`, mới đóng gói theo trang để lưu socket gốc cùng metadata inline tùy chọn `T`, đồng thời hỗ trợ đường nhanh khung ngắn `try_recv` / `try_send` / `rearm` không giải neo, phân bổ zero tác vụ.

## So sánh thực tế bộ nhớ

Sử dụng bộ suite tiến trình cách ly độc lập [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (bao gồm thống kê heap toàn cục `CountingAlloc` và lấy mẫu RSS hệ điều hành, tất cả kiểm tra runtime cùng tóm tắt XOR phản hồi hai chiều giống nhau):

Linux x86_64 (Ubuntu `sea`, 20.000 kết nối nhàn rỗi, 8 cổng lắng nghe):

| Mô hình runtime | Tăng heap nhàn rỗi (KiB) | Tăng heap đỉnh (KiB) | Chiếm heap mỗi kết nối (B) | Tăng RSS nhàn rỗi (KiB) | Thu hồi heap khi đóng tất cả |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (mỗi kết nối một tác vụ + bộ đệm 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (mỗi kết nối `readable` không bộ đệm) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (mỗi kết nối một tác vụ không bộ đệm) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, không có tác vụ mỗi kết nối)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (máy này, 2.000 kết nối nhàn rỗi, 8 cổng lắng nghe):

| Mô hình runtime | Tăng heap nhàn rỗi (KiB) | Tăng heap đỉnh (KiB) | Chiếm heap mỗi kết nối (B) | Tăng RSS nhàn rỗi (KiB) | Thu hồi heap khi đóng tất cả |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Ở quy mô 20.000 kết nối, heap nhàn rỗi phía user của `hio-idle` chỉ bằng 1/305 của `tokio-buf`, 1/48 của `tokio-readable`; sau khi đỉnh hồi về nhàn rỗi tĩnh, hơn 98% bộ nhớ heap tức thời đã được giải phóng.

## Thiết kế cốt lõi

- Lưu trữ slot nén: `ParkedUnix<()>` cố định 8 byte, `ParkedWin<()>` không vượt 40 byte; dựa vào mảng `[MaybeUninit<T>; 64]` không discriminator của `PagedGenSlab<T>` cùng tái sử dụng lỗ trống `hole_li` $O(1)$, sau khi kết nối được neo hàng loạt không giữ lại frame tác vụ hay bộ đệm nhận.
- Linux (`epoll_ctl_mod`): sử dụng mô tả `epoll` nhúng kết hợp `EPOLLONESHOT`, `clear_read_ready` chỉ kích hoạt xả lần hai khi thực sự đã xóa bit sẵn trong cache; đường chính `io_uring` và `epoll` của kết nối bình thường không thay đổi, không kiểm tra.
- macOS (tái trang kèm theo `EV_ONESHOT`): `kqueue` nhúng đăng ký kích hoạt một lần, sự kiện kích hoạt sẽ bị tự động gỡ trong kernel, thay đổi `rearm` được xếp vào lô và gửi kèm theo một lần khi vòng lấy `kevent64` tiếp theo, khi `close` thì đóng fd trực tiếp bỏ qua system call `EV_DELETE`.
- Windows (thẻ `WakePage` căn 512 byte + thăm dò sống zero byte): tận dụng `WSARecv` zero byte không bộ đệm của IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), không khóa pool bộ nhớ phi phân trang; mỗi 64 slot chia sẻ một thẻ `WakePage` căn 512 byte, `RawWaker` theo truy xuất pointer nghiêm ngặt che 9 bit thấp để tiếp cận địa chỉ cơ sở trang và kiểm tra thế hệ, triệt tiêu `Waker` lơ lửng và ABA.
- Đường nhanh inline: `try_recv`, `try_send`, `rearm` thực thi trực tiếp trên slot đã neo để gửi/nhận non-blocking và tái trang tại chỗ, gói trả cho yêu cầu ngắn không kích hoạt giải neo, lấy mẫu lại hay đăng ký lại.
- Trả về cấp trang: sau khi `close` hoặc `unpark` làm trống cả trang, gọi `reclaim_idle()` đồng bộ để giải phóng trang `Slab` trống hoàn toàn cùng `WakePageHandle` của Windows về bộ cấp phát.

## Cổng tính năng

- Build mặc định: chỉ biên dịch nền tảng host hiện tại cùng hỗ trợ `PagedGenSlab`.
- `mock`: kích hoạt backend bộ nhớ xác định `MockIdleSet`, dùng cho kiểm tra và ví dụ không kernel đa nền tảng.

## Bố cục tệp

- `src/lib.rs`: hợp đồng `IdleKey`, `IdleEvent`, `IdlePollDriver` cùng cổng vào thống nhất `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` 8 byte dùng chung giữa Linux và macOS, bit trạng thái cùng vòng lặp chính `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` dựa trên `epoll` lồng nhau.
- `src/macos.rs`: `MacIdleSet<T>` dựa trên `EV_ONESHOT` cùng hàng đợi kèm theo hàng loạt.
- `src/windows.rs`: `WakePage` căn 512B, bảo vệ hủy `ZeroRecvOwner` cùng `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` dưới tính năng `mock`.
- `examples/basic.rs`: ví dụ chạy được đầy đủ về neo, chờ sẵn sàng, giải neo đọc cùng thu hồi trang.

## Sử dụng và giao diện

Ví dụ chạy được đầy đủ dưới đây tương ứng với `examples/basic.rs`:

```rust
//! Ví dụ tối thiểu để neo kết nối TCP nhàn rỗi vào `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
