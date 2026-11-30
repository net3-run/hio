# hio_bench

Bộ benchmark đánh giá hiệu năng đa runtime cho các thành phần hio. 14 nhóm benchmark gồm `buf`, `slab`, `queue`, `spawn` (bao gồm đánh thức mesh xuyên nhân và chuyển khối tải), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` đều đã tích hợp triển khai hio, so sánh cùng máy với đối thủ.

Mỗi máy chủ đích đều chạy native trên phần cứng thật, không dùng máy mô phỏng dị thể thay thế: máy chủ có khả năng biên dịch thì biên dịch và chạy tại chỗ, thiết bị chỉ chạy (`build: false`) (như `6t`) do máy biên dịch chỉ định trong `build.js` biên dịch chéo, sau khi phân phối sản phẩm ra máy thật thì chạy native. Kết quả thu về theo từng máy dưới dạng JSON, khi gộp lại sẽ xác minh dấu vân tay tất định, cuối cùng render thành phần hiệu năng trong tài liệu.

Máy chủ Linux nếu kernel không hỗ trợ `io_uring` (ví dụ Linux 4.9 của `6t`), mọi kịch bản `hio` chạy qua fallback `epoll` tự động; `compio` và `monoio` bị bỏ qua trên máy đó, không ảnh hưởng `parity` của Linux. Dòng bị bỏ qua không giả làm 0 mà mang `meta.skip_reason` trong kết quả, chi tiết tài liệu hiển thị "không áp dụng" kèm lý do. Lỗi chỉ lộ ra lúc chạy cũng chỉ mất một dòng: khi trường hợp kiểm thử ném lỗi trong luồng đo (ví dụ kernel từ chối socket), khung đánh bắt panic này, ghi cả dòng là bỏ qua kèm lý do, các dòng còn tiếp tục đo hết, thu thập đa máy không bị hủy vì một vấn đề môi trường. Dòng Direct I/O kiểm tra thực tế thư mục đích ở giai đoạn đăng ký: thư mục do `HIO_BENCH_DIRECT_DIR` chỉ định được ưu tiên và độc quyền, khi chưa đặt thì lần lượt dò thư mục tạm hệ thống, `/var/tmp` và thư mục hiện tại; bất kỳ `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) thất bại đều `reg.skip`, tuyệt đối không âm thầm fallback về bộ đệm trang mà vẫn đánh dấu `direct = true`. Meta reactor Linux của `compio` ghi là `io_uring`, không còn sai thành `epoll`.

## Công bằng và siêu dữ liệu

Mỗi dòng kết quả đều mang `meta`: phiên bản thư viện triển khai, đặc tính biên dịch, số luồng runtime, reactor tầng dưới (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), có Direct I/O hay không, có SIMD hay không, lý do bỏ qua, cùng bản tóm tắt phân cấp phần cứng thực tế đang hiệu lực của runtime `hio` là `meta.profile`.

`meta.profile` ghi lại giá trị thực tế có hiệu lực mà `Runtime::profile()` và `Runtime::cap()` báo cáo, `preset` ghi riêng hạng được yêu cầu. Các trường bao gồm `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` và `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` và `poll_us`, `net_busy_poll_us`, `napi`, cùng các bit khả năng `cap_sqpoll` / `cap_iopoll` / `cap_napi`. `SqPoll` / `IoPoll` / NAPI bị kernel từ chối hoặc hạ xuống sẽ xuất hiện với `interrupt` và `napi = false` sau khi lùi về, không ghi giá trị yêu cầu thành sự thật.

Trong một máy, trước tiên tính hệ số tăng tốc trong các nhóm có `direct`, số luồng, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, bit khả năng, `sq_cap` và `max_blocking` hoàn toàn giống nhau; cấm đưa dòng Direct I/O với bộ đệm trang, đơn luồng với đa luồng, hoặc các phân cấp phần cứng khác nhau vào cùng một lần trung bình. Tổng hợp đa máy lần nữa gộp theo khóa ý định độc lập máy (kịch bản, direct, số luồng, preset, chiến lược poll, NAPI và bit khả năng), `page_byte`, `sq_cap`, `max_blocking` chỉ hiệu lực trong khóa công bằng cùng máy; do đó các máy khác kích thước trang hoặc chiều sâu ring vẫn gộp được thành một trung bình hình học, mà không bị tách thành nhiều nhóm không cộng được. Dòng đối thủ không có `profile` dùng nhóm của dòng `hio` mặc định cùng kịch bản, đảm bảo nhóm kiểm soát vẫn hợp lệ; bộ đệm lịch sử hoàn toàn không `meta` được gộp riêng vào nhóm dữ liệu cũ, không tính trộn với bất kỳ phân cấp đo thực nào. `reqwest` và `hyper` mỗi bên thành dòng độc lập, không gộp thành một client cao tầng/thấp tầng duy nhất. Chi tiết gốc giữ toàn bộ dòng và metadata, tiện xem lại theo điều kiện.

