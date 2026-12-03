//! Windows IOCP idle batch watch over [`ZeroRecvProbe`] and paged wake slots.
//!
//! Normal IOCP completions know nothing about `hio_idle`: each parked socket
//! keeps a [`ZeroRecvProbe`] armed through the standard `WinDriver::arm_zero_recv`
//! primitive with a refcounted [`WakePage`] raw waker tied to its [`SlabKey`].
//! When IOCP harvests a zero-byte `WSARecv`, the waker enqueues the slot key into
//! [`WinIdleSet`]'s ready queue and wakes any active waiter without touching
//! normal `hio_win` hot paths.

use std::{
  array::from_fn,
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::poll_fn,
  ptr,
  rc::{Rc, Weak},
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use hio_slab::{PAGE_SLOT_CNT, PagedGenSlab, SlabKey};
use hio_trait::{IoError, IoResult};
use hio_win::{WinDriver, WinSock, ZeroRecvProbe};

use crate::{IdleEvent, IdleParkResult, IdlePollDriver};

/// Maximum synchronous re-arm attempts on spurious `WSAEWOULDBLOCK` peeks.
const MAX_SPURIOUS_REARM: usize = 8;

/// Static waker vtable dispatching IOCP slot completions into a [`WinIdleInner`].
static WAKE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(waker_clone, waker_wake, waker_wake_by_ref, waker_drop);

/// One slot in a 64-entry wake page bound to a single parked socket key.
struct WakeSlot {
  /// Raw pointer back to the owning `WakePage` allocation.
  page: Cell<*const WakePage>,
  /// Encoded non-zero `SlabKey` of the parked socket, or `0` once disarmed/closed.
  key: Cell<u64>,
}

impl WakeSlot {
  /// Creates an empty wake slot before its enclosing `Rc<WakePage>` is pinned.
  #[inline]
  fn new() -> Self {
    Self {
      page: Cell::new(ptr::null()),
      key: Cell::new(0),
    }
  }
}

/// Page of 64 single-core waker slots sharing one weak reference to [`WinIdleInner`].
struct WakePage {
  /// Fixed array of 64 inline wake slots indexed by `SlabKey::index() % PAGE_SLOT_CNT`.
  slots: [WakeSlot; PAGE_SLOT_CNT],
  /// Owning idle set state, cleared once the set drops.
  owner: Weak<RefCell<WinIdleInner>>,
}

impl WakePage {
  /// Builds an unpinned page bound to `owner`.
  fn new(owner: Weak<RefCell<WinIdleInner>>) -> Self {
    Self {
      slots: from_fn(|_| WakeSlot::new()),
      owner,
    }
  }
}

/// Clones a raw waker handle by retaining the enclosing `WakePage` `Rc`.
unsafe fn waker_clone(ptr: *const ()) -> RawWaker {
  // SAFETY: `ptr` points at a `WakeSlot` whose `WakePage` strong count is >= 1.
  let page = unsafe { (*ptr.cast::<WakeSlot>()).page.get() };
  // SAFETY: `page` was produced from `Rc::into_raw`/`Rc::as_ptr` and remains live.
  unsafe { Rc::increment_strong_count(page) };
  RawWaker::new(ptr, &WAKE_VTABLE)
}

/// Consumes a raw waker, waking the parked slot and dropping its `WakePage` ref.
unsafe fn waker_wake(ptr: *const ()) {
  // SAFETY: forwarding the same valid `WakeSlot` pointer before dropping its ref.
  unsafe {
    waker_wake_by_ref(ptr);
    waker_drop(ptr);
  }
}

/// Marks the slot queued in `WinIdleInner` and wakes any waiting `idle_wait` future.
unsafe fn waker_wake_by_ref(ptr: *const ()) {
  // SAFETY: `ptr` points at a live `WakeSlot` inside an initialized `WakePage`.
  let slot = unsafe { &*ptr.cast::<WakeSlot>() };
  let raw_key = slot.key.get();
  if raw_key == 0 {
    return;
  }
  // SAFETY: `slot.page` points at the enclosing `WakePage`.
  let page = unsafe { &*slot.page.get() };
  let Some(inner_rc) = page.owner.upgrade() else {
    return;
  };
  let waiter = {
    let Ok(mut inner) = inner_rc.try_borrow_mut() else {
      return;
    };
    let key = SlabKey::from_u64(raw_key);
    if let Some(entry) = inner.slab.get_mut(key)
      && !entry.queued
    {
      entry.queued = true;
      inner.ready_queue.push_back(key);
    }
    inner.waiter.take()
  };
  if let Some(waker) = waiter {
    waker.wake();
  }
}

/// Releases one retained `Rc<WakePage>` reference held by a `Waker`.
unsafe fn waker_drop(ptr: *const ()) {
  // SAFETY: `ptr` points at a `WakeSlot` matching the increment in `make_waker` / `waker_clone`.
  let page = unsafe { (*ptr.cast::<WakeSlot>()).page.get() };
  // SAFETY: balances one `Rc::increment_strong_count(page)`.
  unsafe { Rc::decrement_strong_count(page) };
}

/// Builds a `Waker` backed by `slot` with zero per-socket heap allocation.
fn make_waker(slot: *const WakeSlot) -> Waker {
  // SAFETY: `slot` belongs to an allocated `WakePage` held by `WinIdleInner`.
  let page = unsafe { (*slot).page.get() };
  // SAFETY: matched by `waker_drop` when the returned `Waker` is dropped.
  unsafe { Rc::increment_strong_count(page) };
  // SAFETY: `WAKE_VTABLE` upholds all `RawWaker` clone/wake/drop invariants.
  unsafe { Waker::from_raw(RawWaker::new(slot.cast(), &WAKE_VTABLE)) }
}

/// One parked Windows TCP socket alongside its zero-byte `WSARecv` probe.
struct ParkedWin {
  /// Pending zero-byte probe.
  ///
  /// Declared BEFORE `sock` so dropping a parked entry orphans and cancels its
  /// overlapped IOCP slot while the Winsock handle is still open.
  probe: Option<ZeroRecvProbe>,
  /// Socket kept alive across the batch wait.
  sock: WinSock,
  /// Caller token reported when the probe finishes.
  token: u64,
  /// Whether `key` is already queued in `WinIdleInner::ready_queue`.
  queued: bool,
  /// Pre-classified `hup` state when an inline probe already completed.
  ready_hup: Option<bool>,
}

/// Shared single-core state referenced by [`WakePage`] raw wakers.
struct WinIdleInner {
  /// Parked sockets indexed by generation-guarded slot keys.
  ///
  /// Declared first so parked probes and sockets drop before wake pages.
  slab: PagedGenSlab<ParkedWin>,
  /// Pages of 64 wake slots matching `slab` slot indices.
  wake_page_li: Vec<Rc<WakePage>>,
  /// FIFO queue of slot keys ready to resolve or re-poll.
  ready_queue: VecDeque<SlabKey>,
  /// Active `idle_wait` task waker parked while `ready_queue` was empty.
  waiter: Option<Waker>,
}

impl WinIdleInner {
  /// Resolves or allocates the [`WakeSlot`] backing `key` and binds its tag.
  fn bind_wake_slot(&mut self, owner: &Weak<RefCell<Self>>, key: SlabKey) -> *const WakeSlot {
    let idx = key.index() as usize;
    let page_idx = idx / PAGE_SLOT_CNT;
    let local_idx = idx % PAGE_SLOT_CNT;
    while self.wake_page_li.len() <= page_idx {
      let page = Rc::new(WakePage::new(Weak::clone(owner)));
      let page_ptr = Rc::as_ptr(&page);
      for slot in &page.slots {
        slot.page.set(page_ptr);
      }
      self.wake_page_li.push(page);
    }
    let slot = &self.wake_page_li[page_idx].slots[local_idx];
    slot.key.set(key.to_u64());
    ptr::from_ref(slot)
  }

  /// Clears the wake key of `key` so late completions become no-ops.
  fn clear_wake_slot(&self, key: SlabKey) {
    let idx = key.index() as usize;
    if let Some(page) = self.wake_page_li.get(idx / PAGE_SLOT_CNT) {
      let slot = &page.slots[idx % PAGE_SLOT_CNT];
      if slot.key.get() == key.to_u64() {
        slot.key.set(0);
      }
    }
  }
}

/// Batch watch set of parked Windows TCP connections.
pub struct WinIdleSet {
  /// Single-core batch state shared with [`WakePage`] callbacks.
  inner: Rc<RefCell<WinIdleInner>>,
}

/// Handle naming one Windows connection parked in [`WinIdleSet`].
pub struct WinIdleSock {
  /// Generation-guarded slot key inside `WinIdleSet`.
  key: SlabKey,
}

/// Polls `probe` and resolves inline readiness or spurious wakes up to `MAX_SPURIOUS_REARM`.
enum ProbeStep {
  /// Still awaiting IOCP completion; `slot_waker` is installed.
  Pending(ZeroRecvProbe),
  /// Ready for delivery with the given hangup classification.
  Ready(bool),
}

/// Advances a freshly armed or woken probe into either `Pending` or `Ready(hup)`.
fn drive_probe(
  driver: &WinDriver,
  sock: &WinSock,
  mut probe: ZeroRecvProbe,
  waker: &Waker,
) -> ProbeStep {
  let mut cx = Context::from_waker(waker);
  for _ in 0..MAX_SPURIOUS_REARM {
    match probe.poll(&mut cx) {
      Poll::Pending => return ProbeStep::Pending(probe),
      Poll::Ready(Err(_)) => return ProbeStep::Ready(true),
      Poll::Ready(Ok(())) => {
        if let Some(hup) = ZeroRecvProbe::peek_hup(sock) {
          return ProbeStep::Ready(hup);
        }
        probe = match driver.arm_zero_recv(sock) {
          Ok(next) => next,
          Err(_) => return ProbeStep::Ready(true),
        };
      }
    }
  }
  ProbeStep::Ready(false)
}

impl IdlePollDriver for WinDriver {
  type IdleSet = WinIdleSet;
  type IdleSock = WinIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(WinIdleSet {
      inner: Rc::new(RefCell::new(WinIdleInner {
        slab: PagedGenSlab::new(),
        wake_page_li: Vec::new(),
        ready_queue: VecDeque::new(),
        waiter: None,
      })),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    let mut probe = match self.arm_zero_recv(&sock) {
      Ok(probe) => probe,
      Err(err) => return Err((sock, err)),
    };
    let owner = Rc::downgrade(&set.inner);
    let (key, slot_ptr) = {
      let mut inner = set.inner.borrow_mut();
      let key = inner.slab.insert(ParkedWin {
        probe: None,
        sock,
        token,
        queued: false,
        ready_hup: None,
      });
      let slot_ptr = inner.bind_wake_slot(&owner, key);
      (key, slot_ptr)
    };
    let waker = make_waker(slot_ptr);
    let mut cx = Context::from_waker(&waker);
    let waiter = match probe.poll(&mut cx) {
      Poll::Pending => {
        let mut inner = set.inner.borrow_mut();
        if let Some(entry) = inner.slab.get_mut(key) {
          entry.probe = Some(probe);
        }
        None
      }
      Poll::Ready(res) => {
        let mut inner = set.inner.borrow_mut();
        let WinIdleInner {
          slab,
          ready_queue,
          waiter,
          ..
        } = &mut *inner;
        if let Some(entry) = slab.get_mut(key) {
          let hup_opt = match res {
            Err(_) => Some(true),
            Ok(()) => match ZeroRecvProbe::peek_hup(&entry.sock) {
              Some(hup) => Some(hup),
              None => match self.arm_zero_recv(&entry.sock) {
                Ok(next) => match drive_probe(self, &entry.sock, next, &waker) {
                  ProbeStep::Pending(pending) => {
                    entry.probe = Some(pending);
                    None
                  }
                  ProbeStep::Ready(hup) => Some(hup),
                },
                Err(_) => Some(true),
              },
            },
          };
          if let Some(hup) = hup_opt {
            entry.ready_hup = Some(hup);
            if !entry.queued {
              entry.queued = true;
              ready_queue.push_back(key);
            }
            waiter.take()
          } else {
            None
          }
        } else {
          None
        }
      }
    };
    if let Some(waiter) = waiter {
      waiter.wake();
    }
    Ok(WinIdleSock { key })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let mut inner = set.inner.borrow_mut();
    inner.clear_wake_slot(idle.key);
    let Some(parked) = inner.slab.remove(idle.key) else {
      return Err(IoError::closed());
    };
    // Dropping `probe` first cancels its zero-byte `WSARecv` before handing back `sock`.
    drop(parked.probe);
    Ok(parked.sock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    let mut inner = set.inner.borrow_mut();
    inner.clear_wake_slot(idle.key);
    let _ = inner.slab.remove(idle.key);
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      let mut inner = set.inner.borrow_mut();
      let WinIdleInner {
        slab,
        wake_page_li,
        ready_queue,
        waiter,
      } = &mut *inner;
      let mut cnt = 0usize;
      while cnt < out.len() {
        let Some(key) = ready_queue.pop_front() else {
          break;
        };
        let Some(entry) = slab.get_mut(key) else {
          continue;
        };
        entry.queued = false;
        let ready = if let Some(hup) = entry.ready_hup.take() {
          Some(hup)
        } else if let Some(probe) = entry.probe.take() {
          let idx = key.index() as usize;
          let slot_ptr =
            ptr::from_ref(&wake_page_li[idx / PAGE_SLOT_CNT].slots[idx % PAGE_SLOT_CNT]);
          let waker = make_waker(slot_ptr);
          match drive_probe(self, &entry.sock, probe, &waker) {
            ProbeStep::Pending(pending) => {
              entry.probe = Some(pending);
              None
            }
            ProbeStep::Ready(hup) => Some(hup),
          }
        } else {
          None
        };
        if let Some(hup) = ready {
          out[cnt] = IdleEvent {
            token: entry.token,
            hup,
          };
          cnt += 1;
        }
      }
      if cnt > 0 {
        Poll::Ready(Ok(cnt))
      } else {
        *waiter = Some(cx.waker().clone());
        Poll::Pending
      }
    })
    .await
  }
}
