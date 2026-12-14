[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Lapisan fondasi ber-memory rendah untuk runtime hio, menyediakan tiga struktur untuk loop event inti tunggal: daftar tunggu intrusif, slot in-flight dengan manajemen berhalaman, dan tabel pen-cache status kesiapan deskriptor.

Panggilan sistem tipe completed memegang buffer dan struktur platform hingga kembali, namun task dapat dibatalkan lebih dulu; scheduler juga harus menguras waker dalam urutan FIFO dan membiarkan event tepi yang hanya dilaporkan sekali oleh kernel tetap di sisi pengguna. Ketiga struktur hanya milik satu core, tidak dibagikan lintas thread.

## Ciri Utama

- Daftar tunggu intrusif: `LinkNode` berukuran 16 byte, diposisikan oleh penunjuk depan-belakang dan offset tetap; daftar tidak memiliki elemen, `DrainGuard` menggunakan sentinel untuk pengurasan FIFO yang aman dari re-entrancy, callback dapat terus memasukkan elemen setelah sentinel.
- Slot in-flight: `InFlightSlot` tepat 64 byte, `SlotCtx` berada di offset 0, struktur overlay platform dapat menyerahkan alamat slot langsung ke kernel.
- Beatan yatim: saat pembatalan, beban dengan ukuran tidak melebihi 24 byte dan alignment tidak melebihi 8 byte disimpan inline, sisanya dibungkus (boxed); keduanya baru dilepas saat completion tiba, destruksi tetap di core pemilik.
- Papan berhalaman: setiap halaman 4KB, menampung 64 slot, dua level bitmap `u64` masing-masing menggunakan satu `trailing_zeros` untuk menemukan halaman kosong dan slot kosong.
- Reclaim adaptif: `PagedSlab::reclaim_idle` memperkirakan jumlah slot aktif menggunakan EWMA bilangan bulat, hanya membebaskan halaman yang masknya penuh.
- Pencegahan ABA: gen maksimum halaman yang di-reclaim menaikkan `gen_floor` monotonik, halaman baru dimulai dari gen yang lebih tinggi, completion terlambat tidak akan mengenai slot yang dipakai ulang.
- Cache siap: `ReadySlot` tidak melebihi 48 byte, menyimpan `ReadyMask`, jumlah byte terbaca, dan waker di sisi baca serta tulis; reclaim segmen juga mensyaratkan slot benar-benar kosong.
- Penentuan kelangsungan dengan satu perbandingan: slot menempatkan gen apa adanya ke 32 bit bawah kata 64-bit, bit tertinggi ditinggalkan sebagai penanda kosong; kunci yang melebihi `GEN_MAX` ditolak lebih dulu, satu perbandingan cukup untuk menentukan apakah masih aktif, slot kosong, slot pensiun, dan entri direktori kosong tidak cocok untuk kunci apa pun, event terlambat dan kunci palsu tidak bisa masuk.
- Cache slot terdekat: slot yang terakhir diserahkan atau dibebaskan beserta alamat dan kuncinya tetap di tabel, registrasi dan unregister-nya tidak membaca direktori, tidak menyentuh bitmap; saat koneksi ditutup, yang mengenai tepat adalah baris cache yang di-prewarm saat koneksi diterima.
- Tanpa dependensi eksternal: hanya menggunakan library standar dan layout assertions dari `hio_trait`, tidak memperkenalkan lock, atom, atau tipe yang dibagikan lintas core.
- Layout waktu kompilasi: struktur kunci dikunci ukuran byte dan alignment-nya oleh `assert_size!` dan `assert_align!`.

## Tata Letak File

- `src/lib.rs`: ekspor modul, semua tipe publik diimpor dari akar crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, dan `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 byte, kunci gen, dan konteks beban yatim.
- `src/paged.rs`: halaman 4KB, bitmap dua level, dan reclaim level halaman.
- `src/ready.rs`: slot siap dalam 48 byte, direktori segmen, dan cache siap.
- `examples/slab_basic.rs`: demo lengkap yang dapat dijalankan.

## Penggunaan dan Antarmuka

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

Lihat demo lengkap di [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Antarmuka

### Daftar Taut Intrusif

`LinkTarget` menentukan offset byte `NODE_OFFSET` dari `LinkNode` yang tertanam; nilai setelah masuk daftar harus mempertahankan alamat tetap, demo mencapainya dengan `Box` plus pin.

`IntrusiveList<T>` tidak memiliki elemen, hanya menulis ulang penunjuk node.

- `new` / `is_empty`: membuat daftar kosong dan cek kosong.
- `push_back` / `push_front`: memasukkan ke ekor atau kepala, pemanggil menjamin target tetap dan belum masuk daftar lain.
- `peek_front` / `peek_back`: membaca target depan/belakang tanpa melepas dari daftar.
- `pop_front` / `pop_back`: melepas dan mengembalikan target.
- `remove`: melepas target tertentu dalam waktu konstan, mengembalikan `false` jika belum masuk daftar.
- `detach_all`: mengambil seluruh daftar dalam waktu konstan, daftar asli dikosongkan.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel menandai batas pengurasan ronde di ekor daftar, hanya mempop elemen sebelum sentinel.

`DrainGuard::new` menggantung sentinel di ekor daftar, `pop_next` mengembalikan elemen sebelum sentinel satu per satu; saat guard di-destruksi, sentinel dilepas. Selama pengurasan, callback hanya boleh `push_back` atau `remove`, elemen baru jatuh setelah sentinel, tidak memperpanjang ronde saat ini.

### Slot In-Flight

`SlotState` berupa `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, dan `OrphanNotif`.

`InFlightSlot` tetap 64 byte, status dan penanda yatim ditekan ke satu byte.

- `new`: membuat slot kosong dengan gen tertentu.
- `arm`: slot dari kosong masuk `Submitted`, mencatat jenis operasi dan penanda bantu.
- `register_waker` / `complete` / `complete_notif`: mendaftarkan waker, menerapkan completion; operasi dua tahap masuk `PendingNotif` dulu, tahap kedua selesai baru membangunkan.
- `take_result`: setelah selesai, mengambil kode hasil dan flag completion.
- `abandon`: menyerahkan beban saat task dibuang; beban dengan ukuran tidak melebihi 24 byte dan alignment tidak melebihi 8 byte disimpan inline, sisanya dibungkus, destruksi baru saat completion tiba, mengembalikan `true` berarti slot dapat langsung dibebaskan.
- `abandon_keep_ctx`: saat kernel masih memegang struktur overlay konteks, hanya mengubah status, tidak menulis beban.
- `reset_free`: mengosongkan slot dan menaikkan gen; saat gen habis, dilaporkan tidak dapat digunakan kembali.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: membaca status, penanda, dan gen.
- `ctx_raw_ptr` / `raw_ctx_ptr`: mendapatkan alamat mentah konteks; `gen_raw` / `is_free_raw` membaca gen dan status kosong tanpa membentuk referensi.

`SlotCtx` adalah union 32 byte, offset 0 berimpitan dengan alamat slot.

- `empty` / `is_inline`: membuat konteks kosong, menentukan apakah beban dapat disimpan inline.
- `raw_ptr`: pandangan mentah 32 byte yang diserahkan ke platform.
- `store_orphan` / `drop_orphan`: menulis beban yatim dan memasang destruksi, atau melepas di core pemilik.

`SlotKey` terdiri dari `idx` dan `r#gen`, `encode` / `decode` mengonversi antara kata 64-bit dan kunci. `CompleteAction` berupa `None`, `Wake`, dan `ReleaseSlot`.

### Papan Berhalaman

`PagedSlab` mengelola 64 slot in-flight dalam halaman 4KB, `SLOT_PER_PAGE` adalah jumlah slot per halaman, `Page` adalah tipe layout halaman, di-assert waktu kompilasi sebesar 4096 byte dengan alignment 4096.

- `new` / `with_min_keep_page`: membuat tabel, dan menetapkan jumlah halaman minimum yang dipertahankan.
- `alloc` / `free`: mengalokasikan slot yang dimuat dan mengembalikan kunci, atau membebaskan berdasarkan kunci; slot dengan gen habis dipensiunkan, tidak kembali ke bitmap kosong.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: mendapatkan pointer mentah, view bersama, atau view eksklusif berdasarkan kunci; kunci kedaluwarsa mengembalikan `None`.
- `reclaim_idle`: menerima clock nanosecond monotonik, membebaskan halaman kosong berdasarkan target EWMA dan mengembalikan jumlah halaman.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: jumlah slot aktif, jumlah halaman aktif, byte terpakai, dan titik awal gen halaman baru.

### Tabel Siap

`ReadyTable` menyimpan status deskriptor dalam segmen 64 slot, `READY_PER_SEG` adalah jumlah slot per segmen.

- `new` / `with_min_keep_seg`: membuat tabel, dan menetapkan jumlah segmen minimum yang dipertahankan.
- `register` / `unregister`: mendaftarkan deskriptor dan mengembalikan `ReadyKey`, atau mendaftarkan berdasarkan kunci dan menaikkan gen; slot terakhir yang dibebaskan diprioritaskan untuk diserahkan, sisanya mengambil slot kosong terendah.
- `mark_ready`: menggabungkan bit siap dan hint byte terbaca, mengembalikan waker dari sisi baca dan tulis yang dibangunkan.
- `take_rd_hint` / `peek_rd_hint`: mengambil atau membaca hint byte terbaca, kunci kedaluwarsa mengembalikan `None`.
- `poll_read` / `poll_write`: jika sudah siap, mengembalikan mask cache, jika tidak, mendaftarkan waker saat ini dan mengembalikan `Pending`; kunci kedaluwarsa mengembalikan `Ready(None)`.
- `clear_ready`: menghapus bit siap tertentu; saat menghapus bit terbaca, hint byte juga dibuang.
- `reclaim_idle`: membebaskan segmen kosong dan mengembalikan jumlah segmen, segmen berisi slot pensiun dipertahankan.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: pointer mentah dan statistik aktif.

`ReadyMask` adalah himpunan 4-bit tertutup (disimpan sebagai `u8`), `EMPTY`, `READ`, `WRITE`, `EOF`, dan `ERR` adalah bit tetap; `from_raw` membuang bit tidak dikenal, `raw`, `is_empty`, `has`, `has_any`, `union`, dan `without` menyediakan operasi bit, serta implementasi `BitOr`, `BitOrAssign`, dan `BitAnd`.

`ReadyKey` terdiri dari `idx` dan `r#gen`, `encode` / `decode` mengonversi antara kata 64-bit dan kunci. Gen tidak melebihi `GEN_MAX` (2³¹ − 1), slot yang mencapai batas dipensiunkan dan tidak diserahkan lagi. `ReadySlot` menyediakan `new`, `r#gen`, `rd_hint`, dan `ready_mask`.