### Hạng phần cứng và đối chứng NAPI

`net/tcp_echo_64b` ngoài dòng `hio` mặc định, còn đăng ký thêm ba dòng đối chiếu phân cấp hiển thị và một dòng đối chiếu NAPI, tất cả dùng hậu tố triển khai độc lập, nên ID và ngữ nghĩa dòng mặc định hiện có không thay đổi, cũng không vào trung bình mặc định:

- `hio-latency`: `.preset(ProfilePreset::Latency)`, rút ngắn độ dài tick bánh xe thời gian và thắt chặt ngân sách in-flight; preset không suy ra chế độ polling.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)`, tăng chiều sâu ring và mở rộng ngân sách đang đi.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)`, thu hẹp chiều sâu ring và trần pool blocking.
- `hio-napi`: đọc phân cấp của runtime dò, đặt `napi = true` và đưa ra ngân sách socket busy-poll, do driver đăng ký NAPI khi build thực tế. Chỉ đo khi trên Linux và kernel chấp nhận đăng ký (`Runtime::profile().napi` đúng); nếu không dòng đó ghi lý do qua `meta.skip_reason` và hiển thị "không áp dụng" trong chi tiết, không làm cả vòng benchmark thất bại.

Các dòng đối chiếu nêu trên hiển thị song song với dòng `hio` mặc định trong bảng chi tiết; trung bình hình học phần tổng quan chỉ thống kê dòng mặc định cùng nhóm với đối thủ cạnh tranh, dòng phân cấp và NAPI không bị trộn vào trung bình mặc định.

Tổng quan trước tiên đưa ra hệ số tăng tốc trung bình hình học cho toàn bộ kịch bản và phân loại có thể so sánh, sau đó liệt kê theo từng kịch bản triển khai hio nhanh nhất, đối thủ tốt nhất và thời gian trung vị của cả hai. Kết quả chỉ một máy chủ được ghi rõ máy đo, không giả là tổng hợp đa máy.

NAPI mặc định tắt, hạng tường minh cũng chỉ tác dụng lên dòng đối chứng; `RuntimeBuilder::new()` mặc định vẫn dùng hạng `Balanced`, ID và ngữ nghĩa dòng mặc định không đổi. Thêm dòng đối chứng sẽ làm thay đổi dấu vân tay registry, khi gộp kết quả phải chạy lại toàn bộ theo cùng một build trên mọi máy.

${ ./bench/overview.md }

## Kịch bản

