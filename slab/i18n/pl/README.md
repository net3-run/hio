[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Warstwa niskopaństwiowa pamięci w runtime hio, dostarczająca trzy struktury dla pojedynczego rdzenia w pętli zdarzeń: inwazyjny łańcuch oczekujących, stronicowane zasoby in-flight oraz tablica cache'ująca stan gotowości deskryptorów.

Wywołania systemowe typu completion przez cały czas do momentu zwrotu trzymają bufory i struktury platformy, a zadanie może zostać wcześniej anulowane; harmonizator musi ponadto opróżniać waker'y w kolejności FIFO i pozostawiać zdarzenia krawędziowe raportowane przez jądro tylko raz po stronie użytkownika. Wszystkie trzy struktury należą wyłącznie do jednego rdzenia i nie są współdzielone między wątkami.

## Kluczowe cechy

- Inwazyjny łańcuch oczekujących: `LinkNode` zajmuje 16 bajtów, lokalizowany przez wskaźniki poprzedniego/następnego i stałe przesunięcie; lista nie posiada elementów, `DrainGuard` wykorzystuje sentinel do bezpiecznego co do ponownego wejścia opróżniania FIFO — wywołania zwrotne mogą nadal dodawać elementy za sentinel.
- Zasoby in-flight: `InFlightSlot` ma dokładnie 64 bajty, `SlotCtx` znajduje się na przesunięciu 0, a struktura nadpisująca platformy może przekazać adres zasobu bezpośrednio do jądra.
- Pola osieroce: przy anulowaniu pola o rozmiarze ≤ 24 bajtów i wyrównaniu ≤ 8 bajtów są przechowywane inline, pozostałe są skrzynkowane; oba są uwalniane dopiero po nadejściu zakończenia, destruktor pozostaje na rdzeniu właściciela.
- Stronicowana tablica: każda strona ma 4 KB i mieści 64 slotów; dwupoziomowe tablice bitowe `u64` używają po jednym wywołaniu `trailing_zeros` do znalezienia wolnej strony i wolnego slotu.
- Adaptacyjne odzyskiwanie: `PagedSlab::reclaim_idle` szacuje liczbę aktywnych slotów za pomocą całkowitego EWMA i uwalnia wyłącznie strony, których maska jest w pełni zajęta.
- Ochrona przed ABA: największe pokolenie odzyskanych stron podnosi monotonnie rosnące `gen_floor`; nowe strony zaczynają od wyższego pokolenia, dzięki czemu spóźnione zakończenia nie trafiają na ponownie użyty slot.
- Cache gotowości: `ReadySlot` nie przekracza 48 bajtów, przechowuje `ReadyMask`, liczbę bajtów do odczytu oraz waker'y po stronie odczytu i zapisu; odzyskiwanie segmentu wymaga również, aby wszystkie sloty były puste.
- Jednoelementowy test przeżywalności: slot umieszcza pokolenie bez zmian w 32 dolnych bitach 64-bitowego słowa, a najstarszy bit zostawia jako znacznik wolności; klucze przekraczające `GEN_MAX` są odrzucane z góry, a jedna porównanie wystarcza do określenia przeżywalności — wolne sloty, wycofane sloty i puste pozycje katalogu nie pasują do żadnego klucza, więc spóźnione zdarzenia i sfałszowane klucze nie przejdą。
- Cache ostatniego slotu: ostatnio dostarczony lub zwolniony slot wraz z adresem i kluczem pozostaje w tablicy; jego rejestracja i wyrejestrowanie nie odczytują katalogu ani nie dotykają tablicy bitowej; zamykanie połączenia trafia dokładnie w tę linię cache, która została przygotowana przy przyjmowaniu połączenia.
- Brak zewnętrznych zależności: używana jest wyłącznie biblioteka standardowa oraz asercje układu z `hio_trait`; nie wprowadzono blokad, operacji atomowych ani typów współdzielonych między rdzeniami.
- Układ w czasie kompilacji: kluczowe struktury mają rozmiar w bajtach i wyrównanie ustalone przez `assert_size!` oraz `assert_align!`.

## Układ plików

- `src/lib.rs`: eksport modułów; wszystkie publiczne typy są importowane z korzenia crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` oraz `DrainGuard`.
- `src/slot.rs`: 64-bajtowy `InFlightSlot`, klucze pokoleniowe oraz kontekst pola osierocego.
- `src/paged.rs`: strony 4 KB, dwupoziomowe tablice bitowe i odzyskiwanie na poziomie stron.
- `src/ready.rs`: sloty gotowości w granicach 48 bajtów, katalog segmentów i cache gotowości.
- `examples/slab_basic.rs`: kompletny, działający przykład.

## Użycie i interfejs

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

Pełny przykład w [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfejs

### Inwazyjna lista łączy

`LinkTarget` wskazuje przesunięcie bajtowe `NODE_OFFSET` osadzonego `LinkNode`; po umieszczeniu wartości w liście musi ona zachować stały adres — w przykładzie realizuje się to przez `Box` z przypięciem.

`IntrusiveList<T>` nie posiada elementów; jedynie modyfikuje wskaźniki węzłów.

- `new` / `is_empty`: utworzenie pustej listy i sprawdzenie, czy jest pusta.
- `push_back` / `push_front`: wstawienie na końcu lub na początku; wywołujący gwarantuje, że cel jest przypięty i nie znajduje się w innej liście.
- `peek_front` / `peek_back`: odczyt celu z początku lub końca bez odłączania go od listy.
- `pop_front` / `pop_back`: odłączenie i zwrócenie celu.
- `remove`: odłączenie zadanego celu w czasie stałym; zwraca `false`, jeśli cel nie jest w liście.
- `detach_all`: przejście całej listy w czasie stałym; pierwotna lista zostaje pusta.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel na końcu listy oznacza granicę opróżniania bieżącej rundy; wypychane są jedynie elementy przed sentinelem.

`DrainGuard::new` zawiesza sentinel na końcu listy; `pop_next` zwraca elementy przed sentinelem po kolei; przy destrukcji guard usuwa sentinel. W trakcie opróżniania wywołania zwrotne mogą wyłącznie `push_back` lub `remove`; nowe elementy lądują za sentinelem i nie przedłużają bieżącej rundy.

### Zasoby in-flight

`SlotState` to `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` oraz `OrphanNotif`.

`InFlightSlot` ma stałe 64 bajty; stan i znacznik osierocenia są upakowane w tym samym bajcie.

- `new`: utworzenie wolnego slotu o zadanym pokoleniu.
- `arm`: slot przechodzi ze stanu wolnego do `Submitted`, zapisując typ operacji i znacznik pomocniczy.
- `register_waker` / `complete` / `complete_notif`: rejestracja wakera i zastosowanie zakończenia; operacje dwufazowe najpierw wchodzą w `PendingNotif`, a wezwanie następuje po zakończeniu drugiej fazy.
- `take_result`: pobranie kodu wyniku i znacznika zakończenia po ukończeniu.
- `abandon`: przekazanie pola przy odrzuceniu zadania; pola o rozmiarze ≤ 24 bajtów i wyrównaniu ≤ 8 bajtów są przechowywane inline, pozostałe są skrzynkowane; destrukcja następuje dopiero po nadejściu zakończenia; zwrócenie `true` oznacza, że slot można natychmiast zwolnić.
- `abandon_keep_ctx`: gdy jądro nadal posiada strukturę nadpisującą kontekst, modyfikowany jest tylko stan, pole nie jest zapisywane.
- `reset_free`: wyczyszczenie slotu i przesunięcie pokolenia; wyczerpanie pokolenia zgłasza niemożność ponownego użycia.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: odczyt stanu, znaczników i pokolenia.
- `ctx_raw_ptr` / `raw_ctx_ptr`: uzyskanie surowego adresu kontekstu; `gen_raw` / `is_free_raw` odczytują pokolenie i stan wolności bez tworzenia referencji。

`SlotCtx` to 32-bajtowa unia; przesunięcie 0 pokrywa się z adresem slotu.

- `empty` / `is_inline`: utworzenie pustego kontekstu i sprawdzenie, czy pole może być przechowywane inline.
- `raw_ptr`: surowy 32-bajtowy widok do przekazania platformie.
- `store_orphan` / `drop_orphan`: zapisanie pola osierocego i instalacja destruktora, lub zwolnienie na rdzeniu właściciela.

`SlotKey` składa się z `idx` i `r#gen`; `encode` / `decode` konwertują między 64-bitowym słowem a kluczem. `CompleteAction` to `None`, `Wake` lub `ReleaseSlot`.

### Stronicowana tablica

`PagedSlab` zarządza 64 slotami in-flight w stronicach 4 KB; `SLOT_PER_PAGE` to liczba slotów na stronę; `Page` jest typem układu strony, asertycznie w czasie kompilacji 4096 bajtów z wyrównaniem 4096.

- `new` / `with_min_keep_page`: utworzenie tablicy i ustawienie minimalnej liczby stron do zachowania.
- `alloc` / `free`: przydzielenie załadowanego slotu i zwrócenie klucza, lub zwolnienie po kluczu; sloty o wyczerpanym pokoleniu są wycofywane i nie wracają do wolnej tablicy bitowej.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: uzyskanie surowego wskaźnika, widoku współdzielonego lub wyłącznego po kluczu; przeterminowany klucz zwraca `None`.
- `reclaim_idle`: przyjmuje monotonny zegar nanosekundowy, uwalnia w pełni puste strony zgodnie z celem EWMA i zwraca liczbę stron.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: liczba aktywnych slotów, liczba aktywnych stron, zajęte bajty i dolna granica pokolenia dla nowych stron.

### Tablica gotowości

`ReadyTable` przechowuje stan deskryptorów w segmentach 64-slotowych; `READY_PER_SEG` to liczba slotów na segment.

- `new` / `with_min_keep_seg`: utworzenie tablicy i ustawienie minimalnej liczby segmentów do zachowania.
- `register` / `unregister`: rejestracja deskryptora i zwrócenie `ReadyKey`, lub wyrejestrowanie po kluczu z przesunięciem pokolenia; ostatnio zwolniony slot jest dostarczany preferencyjnie, w pozostałych przypadkach pobierany jest najniższy wolny slot.
- `mark_ready`: scalenie bitów gotowości z podpowiedzią bajtów do odczytu, zwracając waker'y przebudzone po stronie odczytu i zapisu.
- `take_rd_hint` / `peek_rd_hint`: pobranie lub odczyt podpowiedzi bajtów do odczytu; przeterminowany klucz zwraca `None`.
- `poll_read` / `poll_write`: jeśli gotowe, zwraca maskę cache; w przeciwnym razie rejestruje bieżącego wakera i zwraca `Pending`; przeterminowany klucz zwraca `Ready(None)`.
- `clear_ready`: usunięcie wskazanych bitów gotowości; wyczyszczenie bitu odczytywalności jednocześnie porzuca podpowiedź bajtową.
- `reclaim_idle`: zwolnienie w pełni pustych segmentów i zwrócenie ich liczby; segmenty zawierające wycofane sloty są zachowywane.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: surowy wskaźnik i statystyki aktywności.

`ReadyMask` to zamknięta 4-bitowa zbiór (przechowywany jako `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` i `ERR` to stałe bity; `from_raw` odrzuca nieznane bity, `raw`, `is_empty`, `has`, `has_any`, `union` i `without` zapewniają operacje bitowe, a dodatkowo zaimplementowano `BitOr`, `BitOrAssign` i `BitAnd`.

`ReadyKey` składa się z `idx` i `r#gen`; `encode` / `decode` konwertują między 64-bitowym słowem a kluczem. Pokolenie nie przekracza `GEN_MAX` (2³¹ − 1); sloty osiągnąwszy sufit są wycofywane i nie są już dostarczane. `ReadySlot` udostępnia `new`, `r#gen`, `rd_hint` i `ready_mask`.
