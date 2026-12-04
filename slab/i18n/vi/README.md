[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Lớp nền tảng tiết kiệm bộ nhớ của runtime hio cung cấp ba cấu trúc cho vòng lặp sự kiện một lõi: chuỗi chờ xâm nhập, các slot đang xử lý được quản lý theo trang, và bảng cache trạng thái sẵn sàng của descriptor.

Các lời gọi hệ thống kiểu hoàn tất vẫn giữ buffer và cấu trúc nền tảng cho đến khi trả về, trong khi task có thể bị hủy trước; bộ lập lịch còn phải xả các waker theo thứ tự FIFO và giữ lại phía người dùng các sự kiện biên mà kernel chỉ báo cáo một lần. Cả ba cấu trúc đều chỉ thuộc về một lõi và không được chia sẻ giữa các luồng.

## Đặc điểm cốt lõi

- Chuỗi chờ xâm nhập: `LinkNode` chiếm 16 byte, được định vị bằng con trỏ trước/sau và độ lệch cố định; danh sách liên kết không sở hữu phần tử, `DrainGuard` dùng sentinel để triển khai xả FIFO an toàn tái nhập, callback có thể tiếp tục enqueue sau sentinel.
- Slot đang xử lý: `InFlightSlot` đúng 64 byte, `SlotCtx` nằm ở độ lệch 0, cấu trúc phủ của nền tảng có thể trao trực tiếp địa chỉ slot cho kernel.
- Payload mồ côi: payload có kích thước không quá 24 byte và căn chỉnh không quá 8 byte khi hủy được lưu nội tuyến, các payload còn lại được box; cả hai chỉ được giải phóng khi completion đến, destructor vẫn ở trên lõi sở hữu.
- Bảng phân trang: mỗi trang 4KB, chứa 64 slot; bitmap `u64` hai cấp, mỗi lần tìm trang trống và slot trống chỉ dùng một `trailing_zeros`.
- Thu hồi thích ứng: `PagedSlab::reclaim_idle` dùng EWMA số nguyên để ước lượng số slot đang hoạt động, chỉ giải phóng các trang có mặt nạ đầy hoàn toàn.
- Chống ABA: số thế hệ lớn nhất của trang được thu hồi nâng `gen_floor` một cách đơn điệu, trang mới bắt đầu từ thế hệ cao hơn, completion đến muộn sẽ không khớp với slot được tái sử dụng.
- Cache sẵn sàng: `ReadySlot` không quá 48 byte, lưu `ReadyMask`, số byte có thể đọc và các waker ở hai phía đọc/ghi; việc thu hồi segment cũng yêu cầu mọi slot đều trống.
- Xác định còn sống bằng một lần so sánh: slot đặt nguyên thế hệ vào 32 bit thấp của một word 64 bit, bit cao nhất để làm dấu hiệu rảnh; các key vượt quá `GEN_MAX` bị từ chối trước, chỉ một phép so sánh là đủ để xác định còn sống hay không; slot rảnh, slot đã nghỉ và mục thư mục trống đều không khớp với bất kỳ key nào, nên sự kiện đến muộn và key giả mạo đều không lọt vào.
- Cache slot gần nhất: slot vừa được cấp phát hoặc giải phóng, cùng địa chỉ và key, được giữ lại trong bảng; việc đăng ký và hủy đăng ký của nó không đọc directory, không chạm vào bitmap; khi đóng kết nối, đúng là dòng cache được làm nóng lúc chấp nhận kết nối sẽ được hit.
- Không phụ thuộc bên ngoài: chỉ dùng standard library và các layout assertion của `hio_trait`, không đưa vào lock, atomic hoặc kiểu chia sẻ liên lõi.
- Bố cục tại thời điểm biên dịch: các cấu trúc quan trọng được cố định kích thước byte và căn chỉnh bằng `assert_size!` và `assert_align!`.

## Bố cục tệp

- `src/lib.rs`: xuất module, mọi kiểu công khai đều được import từ gốc crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` và `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 byte, key thế hệ và ngữ cảnh payload mồ côi.
- `src/paged.rs`: trang 4KB, bitmap hai cấp và thu hồi cấp trang.
- `src/ready.rs`: slot sẵn sàng không quá 48 byte, thư mục segment và cache sẵn sàng.
- `examples/slab_basic.rs`: ví dụ minh họa đầy đủ có thể chạy được.

## Sử dụng và giao diện

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Xem ví dụ minh họa đầy đủ tại [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Giao diện

### Danh sách liên kết xâm nhập

`LinkTarget` chỉ ra độ lệch byte `NODE_OFFSET` của `LinkNode` được nhúng; một khi giá trị đã vào danh sách thì phải giữ địa chỉ cố định, ví dụ minh họa dùng `Box` kết hợp pin để thực hiện.

`IntrusiveList<T>` không sở hữu phần tử, chỉ ghi lại con trỏ nút.

- `new` / `is_empty`: tạo danh sách trống và kiểm tra rỗng.
- `push_back` / `push_front`: đưa vào danh sách ở đuôi hoặc đầu; bên gọi đảm bảo target cố định và chưa được liên kết vào danh sách khác.
- `peek_front` / `peek_back`: đọc target ở đầu hoặc cuối mà không tách khỏi danh sách.
- `pop_front` / `pop_back`: tách khỏi danh sách và trả về target.
- `remove`: tách target được chỉ định trong thời gian hằng số, trả về `false` nếu chưa được đưa vào danh sách.
- `detach_all`: lấy toàn bộ danh sách trong thời gian hằng số, danh sách gốc được làm trống.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel đánh dấu ranh giới xả của lượt này ở cuối danh sách; chỉ các phần tử trước sentinel mới được pop.

`DrainGuard::new` gắn sentinel vào cuối danh sách, `pop_next` lần lượt trả về các phần tử trước sentinel; khi guard bị hủy thì tháo sentinel. Trong thời gian xả, callback chỉ có thể `push_back` hoặc `remove`; phần tử mới rơi vào sau sentinel nên không kéo dài lượt này.

### Slot đang xử lý

`SlotState` gồm `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` và `OrphanNotif`.

`InFlightSlot` cố định 64 byte, trạng thái và cờ orphan được nén chung trong một byte.

- `new`: tạo slot rảnh với thế hệ được chỉ định.
- `arm`: đưa slot từ rảnh sang `Submitted`, ghi lại loại thao tác và cờ phụ.
- `register_waker` / `complete` / `complete_notif`: đăng ký waker, áp dụng hoàn tất; thao tác hai giai đoạn trước tiên chuyển vào `PendingNotif`, giai đoạn thứ hai hoàn tất rồi mới wake.
- `take_result`: sau khi hoàn tất, lấy ra mã kết quả và cờ hoàn tất.
- `abandon`: chuyển giao payload khi task bị bỏ; payload có kích thước không quá 24 byte và căn chỉnh không quá 8 byte được lưu nội tuyến, phần còn lại được box, chỉ khi completion đến mới được hủy, trả về `true` cho biết slot có thể được giải phóng ngay lập tức.
- `abandon_keep_ctx`: khi kernel vẫn còn giữ cấu trúc phủ ngữ cảnh, chỉ đổi trạng thái, không ghi payload.
- `reset_free`: xóa trống slot và tăng thế hệ; báo không thể tái sử dụng khi thế hệ cạn kiệt.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: đọc trạng thái, cờ và thế hệ.
- `ctx_raw_ptr` / `raw_ctx_ptr`: lấy địa chỉ thô của ngữ cảnh; `gen_raw` / `is_free_raw` đọc thế hệ và trạng thái rảnh mà không tạo tham chiếu.

`SlotCtx` là một union 32 byte, độ lệch 0 trùng với địa chỉ slot.

- `empty` / `is_inline`: tạo ngữ cảnh rỗng, xác định payload có thể lưu nội tuyến hay không.
- `raw_ptr`: dạng xem thô 32 byte được trao cho nền tảng.
- `store_orphan` / `drop_orphan`: ghi payload mồ côi và cài đặt destructor, hoặc giải phóng trên lõi sở hữu.

`SlotKey` gồm `idx` và `r#gen`; `encode` / `decode` chuyển đổi giữa word 64 bit và key. `CompleteAction` là `None`, `Wake` và `ReleaseSlot`.

### Bảng phân trang

`PagedSlab` quản lý 64 slot đang xử lý theo trang 4KB; `SLOT_PER_PAGE` là số slot mỗi trang; `Page` là kiểu bố cục trang, được assert tại thời điểm biên dịch là 4096 byte và căn chỉnh 4096.

- `new` / `with_min_keep_page`: tạo bảng và đặt số trang tối thiểu cần giữ lại.
- `alloc` / `free`: phân bổ slot đã được nạp và trả về key, hoặc giải phóng theo key; slot cạn kiệt thế hệ sẽ nghỉ hưu, không quay lại bitmap rảnh nữa.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: lấy con trỏ thô, view chia sẻ hoặc view độc quyền theo key; key hết hạn trả về `None`.
- `reclaim_idle`: nhận đồng hồ nanosecond đơn điệu, giải phóng các trang trống hoàn toàn theo mục tiêu EWMA và trả về số trang.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: số slot đang hoạt động, số trang đang hoạt động, số byte đã chiếm và điểm bắt đầu thế hệ của trang mới.

### Bảng sẵn sàng

`ReadyTable` lưu trạng thái descriptor theo segment 64 slot; `READY_PER_SEG` là số slot mỗi segment.

- `new` / `with_min_keep_seg`: tạo bảng và đặt số segment tối thiểu cần giữ lại.
- `register` / `unregister`: đăng ký descriptor và trả về `ReadyKey`, hoặc hủy đăng ký theo key và tăng thế hệ; slot vừa được giải phóng được ưu tiên cấp phát, còn lại lấy slot rảnh thấp nhất.
- `mark_ready`: hợp nhất bit sẵn sàng và gợi ý byte có thể đọc, trả về các waker được đánh thức ở cả phía đọc và phía ghi.
- `take_rd_hint` / `peek_rd_hint`: lấy đi hoặc đọc gợi ý byte có thể đọc; key hết hạn trả về `None`.
- `poll_read` / `poll_write`: nếu đã sẵn sàng thì trả về mặt nạ đã cache, ngược lại đăng ký waker hiện tại và trả về `Pending`; key hết hạn trả về `Ready(None)`.
- `clear_ready`: xóa bit sẵn sàng được chỉ định; khi xóa bit có thể đọc thì đồng thời bỏ gợi ý byte.
- `reclaim_idle`: giải phóng các segment trống hoàn toàn và trả về số segment; segment chứa slot đã nghỉ vẫn được giữ lại.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: con trỏ thô và thống kê đang hoạt động.

`ReadyMask` là tập 4 bit đóng (lưu dưới dạng `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` và `ERR` là các bit cố định; `from_raw` loại bỏ các bit không xác định, `raw`, `is_empty`, `has`, `has_any`, `union` và `without` cung cấp phép toán bit, ngoài ra còn triển khai `BitOr`, `BitOrAssign` và `BitAnd`.

`ReadyKey` gồm `idx` và `r#gen`; `encode` / `decode` chuyển đổi giữa word 64 bit và key. Thế hệ không vượt quá `GEN_MAX` (2³¹ − 1); slot đã chạm đỉnh sẽ nghỉ hưu và không được cấp phát nữa. `ReadySlot` cung cấp `new`, `r#gen`, `rd_hint` và `ready_mask`.
