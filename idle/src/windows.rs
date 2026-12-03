//! Windows IOCP idle batch watch using 512B-aligned wake pages and lightweight
//! zero-byte `WSARecv` slot keys.
//!
//! Each `WakePage` aligns to 512 bytes so a `RawWaker` points directly to a
//! 4-byte `Cell<u32>` generation entry (`&gen_li[local_idx]`), eliminating the
//! per-slot page pointer and monomorphization over caller metadata `T`.

use std::{
  array::from_fn,
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::poll_fn,
  mem::size_of,
  ptr::NonNull,
  rc::{Rc, Weak},
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use hio_slab::{PAGE_SLOT_CNT, PagedGenSlab, SlabKey, SlotKey};
use hio_trait::{IoError, IoResult, assert_align, assert_size};
use hio_win::{WinDriver, WinSock, ZeroRecvArm, ZeroRecvOwner};

use crate::{IdleEvent, IdleKey, IdleParkResult, IdlePollDriver};

/// Maximum synchronous re-arm attempts on spurious `WSAEWOULDBLOCK` peeks.
const MAX_SPURIOUS_REARM: usize = 8;

/// Alignment of each [`WakePage`] in bytes (exact power of two > `size_of::<WakePage>()`).
const WAKE_PAGE_ALIGN: usize = 512;

/// Mask separating page base (`& !MASK`) and byte offset (`& MASK`) inside [`WakePage`].
const WAKE_PAGE_MASK: usize = WAKE_PAGE_ALIGN - 1;

/// `ParkedWin::state` flag: `probe_key` owns a pending zero-byte `WSARecv` slot.
const BIT_HAS_PROBE: u8 = 1 << 0;
/// `ParkedWin::state` flag: readiness has already been classified inline.
const BIT_READY: u8 = 1 << 1;
/// `ParkedWin::state` flag: classified readiness is EOF/error (`hup = true`).
const BIT_HUP: u8 = 1 << 2;

/// Static waker vtable dispatching IOCP slot completions into a non-generic [`WakeState`].
static WAKE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(waker_clone, waker_wake, waker_wake_by_ref, waker_drop);

/// Shared non-generic readiness queue touched by [`WakePage`] raw wakers.
struct WakeState {
  /// FIFO queue of slot keys signaled by IOCP harvest.
  ready_queue: VecDeque<SlabKey>,
  /// Per-slot bitset preventing duplicate pushes of the same `index` into `ready_queue`.
  queued_bit_li: Vec<u64>,
  /// Active `idle_wait` task waker parked while `ready_queue` was empty.
  waiter: Option<Waker>,
}

impl WakeState {
  /// Creates an empty wake state.
  fn new() -> Self {
    Self {
      ready_queue: VecDeque::new(),
      queued_bit_li: Vec::new(),
      waiter: None,
    }
  }

  /// Marks `index` queued if clear and returns whether it transitioned to queued.
  #[inline]
  fn test_and_set_queued(&mut self, index: usize) -> bool {
    let word_idx = index / 64;
    if self.queued_bit_li.len() <= word_idx {
      self.queued_bit_li.resize(word_idx + 1, 0);
    }
    let bit = 1u64 << (index % 64);
    let prev = self.queued_bit_li[word_idx];
    if (prev & bit) != 0 {
      return false;
    }
    self.queued_bit_li[word_idx] = prev | bit;
    true
  }

  /// Clears the queued bit for `index`.
  #[inline]
  fn clear_queued(&mut self, index: usize) {
    let word_idx = index / 64;
    if let Some(word) = self.queued_bit_li.get_mut(word_idx) {
      *word &= !(1u64 << (index % 64));
    }
  }

  /// Enqueues `key` if not already queued, returning any waiting task waker.
  #[inline]
  fn enqueue(&mut self, key: SlabKey) -> Option<Waker> {
    if self.test_and_set_queued(key.index() as usize) {
      self.ready_queue.push_back(key);
    }
    self.waiter.take()
  }
}

/// 512B-aligned wake page storing 64 4-byte slot generations at byte offset `0`.
///
/// Storing `gen_li` first at offset `0` lets a `RawWaker` point straight to
/// `gen_li[local_idx]` and recover the page base with `addr & !511`.
#[repr(C, align(512))]
struct WakePage {
  /// Encoded generation of each slot, or `0` once disarmed/closed.
  gen_li: [Cell<u32>; PAGE_SLOT_CNT],
  /// Flat index of slot 0 on this page (`page_idx * PAGE_SLOT_CNT`).
  base_idx: u32,
  /// Active reference count: 1 for `WakePageHandle` plus 1 per live `Waker`.
  ref_cnt: Cell<u32>,
  /// Shared wake queue owner.
  owner: Weak<RefCell<WakeState>>,
}

assert_size!(WakePage, 512);
assert_align!(WakePage, 512);

/// Owning handle to one heap-allocated [`WakePage`], keeping `ref_cnt >= 1` while held.
struct WakePageHandle(NonNull<WakePage>);

impl WakePageHandle {
  /// Allocates a new 512B-aligned page with `ref_cnt = 1`.
  fn new(page_idx: usize, owner: Weak<RefCell<WakeState>>) -> Self {
    let boxed = Box::new(WakePage {
      gen_li: from_fn(|_| Cell::new(0)),
      base_idx: (page_idx * PAGE_SLOT_CNT) as u32,
      ref_cnt: Cell::new(1),
      owner,
    });
    // SAFETY: `Box::into_raw` returns a non-null, 512B-aligned allocation.
    let ptr = unsafe { NonNull::new_unchecked(Box::into_raw(boxed)) };
    Self(ptr)
  }

  /// Sets the generation tag of `local_idx` and builds a `RawWaker` handle to it.
  fn make_waker(&self, local_idx: usize, r#gen: u32) -> Waker {
    // SAFETY: `self.0` points to a live `WakePage` whose `ref_cnt >= 1`.
    let page = unsafe { self.0.as_ref() };
    page.gen_li[local_idx].set(r#gen);
    page.ref_cnt.set(page.ref_cnt.get() + 1);
    // Cast directly from `*mut WakePage` (preserving full 512B allocation provenance)
    // to slot `local_idx` at offset `local_idx * 4`.
    // SAFETY: `local_idx < PAGE_SLOT_CNT` stays inside `gen_li` at offset `0..256`.
    let slot_ptr = unsafe { self.0.as_ptr().cast::<Cell<u32>>().add(local_idx) };
    // SAFETY: `WAKE_VTABLE` upholds every `RawWaker` clone/wake/drop invariant.
    unsafe { Waker::from_raw(RawWaker::new(slot_ptr.cast(), &WAKE_VTABLE)) }
  }

  /// Clears the generation tag of `local_idx` when a slot is unparked or closed.
  #[inline]
  fn clear_gen(&self, local_idx: usize, expected_gen: u32) {
    // SAFETY: `self.0` points to a live `WakePage`.
    let cell = unsafe { &self.0.as_ref().gen_li[local_idx] };
    if cell.get() == expected_gen {
      cell.set(0);
    }
  }
}

impl Drop for WakePageHandle {
  fn drop(&mut self) {
    // SAFETY: `self.0` owns one count on `WakePage::ref_cnt`.
    unsafe { release_wake_page(self.0.as_ptr()) };
  }
}

/// Decrements `page.ref_cnt` and frees the boxed [`WakePage`] when it hits `0`.
unsafe fn release_wake_page(page_ptr: *const WakePage) {
  // SAFETY: `page_ptr` addresses a live `WakePage` with `ref_cnt >= 1`.
  let page = unsafe { &*page_ptr };
  let cur = page.ref_cnt.get();
  if cur == 1 {
    // SAFETY: final count dropped; allocation came from `Box::into_raw`.
    drop(unsafe { Box::from_raw(page_ptr.cast_mut()) });
  } else {
    page.ref_cnt.set(cur - 1);
  }
}

/// Recovers `(page_ptr, local_idx)` from a `WakePage` slot pointer using strict provenance.
#[inline]
fn decode_slot_ptr(ptr: *const ()) -> (*const WakePage, usize) {
  let local_idx = (ptr.addr() & WAKE_PAGE_MASK) / size_of::<Cell<u32>>();
  let page_ptr = ptr
    .map_addr(|addr| addr & !WAKE_PAGE_MASK)
    .cast::<WakePage>();
  (page_ptr, local_idx)
}

/// Clones a raw waker handle by retaining the enclosing [`WakePage`].
unsafe fn waker_clone(ptr: *const ()) -> RawWaker {
  let (page_ptr, _) = decode_slot_ptr(ptr);
  // SAFETY: `page_ptr` addresses a live `WakePage` with `ref_cnt >= 1`.
  let page = unsafe { &*page_ptr };
  page.ref_cnt.set(page.ref_cnt.get() + 1);
  RawWaker::new(ptr, &WAKE_VTABLE)
}

/// Consumes a raw waker, queuing its slot and decrementing its page reference.
unsafe fn waker_wake(ptr: *const ()) {
  // SAFETY: forwarding the same valid slot pointer before dropping its reference.
  unsafe {
    waker_wake_by_ref(ptr);
    waker_drop(ptr);
  }
}

/// Marks the slot queued in [`WakeState`] and wakes any active `idle_wait` waiter.
unsafe fn waker_wake_by_ref(ptr: *const ()) {
  let (page_ptr, local_idx) = decode_slot_ptr(ptr);
  // SAFETY: `page_ptr` addresses a live `WakePage` over all 512 bytes.
  let page = unsafe { &*page_ptr };
  let r#gen = page.gen_li[local_idx].get();
  if r#gen == 0 {
    return;
  }
  let Some(wake_rc) = page.owner.upgrade() else {
    return;
  };
  let key = SlabKey::new(page.base_idx + local_idx as u32, r#gen);
  let waiter = {
    let Ok(mut wake) = wake_rc.try_borrow_mut() else {
      return;
    };
    wake.enqueue(key)
  };
  if let Some(waiter) = waiter {
    waiter.wake();
  }
}

/// Releases one retained reference held by a `Waker`.
unsafe fn waker_drop(ptr: *const ()) {
  let (page_ptr, _) = decode_slot_ptr(ptr);
  // SAFETY: balances one `ref_cnt` increment in `make_waker` / `waker_clone`.
  unsafe { release_wake_page(page_ptr) };
}

/// Compact parked Windows TCP socket + zero-byte probe slot key + inline state `T`.
struct ParkedWin<T> {
  /// Winsock handle kept open while parked.
  sock: WinSock,
  /// Pending IOCP zero-byte `WSARecv` slot key when `BIT_HAS_PROBE` is set.
  probe_key: SlotKey,
  /// Compact flags (`BIT_HAS_PROBE`, `BIT_READY`, `BIT_HUP`).
  state: u8,
  /// Caller-supplied per-connection state stored inline.
  user: T,
}

const _: () = assert!(size_of::<ParkedWin<()>>() <= 40);

/// Batch watch set of parked Windows TCP connections and inline caller state `T`.
pub struct WinIdleSet<T = ()> {
  /// Parked sockets indexed by generation-guarded slot keys.
  slab: PagedGenSlab<ParkedWin<T>>,
  /// 512B-aligned wake pages matching live `slab` pages.
  wake_page_li: Vec<Option<WakePageHandle>>,
  /// Non-generic queue shared with `WakePage` wakers.
  wake: Rc<RefCell<WakeState>>,
  /// Lightweight weak owner used during teardown/unpark to cancel pending slots.
  owner: ZeroRecvOwner,
}

impl<T> Drop for WinIdleSet<T> {
  fn drop(&mut self) {
    // Cancel all pending zero-byte `WSARecv` probes BEFORE `self.slab` drops the sockets,
    // keeping every overlapped slot orphaned cleanly before closes arrive.
    for (_, entry) in self.slab.iter_mut() {
      if (entry.state & BIT_HAS_PROBE) != 0 {
        entry.state &= !BIT_HAS_PROBE;
        self.owner.cancel(&entry.sock, entry.probe_key);
      }
    }
  }
}

impl<T> WinIdleSet<T> {
  /// Ensures a [`WakePageHandle`] exists for `key` and returns a `Waker` bound to it.
  fn make_slot_waker(&mut self, key: SlabKey) -> Waker {
    let idx = key.index() as usize;
    let page_idx = idx / PAGE_SLOT_CNT;
    let local_idx = idx % PAGE_SLOT_CNT;
    if self.wake_page_li.len() <= page_idx {
      self.wake_page_li.resize_with(page_idx + 1, || None);
    }
    let owner = Rc::downgrade(&self.wake);
    let page =
      self.wake_page_li[page_idx].get_or_insert_with(|| WakePageHandle::new(page_idx, owner));
    page.make_waker(local_idx, key.r#gen())
  }

  /// Clears the wake generation tag of `key` when a slot leaves the set.
  #[inline]
  fn clear_slot_waker(&self, key: SlabKey) {
    let idx = key.index() as usize;
    if let Some(Some(page)) = self.wake_page_li.get(idx / PAGE_SLOT_CNT) {
      page.clear_gen(idx % PAGE_SLOT_CNT, key.r#gen());
    }
  }
}

/// Outcome of driving a freshly armed or woken probe into pending or ready state.
enum ProbeStep {
  /// Probe remains pending on IOCP under `SlotKey`.
  Pending(SlotKey),
  /// Readiness has been classified (`true` = peer EOF/error).
  Ready(bool),
}

/// Arms and polls `sock`'s zero-byte `WSARecv` until pending or classified.
fn drive_arm(driver: &WinDriver, sock: &WinSock, mut arm: ZeroRecvArm, waker: &Waker) -> ProbeStep {
  let owner = driver.zero_recv_owner();
  let mut cx = Context::from_waker(waker);
  for _ in 0..MAX_SPURIOUS_REARM {
    let res = match arm {
      ZeroRecvArm::Ready(res) => res,
      ZeroRecvArm::Pending(key) => match driver.poll_zero_recv(key, &mut cx) {
        Poll::Pending => return ProbeStep::Pending(key),
        Poll::Ready(res) => res,
      },
    };
    if res.is_err() {
      return ProbeStep::Ready(true);
    }
    if let Some(hup) = WinDriver::peek_read_hup(sock) {
      return ProbeStep::Ready(hup);
    }
    arm = match driver.arm_zero_recv(sock) {
      Ok(next) => next,
      Err(_) => return ProbeStep::Ready(true),
    };
  }
  if let ZeroRecvArm::Pending(key) = arm {
    owner.cancel(sock, key);
  }
  ProbeStep::Ready(false)
}

impl IdlePollDriver for WinDriver {
  type IdleSet<T> = WinIdleSet<T>;

  fn idle_set_new<T>(&self) -> IoResult<Self::IdleSet<T>> {
    Ok(WinIdleSet {
      slab: PagedGenSlab::new(),
      wake_page_li: Vec::new(),
      wake: Rc::new(RefCell::new(WakeState::new())),
      owner: self.zero_recv_owner(),
    })
  }

  #[inline]
  fn idle_len<T>(set: &Self::IdleSet<T>) -> usize {
    set.slab.len()
  }

  #[inline]
  fn idle_page_cnt<T>(set: &Self::IdleSet<T>) -> usize {
    set.slab.page_cnt()
  }

  fn idle_park<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    sock: Self::Sock,
    meta: T,
  ) -> IdleParkResult<(Self::Sock, T)> {
    let arm = match self.arm_zero_recv(&sock) {
      Ok(arm) => arm,
      Err(err) => return Err(((sock, meta), err)),
    };
    let key = set.slab.insert(ParkedWin {
      sock,
      probe_key: SlotKey::new(0, 0),
      state: 0,
      user: meta,
    });
    let waker = set.make_slot_waker(key);
    let waiter = if let Some(entry) = set.slab.get_mut(key) {
      match drive_arm(self, &entry.sock, arm, &waker) {
        ProbeStep::Pending(slot_key) => {
          entry.probe_key = slot_key;
          entry.state = BIT_HAS_PROBE;
          None
        }
        ProbeStep::Ready(hup) => {
          entry.state = BIT_READY | if hup { BIT_HUP } else { 0 };
          set.wake.borrow_mut().enqueue(key)
        }
      }
    } else {
      None
    };
    if let Some(waiter) = waiter {
      waiter.wake();
    }
    Ok(IdleKey(key))
  }

  #[inline]
  fn idle_get<T>(set: &Self::IdleSet<T>, key: IdleKey) -> Option<&T> {
    set.slab.get(key.0).map(|entry| &entry.user)
  }

  #[inline]
  fn idle_get_mut<T>(set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<&mut T> {
    set.slab.get_mut(key.0).map(|entry| &mut entry.user)
  }

  #[inline]
  fn idle_try_recv<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &mut [u8],
  ) -> IoResult<usize> {
    let Some(entry) = set.slab.get(key.0) else {
      return Err(IoError::closed());
    };
    WinDriver::try_recv_sock(&entry.sock, buf)
  }

  #[inline]
  fn idle_try_send<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &[u8],
  ) -> IoResult<usize> {
    let Some(entry) = set.slab.get(key.0) else {
      return Err(IoError::closed());
    };
    WinDriver::try_send_sock(&entry.sock, buf)
  }

  fn idle_rearm<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<()> {
    let Some(entry) = set.slab.get(key.0) else {
      return Err(IoError::closed());
    };
    if (entry.state & (BIT_HAS_PROBE | BIT_READY)) != 0 {
      return Ok(());
    }
    let arm = self.arm_zero_recv(&entry.sock)?;
    let waker = set.make_slot_waker(key.0);
    let waiter = if let Some(entry) = set.slab.get_mut(key.0) {
      match drive_arm(self, &entry.sock, arm, &waker) {
        ProbeStep::Pending(slot_key) => {
          entry.probe_key = slot_key;
          entry.state = BIT_HAS_PROBE;
          None
        }
        ProbeStep::Ready(hup) => {
          entry.state = BIT_READY | if hup { BIT_HUP } else { 0 };
          set.wake.borrow_mut().enqueue(key.0)
        }
      }
    } else {
      None
    };
    if let Some(waiter) = waiter {
      waiter.wake();
    }
    Ok(())
  }

  fn idle_unpark<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<(Self::Sock, T)> {
    set.clear_slot_waker(key.0);
    let Some(parked) = set.slab.remove(key.0) else {
      return Err(IoError::closed());
    };
    set.wake.borrow_mut().clear_queued(key.0.index() as usize);
    if (parked.state & BIT_HAS_PROBE) != 0 {
      set.owner.cancel(&parked.sock, parked.probe_key);
    }
    Ok((parked.sock, parked.user))
  }

  fn idle_close<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<T> {
    set.clear_slot_waker(key.0);
    let parked = set.slab.remove(key.0)?;
    set.wake.borrow_mut().clear_queued(key.0.index() as usize);
    if (parked.state & BIT_HAS_PROBE) != 0 {
      set.owner.cancel(&parked.sock, parked.probe_key);
    }
    Some(parked.user)
  }

  fn idle_reclaim<T>(&self, set: &mut Self::IdleSet<T>) -> usize {
    let WinIdleSet {
      slab,
      wake_page_li,
      wake,
      ..
    } = set;
    let freed = slab.reclaim_idle_with(|page_idx| {
      if let Some(slot) = wake_page_li.get_mut(page_idx) {
        *slot = None;
      }
    });
    while wake_page_li.last().is_some_and(Option::is_none) {
      wake_page_li.pop();
    }
    if (wake_page_li.is_empty() && wake_page_li.capacity() > 0)
      || (wake_page_li.capacity() > PAGE_SLOT_CNT
        && wake_page_li.len() * 4 <= wake_page_li.capacity())
    {
      wake_page_li.shrink_to_fit();
    }
    let mut wake_inner = wake.borrow_mut();
    if wake_inner.ready_queue.is_empty() && wake_inner.ready_queue.capacity() > PAGE_SLOT_CNT {
      wake_inner.ready_queue.shrink_to_fit();
    }
    let keep_words = slab.capacity().div_ceil(PAGE_SLOT_CNT);
    if wake_inner.queued_bit_li.len() > keep_words {
      wake_inner.queued_bit_li.truncate(keep_words);
      if wake_inner.queued_bit_li.capacity() > PAGE_SLOT_CNT {
        wake_inner.queued_bit_li.shrink_to_fit();
      }
    }
    freed
  }

  async fn idle_wait<'a, T>(
    &'a self,
    set: &'a mut Self::IdleSet<T>,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      let mut cnt = 0usize;
      while cnt < out.len() {
        let Some(key) = set.wake.borrow_mut().ready_queue.pop_front() else {
          break;
        };
        let Some(entry) = set.slab.get_mut(key) else {
          // Stale queued entry from a removed slot: skip without clearing any
          // bit that a newer generation in this slot may already own.
          continue;
        };
        set.wake.borrow_mut().clear_queued(key.index() as usize);
        let ready = if (entry.state & BIT_READY) != 0 {
          let hup = (entry.state & BIT_HUP) != 0;
          entry.state &= !(BIT_READY | BIT_HUP);
          Some(hup)
        } else if (entry.state & BIT_HAS_PROBE) != 0 {
          let probe_key = entry.probe_key;
          entry.state &= !BIT_HAS_PROBE;
          let waker = set.make_slot_waker(key);
          let Some(entry) = set.slab.get_mut(key) else {
            continue;
          };
          match drive_arm(self, &entry.sock, ZeroRecvArm::Pending(probe_key), &waker) {
            ProbeStep::Pending(next_key) => {
              entry.probe_key = next_key;
              entry.state = BIT_HAS_PROBE;
              None
            }
            ProbeStep::Ready(hup) => Some(hup),
          }
        } else {
          None
        };
        if let Some(hup) = ready {
          out[cnt] = IdleEvent {
            key: IdleKey(key),
            hup,
          };
          cnt += 1;
        }
      }
      if cnt > 0 {
        Poll::Ready(Ok(cnt))
      } else {
        set.wake.borrow_mut().waiter = Some(cx.waker().clone());
        Poll::Pending
      }
    })
    .await
  }
}
