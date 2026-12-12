[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio çalışma zamanının düşük bellekli temel katmanı, tek çekirdekli olay döngüsüne üç yapı sunar: intrusive bekleme zinciri, sayfalı yönetilen in-flight yuvalar ve tanımlayıcıların hazır durumunu önbelleğe alan tablo.

Tamamlanma tabanlı sistem çağrıları dönmeden önce tamponu ve platform yapılarını tutmaya devam eder, ancak görev daha önce iptal edilebilir; zamanlayıcı ayrıca uyandırıcıları FIFO sırasıyla boşaltmalı ve çekirdeğin yalnızca bir kez bildirdiği kenar olaylarını kullanıcı tarafında tutmalıdır. Üç yapı da yalnızca tek bir çekirdeğe aittir ve iş parçacıkları arasında paylaşılmaz.

## Temel Özellikler

- Intrusive bekleme zinciri: `LinkNode` 16 bayt yer kaplar, önceki/sonraki işaretçiler ve sabit ofsetle konumlandırılır; bağlı liste öğeleri sahiplenmez, `DrainGuard` bir nöbetçi ile yeniden girişe güvenli FIFO boşaltma uygular, geri çağrılar nöbetçiden sonra kuyruğa eklemeye devam edebilir.
- In-flight yuva: `InFlightSlot` tam olarak 64 bayttır, `SlotCtx` 0 ofsetinde bulunur; platform kaplama yapısı yuva adresini doğrudan çekirdeğe verebilir.
- Sahipsiz yük: İptal sırasında boyutu 24 baytı ve hizalaması 8 baytı aşmayan yükler satır içi saklanır, diğer yükler kutuya konur; her ikisi de yalnızca tamamlanma geldiğinde serbest bırakılır ve yıkım hâlâ sahip çekirdekte gerçekleşir.
- Sayfalama panosu: Her sayfa 4KB olup 64 yuva barındırır; iki seviyeli `u64` bit haritası boş sayfa ve boş yuvayı bulmak için birer kez `trailing_zeros` kullanır.
- Uyarlanabilir geri kazanım: `PagedSlab::reclaim_idle` etkin yuva sayısını tamsayı EWMA ile tahmin eder ve yalnızca maskesi tamamen dolu sayfaları serbest bırakır.
- ABA önleme: Geri kazanılan sayfaların en büyük nesil numarası monoton `gen_floor` değerini yükseltir; yeni sayfalar daha yüksek bir nesil numarasından başlar, geciken tamamlanmalar yeniden kullanılan bir yuvaya denk gelmez.
- Hazır önbellek: `ReadySlot` 48 baytı aşmaz; `ReadyMask`, okunabilir bayt sayısı ile okuma ve yazma tarafındaki uyandırıcıları saklar; segment geri kazanımı da yuvaların tamamen boş olmasını gerektirir.
- Tek karşılaştırmalı canlılık tespiti: Yuva, nesil numarasını olduğu gibi 64 bitlik sözcüğün düşük 32 bitine yerleştirir; en yüksek bit boşta işareti olarak ayrılır. `GEN_MAX` değerini aşan anahtarlar önceden reddedilir; bir karşılaştırma ile canlı olup olmadığı belirlenir. Boş yuva, emekli yuva ve boş dizin girdisi hiçbir anahtarla eşleşmez; geciken olaylar ve sahte anahtarlar içeri giremez.
- En son yuva önbelleği: En son teslim edilen veya serbest bırakılan yuva, adresi ve anahtarıyla birlikte tabloda kalır; kaydı ve kaydının silinmesi dizini okumaz, bit haritasına dokunmaz; bağlantı kapatıldığında isabet eden tam olarak bağlantı kabul edilirken önceden ısıtılan önbellek satırıdır.
- Harici bağımlılık yok: Yalnızca standart kütüphane ve `hio_trait`'in düzen doğrulamalarını kullanır; kilit, atomik veya çekirdekler arası paylaşılan türler getirmez.
- Derleme zamanı düzeni: Kritik yapıların bayt boyutları ve hizalamaları `assert_size!` ve `assert_align!` ile sabitlenir.

## Dosya Düzeni

- `src/lib.rs`: Modül dışa aktarımları; herkese açık türler crate kökünden içe aktarılır.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ve `DrainGuard`.
- `src/slot.rs`: 64 baytlık `InFlightSlot`, nesil anahtarı ve sahipsiz yük bağlamı.
- `src/paged.rs`: 4KB sayfalar, iki seviyeli bit haritaları ve sayfa düzeyinde geri kazanım.
- `src/ready.rs`: 48 baytı aşmayan hazır yuvalar, segment dizini ve hazır önbellek.
- `examples/slab_basic.rs`: Tam çalıştırılabilir örnek.

## Kullanım ve Arayüz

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

Tam gösterim için bkz. [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Arayüz

### Intrusive Bağlı Liste

`LinkTarget`, gömülü `LinkNode`'un bayt ofseti olan `NODE_OFFSET` değerini belirtir; bir değer listeye girdikten sonra sabit adresini korumalıdır; gösterimde bu, `Box` ile pin kullanılarak yapılır.

`IntrusiveList<T>` öğelere sahip değildir; yalnızca düğüm işaretçilerini değiştirir.

- `new` / `is_empty`: Boş liste oluşturma ve boş olup olmadığını sorgulama.
- `push_back` / `push_front`: Sona veya başa bağlar; çağıran taraf hedefin sabit olduğunu ve başka bir listeye bağlı olmadığını garanti eder.
- `peek_front` / `peek_back`: Baş veya sondaki hedefi listeden çıkarmadan okur.
- `pop_front` / `pop_back`: Hedefi listeden çıkarır ve döndürür.
- `remove`: Belirtilen hedefi sabit zamanda listeden çıkarır; hedef listede değilse `false` döndürür.
- `detach_all`: Tüm zinciri sabit zamanda alır ve özgün listeyi boşaltır.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: Nöbetçi, liste sonunda bu turdaki boşaltmanın sınırını işaretler; yalnızca nöbetçiden önceki öğeleri çıkarır.

`DrainGuard::new` liste sonuna bir nöbetçi ekler, `pop_next` nöbetçiden önceki öğeleri sırayla döndürür; guard yok edildiğinde nöbetçiyi listeden çıkarır. Boşaltma sırasında geri çağrılar yalnızca `push_back` veya `remove` yapabilir; yeni öğeler nöbetçinin arkasına düşer ve bu turu uzatmaz.

### In-Flight Yuvalar

`SlotState`: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ve `OrphanNotif`.

`InFlightSlot` sabit 64 bayttır; durum ve sahipsiz işareti aynı bayta sıkıştırılır.

- `new`: Belirtilen nesil numarasına sahip boş yuva oluşturur.
- `arm`: Yuva boş durumdan `Submitted` durumuna geçer; işlem türünü ve yardımcı işareti kaydeder.
- `register_waker` / `complete` / `complete_notif`: Uyandırıcıyı kaydeder, tamamlamayı uygular; iki aşamalı işlem önce `PendingNotif` durumuna girer, ikinci aşama tamamlanınca uyandırır.
- `take_result`: Tamamlandıktan sonra sonuç kodunu ve tamamlanma işaretini alır.
- `abandon`: Görev bırakıldığında yükü devreder; boyutu 24 baytı ve hizalaması 8 baytı aşmayan yükler satır içi saklanır, diğerleri kutuya konur; ancak tamamlanma geldiğinde yok edilir; `true` döndürülmesi yuvanın hemen serbest bırakılabileceğini gösterir.
- `abandon_keep_ctx`: Çekirdek hâlâ bağlam kaplama yapısını elinde tutarken yalnızca durumu değiştirir, yükü yazmaz.
- `reset_free`: Yuvayı temizler ve nesil numarasını ilerletir; nesil numarası tükendiğinde yeniden kullanılamaz olduğunu bildirir.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: Durumu, işaretleri ve nesil numarasını okur.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Bağlamın ham adresini alır; `gen_raw` / `is_free_raw` referans oluşturmadan nesil numarasını ve boşta durumunu okur.

`SlotCtx`, 32 baytlık bir birlik (union) olup 0 ofseti yuva adresiyle çakışır.

- `empty` / `is_inline`: Boş bağlam oluşturur, yükün satır içi tutulup tutulamayacağını belirler.
- `raw_ptr`: Platforma verilen ham 32 baytlık görünüm.
- `store_orphan` / `drop_orphan`: Sahipsiz yükü yazar ve yıkıcıyı kurar ya da sahip çekirdekte serbest bırakır.

`SlotKey`, `idx` ve `r#gen`'den oluşur; `encode` / `decode` 64 bitlik sözcük ile anahtar arasında dönüşüm yapar. `CompleteAction` değerleri `None`, `Wake` ve `ReleaseSlot`'tur.

### Sayfalama Panosu

`PagedSlab`, 4KB'lık sayfalar hâlinde 64 in-flight yuvayı yönetir; `SLOT_PER_PAGE` sayfa başına yuva sayısıdır, `Page` sayfa düzeni türüdür ve derleme zamanı doğrulamasıyla 4096 bayt boyutunda ve 4096 hizalı olduğu doğrulanır.

- `new` / `with_min_keep_page`: Tabloyu oluşturur ve en az saklanacak sayfa sayısını ayarlar.
- `alloc` / `free`: Yüklenmiş yuvayı ayırır ve anahtarını döndürür ya da anahtarla serbest bırakır; nesil numarası tükenen yuva emekliye ayrılır ve artık boş bit haritasına dönmez.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: Anahtarla ham işaretçi, paylaşılan görünüm veya özel görünüm alır; süresi geçmiş anahtar `None` döndürür.
- `reclaim_idle`: Monoton nanasaniye saatini alır, EWMA hedefine göre tamamen boş sayfaları serbest bırakır ve sayfa sayısını döndürür.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: Etkin yuva sayısı, etkin sayfa sayısı, kullanılan bayt sayısı ve yeni sayfaların nesil numarası başlangıcı.

### Hazır Tablosu

`ReadyTable`, tanımlayıcı durumlarını 64 yuvalı segmentler hâlinde saklar; `READY_PER_SEG` segment başına yuva sayısıdır.

- `new` / `with_min_keep_seg`: Tabloyu oluşturur ve en az saklanacak segment sayısını ayarlar.
- `register` / `unregister`: Tanımlayıcıyı kaydeder ve `ReadyKey` döndürür ya da anahtara göre kaydını siler ve nesil numarasını ilerletir; en son serbest bırakılan yuva öncelikli olarak teslim edilir, diğerlerinde en düşük boş yuva seçilir.
- `mark_ready`: Hazır bitlerini ve okunabilir bayt ipucunu birleştirir; okuma ve yazma taraflarında uyandırılan uyandırıcıları döndürür.
- `take_rd_hint` / `peek_rd_hint`: Okunabilir bayt ipucunu alır veya okur; süresi geçmiş anahtar `None` döndürür.
- `poll_read` / `poll_write`: Hazırsa önbelleğe alınmış maskeyi döndürür; değilse geçerli uyandırıcıyı kaydeder ve `Pending` döndürür; süresi geçmiş anahtar `Ready(None)` döndürür.
- `clear_ready`: Belirtilen hazır bitini kaldırır; okunabilirlik biti temizlenirken bayt ipucu da atılır.
- `reclaim_idle`: Tamamen boş segmentleri serbest bırakır ve segment sayısını döndürür; emekli yuva içeren segmentler korunur.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: Ham işaretçi ve etkin istatistikler.

`ReadyMask`, kapalı bir 4 bitlik kümedir (`u8` olarak saklanır); `EMPTY`, `READ`, `WRITE`, `EOF` ve `ERR` sabit bitlerdir; `from_raw` bilinmeyen bitleri atar; `raw`, `is_empty`, `has`, `has_any`, `union` ve `without` bit işlemleri sunar; ayrıca `BitOr`, `BitOrAssign` ve `BitAnd` uygular.

`ReadyKey`, `idx` ve `r#gen`'den oluşur; `encode` / `decode` 64 bitlik sözcük ile anahtar arasında dönüşüm yapar. Nesil numarası `GEN_MAX` (2³¹ − 1) değerini aşmaz; üst sınıra ulaşan yuva emekliye ayrıldıktan sonra artık teslim edilmez. `ReadySlot`; `new`, `r#gen`, `rd_hint` ve `ready_mask` sağlar.