- `buf`: phân bổ/thả (bốn mức 64B～1MB), clone handle, view vùng, ghi lấp đầy. `hio_buf` so với `Vec` và `bytes`. Phân bổ, lấy pool, view vùng và clone handle của `bytes`/`hio_buf` đều không di chuyển byte, chỉ báo số thao tác mỗi giây; chỉ sao chép khối của `Vec` và ghi lấp đầy báo tốc độ byte.
- `slab`: đăng ký/giải đăng ký slot và tìm kiếm khóa nóng. `Slab` dày đặc của `hio_slab` so với `slab` không kiểm tra thế hệ; `GenSlab` có thế hệ và `PagedSlab` dạng trang đối chiếu riêng với `slotmap` cũng kiểm tra thế hệ, chi phí riêng của lớp bảo vệ và cái giá đối thủ trả cho an toàn thế hệ được tách rõ.
- `queue`: vòng lặp đơn luồng, liên nhân một-sản-xuất-một-tiêu-thụ và bốn-sản-xuất-bốn-tiêu-thụ quạt ra. `SpscRing`, `MpmcRing`, `OneSpsc` dung lượng 1024 so với `ArrayQueue` của `crossbeam-queue`, vòng SPSC thêm đối chiếu với `rtrb`; `SpscSeg`, `MpmcSeg` phân đoạn vô hạn so với `SegQueue`; kịch bản liên nhân mỗi batch 65536 tin nhắn, đo theo batch cố định, thời gian đơn và tail latency trong bảng là thời gian của batch đó, throughput đã quy đổi thành tin nhắn/giây. Batch liên nhân chỉ gửi tác vụ vào pool worker thường trú, không tạo lại luồng.
- `spawn`: tạo và hội tụ task rỗng, nhượng quyền round-trip, tạo lô 64 task, đánh thức mesh xuyên nhân từ xa, chuyển blocking đơn và 64 song song. `hio_exec` so với `tokio` (đơn luồng và đa luồng), `smol`, `compio`, trên Linux thêm `monoio`; `spawn/remote_wake` do `hio_mesh::Sharded` luân phiên gửi giữa bốn shard thường trú; `spawn/blocking_round` và `spawn/blocking_batch64` do `hio_exec::spawn_blocking` so với `tokio::task::spawn_blocking`, cả hai bên giữ chiều rộng pool blocking mặc định của runtime (hio mặc định trần 16, tokio mặc định 512). Dòng `tokio` đa luồng dùng `tokio::spawn` để thực sự đẩy task lô vào luồng worker work-stealing, không phải quay trống trên `LocalSet`.
- `timer`: hủy sau khi lắp đặt sleep, lô sleep song song mức nghìn đến hạn, đường timeout nhanh cho request đã sẵn sàng. Scene đồng hồ ảo (`timer/fire_batch_virtual`, hio và tokio dừng thời gian) và scene đồng hồ tường thực (`timer/fire_batch`, các runtime còn lại) dùng ID kịch bản khác nhau, báo cáo không đưa hai loại đồng hồ vào cùng một lần so sánh; số đếm lô `Work::Op` (batch × số song song) của từng scene nhất quán trên toàn bộ runtime.
- `sync`: mutex không tranh, đọc chia sẻ và ghi độc quyền của rwlock, semaphore, oneshot, mpsc có giới hạn, ping-pong thông báo. `hio_sync` và `tokio::sync` mỗi bên ghép runtime riêng, so sánh cùng stack.
- `signal`: mỗi vòng gửi một tín hiệu cho chính mình và chờ giao, đo đường kernel giao cùng runtime đánh thức. `hio_signal` dùng `SIGUSR1`, `tokio::signal` dùng `SIGUSR2`, hai bộ handler có thể đồng tồn trong cùng tiến trình; chỉ Unix đăng ký kịch bản này.
- `chan`: ma trận blocking đầy đủ — dung lượng 1 (spsc) cùng giới 100, không giới × `spsc`, `mpsc` (1/2/4/8/16 producer), `mpmc` (2/4/8/16 tỏa đối xứng), thêm `select` (ba chiến lược round-robin/ngẫu nhiên/định thiên), `multiplex` có trọng số, nhóm chờ vạn guard và oneshot async; so sánh async cùng stack chạy trên luồng hiện tại của tokio. Đối thủ gồm `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`, `hio_chan` đã tích hợp. Producer/consumer của lô blocking thường trú trong pool worker cấp tiến trình, trong lô chỉ đẩy task, không `pthread_create` mỗi vòng nữa. `chan/rt_*` thêm ma trận async cùng stack: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, park dày đặc `rt_spsc_park`, `rt_mpsc4_park` (dung lượng 1, mỗi message bắt buộc park) cùng dòng đối chiếu bắt buộc giao thức không đối xứng `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (tên triển khai `hio-chan-asym`; ở dung lượng 1 `ASYNC_SC_MAX_BOUND` vốn chọn SC đối xứng, dòng đối chiếu phải ép bên kia mới định giá được), cùng dòng đối chiếu SC bắt buộc cho dòng throughput `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (tên triển khai đều là `hio-chan-sc`); số lượng message, dung lượng và topology producer/consumer nhất với ma trận blocking, nhận dạng các dòng blocking hiện có không thay đổi. `rt_select4_typed_rr` cùng `rt_select4_rr` cùng giao thức cùng tham số, chỉ đổi selector thành `TypedSelect` đơn thái; `rt_*_local_b100` dùng endpoint `!Send` cục bộ, chỉ đăng ký trên `HioCore` đơn luồng; hai dòng park cùng đối chiếu `_sc` của dòng throughput chung giữ quy tắc chọn phía "dung lượng nhỏ đi SC đối xứng, dung lượng lớn và không giới đi không đối xứng", `./tool/benchGuard.js` dùng tỷ số trung vị của hai bên để đưa ngưỡng hồi quy có thể thực thi. Khẩu độ đối thủ: endpoint async của `hio_chan` chạy trên `hio_exec`, `select` dùng `SelectMode::Rr`, `multiplex` dùng `Multiplex` bốn ring độc lập, `oneshot` dùng oneshot native; spsc/mpsc của `tokio` dùng `tokio::sync::mpsc`, `rt_select4_rr` và `rt_multiplex4` đều là `tokio::select!` luân phiên điểm khởi đầu trên bốn channel độc lập (an toàn hủy, không mất message), `rt_oneshot` dùng `tokio::sync::oneshot`, `rt_mpmc4_b100` do phía nhận mpsc không clone được mà mang `skip_reason` bỏ qua; `async-channel`, `kanal` và `crossfire` không có select/multiplex async bốn đường native, `rt_select4_rr`/`rt_multiplex4` của chúng dùng `select` công bằng thực sự treo trên bốn channel hữu hạn độc lập (xoay điểm khởi đầu poll bốn future `recv`, cả bốn đường chưa sẵn thì đăng ký toàn bộ waker và trả về `Pending`, không dùng `try_recv` + `yield` giả blocking nữa), `rt_oneshot` do task gửi độc lập điều khiển phía nhận treo thực; oneshot của `async-channel`/`kanal` dùng `bounded(1)` mô phỏng giao một lần.
- `net`: 64B echo, echo đồng thời 64 kết nối, proxy L4 4KiB, pipe stream 64KiB, tốc độ thiết lập kết nối, UDP ping-pong, UDP batch 64 gói, `net/udp_managed_64` (so sánh nhận gói có pool hóa quản trị và nhận gói bằng buffer phía gọi cổ điển trên cùng server loopback), Unix domain echo và echo mesh 4 lõi. `std::net`, `tokio`, `smol`, `compio` (Linux có thêm `monoio`) cùng `hio_tcp`/`hio_udp`/`hio_uds` so sánh trên cùng kịch bản; kết nối `hio` được tái sử dụng xuyên batch, mọi socket TCP bật `TCP_NODELAY`, `write_all` toàn bộ, kiểm tra EOF `got == 0` và dọn dẹp khi đóng. Các kịch bản mà mỗi lượt round-trip hoặc mỗi lần flush buffer socket cần đánh thức phía đối bên (echo đơn kết nối, proxy L4 4KiB, UDP ping-pong, UDP batch 64 gói và tốc độ thiết lập kết nối, tức `net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) cùng hai kịch bản pipe stream (`net/tcp_pipe_64k`, `net/uds_echo_64k`) cho task client và server chia sẻ cùng một runtime thread, nhất quán với mô hình phía đối bên của `tokio`/`smol`/`compio`, tránh tính chi phí scheduling đánh thức xuyên thread vào chi phí truyền dẫn. Echo 64 kết nối (`net/tcp_echo_multi_64`) và hai hàng managed/classic của `net/udp_managed_64` vẫn giữ server trên runtime thread độc lập: mỗi lần đánh thức phía client đều mang vài chục thao tác in-flight, một lần đánh thức đã phân bổ đều cho cả batch. Hành vi `hio` của `net/tcp_echo_multi_64` là 2 thread (client 1 + server 1), hành vi `std` là mỗi kết nối một thread, tổng cộng 64 thread, hàng này chỉ đo mô hình async đơn lõi, không trộn với mô hình cùng số lõi. Các hàng multi/proxy/udp-batch chưa được `compio`/`monoio` thực hiện được ghi rõ là không áp dụng thông qua `skip_reason`.
- `fs`: đọc tuần tự 64MiB (khối 1MiB), đọc ngẫu nhiên 4KiB (bộ đệm trang nóng), ghi tuần tự 64MiB (khối 1MiB), mở/đóng file, ghi vector batch 4×4KiB, thêm phía hio đọc Direct ngẫu nhiên 4KiB, ghi Direct ngẫu nhiên 4KiB và đọc Direct độ sâu hàng đợi cao QD=16. `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` và `hio_fs` so cùng máy; buffer phân bổ trước ngoài vòng lặp đo thời gian và tái sử dụng xuyên batch, đích ghi `truncate` hiển thị. File tạm do guard RAII xóa: đích ghi theo trường hợp kiểm thử giải phóng, file dữ liệu dùng chung xóa thống nhất khi kết thúc cả vòng chạy (kể cả unwind panic). `1m`, `4k` trong tên kịch bản chỉ độ dài khối; đọc tuần tự và ghi tuần tự mỗi bên di chuyển 64MiB.
- `req`: kết nối tái sử dụng Keep-Alive của HTTP/1.1 và HTTPS, 16 request song song và thân response 64KiB, máy chủ thường trú ngoài batch đo thời gian và client async `reqwest`/`hyper` không fallback API blocking. Client lần lượt là `hio::req`, `reqwest` async cao tầng (`resp.bytes().await`) và `hyper 1.x` thấp tầng. `hyper` có hai dòng tokio current-thread (`hyper-ct`) và 4 worker đa luồng (`hyper-mt`), cùng `hio`/`reqwest` dùng cùng một máy chủ loopback, cùng một tái sử dụng kết nối HTTP/1.1, cùng một provider TLS (rustls + ring) và tắt session ticket; `reqwest` và `hyper` đánh dấu riêng, không gộp. Báo cáo thời gian thực mỗi request (`ns_med`) và số request mỗi giây, dòng thân response lớn thống kê theo throughput byte.
- `tls`: TLS 1.3 bắt tay đầy đủ (`tls/handshake_full`), bắt tay khôi phục phiên (`tls/handshake_resume`), echo 4KiB, stream một chiều 16MiB. `hio_tls` chạy trên `hio_tcp` so với `tokio-rustls`; máy chủ dùng luồng và runtime độc lập, nhóm bắt tay đầy đủ tắt chứng nhận phiên, nhóm khôi phục máy chủ phát chứng nhận, client tái sử dụng cùng bộ lưu phiên; echo và stream một chiều sau khi thiết lập kết nối ở batch đầu thì tái sử dụng kết nối nóng xuyên batch, chỉ đo thời gian truyền, không trộn bắt tay vào mỗi mẫu nữa. Toàn bộ socket bật `TCP_NODELAY`.
- `dns`: hit bản ghi tĩnh, query toàn chuỗi UDP loopback, 64 query đồng thời cùng tên và micro-benchmark thuần mã/giải mã. `hio_dns` so với baseline `tokio` tối giản: kịch bản hit dùng bảng băm trần làm cận dưới, kịch bản query tắt cache, chỉ đo chi phí thực của mã hóa, gửi/nhận và giải mã; `dns/singleflight_64` kiểm chứng hio gộp 64 bên chờ thành một query đang đi, baseline tokio phát 64 datagram. `dns/codec_encode_query` và `dns/codec_decode_reply_a4` dùng cùng một tên và cùng một gói tin bốn bản ghi A, so mã/giải mã trên stack của `hio_dns` với `hickory-proto` 0.25. `hickory-resolver` sẽ đưa vào bộ stack DNS async đầy đủ thứ hai với các giá trị mặc định cache/truyền/single-flight hoàn toàn khác, nên vẫn chưa tích hợp.
- `mock`: hồi quy echo toàn chuỗi của `hio_mock` và hệ số chi phí hỗn loạn, không có đối thủ.

## Tích hợp đánh giá

trait là mặt tích hợp: kịch bản đồng bộ implement `SyncCase`, kịch bản async viết một lần trên adapter `Drive` rồi instantiate toàn bộ runtime, thư viện channel implement theo topology `ChanLib` (chặn), `MpmcLib` (nhiều consumer) hoặc `RtLib` dùng chung (endpoint async, ma trận chặn và `rt` dùng cùng một flavour, không còn duy trì hai bản sao). Đối thủ cắt riêng theo tính năng `bench-tên_thư_viện`, tính năng `bench` chứa toàn bộ; `monoio` chỉ biên dịch dưới tính năng `bench-monoio` của Linux, không vào đồ thị phụ thuộc Darwin/Windows.

Vòng lặp nhanh trên máy cục bộ:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

Bản nhị phân benchmark dùng chế độ biên dịch `bench`: thuộc tính `panic = "unwind"` của nó khớp với thư viện chuẩn được biên dịch sẵn, trong khi chế độ `release` dùng `immediate-abort` thì cần biên dịch lại `core`.

`--filter` lọc theo tên kịch bản, `--imp` lọc theo tên thực hiện, dạng con chuỗi, có thể chồng. Chạy riêng một thực hiện để phối hợp phân tích `sample`, `perf`. `--exact` đổi cả hai sang so khớp toàn chuỗi: một số tên kịch bản là tiền tố của kịch bạn (`chan/rt_spsc_b100` và đối chứng ép SC `chan/rt_spsc_b100_sc`), lọc con chuỗi nhất thiết chọn cả hai dòng, trong khi đếm cấp tiến trình không tách được xuống dòng, chỉ có thể dùng khớp toàn chuỗi để chọn riêng một dòng. `--sec` đặt số giây mục tiêu cho một mẫu đo, chỉ nhận giá trị từ 0.001 đến 1, vượt phạm vi thì báo lỗi thoát ngay, không cắt im lặng; sau lọc không còn use case đo được thì cũng thoát mã khác không, theo gợi ý đổi `--filter` rộng hơn để thử lại.

File báo cáo do `--out` chỉ định được ghi lại sau mỗi use case hoàn thành, khi một use case treo thì các use case đã xong vẫn giữ trong file, có thể gộp với kết quả chạy lại theo danh mục; chỉ thoát bình thường mới đại diện cả vòng hoàn chỉnh, bộ thu thập vẫn dùng mã thoát và dấu vân tay registry để xác định kết quả có dùng được không.

Benchmark đa máy phần cứng thật (danh sách máy trong mảng export của `~/.config/action/bench.js`):

```sh
bunx rs.bench            # tất cả máy chủ
bunx rs.bench -H local   # chỉ máy cục bộ
```

Đánh giá và kết xuất tài liệu bằng một lệnh (bao gồm xác minh dấu vân tay, tải SVG lên, kết xuất lại ngoại tuyến):

```sh
./bench/bench/bench.js                 # toàn bộ máy chủ
./bench/bench/bench.js --local         # chỉ máy hiện tại
./bench/bench/bench.js --host n1,sea   # máy chỉ định
./bench/bench/bench.js --render --offline
```

Mỗi host chạy độc lập: một host thất bại không ảnh hưởng các host còn lại, host thất bại không đưa kết quả cũ vào báo cáo; script liệt kê nguyên nhân thất bại sau khi render xong và thoát với mã khác không.

## Bằng chứng cấp tiến trình

`./tool/perfAudit.js` thu thập bằng chứng mà trung vị trạng thái ổn định không trả lời được, output cố định vào `target/perf/<run_id>/<host>/`, dọn thư mục tạm khi thoát hoặc nhận tín hiệu:

```sh
./tool/perfAudit.js hyperfine   # khởi động lạnh: net/tcp_conn_rate và fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` ưu tiên dùng `sync; echo 3 > /proc/sys/vm/drop_caches` làm `--prepare`, khi kernel từ chối thì hạ xuống warmup dài hơn; `asm` build sản phẩm `hio --bench audit_atomic` rồi dùng `objdump` trích mã máy của symbol chỉ định (có thể dùng `--package/--bench/--example` đổi mục tiêu); `mca` đưa cùng symbol vào `llvm-mca` xuất bảng nghẽn cổ; `strace` đếm số lần gọi hệ thống `epoll_wait`/`io_uring_enter`/`read`/`write` v.v. `--runs` kiểm tra số nguyên dương, `--warmup` kiểm tra số nguyên không âm, `--symbol` lọc dấu phẩy phải giữ ít nhất một symbol; chỉ subcommand thực sự chạy tạo thư mục con output tương ứng. Công cụ yêu cầu biên dịch native trên máy; máy chủ từ xa hiện chưa có đường dẫn thống nhất, có thể tự SSH vào máy đích chạy native script này (các wrapper chạy như `tool/testRun.js` v.v. chưa tích hợp vào `perfAudit.js`, sẽ kết nối sau).

## Công việc đơn vị không phụ thuộc tải

`./tool/insBench.js` dùng `perf stat` đếm một kịch bản làm bao nhiêu việc, chứ không đo nó mất bao lâu: tiến trình lân cận, tần số turbo và trần tần số có thể đẩy `ns_med` lệch mấy chục phần trăm, còn số lệnh thì không đổi. Vậy khi xác định "thay đổi có thực sự tiết kiệm hơn" thì dùng nó, khi xác định "người dùng chờ bao lâu" mới dùng `ns_med`.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` bao phủ toàn bộ tiến trình benchmark: warmup, hiệu chuẩn và mẫu đo thời gian đều chạy cùng một dòng, nên công cụ dựa trên cấu trúc lấy mẫu của `hio_bench` (`iter`, `lat_iter`, `retry_cnt`) tái tạo số đơn vị thực sự được tiến trình xử lý, rồi quy đổi thành số lệnh, chu kỳ, nhát rẽ, nhát rẽ sai và L1 miss cho mỗi message (hoặc mỗi byte, mỗi thao tác). `--repeat` lấy trung vị và đưa ra hệ số biến thiên giữa các lần lặp: cùng một build, biến động số lệnh thường dưới 1%, xuyên phiên do tỷ lệ thang hiệu chuẩn khác nhau có thể lệch hệ thống khoảng 2%. `--base` cho baseline và binary hiện tại đo xen kẽ từng vòng, chống trôi tốt hơn chạy tuần tự một vòng.

`--check` chạy tự kiểm tra built-in. Hướng: `TypedSelect` đơn hình phải làm ít việc hơn `Select` dị thể (cùng máy 409.7 so với 452.0 lệnh/tin, tỷ số 0.907). Lợi ích đã biết: trước và sau sửa wake bộ chọn, hai binary chạy xen kẽ ba vòng, số lệnh từ 541–553 giảm về 458–462 (−16.6%), chu kỳ −19.0%, cùng hướng với −23% của `ns_med`; hệ số biến động lặp cùng build 0.02%–1.1%.

Lọc benchmark mặc định là khớp con chuỗi, đếm lại là toàn tiến trình, nên mỗi lần chỉ đo được một dòng: khi va phải nhiều dòng khớp, công cụ tự đổi sang `--exact` thử lại, vẫn không chọn được mới báo lỗi, chứ không đưa ra con số sai do loãng. `perf_event_paranoid` cao quá cũng báo lỗi thoát, không im lặng trả 0.

## Chỉ số

Mỗi entry trước tiên hiệu chuẩn số lặp cho đến khi một batch lấp đầy cửa sổ lấy mẫu, rồi đo thời gian mười lăm mẫu, báo trung vị, độ sai tuyệt đối trung vị, P05, P95, cùng độ trễ đuôi P50 / P99 / P999 từ 128 lần dò thao tác đơn riêng biệt; khi thao tác đơn ngắn hơn độ hạt đồng hồ nền tảng, dò tự động đo thời gian trên một batch vài thao tác rồi quy đổi, batch ghi vào `lat_iter`, tránh thao tác cấp nanosecond bị lượng hóa thành 0. Kịch bản batch cố định (như quét cả file) không tách được thao tác đơn thì dùng đuôi trên của mẫu batch thay thế và giữ đầy đủ trường (`lat_iter` là 0). Throughput output theo đơn vị `Work`: dòng byte cho băng thông, dòng message cho msg/s, dòng thao tác không giả tốc độ byte. Khi độ sai tuyệt đối mẫu vượt 10% trung vị, hoặc P95 vượt 1,5 lần trung vị (đình chỉ ngẫu nhiên), tối đa đo lại hai nhóm và lấy nhóm có phân tán nhỏ hơn, số lần đo lại ghi theo dòng, tránh chiếm dụng tức thời trên máy dùng chung làm ô nhiễm tổng hợp. Cùng một kịch bản đăng ký nhiều triển khai hio, tổng hợp lấy cái nhanh nhất so với đối thủ tốt nhất. Tiến độ in stderr, stdout giữ JSON thuần cho bộ thu đọc.

Quyền lập lịch thread trong kịch bản kênh chặn giữa các lõi nằm trong tay hệ điều hành; cùng một bản build có thể ổn định rơi vào hai chế độ đánh thức khác nhau, khiến trung vị mỗi vòng biến đổi theo bội số. Chênh lệch dưới 2 lần không nên kết luận chỉ bằng một vòng, cần thu thập lại hoặc tăng `--sec` trước khi so sánh.

${ ./bench/detail.md }
