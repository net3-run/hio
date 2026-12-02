# hio_bare

Backend bare-metal và unikernel của hio. Nó dùng một `BarePlatHook` do mã cấp board cung cấp để thay thế các gọi hệ điều hành: đồng hồ monotonic, chờ ngắn `sevl`/`wfe`, ngủ dài `wfi` và ngắt liên nhân, cùng hai vòng hoàn thành cho thiết bị khối và NIC. Các năng lực miền như liệt kê volume, theo dõi mount, bộ nhớ dùng chung, cách ly tác vụ, console và tín hiệu được tích hợp qua các hook miền có thể tháo rời, không cần nhồi tất cả thiết bị vào cùng một giao diện.

Driver chỉ phụ thuộc `core` và `alloc`, có thể biên dịch trực tiếp trên `target_os = "none"`. Việc submit vẫn do thread vòng lặp kiểm soát: runtime lấy trình mô tả từ hàng đợi submit và lập trình thiết bị, sau khi thiết bị hoàn tác thì vòng hoàn tác của móc được điền `BareDoneItem`, móc chỉ thực hiện các thao tác phía ngắt không cấp phát, không khóa chặn. Móc miền thực thi đồng bộ trên lõi sở hữu, có thể giữ khóa cấp board trong thời gian ngắn, nhưng không được chặn hay ngủ.

## Đặc điểm cốt lõi

- Hai vòng submit và hai vòng hoàn tác: yêu cầu thiết bị khối và mạng được xếp hàng riêng, mã cấp board lấy trình mô tả theo hàng, phía ngắt điền hoàn tác theo khóa slot.
- Tăng bảng slot theo nhu cầu: driver không dự trữ slot khi khởi động, dung lượng tăng theo trang từ lần ghi đầu đến giới hạn `sq_cap`, địa chỉ slot ổn định suốt vòng đời của trình mô tả.
- Epoch chống tái sử dụng: khi giải phóng slot, epoch được tăng; sau khi tác vụ bị hủy, hoàn tác đến muộn do epoch không khớp sẽ được tính là hoàn tác cũ, không chạm vào slot đã tái sử dụng.
- Đánh thức không mất mát: mã đánh thức và bộ đếm hoàn thành được nén vào một `AtomicU64`, dùng một lần CAS để nhận thông báo và đẩy thế hệ; trước khi ngủ kiểm tra trong cùng vùng tới hạn, chờ ngắn dùng `sevl`/`wfe`, chờ dài dùng `wfi` cộng ngắt giữa các nhân.
- Tính năng chính giao: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` đều độc lập; mặc định tắt tất cả, có thể kết hợp tự do để biên dịch cho `aarch64-unknown-none` và `x86_64-unknown-none`.
- Hook lĩnh vực có thể tháo lắp: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` được gắn qua `BareDriver::set_*_hook`; khi thiếu hook, khả năng tương ứng sẽ trả về `Unsupported`, `cap()` cũng sẽ tắt khả năng đó theo.
- Kiểm tra quyền sở hữu handle: handle giám sát mount và giám sát tín hiệu mang định danh sở hữu, khi chuyển cho driver khác sẽ trả về `InvalidInput`, không thao tác nhầm slot không liên quan.
- Không phụ thuộc thư viện chuẩn: lỗi nội bộ driver thực hiện `Display` viết tay và chuyển đổi sang `hio_trait::IoError`, giữ nguyên mã trạng thái gốc của thiết bị; hook miền trả về trực tiếp `IoResult`, giao diện công khai không lộ enum lỗi nội bộ.

## Cổng tính năng

