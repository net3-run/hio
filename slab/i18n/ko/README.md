[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio 런타임의 저메모리 기반 레이어로, 단일 코어 이벤트 루프를 위해 세 가지 구조를 제공한다: 인트루시브 대기 체인, 페이지 관리되는 인플라이트 슬롯, 디스크립터의 준비 상태를 캐시하는 테이블.

완료 기반 시스템 호출은 반환 전까지 버퍼와 플랫폼 구조를 계속 보유하지만, 작업은 먼저 취소될 수 있다. 스케줄러는 또한 FIFO 순서로 웨이커를 비워야 하며, 커널이 한 번만 보고하는 엣지 이벤트를 사용자 측에 남겨 둔다. 세 구조 모두 하나의 코어에만 속하며 스레드 간에 공유되지 않는다.

## 핵심 특징

- 인트루시브 대기 체인: `LinkNode`는 16바이트를 차지하며, 앞뒤 포인터와 고정 오프셋으로 위치를 찾는다. 리스트는 요소를 소유하지 않으며, `DrainGuard`는 센티널을 사용해 재진입 안전한 FIFO 드레인을 구현한다. 콜백은 센티널 뒤에 계속 enqueue할 수 있다.
- 인플라이트 슬롯: `InFlightSlot`은 정확히 64바이트이고, `SlotCtx`는 오프셋 0에 위치하며, 플랫폼 오버레이 구조는 슬롯 주소를 커널에 직접 전달할 수 있다.
- 고아 페이로드: 취소 시 크기가 24바이트 이하이고 정렬이 8바이트 이하인 페이로드는 인라인으로 저장하고, 나머지 페이로드는 박싱한다. 둘 다 완료가 도착할 때만 해제하며, 소멸은 여전히 소유 코어에서 수행한다.
- 페이징 슬래브: 각 페이지는 4KB이고 64개의 슬롯을 수용하며, 2단계 `u64` 비트맵이 각각 `trailing_zeros`를 한 번씩 사용해 빈 페이지와 빈 슬롯을 찾는다.
- 적응형 회수: `PagedSlab::reclaim_idle`은 정수 EWMA로 활성 슬롯 수를 추정하고, 마스크가 모두 채워진 페이지만 해제한다.
- ABA 방지: 회수된 페이지의 최대 세대 번호가 단조 `gen_floor`를 올리며, 새 페이지는 더 높은 세대 번호에서 시작하므로 늦게 도착한 완료가 재사용된 슬롯에 매칭되지 않는다.
- 레디 캐시: `ReadySlot`은 48바이트를 넘지 않으며, `ReadyMask`, 읽을 수 있는 바이트 수, 읽기/쓰기 양측의 웨이커를 저장한다. 세그먼트 회수 또한 슬롯이 모두 비어 있을 것을 요구한다.
- 단일 비교 생존 판정: 슬롯은 세대 번호를 그대로 64비트 워드의 하위 32비트에 넣고, 최상위 비트는 유휴 표시로 남겨 둔다. `GEN_MAX`를 초과하는 키는 먼저 거부하며, 한 번의 비교로 생존 여부를 판정할 수 있다. 유휴 슬롯, 퇴역 슬롯, 빈 디렉터리 항목은 어떤 키와도 매칭되지 않으므로 늦게 도착한 이벤트와 위조 키는 들어올 수 없다.
- 최근 슬롯 캐시: 최근에 전달되거나 해제된 슬롯이 주소 및 키와 함께 테이블에 남는다. 이 캐시의 등록과 등록 해제는 디렉터리를 읽지 않고 비트맵도 건드리지 않는다. 연결을 닫을 때 적중하는 것은 바로 연결을 수락할 때 예열한 그 캐시 라인이다.
- 외부 의존성 없음: 표준 라이브러리와 `hio_trait`의 레이아웃 단언만 사용하며, 락, 아토믹 또는 코어 간 공유 타입을 도입하지 않는다.
- 컴파일 타임 레이아웃: 핵심 구조체는 `assert_size!`와 `assert_align!`로 바이트 크기와 정렬을 고정한다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 내보내기, 공개 타입은 모두 crate 루트에서 임포트한다.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, `DrainGuard`.
- `src/slot.rs`: 64바이트 `InFlightSlot`, 세대 키, 고아 페이로드 컨텍스트.
- `src/paged.rs`: 4KB 페이지, 2단계 비트맵, 페이지 수준 회수.
- `src/ready.rs`: 48바이트 이내의 레디 슬롯, 세그먼트 디렉터리, 레디 캐시.
- `examples/slab_basic.rs`: 전체 실행 가능 데모.

## 사용법과 인터페이스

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

전체 데모는 [examples/slab_basic.rs](../../examples/slab_basic.rs)를 참고.

## 인터페이스

### 인트루시브 연결 리스트

`LinkTarget`은 내장된 `LinkNode`의 바이트 오프셋 `NODE_OFFSET`을 표시한다. 값은 한 번 리스트에 들어가면 고정 주소를 유지해야 하며, 데모에서는 `Box`에 pin을 적용해 이를 구현한다.

`IntrusiveList<T>`는 요소를 소유하지 않고 노드 포인터만 다시 쓴다.

- `new` / `is_empty`: 빈 리스트를 생성하고 비어 있는지 판정한다.
- `push_back` / `push_front`: 꼬리 또는 머리에 연결하며, 호출자는 대상이 고정되어 있고 다른 리스트에 연결되어 있지 않음을 보장한다.
- `peek_front` / `peek_back`: 리스트에서 분리하지 않고 머리/꼬리 대상을 읽는다.
- `pop_front` / `pop_back`: 리스트에서 분리하고 대상을 반환한다.
- `remove`: 상수 시간에 지정한 대상을 분리하며, 리스트에 연결되어 있지 않으면 `false`를 반환한다.
- `detach_all`: 상수 시간에 전체 리스트를 떼어 가고, 원래 리스트는 비운다.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: 센티널은 리스트 꼬리에서 이번 드레인의 경계를 표시하며, 센티널 앞의 요소만 팝한다.

`DrainGuard::new`는 리스트 꼬리에 센티널을 매단다. `pop_next`는 센티널 앞의 요소를 차례로 반환하고, 가드가 소멸할 때 센티널을 떼어낸다. 드레인 중 콜백은 `push_back` 또는 `remove`만 할 수 있으며, 새 요소는 센티널 뒤에 놓이므로 이번 라운드를 연장하지 않는다.

### 인플라이트 슬롯

`SlotState`는 `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, `OrphanNotif`이다.

`InFlightSlot`은 64바이트로 고정되며, 상태와 고아 표시가 같은 바이트에 압축되어 있다.

- `new`: 지정된 세대 번호의 유휴 슬롯을 생성한다.
- `arm`: 슬롯을 유휴 상태에서 `Submitted`로 전환하고, 작업 유형과 보조 표시를 기록한다.
- `register_waker` / `complete` / `complete_notif`: 웨이커를 등록하고 완료를 적용한다. 2단계 작업은 먼저 `PendingNotif`로 진입하고, 두 번째 단계가 완료되면 웨이크한다.
- `take_result`: 완료 후 결과 코드와 완료 플래그를 꺼낸다.
- `abandon`: 작업이 폐기될 때 페이로드를 넘긴다. 크기가 24바이트 이하이고 정렬이 8바이트 이하인 페이로드는 인라인으로 저장하고, 나머지는 박싱한다. 완료가 도착할 때에만 소멸하며, `true`를 반환하면 슬롯을 즉시 해제할 수 있음을 뜻한다.
- `abandon_keep_ctx`: 커널이 여전히 컨텍스트 오버레이 구조를 보유하고 있을 때는 상태만 변경하고 페이로드는 쓰지 않는다.
- `reset_free`: 슬롯을 비우고 세대 번호를 진행시킨다. 세대 번호가 고갈되면 재사용 불가를 보고한다.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: 상태, 표시, 세대 번호를 읽는다.
- `ctx_raw_ptr` / `raw_ctx_ptr`: 컨텍스트 원시 주소를 얻는다. `gen_raw` / `is_free_raw`는 참조를 만들지 않고 세대 번호와 유휴 상태를 읽는다.

`SlotCtx`는 32바이트 공용체(유니언)이며, 오프셋 0이 슬롯 주소와 일치한다.

- `empty` / `is_inline`: 빈 컨텍스트를 생성하고, 페이로드가 인라인 가능한지 판정한다.
- `raw_ptr`: 플랫폼에 넘기는 원시 32바이트 뷰.
- `store_orphan` / `drop_orphan`: 고아 페이로드를 기록하고 소멸자를 설치하거나, 소유 코어에서 해제한다.

`SlotKey`는 `idx`와 `r#gen`으로 구성되며, `encode` / `decode`는 64비트 워드와 키 사이를 변환한다. `CompleteAction`은 `None`, `Wake`, `ReleaseSlot`이다.

### 페이징 슬래브

`PagedSlab`은 4KB 페이지로 64개의 인플라이트 슬롯을 관리한다. `SLOT_PER_PAGE`는 페이지당 슬롯 수이고, `Page`는 페이지 레이아웃 타입이며, 컴파일 타임에 4096바이트이고 4096 정렬임을 단언한다.

- `new` / `with_min_keep_page`: 테이블을 생성하고 최소 유지 페이지 수를 설정한다.
- `alloc` / `free`: 로드된 슬롯을 할당하고 키를 반환하거나, 키로 해제한다. 세대 번호가 고갈된 슬롯은 퇴역하며 유휴 비트맵으로 돌아가지 않는다.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: 키로 원시 포인터, 공유 뷰, 독점 뷰를 얻는다. 만료된 키는 `None`을 반환한다.
- `reclaim_idle`: 단조 나노초 시계를 받아 EWMA 목표에 따라 완전히 빈 페이지를 해제하고 페이지 수를 반환한다.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: 활성 슬롯 수, 활성 페이지 수, 점유 바이트, 새 페이지의 세대 번호 시작점.

### 레디 테이블

`ReadyTable`은 64개 슬롯의 세그먼트로 디스크립터 상태를 저장하며, `READY_PER_SEG`는 세그먼트당 슬롯 수이다.

- `new` / `with_min_keep_seg`: 테이블을 생성하고 최소 유지 세그먼트 수를 설정한다.
- `register` / `unregister`: 디스크립터를 등록하고 `ReadyKey`를 반환하거나, 키로 등록 해제하고 세대 번호를 진행시킨다. 최근에 해제된 슬롯이 우선 전달되며, 나머지는 가장 낮은 유휴 슬롯을 취한다.
- `mark_ready`: 레디 비트와 읽을 수 있는 바이트 힌트를 병합하고, 읽기/쓰기 양측에서 깨어난 웨이커를 반환한다.
- `take_rd_hint` / `peek_rd_hint`: 읽을 수 있는 바이트 힌트를 꺼내거나 읽는다. 만료된 키는 `None`을 반환한다.
- `poll_read` / `poll_write`: 이미 준비되었으면 캐시된 마스크를 반환하고, 그렇지 않으면 현재 웨이커를 등록한 뒤 `Pending`을 반환한다. 만료된 키는 `Ready(None)`을 반환한다.
- `clear_ready`: 지정된 레디 비트를 제거한다. 읽기 가능 비트를 지울 때는 바이트 힌트도 함께 버린다.
- `reclaim_idle`: 완전히 빈 세그먼트를 해제하고 세그먼트 수를 반환한다. 퇴역 슬롯이 포함된 세그먼트는 보존한다.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: 원시 포인터와 활성 통계.

`ReadyMask`는 닫힌 4비트 집합(`u8`로 저장)이며, `EMPTY`, `READ`, `WRITE`, `EOF`, `ERR`은 고정 비트이다. `from_raw`는 알 수 없는 비트를 버리고, `raw`, `is_empty`, `has`, `has_any`, `union`, `without`은 비트 연산을 제공하며, 추가로 `BitOr`, `BitOrAssign`, `BitAnd`를 구현한다.

`ReadyKey`는 `idx`와 `r#gen`으로 구성되며, `encode` / `decode`는 64비트 워드와 키 사이를 변환한다. 세대 번호는 `GEN_MAX`(2³¹ − 1)를 넘지 않으며, 한계에 도달한 슬롯은 퇴역 후 더 이상 전달되지 않는다. `ReadySlot`은 `new`, `r#gen`, `rd_hint`, `ready_mask`를 제공한다.
