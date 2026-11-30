# hio

Thời gian chạy bất đồng bộ đa nền tảng, mỗi nhân một luồng, bộ nhớ thấp, được thiết kế chuyên dụng cho bộ điều khiển lưu trữ và truyền thông mạng đa đường dẫn.

Mỗi nhân thực thi chạy độc lập vòng lặp sự kiện riêng tư và hồ bộ nhớ, loại bỏ thao tác nguyên tử và tranh chấp khóa trên đường nóng, đồng thời tự động trả về bộ nhớ vật lý nhàn rỗi cho hệ điều hành sau khi đỉnh tải song song cao qua đi.

## Đặc điểm cốt lõi

- Lịch trình hóa đơn nhân: đầu nhiệm vụ đếm bù 56 byte, vòng sẵn sàng cố định 2 KB kết hợp danh sách liên kết tràn xâm nhập, bánh xe thời gian phân cấp bitmap 4 KB, bộ nhớ thường trú đơn nhân dưới 64 KB, đường dẫn nóng không chứa lệnh nguyên tử nào.
- Thu hồi trang vật lý co giãn: bảng ổ bitmap hai tầng vi trang 4 KB kết hợp cận dưới thế hệ đơn điệu chống sai khớp, hồ đệm căn chỉnh trang năm mức tự động trả về bộ nhớ vật lý theo ngưỡng trượt, bộ nhớ người dùng của 100.000 kết nối nhàn rỗi dưới 13 MB.
- Driver bản địa đa nền tảng: Linux trên kernel hiện đại (5.1+) mặc định sử dụng `io_uring` và giữ offload nội nhân, trên kernel cũ hoặc container bị hạn chế tự động chuyển sang `epoll`, có thể chỉ định bằng `RuntimeBuilder::backend` / `Backend` hoặc `HIO_LINUX_BACKEND`, và truy vấn backend thực tế qua `Runtime::backend()`; macOS thích ứng với cấp độ dịch vụ nhân lớn/nhỏ và gợi ý byte sự kiện; Windows tích hợp khám phá hoạt động không byte và vòng I/O không luồng. Các nền tảng được đóng gói độc lập, biên dịch cách ly.
- Tối ưu thích ứng nền tảng: khi build, dò năng lượng thấp, hạn ngạch CPU cgroup và nút NUMA cục bộ, tự động chuyển sang chờ ngắt, tránh luồng vòng lặp nhân và phân bổ hàng đợi vòng trên nút cục bộ; luồng chặn hạ cấp theo nền tảng (cấp độ dịch vụ nền macOS, EcoQoS Windows, Linux giới hạn trên tập nhân hiệu quả năng lượng), có thể ghi đè bằng `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Đặc tính chính giao theo lát: nền tảng mạng, truyền thông stream, datagram, socket miền địa phương, đọc/ghi tệp, phân giải tên miền, truyền thông mã hóa và yêu cầu siêu văn bản được tách ghép độc lập, bật đặc tính theo nhu cầu, module chưa kích hoạt không có chi phí biên dịch.
- Cho thuê sở hữu thuần túy: toàn bộ stack dựa trên mô hình cho thuê sở hữu và cửa sổ quản trị zero-copy, luồng mã hóa sử dụng giải/mã hóa tại chỗ không buffer kép và hỗ trợ offload hạt nhân, công cụ xử lý yêu cầu dùng khóa site inline và quét vector chiều rộng từ.

## Đánh giá hiệu năng

So sánh cùng máy với `tokio`, `smol`, `compio`, `monoio` cùng các thư viện kênh, hàng đợi và bộ đệm byte trên 11 máy thật, bao phủ Linux (x86_64, aarch64), macOS và Windows, tổng cộng 100 kịch bản có thể so sánh.

Tỷ lệ gia tốc trung bình hình học so với đối thủ tốt nhất (lớn hơn 1 có nghĩa là hio nhanh hơn):

| Nền tảng | Số máy | Tỷ lệ gia tốc |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Nguyên thủy đồng bộ, phân giải tên miền, tín hiệu, bộ định thời và sinh nhiệm vụ dẫn đầu rõ rệt; echo gói tin mạng nhỏ và bảng slot vẫn còn thua, khoảng cách và các mục cải thiện được ghi trong [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Tổng hợp phân loại, so sánh từng kịch bản và chi tiết theo từng máy xem tại [báo cáo đánh giá](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Cấu trúc gói phân tầng

Dự án bao gồm 31 thành viên workspace: sáu tầng cùng tầng nền POSIX với tổng cộng 30 crate lõi, ngoài ra có bộ suite đánh giá liên thời gian chạy `hio_bench`.

1. Tầng hợp đồng: `hio_trait` (giao thức phân rã buffer, topology phần cứng, đánh thức liên nhân và đặc trưng driver trực giao).
2. Tầng nền: `hio_slab` (danh sách liên kết xâm nhập và bảng slot micro-page), `hio_buf` (phân rã pointer trần, buffer slice phi nguyên tử, pool bộ nhớ năm mức và tổ hợp tử luồng phổ quát), `hio_queue` (vòng bộ nhớ chia sẻ không khóa liên tiến trình, bảng slot khóa trình tự và đồng bộ chờ địa chỉ).
3. Tầng nền POSIX: `hio_posix` (vỏ bọc POSIX dùng chung cho backend Linux và macOS), `hio_linux_sys` (nguyên thủy hệ thống dùng chung cho hai vòng sự kiện Linux), `hio_fsblock` (động cơ file chặn), `hio_reactor` (động cơ sẵn sàng dùng chung cho hai vòng sự kiện POSIX).
4. Tầng backend: `hio_uring` (kết nối trực tiếp vòng `io_uring` không vỏ bọc), `hio_linux` (tự thích ứng `io_uring` và `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend kiểm thử hỗn loạn xác định thuần bộ nhớ `hio_mock` và backend bare-metal `hio_bare`.
5. Tầng lên lịch: `hio_exec` (vòng sự kiện đơn nhân và pool chặn khởi động lười), `hio_sync` (nguyên thủy đồng bộ inline ngăn xếp, không phân bổ heap), `hio_mesh` (lưới kênh liên nhân phân bổ lười theo nhu cầu), `hio_chan` (kênh chặn và bất đồng bộ không khóa).
6. Tầng miền: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` và `hio_req`.
7. Tầng facade: `hio_macro` (mác quá trình thuần thư viện chuẩn, zero phụ thuộc) và facade lắp ráp tĩnh cấp trên cùng `hio`.
8. Bộ suite đánh giá: `hio_bench` (đánh giá chuẩn liên thời gian chạy).

## Sử dụng và giao diện

Việc chia nhỏ nhiệm vụ và diễn tiến kiến trúc xem tại [issue](https://atomgit.com/net3/hio/tree/main/issue). Tên gói của gói facade là `hio_runtime`, tên thư viện là `hio`.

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
