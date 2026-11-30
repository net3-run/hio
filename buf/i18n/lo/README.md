[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

ຊັ້ນພື້ນຖານຂອງ buffer ໃນ runtime ຂອງ hio, ສະໜອງ aligned storage, compact view, non-atomic local ownership, page-aligned page block pool, ແລະ read/write combinator ທີ່ບໍ່ຕ້ອງ boxing ໃຫ້ single-core event loop.

ການສຳພັດອ່ານຂຽນແບບ completion ທີ່ kernel ດຶງຖື buffer ໄວ້ນັ້ນ, user-space ບໍ່ສາມາດມີ exclusive pointer ໄດ້, ເມື່ອ return ກັບມາ buffer ຕ້ອງຖືກ hand over ກັບໄປດັ່ງເກົ່າ. `hio_buf` ບັນລຸ constraints ເຫຼົ່ານີ້ເປັນ type: address ບໍ່ປ່ຽນໃນ lifecycle, ownership ຖືກ hand over ທັງໂຕ ແລ້ວ reconstruct, ທັງ failure ຫຼື cancel ບໍ່ leak allocation.

## ລັກສະນະຫຼັກ

- ການ hand over ບໍ່ມີ alias ເຫຼືມ: token ດຶງຖື ownership ທັງໂຕ, ໃນລະຫວ່າງ kernel ໃຊ້ບໍ່ມີ dangling reference.
- Address ຢູ່ໄໝດຽວ: inline payload ຖືກ promote ເຂົ້າ shared block ກ່ອນ hand over ໃຫ້ kernel, move token ບໍ່ເຮັດໃຫ້ pointer ແຕກ.
- Compact view: offset ແຮ່ງໃນ `u32`, ເລີ່ມ slice ອີກຄັ້ງບໍ່ຕ້ອງ allocate.
- Non-atomic count: ໃນ single-core ໃຊ້ integer ທຳມະດາບັນຊີ ownership count, ບໍ່ຕ້ອງ atomic instruction.
- Pooled zero-copy: freeze ສົ່ງ ownership ກັບເທົ່ານັ້ນ, block ຖືກ reclaim ຕົ້ນທ້າຍເມື່ອ last view ແຫຼຸມ.
- Idle reclaim: ກຳນົດແຍກ mapping ຫຼື ຕັດ resident page ນາທີ່ ໂດຍກວດ active high watermark.
- ຮອບ error ບໍ່ປ່ອຍ buffer: combinator ສົ່ງ error ກັບ buffer ແໜ່ງກັນ.
- `bytes` ທີ່ optional: ໃຫ້ wrapper ສຳລັບ `Bytes` ແລະ `BytesMut`.

## File layout

- `src/lib.rs`: ອອກແຈ້ງ module, type ທັງໝົດທີ່ public ຖືກ import ຈາກ crate root.
- `src/error.rs`: `BufError` ແລະ ການ convert ໄປ `io::Error`.
- `src/sys.rs`: syscall ທີ່ private, huge page hint, page block mapping ແລະ unmap, ຕັດ resident page ອອກ.
- `src/raw.rs`: `IoPair`, ແລະ `ByteBuf` ແລະ `ByteBufMut` ທີ່ optional `bytes` dependency.
- `src/aligned.rs`: `ALIGN_4K` ແລະ `AlignedBuf`.
- `src/slice.rs`: `Slice` ແລະ slicing extension trait ຕາງຝ່າງອ່ານ-ຂຽນ `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ແລະ token `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ແລະ `CLASS_CNT`.
- `src/comb.rs`: combinator trait ລາຍບາດ 4, ແລະ `copy_managed` ແລະ `copy_managed_pooled`.
- `examples/buf_basic.rs`: demo ທີ່ run ໄດ້ສົມບູນ.

## ການໃຊ້ ແລະ interface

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

ເບິ່ງ demo ທີ່ run ໄດ້ສົມບູນທີ່ [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interface

### Aligned storage

`AlignedBuf` ເລີ່ມຕົ້ນຂອງ address ເປັນ aligned ໂດຍ `ALIGN_4K` (4096 byte), structure ໃຊ້ 24 byte, ໃຊ້ໄດ້ອ່ານ-ຂຽນໂດຍກົງ; ມັນ hold allocation ທັງໂຕ, ສາມາດ move ລ້ານ thread, ແຕ່ບໍ່ share writable byte.

- `try_with_cap` / `with_cap`: allocate `cap` byte, visible length ເປັນ zero; ຖ້າ layout ເຮັດສະເໜີບໍ່ໄດ້, ຕົ້ນທຳອິດກັບ `BufError::CapOverflow`, ທີ່ສອງ panic ໂດຍກົງ.
- `with_zeroed`: allocate `cap` byte ແລ້ວ zero-initialize, visible length ສະບັບ capacity.
- `from_slice`: allocate ແລະ copy `src`, visible length ສະບັບ length ຂອງ slice.
- `cap` / `len` / `is_empty`: capacity, visible length ແລະ ກວດວ່າເປັນປົກກະຕິ.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: address ຂອງ byte ທຳອິດ ແລະ visible prefix.
- `clear` / `truncate` / `set_len`: ຝ່ອມ visible byte ທັງໝົດ, truncate, ປັບ visible length; `set_len` ເປັນ `unsafe`, ຖ້າເກີນ capacity ຈະ truncated ເຂົ້າ capacity.
- `hint_hugepage`: ອະວິສ kernel ໃຫ້ support allocation ນີ້ດ້ວຍ huge page, `false` ໝາຍເຖິງບໍ່ support, ຖືກ reject ຫຼື ບໍ່ມີ byte ທີ່ຈະ hint.

ຄ່າປົກກະຕິໃຊ້ address ທີ່ເປັນ `ALIGN_4K` ທີ່ dangling, zero-length slice ຍັງ valid; `Deref`, `AsRef` ແລະ `AsMut` ທັງໝົດຊີ້ໄປ visible prefix. `IoBuf` token ເປັນ address, capacity ແລະ length, `IoBufMut` ສົ່ງ capacity ທັງໝົດໃຫ້ kernel ເພີ່ມ.

### Compact view

`Slice<B>` ບັນທຶກ `start..end` ຕົ້ນ buffer ທີ່ຢູ່ລຸ່ມ, ການແກ້ offset ທັງ 2 ເປັນ `u32`, `Slice<Vec<u8>>` ຮູບຮ່າງ 32 byte ແທ້, slice ອີກຄັ້ງບໍ່ allocate.

- `Slice::new` / `new_mut`: ກວດ range ຕາມ initialized prefix ແລະ writable capacity ແຕ່ລະຕາມແຍກ; out-of-range ກັບ `BufError::SliceOutOfBound`, ຖ້າ end offset ເຂົ້າ `u32` ບໍ່ໄດ້ກັບ `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ດຶງຖື ຫຼື borrow ownership, ທັງ 2 ທີ່ຫຼັງຈະ break ອອກຈາກ view.
- `start` / `end` / `range`: absolute offset ໃນ bottom buffer.
- `sub_slice` / `sub_slice_mut` / `flatten`: slice ຕໍ່, ຫຼື merge 2 layer ຂອງ view ເປັນ 1 layer.
- `IoBufExt::try_slice` / `slice`: slice ຕົ້ນ view ຂອງ read-only buffer ທຸກຕົ້ນ, `slice` ອອກ range ຈະ panic.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: slice ຕົ້ນ writable view ຂອງ writable buffer ທຸກຕົ້ນ.

`Slice` ສະເໜີ `IoBuf`, `IoBufMut` ແລະ `SetLen`: ເມື່ອ deconstruct, move bottom address ໄປ visible start, token ດຶງຖື allocation ທັງໂຕ, reconstruct ຕາມ token ເພື່ອ build ຕົ້ນ view ດຽວກັນ.

### Dual-segment vector

`IoPair<A, B>` ເປັນ pair ຂອງ 2 buffer, field ເປັນ public, ເອັດ submit 2 segments ໃນ 1 ການສຳພັດ.

- `new` / `into_inner`: wrap ແລະ ດຶງ 2 ownership ກັບ.
- `IoVecBuf`: `vec_len` ຄົງເປັນ 2, `total_len` ເປັນຂຶ້ນກັບ 2 initialized length, `into_raw_vec` ຂຽນໄດ້ສູງສຸດ 2 entry.
- `IoVecBufMut`: `total_cap` ເປັນຂຶ້ນກັບ 2 capacity, `into_raw_mut_vec` ຂຽນໄດ້ສູງສຸດ 2 writable entry, `set_vec_len` ວາດ segment ທຳອິດກ່ອນຈາກນັ້ນ allocate segment ທີ່ 2.

ເມື່ອ deconstruct buffer ທຳອິດ, guard ດຶງຖື token ກ່ອນ, ຖ້າ deconstruct ທີ່ 2 ອອກ panic, guard ຈະ restore ທຳອິດກັບ, ບໍ່ leak ແລະບໍ່ double free.

### Local ownership

`LocalBuf` ແລະ `LocalBufMut` ເປັນຂອງ 1 core ເທົ່ານັ້ນ, reference count ໃນ `Cell<u32>`, type ເປັນ neither `Send` ຫຼື `Sync`.

`LocalBuf` ມີວິທີເກັບຮັກສາສາມແບບ：payload ທີ່ບໍ່ເກີນ 23 ໄບທ໌（`INLINE_CAP`）ຈະຮັກສາໄວ້ໃນຕົວຄ່າ；payload ຖາວອນຈະນຳໃຊ້ແບບ borrow ຕໍ່ `&'static [u8]`；payload ທີ່ໃຫຍ່ກວ່ານັ້ນຈະຮັກສາໄວ້ໃນ block ຮ່ວມໃຊ້。Block ຮ່ວມໃຊ້ມີ header ສອງປະເພດ：block ທຳມະດາຈະໄວ້ 16 ໄບທ໌ `RcShared` ພ້ອມ payload ໃນ allocation ເດີ່ມດຽວກັນ，header ແຍກອອກ `DetachedShared` ຈະ allocate ແຍກອອກ ແລະ ຊີ້ໄປຫາ raw block ທີ່ມີຂະໜາດພໍດີ。ພຽງແຕ່ `LocalBuf` ເທົ່ານັ້ນທີ່ implement `Clone`：payload ທີ່ໄວ້ inline ຈະ copy ເຊື່ອມ byte，payload ຖາວອນຈະ share，block ຮ່ວມໃຊ້ຈະເພີ່ມ ref count ຂຶ້ນ 1。

- `new` / `from_static`: empty value ບໍ່ allocate, static payload ບໍ່ copy.
- `copy_from_slice`：copy payload ເຂົ້າໃນ inline value ຫຼື normal shared block。
- `from_vec`：payload ທີ່ບໍ່ເກີນ `INLINE_CAP` ຈະ copy ເຂົ້າ inline；payload ທີ່ໃຫຍ່ກວ່ານັ້ນຈະ takeover heap allocation ຂອງ `Vec` ໂດຍກົງ，ບໍ່ copy ແລະ ບໍ່ reallocate；empty vector ຈະ process ຄື normal copy ແລ້ວ free ໂດຍຕົນເອງ。
- `len` / `is_empty` / `as_slice`: visible byte.
- `slice`: inline payload ຖືກ copy ເປັນ new inline value; static ແລະ shared block zero-copy share, shared block increment ກ່ອນ move pointer.
- `split_to` / `split_off`: ປິດ visible byte ເປັນ 2 ຕົ້ນໃນຕຳແໜ່ງກຳນົດ, shared block increment ref ແລະ move pointer, inline payload copy ນາທີ່.
- `try_into_mut`：ສຳເລັດພຽງເມື່ອ payload ເປັນ normal shared block ຫຼື detached header block ແລະ `ref_cnt == 1`；inline，static，ຍັງມີ owner ອື່ນ，ແລະ pooled block ຈະ return ເຊັ່ນເດີມ。Detached header block ຈະ detach header ກັບໄປພ້ອມ，ຕາມ original base address ແລະ capacity ກັບຄືນເປັນ headless writable buffer。ເມື່ອສຳເລັດ `len > 0` ຈາກ `ptr` ຈົນທ້າຍ block ຈະ writable，`len == 0` ຈະ reclaim prefix ໂດຍກົງ。

`IoBuf::into_raw` ຂອງ `LocalBuf` ດຶງ non-empty inline payload ຂຶ້ນ shared block ກ່ອນ, move token ບໍ່ເຮັດໃຫ້ address ທີ່ hand over ໃຫ້ kernel ແຕກ; empty inline ກັບ zero-length dangling address. Token `LocalRaw` ດຶງຖື original value ທັງໂຕ, `from_raw` ດຶງກັບໂດຍກົງ.

`LocalBufMut` ບໍ່ມີ inline path ແລະ ບໍ່ implement `Clone`：`with_cap` ເມື່ອ `cap > 0` ຈະ allocate raw headless block ຂະໜາດພໍດີ `cap` ໄບທ໌，ບໍ່ມີ header ໃດໆ，ດັ່ງນັ້ນ request 4 KiB ຈະ hit ຕົວ size class 4 KiB ຂອງ allocator ເລີຍ；`cap == 0` ຄືກັບ `new` ບໍ່ allocate。Exclusive drop ຈະ free raw block ໂດຍກົງ。

- `len` / `cap` / `is_empty` / `remaining_mut`: visible length, capacity, ກວດປົກກະຕິ ແລະ ສ່ວນ writable ທີ່ເຫຼືມ.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ອ່ານ-ຂຽນ visible byte ແລະ length adjustment, `set_len` ເປັນ `unsafe`.
- `clear`：hide byte ທັງໝົດ，ແລະ ເມື່ອເປັນ sole owner ຈະນຳ prefix ທີ່ຫວ່າງຢູ່ຕົ້ນ block ກັບຄືນເຂົ້າ capacity；detached header block ຈະ detach header ກັບໄປພ້ອມ，ກັບຄືນເປັນ headless state。
- `reserve`：ເມື່ອ remaining capacity ມີພຽງພໍບໍ່ allocate；ເປັນ sole owner ແລະ block ແດ່ໃຫຍ່ພຽງພໍ ຈະ move prefix ກັບໄປຕົ້ນ block ແລະ reclaim prefix；ຖ້າບໍ່ແລ້ວ allocate raw block ໃໝ່，capacity ເອີ້ນ max ຂອງ `len + additional`，`GROW_MIN`（64） ແລະ ຄົບເຄື່ອງຂອງ old capacity，ຫຼັງຈາກນັ້ນ copy prefix。
- `put_slice` / `put_u8`: ກ່ອນໜ້າ ໃຫ້ space ກ່ອນ append.
- `split_to_frozen` / `freeze`：freeze byte ທີ່ຕົ້ນ `at` ຫຼື ລາຍກຸ່ມທັງໝົດ ເປັນ read-only `LocalBuf`，share block ເດີ່ມກັບ mutable value ແລະ range ບໍ່ overlap；headless block ເມື່ອ share ຄັ້ງທຳອິດຈະ add detached header，`freeze` ຕໍ່ payload ທີ່ບໍ່ເກີນ `INLINE_CAP` ຈະ copy ເຂົ້າ inline ແລະ free raw block。

`LocalMutRaw` ເປັນ token ທີ່ hand over ໃຫ້ kernel; `LocalBufMut` ຂອງ `into_raw` ສົ່ງ visible prefix, `into_raw_mut` ສົ່ງ capacity ທັງໝົດ.

### Page block pool

`SizeClass` ເປັນ 5 block size tiers, `CLASS_CNT` ເປັນ 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ເປັນ 1, 2, 4, 16 ແລະ 64 KB ຕາມລຳດັບ.
- `block_per_arena`: 3 tier ທຳອິດ 64 block ຕົ້ນ page block arena, `K16` ເປັນ 32 block, `K64` ເປັນ 16 block.
- `arena_byte_len`: block size ຄູນ block count, ສະເໜີເປັນຕົວປະກອບຂອງ 4KB.
- `for_size`: ຕົ້ນ tier ທີ່ນ້ອຍສູງສຸດທີ່ໃສ່ໄດ້, zero ຫຼື ເກີນ 64 KB ກັບ `None`.

`PoolCfg` ວັດແທກ reclaim strategy, `new` ດ້ວຍ default ບໍ່ keep page block arena, reclaim ຕໍ່ຕ້ອງໄປຫຼັງ 2 idle tick ຕໍ່ເນື່ອງ.

- `with_min_keep_arena` / `min_keep_arena`: ຕົ້ນ page block arena ທີ່ least ເມື່ອ idle ຕົ້ນ tier.
- `with_idle_tick_min` / `idle_tick_min`: ຈຳນວນ idle tick ຕໍ່ເນື່ອງ ກ່ອນໃຫ້ reclaim.

`BufPool` ໃນ single core ຈະຮັກສາ 5 tier ຂອງ page block region，page block region ແຕ່ລະ tier ຈະ map ໂດຍກົງຈາກ kernel，block state ຈະ compress ເຂົ້າ `u64` bitmap：available bit ຂອງ page block region 64 ຕົ້ນທຳອິດຈະ inline ຢູ່ໃນ bucket，ສ່ວນເພີ່ມຈະໄວ້ໃນ supplementary bitmap。Allocate ແລະ deallocate ເປັນ inline hot path；ເມື່ອ deallocate ໃຫ້ມີພຽງ page block region ທີ່ປ່ຽນຈາກ full ເປັນມີ free block ເທົ່ານັ້ນຈະ write available bit，ກໍລະນີອື່ນໆບໍ່ touch bitmap。Bucket state ຖືກໄວ້ໃນ `UnsafeCell`，operation ທຸກຄັ້ງຈະ take exclusive borrow ໃນດຽວກັນແລ້ວ end ນັ້ນ，ບໍ່ເກີດ borrow conflict ແລະ ບໍ່ pay runtime check ຂອງ `RefCell`；`handle_cnt` ຖືກໄວ້ໃນ first field ຂອງ struct，share first cache line ກັບ `Rc` count ແລະ hot field ຂອງ first bucket，deallocate path ຈະ read ກ່ອນ，ຕາມນັ້ນຈຶ່ງ decide ວ່າຈະ touch idle state ຫຼືບໍ່。

- `new` / `with_cfg` / `cfg`: ສ້າງ pool ແລະ ອ່ານ ຫຼື set strategy.
- `alloc` / `alloc_for`: ໃຫ້ ຕົ້ນ tier ທີ່ກຳນົດ ຫຼື ນ້ອຍສູງສຸດ, ທີ່ສອງ ຕົ້ນ zero ແລະ oversized ກັບ `None`.
- `trim_idle_rss`: ຮັບ monotonic nanosecond reading, ສະທ້ອນ high watermark ດ້ວຍ integer exponential weighted moving average, unmap idle page block arena ຫຼື ຕັດ resident page ນາທີ່, ກັບ reclaim count.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: active block, mapped page block arena ແລະ mapped byte count.
- Clone ເພາະແຕ່ increment handle count; ຕົ້ນ handle ທີ່ຫຼັງຖືກ reclaim, fully idle page block arena ຈະ unmap ທັນທີ, active page block arena ຈະ free ດ້ວຍຕົວເມື່ອ last block ກັບມາ.
- Implement `ReclaimHook`, `on_reclaim` ສົ່ງຕໍ່ໄປ `trim_idle_rss`.

`PooledBuf` ເປັນ writable block ທີ່ borrow, drop, freeze ຫຼື token release ຈະ reclaim block ກັບ page block arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: visible length, block size, tier ແລະ length adjustment.
- `as_slice` / `as_mut_slice` / `set_len`: visible byte ແລະ `unsafe` length adjustment.
- `freeze`: ຝອມ visible byte ເປັນ `LocalBuf`, header ໄປເປັນ block header ທີ່ມີ custom drop callback; ຂຶ້ນກັບ pool handle ທັງໝົດຖືກ reclaim, last view drop ຍັງ reclaim block ກັບ page block arena ທີ່ຖືກຕ້ອງ, empty value ຊ້ອນກັບໂດຍກົງ.
- Implement `IoBuf`, `IoBufMut` ແລະ `SetLen`; token `PooledRaw` ດຶງ block ທັງໂຕ.

### Combinator

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ແລະ `WriteAtRentExt` auto-implement ໃຫ້ corresponding stream ທັງໝົດ, ກັບ native `impl Future`, ບໍ່ boxing.

- `read_exact`：fill `0..buf_cap()`；first pass ຈະ hand ນຳ buffer ໃຫ້ stream ໂດຍກົງ，ບໍ່ wrap ດ້ວຍ `Slice`，fill ທ້າຍແລ້ວ return，ມີພຽງ partial read ຫຼື `Interrupted` ທີ່ຈະເຂົ້າ retry loop；capacity ເປັນ zero ຈະ success ໂດຍກົງ，ເກີນ `u32::MAX` ຈະ reject ກ່ອນ hand；source ເລີກ early ຈະ report `UnexpectedEof`，stream ຈູ່ buffer ໃຫ້ນ້ອຍລົງຈະ report `InvalidData`。
- `write_all`：write entire initialized prefix；first pass ຄືກັນ hand buffer ໂດຍກົງ，write ທ້າຍເດັດຖ້າ return；receiver ບໍ່ accept byte ແທັງໜຶ່ງຈະ report `WriteZero`。
- `write_vec_all`: ຂຽນ vector ທັງໝົດຕາມ `total_len`, partial write ຫຼັງ cursor ນຳຍີ່ຫໍ້ hide ທີ່ accept, ຮອບຕໍ່ໄປ continue ຕົ້ນຕຳແໜ່ງ ທີ່ຖືກຕ້ອງ.
- `read_exact_at`: ດ້ວຍ `&self` ອ່ານ positioned ຕໍ່ເນື່ອງຈາກ `off`, offset ກ້າວຕາມ progress; offset ຜົນບວກເກີນ `u64` ກ່ອນ `BufError::OffsetOverflow`.
- `write_all_at`: ດ້ວຍ `&mut self` exclusive positioned write, ຫຼຸດການ write ຕ້ອງໄປກັນໃນ same handle.

ເມື່ອ method ທຸກຂ້າງ error, buffer ສົ່ງກັບ error ແໜ່ງກັນ.

### Managed copy

`copy_managed` ແລະ `copy_managed_pooled` ຂຽນ window ທີ່ managed reader borrow ໄປ write end, window ທຳອິດ copy ເຂົ້າ staging, ຈາກນັ້ນ `consume` retire, ຈາກນັ້ນ submit write, ສະນັ້ນ write ບໍ່ borrow reader ຂອງ ring buffer.

- `copy_managed`：first round ຈະ allocate fixed 64 KB headless `LocalBufMut` ເປັນ temporary，ຕາມນັ້ນທຸກ round ຈະ `clear` ແລ້ວ `put_slice`。
- `copy_managed_pooled`: ຮອບທຳອິດ ດຶງ ນ້ອຍສູງສຸດ ຕາມ window size ຈາກ pool, window ເພີ່ມຂຶ້ນເພີ່ມໄປ `K64` ສູງສຸດ, ເກີນ tier ທັງໝົດ ກ່ອນ `InvalidInput`; staging block ຈາກ pool, error ຫຼື cancel ຊ້ອນກັບໂດຍກົງ.
- ທັງ 2 ກັບ total accepted byte count ຂອງ write end, count ເກີນ `u64` ກ່ອນ `InvalidData`.

ແຕກຕ່າງກັນຂອງ 2 ເພາະແຕ່ staging source: ຕົ້ນທີ heap block ຕັ້ງເອງ, ຕົ້ນທີ 2 reuse pool block.

### Optional byte handle

ວາງ optional `bytes` dependency, `ByteBuf` wrap immutable `Bytes`, `ByteBufMut` wrap `BytesMut`, ທັງ 2 ເປັນ `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ແລະ convert ຫຼັກ-ຖຽກກັບ `Bytes`; implement `IoBuf`, token ເປັນ `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implement `IoBuf`, `IoBufMut` ແລະ `SetLen`, writable address ວັດ capacity ທັງໝົດ.

### Error

`BufError` ມີ `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ແລະ `OffsetOverflow { off, delta }` 3 variant, ເມື່ອ convert ໄປ `io::Error` ວັດ map ເຂົ້າ `InvalidInput` ຕົ້ນ.