| Tên tính năng   | Mở kèm     | Khả năng bổ sung                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Mặc định rỗng   | Không           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` và `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Không           | `ShmDriver`, `BareShmRegion`, `BareShmHook` và hằng số căn chỉnh                    |
| `proc`   | Không           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` chỉ được đưa vào trong các lát cắt cần bảng slot có thể thu hồi; `shm` và `proc` hoàn toàn do các hook miền đảm nhận, không kéo theo phụ thuộc này.

## Bố cục tệp

| Tệp                     | Nội dung                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Xuất module và giao diện công khai.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` và `BareNullHook` có thể chuyển platform.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, hàng đợi descriptor và bảng slot tăng theo nhu cầu. |
| `src/future.rs`          | Task thao tác chờ hoàn tác: trạng thái, kết quả định dài, buffer đọc và buffer ghi.                 |
| `src/error.rs`           | Phân loại lỗi nội bộ và giải mã trạng thái hoàn tác.                                         |
| `src/event_queue.rs`     | Hàng đợi sự kiện dùng chung cho mount, thư mục và console.                                   |
| `src/op.rs`              | Mã thao tác, bit tùy chọn và bit cờ hoàn tác của trình mô tả.                                   |
| `src/fs.rs`              | Thực hiện `FsDriver` và `BareFile`.                                       |
| `src/fs_bulk.rs`         | Thực hiện `FsBulkDirDriver`: thư mục hàng loạt và thông tin volume.                           |
| `src/net.rs`             | Thực hiện `NetDriver`, `BareSock`, `BareUnboundSock` và `BareBufPool`.    |
| `src/watch.rs`           | Thực hiện `WatchDriver`, `BareDirWatch` và hàng đợi sự kiện thư mục.                  |
| `src/mount.rs`           | Thực hiện `MountWatchDriver`, `BareMountWatch` và hàng đợi sự kiện nóng tháo cắm.         |
| `src/shm.rs`             | Thực hiện `ShmDriver` và `BareShmRegion`.                                 |
| `src/proc.rs`            | Thực hiện `ProcSpawnDriver` và truy vấn trạng thái thoát.                               |
| `src/tty.rs`             | Thực hiện `TtyDriver`, `BareRawGuard` và hàng đợi sự kiện console.                  |
| `src/signal.rs`          | Thực hiện `SignalDriver`, `BareSignal` và gửi bitmap ngắt.                   |
| `tests/bare_sim.rs`      | Mô phỏng xác định: tiêm hoàn tác, ngắt liên lõi, timeout và hủy.                         |
| `tests/bare_ext_sim.rs`  | Mô phỏng móc miền: liệt kê volume, mount, trang chia sẻ, tác vụ, console và tín hiệu.             |

## Sử dụng và giao diện

Mã cấp board thực hiện móc trước, rồi giao driver cho thread vòng lặp:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Khung móc cấp board: mỗi phương pháp đọc hoặc điều khiển phần cứng tương ứng.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Đọc bộ định thời cấp board
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Kích sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Kiểm tra lại epoch đánh thức, rồi wfi hoặc hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Kích ngắt liên lõi
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Di chuyển hoàn tác khối đang chờ vào out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Di chuyển hoàn tác mạng đang chờ vào out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Thread vòng lặp trước tiên đẩy trình mô tả lưu tạm, dùng chúng để lập trình thiết bị, rồi chờ hoàn tác hoặc đánh thức liên lõi.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Lập trình thiết bị khối với item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` nhận `Arc<dyn BarePlatHook>`, mã cấp board có thể giữ handle của cùng một móc để tiêm ngắt, trong khi thread vòng tiếp tục giữ `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: tạo driver và handle đánh thức theo `DriverCfg`, bộ xử lý logic mặc định là zero.
- `with_shared_hook`: tạo driver với móc chia sẻ, tiện cho phía board giữ lối vào ngắt.
- `now_ns`: đọc đồng hồ đơn điệu cấp board, đồng thời thỏa mãn `Clock`.
- `flush_submit`: di chuyển trình mô tả lưu tạm sang hàng đợi submit có thể lấy; `submit_all` là false thì mỗi lần tối đa 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: lấy trình mô tả theo loại thiết bị, trả về số mục đã ghi.
- `submit_wait`: submit trước, rồi rút hết hai vòng hoàn tác; không có hoàn tác thì chờ ngắn theo timeout hoặc `wfi`, được đánh thức bởi ngắt liên lõi thì trả về zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: bộ đếm slot đang xử lý, hoàn thành cũ, orphan được hoàn thành giải phóng sau khi hủy, descriptor tạm lưu và descriptor chờ lấy.
- `local_wake`: trả về `BareWake` trỏ đến vòng lặp hiện tại.
- `BareQueue` phân biệt hàng đợi gửi của thiết bị khối và mạng; `slot_leak_cnt` báo cáo các slot chưa được trả lại khi driver bị hủy, để kiểm thử cấp bo mạch kiểm tra rò rỉ.

