[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

ชั้นพื้นฐานของบัฟเฟอร์ใน hio runtime ให้การจัดเก็บแบบ aligned, view แบบกระชับ, local ownership แบบไม่ใช้ atomics, pool ของ page-aligned block และคอมโพไซเซอร์อ่าน/เขียนแบบไม่ boxing สำหรับ single-core event loop.

การเรียกใช้แบบ completion ของการอ่าน/เขียน ห้ามมี exclusive pointer ใน user-space ระหว่างที่ kernel ครอบครองบัฟเฟอร์ และเมื่อกลับคืนต้องส่งบัฟเฟอร์กลับในสภาพเดิม `hio_buf` กักเก็บข้อจำกัดเหล่านี้ไว้ใน type: ที่อยู่มีเสถียรตลอด lifecycle, ownership ส่งมอบทั้งก้อนแล้วสร้างใหม่, ไม่รั่ว allocation ไม่ว่าล้มเหลวหรือถูกยกเลิก.

## คุณสมบัติหลัก

- การส่งมอบไม่เหลือ alias: token ถือ ownership ของ block ทั้งก้อน ระหว่างที่ kernel ใช้งานไม่มี dangling reference.
- ที่อยู่มีเสถียร: inline payload ถูกระดับสูงเป็น shared block ก่อนส่งมอบให้ kernel การย้าย token ไม่ทำให้ pointer หมดความถูกต้อง.
- View แบบกระชับ: offset ใช้ `u32` เก็บ การตัดแบ่งซ้ำไม่มีการจัดสรรใหม่.
- การนับแบบไม่ใช้ atomics: ใช้จำนวนเต็มธรรมดาใน single-core เพื่อรักษาจำนวน owner ลดคำสั่ง atomic.
- Pool แบบ zero-copy: การ freeze ส่งมอบ ownership เท่านั้น block ถูกส่งคืนเมื่อ view สุดท้ายถูกปล่อย.
- การ reclaim เมื่อว่าง: ตัดสินใจตาม high-watermark ของ active ว่าจะ unmap หรือ discard resident page ในที่.
- ล้มเหลวไม่สูญบัฟเฟอร์: คอมโพไซเซอร์ส่งกลับ error พร้อมบัฟเฟอร์.
- `bytes` เป็น optional: ให้ wrapper สำหรับ `Bytes` และ `BytesMut`.

## โครงสร้างไฟล์

- `src/lib.rs`: การ export โมดูล type ทุกตัวที่ public นำเข้าจาก crate root.
- `src/error.rs`: `BufError` และการแปลงเป็น `io::Error`.
- `src/sys.rs`: system call ส่วนตัว, huge-page hint, การ map/release ของ page block และการ discard resident page.
- `src/raw.rs`: `IoPair` พร้อม `ByteBuf` และ `ByteBufMut` ภายใต้ dependency `bytes` แบบ optional.
- `src/aligned.rs`: `ALIGN_4K` และ `AlignedBuf`.
- `src/slice.rs`: `Slice` และ trait ขยายการตัดแบ่งฝั่งอ่าน/เขียน `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` และ token `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` และ `CLASS_CNT`.
- `src/comb.rs`: trait คอมโพไซเซอร์ทั้งสี่ พร้อม `copy_managed` และ `copy_managed_pooled`.
- `examples/buf_basic.rs`: ตัวอย่างครบถ้วนที่รันได้.

## การใช้งานและอินเทอร์เฟซ

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

ตัวอย่างครบถ้วนที่รันได้ ดูที่ [examples/buf_basic.rs](../../examples/buf_basic.rs).

## อินเทอร์เฟซ

### การจัดเก็บแบบ aligned

ที่อยู่เริ่มต้นของ `AlignedBuf` จัดให้ตรงตาม `ALIGN_4K` (4096 ไบต์) struct ใช้ 24 ไบต์ ใช้สำหรับการอ่าน/เขียนโดยตรง ครอบครอง allocation ทั้งก้อน ย้ายข้าม thread ได้ แต่ไม่แชร์ writable byte.

- `try_with_cap` / `with_cap`: จัดสรร `cap` ไบต์ ความยาวที่มองเห็นเป็นศูนย์ ถ้า layout ไม่สามารถแทนได้ ตัวแรกคืน `BufError::CapOverflow` ตัวหลัง panic โดยตรง.
- `with_zeroed`: จัดสรร `cap` ไบต์และ initialize เป็นศูนย์ ความยาวที่มองเห็นเท่ากับ capacity.
- `from_slice`: จัดสรรและคัดลอก `src` ความยาวที่มองเห็นเท่ากับความยาวของ slice.
- `cap` / `len` / `is_empty`: capacity, ความยาวที่มองเห็น และตรวจว่าง.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ที่อยู่ไบต์แรกและ prefix ที่มองเห็น.
- `clear` / `truncate` / `set_len`: ซ่อนไบต์ทั้งหมด, ตัดสั้น, ปรับความยาวที่มองเห็น; `set_len` เป็น `unsafe` ถ้าเกิน capacity จะตัดให้เท่ากับ capacity.
- `hint_hugepage`: ร้องขอให้ kernel รองรับ allocation นี้ด้วย huge page, `false` หมายถึงไม่รองรับ, ถูกปฏิเสธ หรือไม่มีไบต์ให้ hint.

ค่าว่างใช้ dangling pointer ที่ที่อยู่ `ALIGN_4K`, zero-length slice ยังถือว่าถูกต้อง; `Deref`, `AsRef` และ `AsMut` ชี้ไปที่ prefix ที่มองเห็นทั้งสิ้น `IoBuf` token คือที่อยู่, capacity และความยาว, `IoBufMut` ส่ง capacity ทั้งช่วงให้ kernel ด้วย.

### View แบบกระชับ

`Slice<B>` เก็บ `start..end` บน buffer ชั้นล่าง offset ทั้งสองถูก compress เป็น `u32`, `Slice<Vec<u8>>` กิน ровно 32 ไบต์, การตัดแบ่งซ้ำไม่มีการจัดสรร.

- `Slice::new` / `new_mut`: ตรวจสอบ range ตาม initialized prefix และ writable capacity ตามลำดับ ถ้าเกินขอบเขตคืน `BufError::SliceOutOfBound`, ถ้า end offset ไม่เก็บได้ใน `u32` คืน `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: นำคืนหรือ borrow owner, สองตัวหลังจะออกจาก view.
- `start` / `end` / `range`: offset เทียบกับ buffer ชั้นล่างของ view.
- `sub_slice` / `sub_slice_mut` / `flatten`: ตัดแบ่งต่อ หรือรวม view สองชั้นเป็นชั้นเดียว.
- `IoBufExt::try_slice` / `slice`: ตัด view สำหรับ buffer แบบ read-only แต่ละตัว, `slice` จะ panic ถ้าเกินขอบเขต.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ตัด writable view สำหรับ buffer แบบ writable แต่ละตัว.

`Slice` implement `IoBuf`, `IoBufMut` และ `SetLen`: ตอน deconstruct ย้าย base address ไปที่จุดเริ่มต้นที่มองเห็น, token ถือ allocation ทั้งก้อน, ตอน reconstruct สร้าง view เดิมตาม token.

### Vector สองเซกเมนต์

`IoPair<A, B>` คือ pair ของ buffer สองตัว, field เป็น public, ส่งมอบสองเซกเมนต์ได้ในการเรียกเดียว.

- `new` / `into_inner`: encapsulate และนำคืน owner ทั้งสอง.
- `IoVecBuf`: `vec_len` คงที่ 2, `total_len` คือผลบวกของความยาว initialized ทั้งสอง, `into_raw_vec` เขียนได้ไม่เกินสอง entries.
- `IoVecBufMut`: `total_cap` คือผลบวกของ capacity ทั้งสอง, `into_raw_mut_vec` เขียน writable entries ได้ไม่เกินสอง, `set_vec_len` เติมเซกเมนต์แรกให้เต็มก่อนจึงจัดสรรเซกเมนต์ที่สอง.

หลัง deconstruct buffer ตัวแรก guard จะถือ token ไว้ก่อน ถ้าตัวที่สอง panic ตอน deconstruct guard จะกู้ตัวแรกคืน ไม่รั่วและไม่ double-free.

### Local ownership

`LocalBuf` และ `LocalBufMut` ผูกกับ core เดียว, refcount อยู่ใน `Cell<u32>`, type ถูกทำเครื่องหมายว่าไม่ `Send` และไม่ `Sync`.

`LocalBuf` มีวิธีจัดเก็บสามรูปแบบ: ข้อมูลที่ขนาดไม่เกิน 23 ไบต์ (`INLINE_CAP`) จะถูกเก็บไว้ในค่าโดยตรง ข้อมูลแบบสแตติกจะใช้ประโยชน์จากการอ้างอิง `&'static [u8]` ส่วนข้อมูลที่ใหญ่กว่าจะถูกวางไว้ในบล็อกที่แชร์ร่วมกัน บล็อกที่แชร์มีสองประเภทของเฮดเดอร์: บล็อกธรรมดาจะจัดสรร `RcShared` ขนาด 16 ไบต์พร้อมกับข้อมูลไว้ในหน่วยความจำเดียวกัน ส่วนเฮดเดอร์แบบแยก `DetachedShared` จะถูกจัดสรรแยกต่างหากและชี้ไปยังบล็อกข้อมูลดิบที่มีขนาดเท่ากันพอดี มีเพียง `LocalBuf` ที่ implements `Clone`: ข้อมูลแบบอินไลน์จะถูกคัดลอกทีละไบต์ ข้อมูลแบบสแตติกจะแชร์ร่วมกัน และบล็อกที่แชร์จะเพิ่มค่าการอ้างอิงขึ้นหนึ่ง

- `new` / `from_static`: ค่าว่างไม่จัดสรร, static payload ไม่คัดลอก.
- `copy_from_slice`: คัดลอกข้อมูลที่เก็บไปใส่ในค่าแบบอินไลน์หรือบล็อกแชร์แบบธรรมดา
- `from_vec`: ข้อมูลที่ขนาดไม่เกิน `INLINE_CAP` จะถูกคัดลอกเป็นแบบอินไลน์ ข้อมูลที่ใหญ่กว่าจะเข้าครอบครองการallocate heap ของ `Vec` โดยตรง โดยไม่ต้องคัดลอกหรือจัดสรรใหม่ ส่วนเวกเตอร์ว่างจะถูกจัดการแบบคัดลอกธรรมดาและทำการคืนหน่วยความจำด้วยตนเอง
- `len` / `is_empty` / `as_slice`: ไบต์ที่มองเห็น.
- `slice`: inline payload คัดลอกเป็น inline value ใหม่, static และ shared block แชร์แบบ zero-copy, shared block เพิ่ม ref count ก่อนแล้วจึงเลื่อน pointer.
- `split_to` / `split_off`: แบ่งไบต์ที่มองเห็นเป็นสองส่วนที่ตำแหน่งที่กำหนด, shared block เพิ่ม ref count และเลื่อน pointer เท่านั้น, inline payload คัดลอกใน situ.
- `try_into_mut`: จะสำเร็จก็ต่อเมื่อข้อมูลที่เก็บเป็นบล็อกแชร์แบบธรรมดาหรือบล็อกแบบเฮดเดอร์แยกและ `ref_cnt == 1` เท่านั้น หากเป็นแบบอินไลน์ แบบสแตติก มีเจ้าของอื่นอยู่ หรือเป็นบล็อกจากพูล จะถูกส่งคืนไปเหมือนเดิม บล็อกแบบเฮดเดอร์แยกจะตัดการเชื่อมโยงกับเฮดเดอร์ในพร้อมกัน และสลับกลับเป็นบัฟเฟอร์ที่เขียนได้แบบไม่มีเฮดเดอร์ตามไบเซสและขนาดดั้งเดิม เมื่อสำเร็จ หาก `len > 0` จะสามารถเขียนได้ตั้งแต่ `ptr` ถึงท้ายบล็อก หาก `len == 0` จะทำการคืนหน่วยความจำของพรีฟิกซ์โดยตรง

`IoBuf::into_raw` ของ `LocalBuf` จะยกระดับ inline payload ที่ไม่ว่างเป็น shared block ก่อน การย้าย token ไม่ทำให้ที่อยู่ที่ยกให้ kernel หมดความถูกต้อง; empty inline คืน dangling address ที่ความยาวเป็นศูนย์ token `LocalRaw` ถือค่าเดิมครบถ้วน, `from_raw` นำคืนโดยตรง.

`LocalBufMut` ไม่มีเส้นทางแบบอินไลน์และไม่ implements `Clone`: `with_cap` เมื่อ `cap > 0` จะจัดสรรบล็อกข้อมูลดิบที่ไม่มีเฮดเดอร์ขนาดเท่ากับ `cap` ไบต์พอดี โดยไม่เพิ่มเฮดเดอร์ใดๆ ดังนั้นคำขอขนาด 4 KiB จะตรงกับ class ขนาด 4 KiB ของ allocator พอดี ส่วน `cap == 0` จะไม่ทำการallocate เช่นเดียวกับ `new` การทำลายแบบเฉพาะเจ้าของจะคืนหน่วยความจำของบล็อกข้อมูลดิบโดยตรง

- `len` / `cap` / `is_empty` / `remaining_mut`: ความยาวที่มองเห็น, capacity, ตรวจว่าง และ writable ที่เหลือ.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: อ่าน/เขียนไบต์ที่มองเห็นและปรับความยาว, `set_len` เป็น `unsafe`.
- `clear`: ซ่อนไบต์ทั้งหมด และเมื่อเป็นเจ้าของเพียงรายเดียว จะนำพรีฟิกซ์ว่างที่ต้นบล็อกกลับมาคิดเป็นความจุ ส่วนบล็อกแบบเฮดเดอร์แยกจะตัดการเชื่อมโยงกับเฮดเดอร์พร้อมกัน และสลับกลับสู่สถานะที่ไม่มีเฮดเดอร์
- `reserve`: หากความจุที่เหลือเพียงพอจะไม่ทำการallocate หากเป็นเจ้าของเพียงรายเดียวและบล็อกทั้งหมดมีขนาดเพียงพอ จะย้ายพรีฟิกซ์กลับไปไว้ที่ต้นบล็อกและคืนหน่วยความจำของพรีฟิกซ์ นอกเหนือจากนั้นจะจัดสรรบล็อกข้อมูลดิบใหม่ โดยเลือกความจุเป็นค่าสูงสุดระหว่าง `len + additional` `GROW_MIN` (64) และความจุเดิมคูณสอง จากนั้นจึงคัดลอกพรีฟิกซ์
- `put_slice` / `put_u8`: สำรองพื้นที่ก่อนแล้วจึง append.
- `split_to_frozen` / `freeze`: ทำการฟรีซไบต์ `at` แรกหรือทั้งหมดเป็น `LocalBuf` แบบอ่านอย่างเดียว ซึ่งใช้บล็อกเดียวกันกับค่าที่แก้ไขได้และไม่มีช่วงที่ทับซ้อนกัน บล็อกที่ไม่มีเฮดเดอร์เมื่อถูกแชร์ครั้งแรกจะเพิ่มเฮดเดอร์แบบแยกเข้าไป การทำงานของ `freeze` สำหรับข้อมูลที่ขนาดไม่เกิน `INLINE_CAP` จะเปลี่ยนเป็นคัดลอกเป็นแบบอินไลน์และคืนหน่วยความจำของบล็อกข้อมูลดิบ

`LocalMutRaw` คือ token ที่ส่งให้ kernel; `into_raw` ของ `LocalBufMut` ส่ง visible prefix, `into_raw_mut` ส่ง capacity ทั้งช่วง.

### Page block pool

`SizeClass` คือ block size ห้าระดับ, `CLASS_CNT` คือ 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` คือ 1, 2, 4, 16 และ 64 KB ตามลำดับ.
- `block_per_arena`: สามระดับแรก 64 block ต่อ page-block arena, `K16` 32 block, `K64` 16 block.
- `arena_byte_len`: block size คูณจำนวน block เป็นหลายเท่าของ 4KB เสมอ.
- `for_size`: ระดับที่เล็กรับขนาดนั้นได้ ถ้าเป็นศูนย์หรือเกิน 64 KB คืน `None`.

`PoolCfg` กำหนด reclaim policy, `new` โดย default ไม่กัก page-block arena, reclaim ได้หลัง idle สอง tick ติดกัน.

- `with_min_keep_arena` / `min_keep_arena`: จำนวนขั้นต่ำของ page-block arena ที่กักไว้เมื่อแต่ละระดับว่าง.
- `with_idle_tick_min` / `idle_tick_min`: จำนวน tick ติดต่อกันที่ว่างก่อนจะอนุญาตให้ reclaim.

`BufPool` ถือพื้นที่บล็อกเพจห้าระดับภายในแกนเดี่ยว แต่ละพื้นที่บล็อกเพจถูกแมปจากเคอร์เนลโดยตรง และสถานะของบล็อกถูกบีบอัดลงใน bitmap `u64`: บิตความพร้อมใช้ของ 64 พื้นที่บล็อกเพจแรกถูกเก็บแบบอินไลน์บนบัก ส่วนที่เหลือจะถูกเก็บไว้ใน bitmap เสริม การจัดสรรและการคืนบล็อกเป็นเส้นทางร้อนแบบอินไลน์ เมื่อทำการคืน บิตความพร้อมใช้จะถูกเขียนก็ต่อเมื่อพื้นที่บล็อกเพจเปลี่ยนจากเต็มทั้งหมดเป็นมีบล็อกว่างเท่านั้น กรณีอื่นๆ จะไม่มีการแตะต้อง bitmap สถานะของบักถูกจัดเก็บไว้ใน `UnsafeCell` โดยในแต่ละการทำงาน จะทำการยืมแบบเฉพาะเจาะจงเพียงครั้งเดียวภายใน call เดียวกันแล้วสิ้นสุดทันที ทำให้ไม่เกิดการแย่งชิงการยืม และไม่ต้องแบกรับการตรวจสอบเวลาทำงานของ `RefCell` `handle_cnt` ถูกวางไว้ที่ฟิลด์แรกของโครงสร้าง ซึ่งใช้แคชไลน์แรกร่วมกับการนับของ `Rc` และฟิลด์ร้อนของบักแรก เส้นทางการคืนบล็อกจะอ่านค่านี้ก่อน แล้วจึงตัดสินใจว่าจะแตะต้องสถานะว่างหรือไม่

- `new` / `with_cfg` / `cfg`: สร้าง pool และอ่านหรือตั้งค่า policy.
- `alloc` / `alloc_for`: ขอ block ของระดับที่กำหนดหรือระดับที่เล็กรับขนาดได้, ตัวหลังคืน `None` ถ้าเป็นศูนย์หรือเกินขนาด.
- `trim_idle_rss`: รับ monotonic nanosecond reading, ประเมิน high-watermark ด้วย exponentially weighted moving average แบบเลขเต็ม, unmap page-block arena ที่ว่างหรือ discard resident page ในที่, คืนจำนวนที่ reclaim.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: จำนวน block active, page-block arena ที่ map และจำนวนไบต์ที่ map.
- Clone เพิ่ม handle count เท่านั้น; เมื่อ handle สุดท้ายถูกปล่อย page-block arena ที่ว่างทั้งหมดจะถูก unmap ทันที, arena ที่ยัง active จะปล่อยเองเมื่อ block สุดท้ายถูกคืน.
- implement `ReclaimHook`, `on_reclaim` จะ forward ไป `trim_idle_rss`.

`PooledBuf` คือ writable block ที่ยืมมา, drop, freeze หรือ release token จะคืน block กลับ page-block arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ความยาวที่มองเห็น, block size, ระดับ และการปรับความยาว.
- `as_slice` / `as_mut_slice` / `set_len`: ไบต์ที่มองเห็นและการปรับความยาวแบบ `unsafe`.
- `freeze`: freeze ไบต์ที่มองเห็นเป็น `LocalBuf`, เปลี่ยน header เป็น block header ที่มี custom drop callback; แม้ pool handle ถูกปล่อยหมด, เมื่อ view สุดท้ายถูก drop ยังคืน block กลับ page-block arena ที่ถูกต้อง, ค่าว่างคืนโดยตรง.
- implement `IoBuf`, `IoBufMut` และ `SetLen`; token `PooledRaw` ถือ block ทั้งก้อน.

### คอมโพไซเซอร์

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` และ `WriteAtRentExt` auto-implement สำหรับ stream ที่ตรงกันทุกตัว, คืน native `impl Future`, ไม่ boxing.

- `read_exact`: เติมข้อมูลให้เต็มช่วง `0..buf_cap()` ในรอบแรกจะส่งมอบบัฟเฟอร์ให้กับ stream โดยตรง โดยไม่ห่อหุ้มด้วย `Slice` หากเติมเต็มแล้วจะคืนค่าทันที จะมีวงจรอ่านต่อเนื่องก็ต่อเมื่อมีการอ่านเพียงบางส่วนหรือเกิด `Interrupted` เท่านั้น หากความจุเป็นศูนย์จะสำเร็จทันที หากเกิน `u32::MAX` จะถูกปฏิเสธก่อนการส่งมอบ หากแหล่งข้อมูลจบก่อนเวลาอันควรจะรายงาน `UnexpectedEof` หาก stream ปรับลดขนาดบัฟเฟอร์จะรายงาน `InvalidData`
- `write_all`: เขียนพรีฟิกซ์ที่ได้รับการกำหนดค่าทั้งหมด ในรอบแรกจะส่งมอบบัฟเฟอร์โดยตรงเช่นกัน หากเขียนเสร็จในครั้งเดียวจะคืนค่าทันที หากผู้รับไม่ยอมรับไบต์ใดเลยจะรายงาน `WriteZero`
- `write_vec_all`: เขียน vector ทั้งหมดตาม `total_len`, ถ้าเขียนได้บางส่วน internal cursor จะซ่อนไบต์ที่รับแล้ว, รอบถัดไปต่อจากจุดที่ถูกต้อง.
- `read_exact_at`: อ่านแบบ positioned ต่อเนื่องจาก `off` ด้วย `&self`, offset เลื่อนตาม progress; ถ้าผลรวม offset เกิน `u64` report `BufError::OffsetOverflow`.
- `write_all_at`: เขียนแบบ positioned แบบ exclusive ด้วย `&mut self`, หลีกเลี่ยงการเขียนสลับกันบน handle เดียว.

เมื่อ method แต่ละตัวเกิด error บัฟเฟอร์จะถูกส่งกลับพร้อม error.

### Managed copy

`copy_managed` และ `copy_managed_pooled` เขียน window ที่ managed reader ยืมแต่ละครั้งเข้า writer, window ถูกคัดลอกเข้า staging ก่อน, แล้ว `consume` เพื่อ retire, จากนั้นจึงส่ง write, ดังนั้นการเขียนจึงไม่ borrow ring buffer ของ reader.

- `copy_managed`: ในรอบแรกจะจัดสรร `LocalBufMut` ที่ไม่มีเฮดเดอร์ขนาดคงที่ 64 KB ไว้สำหรับพักข้อมูล หลังจากนั้นในแต่ละรอบจะทำการ `clear` แล้วจึง `put_slice`
- `copy_managed_pooled`: รอบแรกขอ block ที่เล็กรับ window size ได้จาก pool, เมื่อ window ใหญ่ขึ้น upgrade ได้ถึง `K64`, เกินทุก level report `InvalidInput`; staging block มาจาก pool, ล้มเหลวหรือยกเลิกคืนโดยตรง.
- ทั้งสองคืนจำนวนไบต์ที่ writer รับ, ถ้า count เกิน `u64` report `InvalidData`.

ความแตกต่างอยู่แค่ที่ staging มาจากไหน: ตัวแรกสร้าง heap block เอง, ตัวหลัง reuse pool block.

### Optional byte handle

เมื่อเปิด optional `bytes` dependency, `ByteBuf` wrapper `Bytes` ที่ immutable, `ByteBufMut` wrapper `BytesMut`, ทั้งสองเป็น `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, และแปลงสองทางกับ `Bytes`; implement `IoBuf`, token คือ `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implement `IoBuf`, `IoBufMut` และ `SetLen`, writable address ครอบคลุม capacity ทั้งช่วง.

### Error

`BufError` มี variant สามตัว: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` และ `OffsetOverflow { off, delta }`, เมื่อแปลงเป็น `io::Error` จะ map เป็น `InvalidInput` ทั้งหมด.
