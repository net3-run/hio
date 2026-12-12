[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

ชั้นพื้นฐานหน่วยความจำต่ำของรันไทม์ hio ซึ่งจัดเตรียมโครงสร้างสามส่วนให้ลูปเหตุการณ์แบบแกนเดียว: ห่วงโซ่การรอแบบบุกรุก, ช่องที่กำลังดำเนินการซึ่งจัดการแบบแบ่งหน้า, และตารางที่แคชสถานะพร้อมของตัวอธิบาย

การเรียกระบบแบบเสร็จสิ้นยังคงถือบัฟเฟอร์และโครงสร้างแพลตฟอร์มไว้จนกว่าจะกลับ แต่ task อาจถูกยกเลิกก่อน; ตัวจัดกำหนดการยังต้องระบายตัวปลุกตามลำดับเข้าก่อนออกก่อน และเก็บเหตุการณ์ขอบที่เคอร์เนลรายงานเพียงครั้งเดียวไว้ฝั่งผู้ใช้ โครงสร้างทั้งสามส่วนเป็นของแกนเดียวเท่านั้น ไม่แชร์ข้ามเธรด

## คุณสมบัติหลัก

- ห่วงโซ่การรอแบบบุกรุก: `LinkNodete` ใช้ 16 ไบต์ ระบุตำแหน่งด้วยพอยน์เตอร์ก่อนหน้า-ถัดไปและออฟเซ็ตคงที่; ลิสต์เชื่อมไม่ถือครององค์ประกอบ `DrainGuard` ใช้ sentinel ทำการระบายแบบเข้าก่อนออกก่อนที่ปลอดภัยต่อการเข้าซ้ำ callback สามารถเข้าคิวต่อได้หลังจาก sentinel
- ช่องที่กำลังดำเนินการ: `InFlightSlot` มีขนาด 64 ไบต์พอดี `SlotCtx` อยู่ที่ออฟเซ็ต 0 โครงสร้างครอบแพลตฟอร์มสามารถส่งที่อยู่ช่องให้เคอร์เนลได้โดยตรง
- เพย์โหลดกำพร้า: เมื่อยกเลิก เพย์โหลดที่มีขนาดไม่เกิน 24 ไบต์และการจัดแนวไม่เกิน 8 ไบต์จะถูกเก็บแบบอินไลน์ ที่เหลือจะถูกบ็อกซ์; ทั้งสองแบบจะถูกปลดปล่อยเมื่อการเสร็จสิ้นมาถึงเท่านั้น การทำลายยังคงอยู่บนแกนเจ้าของ
- แผ่นแบ่งหน้า: แต่ละหน้า 4KB บรรจุ 64 ช่อง บิตแมป `u64` สองระดับใช้ `trailing_zeros` ครั้งละหนึ่งครั้งเพื่อหาหน้าว่างและช่องว่าง
- การเรียกคืนแบบปรับตัว: `PagedSlab::reclaim_idle` ใช้ EWMA แบบจำนวนเต็มประมาณจำนวนช่องที่ใช้งานอยู่ ปลดปล่อยเฉพาะหน้าที่มาสก์เต็มทั้งหมด
- ป้องกัน ABA: รุ่นสูงสุดของหน้าที่เรียกคืนจะยก `gen_floor` ที่เพิ่มขึ้นทางเดียว หน้าใหม่เริ่มจากรุ่นที่สูงกว่า การเสร็จสิ้นที่มาสายจะไม่ชนกับช่องที่นำกลับมาใช้
- แคชพร้อม: `ReadySlot` ไม่เกิน 48 ไบต์ เก็บ `ReadyMask` จำนวนไบต์ที่อ่านได้ และตัวปลุกทั้งสองฝั่งอ่านและเขียน; การเรียกคืนเซกเมนต์ก็ต้องการให้ช่องว่างทั้งหมดเช่นกัน
- การตัดสินว่ายังมีชีวิตด้วยการเปรียบเทียบครั้งเดียว: ช่องวางรุ่นไว้ตามเดิมใน 32 บิตล่างของคำ 64 บิต บิตสูงสุดกันไว้เป็นเครื่องหมายว่าง; คีย์ที่เกิน `GEN_MAX` จะถูกปฏิเสธก่อน การเปรียบเทียบครั้งเดียวก็ตัดสินได้ว่ายังมีชีวิตหรือไม่ ช่องว่าง ช่องที่ปลดระวาง และรายการไดเรกทอรีว่างจะไม่ตรงกับคีย์ใดเลย เหตุการณ์ที่มาสายและคีย์ปลอมจึงเข้ามาไม่ได้
- แคชช่องล่าสุด: ช่องที่ส่งมอบหรือปลดปล่อยล่าสุดพร้อมที่อยู่และคีย์ยังคงอยู่ในตาราง การลงทะเบียนและการยกเลิกการลงทะเบียนไม่ต้องอ่านไดเรกทอรี ไม่แตะบิตแมป; เมื่อปิดการเชื่อมต่อจะตรงกับแคชไลน์ที่อุ่นไว้ตอนรับการเชื่อมต่อพอดี
- ไม่มีการพึ่งพาภายนอก: ใช้เพียงไลบรารีมาตรฐานและการยืนยันเลย์เอาต์ของ `hio_trait` ไม่นำเข้าล็อก อะตอม หรือประเภทที่แชร์ข้ามแกน
- เลย์เอาต์เวลาคอมไพล์: โครงสร้างสำคัญถูกกำหนดขนาดไบต์และการจัดแนวด้วย `assert_size!` และ `assert_align!`

## เลย์เอาต์ไฟล์

- `src/lib.rs`: การส่งออกโมดูล ประเภทสาธารณะทั้งหมดนำเข้าจากรากของ crate
- `src/list.rs`: `LinkNode`, `IntrusiveList` และ `DrainGuard`
- `src/slot.rs`: `InFlightSlot` 64 ไบต์ คีย์รุ่น และบริบทเพย์โหลดกำพร้า
- `src/paged.rs`: หน้า 4KB บิตแมปสองระดับ และการเรียกคืนระดับหน้า
- `src/ready.rs`: ช่องพร้อมที่มีขนาดไม่เกิน 48 ไบต์ ไดเรกทอรีเซกเมนต์ และแคชพร้อม
- `examples/slab_basic.rs`: ตัวอย่างสาธิตที่รันได้แบบครบถ้วน

## การใช้งานและอินเทอร์เฟซ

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

ดูตัวอย่างสาธิตแบบครบถ้วนได้ที่ [examples/slab_basic.rs](../../examples/slab_basic.rs)

## อินเทอร์เฟซ

### ลิสต์เชื่อมแบบบุกรุก

`LinkTarget` ระบุออฟเซ็ตไบต์ `NODE_OFFSET` ของ `LinkNode` ที่ฝังอยู่; เมื่อค่าเข้าลิสต์เชื่อมแล้วจะต้องรักษาที่อยู่คงที่ ตัวอย่างใช้ `Box` ร่วมกับ pin เพื่อทำเช่นนี้

`IntrusiveList<T>` ไม่ถือครององค์ประกอบ เขียนเฉพาะพอยน์เตอร์โนด

- `new` / `is_empty`: สร้างลิสต์ว่างและตรวจสอบว่าง
- `push_back` / `push_front`: เข้าลิสต์เชื่อมที่ท้ายหรือหัว ผู้เรียกต้องรับประกันว่าเป้าหมายคงที่และไม่ได้เชื่อมอยู่ในลิสต์อื่น
- `peek_front` / `peek_back`: อ่านเป้าหมายหัวหรือท้ายโดยไม่ถอดออกจากลิสต์
- `pop_front` / `pop_back`: ถอดออกจากลิสต์และคืนเป้าหมาย
- `remove`: ถอดเป้าหมายที่ระบุในเวลาคงที่ คืน `false` เมื่อไม่ได้อยู่ในลิสต์
- `detach_all`: ยึดทั้งลิสต์ในเวลาคงที่ ลิสต์เดิมว่างลง
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel อยู่ที่ท้ายลิสต์เพื่อทำเครื่องหมายขอบเขตการระบายรอบนี้ จะป๊อปเฉพาะองค์ประกอบก่อนหน้า sentinel

`DrainGuard::new` แขวน sentinel ไว้ที่ท้ายลิสต์ `pop_next` จะคืนองค์ประกอบก่อนหน้า sentinel ตามลำดับ; เมื่อ guard ถูกทำลายจะถอด sentinel ออก ระหว่างการระบาย callback ทำได้แค่ `push_back` หรือ `remove` องค์ประกอบใหม่จะอยู่หลัง sentinel และไม่ยืดรอบนี้

### ช่องที่กำลังดำเนินการ

`SlotState` ประกอบด้วย `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` และ `OrphanNotif`

`InFlightSlot` ขนาดคงที่ 64 ไบต์ สถานะและเครื่องหมายกำพร้าอัดอยู่ในไบต์เดียวกัน

- `new`: สร้างช่องว่างที่ระบุรุ่น
- `arm`: ช่องเปลี่ยนจากว่างเข้าสู่ `Submitted` บันทึกประเภทการดำเนินการและเครื่องหมายเสริม
- `register_waker` / `complete` / `complete_notif`: ลงทะเบียนตัวปลุก ใช้การเสร็จสิ้น; การดำเนินการแบบสองท่อนจะเข้าสู่ `PendingNotif` ก่อน ท่อนที่สองเสร็จสิ้นแล้วจึงปลุก
- `take_result`: เมื่อเสร็จสิ้นแล้วดึงรหัสผลลัพธ์และเครื่องหมายเสร็จสิ้น
- `abandon`: ส่งต่อเพย์โหลดเมื่อ task ถูกทิ้ง; เพย์โหลดที่มีขนาดไม่เกิน 24 ไบต์และการจัดแนวไม่เกิน 8 ไบต์จะถูกเก็บแบบอินไลน์ ที่เหลือจะถูกบ็อกซ์ ทำลายเมื่อการเสร็จสิ้นมาถึง คืน `true` หมายความว่าช่องสามารถปลดปล่อยได้ทันที
- `abandon_keep_ctx`: เมื่อเคอร์เนลยังคงถือโครงสร้างครอบบริบทอยู่ จะเปลี่ยนแค่สถานะ ไม่เขียนเพย์โหลด
- `reset_free`: ล้างช่องและเลื่อนรุ่น; รายงานว่าไม่สามารถนำกลับมาใช้ได้เมื่อรุ่นหมด
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: อ่านสถานะ เครื่องหมาย และรุ่น
- `ctx_raw_ptr` / `raw_ctx_ptr`: รับที่อยู่ดิบของบริบท; `gen_raw` / `is_free_raw` อ่านรุ่นและสถานะว่างโดยไม่สร้างเรฟเฟอเรนซ์

`SlotCtx` เป็นยูเนียน 32 ไบต์ ออฟเซ็ต 0 ตรงกับที่อยู่ช่อง

- `empty` / `is_inline`: สร้างบริบทว่าง ตัดสินว่าเพย์โหลดสามารถอินไลน์ได้หรือไม่
- `raw_ptr`: มุมมอง 32 ไบต์ดิบที่มอบให้แพลตฟอร์ม
- `store_orphan` / `drop_orphan`: เขียนเพย์โหลดกำพร้าและติดตั้งตัวทำลาย หรือปลดปล่อยบนแกนเจ้าของ

`SlotKey` ประกอบด้วย `idx` และ `r#gen` `encode` / `decode` แปลงระหว่างคำ 64 บิตกับคีย์ `CompleteAction` คือ `None`, `Wake` และ `ReleaseSlot`

### แผ่นแบ่งหน้า

`PagedSlab` จัดการ 64 ช่องที่กำลังดำเนินการด้วยหน้า 4KB `SLOT_PER_PAGE` คือจำนวนช่องต่อหน้า `Page` เป็นประเภทเลย์เอาต์หน้า ยืนยันเวลาคอมไพล์ว่ามีขนาด 4096 ไบต์และการจัดแนว 4096

- `new` / `with_min_keep_page`: สร้างตาราง และกำหนดจำนวนหน้าที่เก็บไว้อย่างน้อย
- `alloc` / `free`: จัดสรรช่องที่โหลดแล้วและคืนคีย์ หรือปลดปล่อยตามคีย์; ช่องที่รุ่นหมดจะปลดระวาง ไม่กลับสู่บิตแมปว่างอีก
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: รับพอยน์เตอร์ดิบ มุมมองร่วม หรือมุมมองผูกขาดตามคีย์; คีย์ที่หมดอายุคืน `None`
- `reclaim_idle`: รับนาฬิกานาโนวินาทีแบบเพิ่มทางเดียว ปลดปล่อยหน้าเต็มที่ว่างตามเป้าหมาย EWMA และคืนจำนวนหน้า
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: จำนวนช่องที่ใช้งาน จำนวนหน้าที่ใช้งาน ไบต์ที่ใช้ และจุดเริ่มรุ่นของหน้าใหม่

### ตารางพร้อม

`ReadyTable` เก็บสถานะตัวอธิบายเป็นเซกเมนต์ละ 64 ช่อง `READY_PER_SEG` คือจำนวนช่องต่อเซกเมนต์

- `new` / `with_min_keep_seg`: สร้างตาราง และกำหนดจำนวนเซกเมนต์ที่เก็บไว้อย่างน้อย
- `register` / `unregister`: ลงทะเบียนตัวอธิบายและคืน `ReadyKey` หรือยกเลิกการลงทะเบียนตามคีย์และเลื่อนรุ่น; ช่องที่ปลดปล่อยล่าสุดจะถูกส่งมอบก่อน ที่เหลือเลือกช่องว่างที่ต่ำสุด
- `mark_ready`: รวมบิตพร้อมและคำใบ้ไบต์ที่อ่านได้ คืนตัวปลุกที่ถูกปลุกของฝั่งอ่านและเขียน
- `take_rd_hint` / `peek_rd_hint`: นำออกหรืออ่านคำใบ้ไบต์ที่อ่านได้ คีย์ที่หมดอายุคืน `None`
- `poll_read` / `poll_write`: หากพร้อมแล้วคืนมาสก์ที่แคชไว้ มิฉะนั้นลงทะเบียนตัวปลุกปัจจุบันและคืน `Pending`; คีย์ที่หมดอายุคืน `Ready(None)`
- `clear_ready`: ลบบิตพร้อมที่ระบุ; เมื่อล้างบิตอ่านได้ จะทิ้งคำใบ้ไบต์พร้อมกัน
- `reclaim_idle`: ปลดปล่อยเซกเมนต์ที่ว่างทั้งหมดและคืนจำนวนเซกเมนต์ เซกเมนต์ที่มีช่องปลดระวางจะเก็บไว้
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: พอยน์เตอร์ดิบและสถิติที่ใช้งาน

`ReadyMask` เป็นเซต 4 บิตแบบปิด (เก็บเป็น `u8`) `EMPTY`, `READ`, `WRITE`, `EOF` และ `ERR` เป็นบิตคงที่; `from_raw` ทิ้งบิตที่ไม่รู้จัก `raw`, `is_empty`, `has`, `has_any`, `union` และ `without` ให้การดำเนินการระดับบิต และยังมี `BitOr`, `BitOrAssign` และ `BitAnd`

`ReadyKey` ประกอบด้วย `idx` และ `r#gen` `encode` / `decode` แปลงระหว่างคำ 64 บิตกับคีย์ รุ่นไม่เกิน `GEN_MAX` (2³¹ − 1) ช่องที่ถึงขีดสูงสุดจะถูกปลดระวางและไม่ถูกส่งมอบอีก `ReadySlot` มี `new`, `r#gen`, `rd_hint` และ `ready_mask`