### Platform và topology

- `BarePlatform<H>` thực hiện `Platform`: `probe_topo` trả về `BareTopo` đơn lõi, `new_driver` dùng `H::default()` để xây móc; board cần tham số runtime dùng trực tiếp `BareDriver::new_on`.
- `BareTopo::new` (và `Default`) xây dựng topology hiệu năng đồng nhất đơn nhân, `with_cpu_li` nhận bảng bộ xử lý sẵn có của bo mạch; `pin_current` ghi lại nhân hiện tại, `pin_verify` đối chiếu bản ghi.
- `BareWake` thực hiện `RemoteWake`: `wake` tăng epoch đánh thức và kích ngắt liên lõi, `wake_from_core` dùng `sev` khi lõi nguồn chính là lõi sở hữu.

### Hệ thống tệp

Bật `fs` thì thực hiện `FsDriver`, loại handle là `BareFile`, `Cap::direct_io` là true.

- Mở, đọc, ghi, đồng bộ, điều chỉnh chiều dài, dự phân bổ, gợi ý truy cập và đóng đều đi qua hàng submit khối, buffer và đường dẫn do task giữ trước khi hoàn tác.
- `file_stat` và `fs_stat` sao chép `FileStat` thiết bị viết về từ buffer kết quả slot; buffer kết quả cố định 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` và `fs_sync_dir` chỉ điền trạng thái.
- `fs_read_dir` trả về `Unsupported`: bản ghi thư mục mang tên tệp dài biến đổi, ABI trình mô tả định dài không thể biểu diễn, board cần định dạng bản ghi riêng.

### Mạng

Bật `net` thì thực hiện `NetDriver`.

- `sock_open` gán số socket và đưa trình mô tả điều khiển vào hàng submit mạng, bit tùy chọn xem module `op`; `sock_adopt` chuyển handle chưa bind thành `BareSock` do vòng lặp sở hữu.
- `buf_pool_new` trả về `BareBufPool`, ghi nhận số khối và số byte mỗi khối; từ chối khi số khối hoặc byte mỗi khối bằng zero. `ManagedBuf` là `Vec<u8>`.
- `sock_close` đi qua vòng hoàn tác mạng, hoàn tác xong trả lại handle.

### Giám sát

Bật `watch` thì thực hiện `WatchDriver`.

- `dir_watch_open` lưu đường dẫn và bit lọc, từ chối lọc rỗng; board trên thread vòng lặp sau khi nhận thay đổi thư mục gọi `inject_dir_event`, driver ghim sự kiện và đánh thức task tương ứng.
- Handle giám sát khi hủy sẽ xóa sự kiện và người chờ của nó, không `dir_watch_close` cũng không để sót.
- `dir_watch_next` lấy toàn bộ sự kiện của giám sát đó một lần; khi task bị hủy chỉ xóa người chờ, không để sót sự kiện.
- `dir_watch_close` idempotent, sự kiện sau khi đóng bị vứt, chờ tiếp trả về `Closed`.
- `proc_wait_exit` và `raw_fd_wait` đi qua vòng hoàn thành mạng, lần lượt giải mã trạng thái thoát và cờ sẵn sàng; handle giám sát descriptor thô là `BareRawHandle`. Nếu đồng thời bật `proc` và gắn hook, `proc_wait_exit` hỏi `BareProcHook::wait_exit` trước, khi hook trả về `Unsupported` thì quay lại vòng hoàn thành.

### Móc miền

Các hook miền đều được lưu trong driver dưới dạng `&'static dyn`, gắn bằng `set_*_hook`. Hook chưa gắn khiến lời gọi tương ứng trả về `Unsupported`, `IoDriver::cap()` sẽ xóa bit tương ứng; hằng `CAP` vẫn phản ánh tính năng thời điểm biên dịch. `BareNullHook` là hiện thực rỗng hoàn toàn của hook nền tảng, dùng cho kiểm thử và khởi động cấp bo mạch chưa nối phần cứng.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` và `volume_info` hỗ trợ `FsBulkDirDriver`; `mount_list` cung cấp snapshot ban đầu cho giám sát mount. Bản ghi thư mục do tầng volume chỉ đọc cấp board sản xuất trực tiếp, không qua trình mô tả khối.
- `MountWatchDriver` (`watch`): `mount_watch_open` lần mở đầu dùng móc gieo snapshot; board báo nóng tháo cắm bằng `inject_mount_event`, driver cập nhật snapshot và đánh thức task chờ. Khi một giám sát tồn đọng quá 8 mục thì gộp thành một `Overflow`, bên gọi nên đọc lại `mount_list`. Handle mang định danh sở hữu, đưa cho driver khác trả `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` trả về địa chỉ gốc ánh xạ trực tiếp và handle vật lý từ pool trang vật lý được giữ lại; driver kiểm tra căn chỉnh và độ dài, khi `BareShmRegion` bị hủy thì trả lại hạn mức qua `shm_free`. Căn chỉnh mặc định 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` hỗ trợ tới 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` tiếp nhận vùng đã chuyển giao qua `shm_adopt`, mặc định trả về `Unsupported`.
- `BareProcHook` (`proc`): `spawn` trả pid và handle pipe luồng chuẩn, `signal` gửi `ProcSignal`, `wait_exit` báo `ProcExitStatus`; `proc_wait_status` lộ truy vấn trạng thái thoát.
- `BareConsoleHook` (`tty`): `info` trả về `TtyInfo`, `set_raw` trả về trạng thái thô trước khi chuyển; khi `BareRawGuard` bị hủy sẽ khôi phục chính xác trạng thái đó, có thể lồng an toàn. Bo mạch dùng `inject_tty_event` để báo phím nhấn, phím hủy hoặc thay đổi kích thước cửa sổ, `tty_next_event` đánh thức tác vụ chờ; giới hạn mỗi lần sự kiện là `BARE_TTY_EVENT_MAX`, loại sự kiện là `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): thủ tục xử lý ngắt chỉ set bit atomic, `take_pending` trên lõi vòng rút hết; driver ghim mỗi loại tín hiệu lên giám sát đã yêu cầu và đánh thức task, tín hiệu trùng được gộp. `inject_signal`/`inject_signal_set` cho thread vòng gửi trực tiếp. Handle giám sát cũng kiểm tra sở hữu, handle bên ngoài trả `InvalidInput`.

## ABI trình mô tả

`BareSubmitItem` là trình mô tả 12 trường `#[repr(C)]` (gồm trường `_pad` điền hiển thị), `slot_key` bằng zero nghĩa là chỉ điều khiển, không thu hoàn tác. Module `op` cho mã thao tác ổn định:

- Thao tác tệp 1 đến 16, thao tác mạng 32 và 33, thao tác giám sát 48 và 49.
- `flag` mang tùy chọn mở, mức đồng bộ, gợi ý truy cập hoặc hướng sẵn sàng; `handle` là handle tệp, socket, giám sát hay tiến trình; `off` cùng `arg0`, `arg1` mang độ lệch và vô hướng thêm; `addr` và `len` mô tả đầu vào, `out_addr` và `out_len` mô tả đầu ra định dài.

`BareDoneItem` là bản ghi 16 byte `#[repr(C)]`: `slot_key` trỏ về slot, `res` là số byte, handle hay trạng thái âm, `flag` là cờ sẵn sàng hay cờ thoát. Trạng thái âm ánh xạ sang `IoError`, mã gốc được giữ.

