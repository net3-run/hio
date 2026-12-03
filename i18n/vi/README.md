# hio

Thời gian chạy bất đồng bộ đa nền tảng, mỗi nhân một luồng, bộ nhớ thấp, được thiết kế chuyên dụng cho bộ điều khiển lưu trữ và truyền thông mạng đa đường dẫn.

Mỗi nhân thực thi chạy độc lập vòng lặp sự kiện riêng tư và hồ bộ nhớ, loại bỏ thao tác nguyên tử và tranh chấp khóa trên đường nóng, đồng thời tự động trả về bộ nhớ vật lý nhàn rỗi cho hệ điều hành sau khi đỉnh tải song song cao qua đi.

## Đánh giá hiệu năng

Biên dịch native trên 11 máy thật, so sánh đồng máy với `tokio`, `smol`, `compio`, `monoio` cùng các thư viện kênh, hàng đợi, bộ đệm byte, phủ Linux (x86_64, aarch64), macOS và Windows, tổng cộng 103 kịch bản có thể so sánh. Hệ số gia tốc trung bình hình học của toàn bộ kịch bản là ×1.4 (lớn hơn 1 nghĩa là hio nhanh hơn):

| Nền tảng | Số máy chủ | Hệ số tăng tốc trung bình hình học |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Nguyên tử đồng bộ (×6.6), phân giải tên miền (×4.4), bộ định thời (×3.8), tín hiệu (×3) và sinh nhiệm vụ (×2.6) đang dẫn đầu, kênh, mạng và client yêu cầu đã bắt kịp mức chuẩn (×1), chỉ có bảng khe (×0.7) vẫn lạc hậu, các mục cải tiến được ghi nhận tại [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Tổng hợp phân loại, so sánh từng kịch bản và chi tiết từng máy xem tại [báo cáo đánh giá](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Đặc điểm cốt lõi

- Lịch trình hóa đơn nhân: đầu nhiệm vụ đếm bù 56 byte, vòng sẵn sàng cố định 2 KB kết hợp danh sách liên kết tràn xâm nhập, bánh xe thời gian phân cấp bitmap 4 KB, bộ nhớ thường trú đơn nhân dưới 64 KB, đường dẫn nóng không chứa lệnh nguyên tử nào.
- Thu hồi động trang vật lý: bảng slot bit-map hai tầng cho micro-trang 4 KB kết hợp slab phân trang không phân biệt kiểu `PagedGenSlab` cùng cận dưới thế hệ đơn điệu để ngăn giả phát, bộ đệm căn trang năm mức tự động trả lại bộ nhớ vật lý theo mức nước trượt; kết hợp crate độc lập `hio_idle`, trên Linux 20.000 kết nối TCP nhàn rỗi chỉ chiếm 15 byte heap mỗi kết nối (tổng bộ nhớ heap 311,2 KiB, xem chi tiết tại [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) và [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Driver bản địa đa nền tảng: Linux trên kernel hiện đại (5.1+) mặc định sử dụng `io_uring` và giữ offload nội nhân, trên kernel cũ hoặc container bị hạn chế tự động chuyển sang `epoll`, có thể chỉ định bằng `RuntimeBuilder::backend` / `Backend` hoặc `HIO_LINUX_BACKEND`, và truy vấn backend thực tế qua `Runtime::backend()`; macOS thích ứng với cấp độ dịch vụ nhân lớn/nhỏ và gợi ý byte sự kiện; Windows tích hợp khám phá hoạt động không byte và vòng I/O không luồng. Các nền tảng được đóng gói độc lập, biên dịch cách ly.
- Tối ưu thích ứng nền tảng: khi build, dò năng lượng thấp, hạn ngạch CPU cgroup và nút NUMA cục bộ, tự động chuyển sang chờ ngắt, tránh luồng vòng lặp nhân và phân bổ hàng đợi vòng trên nút cục bộ; luồng chặn hạ cấp theo nền tảng (cấp độ dịch vụ nền macOS, EcoQoS Windows, Linux giới hạn trên tập nhân hiệu quả năng lượng), có thể ghi đè bằng `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Đặc tính chính giao theo lát: nền tảng mạng, truyền thông stream, datagram, socket miền địa phương, đọc/ghi tệp, phân giải tên miền, truyền thông mã hóa và yêu cầu siêu văn bản được tách ghép độc lập, bật đặc tính theo nhu cầu, module chưa kích hoạt không có chi phí biên dịch.
- Cho thuê sở hữu thuần túy: toàn bộ stack dựa trên mô hình cho thuê sở hữu và cửa sổ quản trị zero-copy, luồng mã hóa sử dụng giải/mã hóa tại chỗ không buffer kép và hỗ trợ offload hạt nhân, công cụ xử lý yêu cầu dùng khóa site inline và quét vector chiều rộng từ.

## Cấu trúc gói phân tầng

Dự án bao gồm 33 thành viên workspace: 30 crate cốt lõi chia thành bảy nhóm hợp đồng, nền tảng, POSIX cơ sở, backend, điều độ, lĩnh vực và mặt tiền, cùng bộ đánh giá đa runtime `hio_bench`, chuẩn so sánh bộ nhớ nhàn rỗi độc lập `hio_bench_mem` và gói tương thích Ctrl+C `hio_ctrl_c`.

1. Tầng hợp đồng: `hio_trait` (giao thức phân rã buffer, topology phần cứng, đánh thức liên nhân và đặc trưng driver trực giao).
2. Tầng nền: `hio_slab` (danh sách liên kết xâm nhập và bảng slot micro-page), `hio_buf` (phân rã pointer trần, buffer slice phi nguyên tử, pool bộ nhớ năm mức và tổ hợp tử luồng phổ quát), `hio_queue` (vòng bộ nhớ chia sẻ không khóa liên tiến trình, bảng slot khóa trình tự và đồng bộ chờ địa chỉ).
3. Tầng nền tảng POSIX: `hio_posix` (lớp bao bọc POSIX dùng chung cho backend Linux và macOS), `hio_linux_sys` (các nguyên hàm hệ thống dùng chung cho hai vòng lặp sự kiện Linux), `hio_fsblock` (engine tệp blocking, sử dụng `fs_driver_impl!` để tạo cơ chế chuyển tiếp cho driver tệp), `hio_reactor` (engine readiness dùng chung cho hai vòng lặp sự kiện POSIX, sử dụng `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` và `uds_driver_impl!` để tạo cơ chế chuyển tiếp cho driver socket).
4. Tầng backend: `hio_uring` (truy cập trực tiếp vào vòng `io_uring` không qua lớp bao bọc, các bộ chờ đa shot dùng chung máy trạng thái `multishot`), `hio_linux` (tự động thích ứng giữa `io_uring` và `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend kiểm thử hỗn loạn có tính xác định và chạy hoàn toàn trong bộ nhớ `hio_mock`, cùng backend bare-metal `hio_bare`. Driver socket và tệp của `hio_epoll` và `hio_mac` được tạo bởi macro của tầng nền, chỉ giữ lại vòng lặp sự kiện, handle công khai và lời gọi hệ thống của nền tảng.
5. Tầng lên lịch: `hio_exec` (vòng sự kiện đơn nhân và pool chặn khởi động lười), `hio_sync` (nguyên thủy đồng bộ inline ngăn xếp, không phân bổ heap), `hio_mesh` (lưới kênh liên nhân phân bổ lười theo nhu cầu), `hio_chan` (kênh chặn và bất đồng bộ không khóa).
6. Tầng lĩnh vực: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` và `hio_req`.
7. Tầng mặt tiền: `hio_macro` (hàng vi xử lý macro thuần thư viện chuẩn, không phụ thuộc) và mặt tiền lắp ráp tĩnh cấp cao nhất `hio` (tên gói và tên thư viện đều là `hio`, các ký hiệu hiệu chỉnh và kết nối nội bộ được đóng bằng `#[doc(hidden)]`, đặc tính `idle-poll` chỉ giữ ở tầng mặt tiền này).
8. Lớp adapter: `hio_ctrl_c` (chốt polling `Ctrl+C` phía trên facade, phụ thuộc vào tính năng `signal` của `hio`).
9. Bộ đánh giá: `hio_bench` (chuẩn hiệu năng đa runtime) và `hio_bench_mem` (chứng minh bộ nhớ kết nối nhàn rỗi trong tiến trình cô lập).

## Sử dụng và giao diện

Phân chia nhiệm vụ và diễn tiến kiến trúc xem [issue](https://atomgit.com/net3/hio/tree/main/issue). Tên gói của gói facade là `hio`, tên thư viện là `hio`.

Facade mặc định chỉ kích hoạt `macro`; ví dụ đơn nhân bên dưới cần bật feature `req` (kéo theo ngầm `tcp`, `dns`, `tls`, `fs`), ví dụ đa nhân cần bật `tcp`.

Ví dụ chạy tối giản đơn nhân:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Tạo client và thực hiện yêu cầu HTTPS, đọc toàn bộ nội dung phản hồi
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Thêm mới giao diện

Facade `hio::tcp` thêm các hàm tiện ích dựa trên core hiện tại, không cần tạo thủ công `NetCore`:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: liên kết địa chỉ lắng nghe trên runtime core hiện tại; phương án sau kích hoạt tái sử dụng địa chỉ.
- `connect`: kết nối địa chỉ số.
- `connect_host`: liên kết trực tiếp IP literal; domain được phân giải xen kẽ A/AAAA và mỗi địa chỉ chạy đua lệch pha, họ lỗi hoặc địa chỉ chết chỉ chịu mất một phần nhỏ của một RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: lấy bộ phân giải trong thread của core hiện tại.

Phía bộ đệm và tệp thêm hai giao diện mới:

- `hio::buf::ReadRentExt::append(buf)`: đọc trực tiếp vào dung lượng còn lại của `Vec` và mở rộng độ dài, khi dung lượng trống bằng zero thì trả về `Ok(0)`, không phát sinh phân bổ trung gian.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ghi định vị chuyển thành người nhận dùng chung, phía sau gửi theo offset tường minh, nhiều đoạn ghi không giao nhau có thể đồng thời đang thực thi.

Polling `Ctrl+C` / `SIGTERM` xem crate độc lập [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Ví dụ nghe đối xứng đa nhân (không có chi phí hàng đợi liên nhân):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Định và tái sử dụng địa chỉ lắng nghe
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Nhận qua cửa sổ do hệ quản lý, rồi ghi trả nguyên dạng zero-copy
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
