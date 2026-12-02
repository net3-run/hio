#![cfg(all(target_os = "windows", feature = "net"))]

//! Batch watch of idle connections on the Windows completion loop.
//!
//! Each parked socket keeps one zero-byte overlapped `WSARecv` probe armed on
//! the shared completion port. The harvest loop routes completed idle slots in
//! O(1) directly into this set's ready queue and wakes the single parked waiter,
//! so `idle_wait` never re-polls parked sockets in O(N) and handles arbitrarily
//! many connections in one set.

use std::{
  cell::RefCell,
  collections::VecDeque,
  future::poll_fn,
  mem::size_of,
  ptr,
  rc::{Rc, Weak},
  task::{Poll, Waker},
  vec::Vec,
};

use hio_slab::{DeferQueue, PAGE_SLOT_CNT, PagedGenSlab, SlabKey, SlotKey};
use hio_trait::{
  IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, text::TXT_FOREIGN_SOCK,
};
use windows_sys::Win32::{
  Foundation::HANDLE,
  Networking::WinSock::{
    FIONREAD, SOCKET, WSABUF, WSAECONNABORTED, WSAECONNRESET, WSAENETRESET, WSAESHUTDOWN, WSARecv,
    ioctlsocket,
  },
  System::IO::CancelIoEx,
};

use crate::{
  iocp::{CancelTarget, DriverInner, OvState, WinDriver, orphan_slot},
  net::{KIND_IDLE_RECV, WinSock, recv_flag_ptr, sock_target, submit_sock_state, wsa_last_error},
};

/// Message reported when a parked handle cannot be resolved again.
const TXT_NO_PARKED: &str = "the socket is not parked in this idle set";

/// Reclaim cadence for partially drained idle sets.
const RECLAIM_REMOVAL_MASK: usize = 63;

/// Registration entry stored in `DriverInner::idle_map` for a pending probe.
pub(crate) struct IdleSlotEntry {
  /// Idle set that owns the parked socket.
  set: Weak<RefCell<WinIdleInner>>,
  /// Key of the parked socket inside `WinIdleInner::sock_slab`.
  sock_key: SlabKey,
  /// Caller token reported when the probe completes.
  token: u64,
  /// Kernel socket handle cancelled on driver teardown.
  handle: HANDLE,
}

/// One probe whose idle set was dropped while its loop was borrowed.
struct DeferAbandon {
  /// Slot the cancelled probe owns until its completion arrives.
  key: SlotKey,
  /// Socket handle kept alive until the cancellation is issued.
  sock: WinSock,
}

thread_local! {
  /// Probes whose idle set was dropped while their loop held the cell, per loop.
  static DEFER_ABANDON: DeferQueue<Weak<RefCell<DriverInner>>, DeferAbandon> =
    const { DeferQueue::new() };
}

/// Abandons one probe immediately, or queues it for the next loop turn.
///
/// The queue keeps the socket alive so the kernel still owns a valid handle
/// when `CancelIoEx` runs; a re-entrant borrow never panics here.
fn abandon_probe(owner: &Rc<RefCell<DriverInner>>, key: SlotKey, sock: WinSock) {
  let Ok(mut inner) = owner.try_borrow_mut() else {
    DEFER_ABANDON.with(|queue| {
      queue.push(Rc::downgrade(owner), DeferAbandon { key, sock });
    });
    return;
  };
  let _ = inner.idle_map.remove(&key);
  let ov_ptr = orphan_slot(&mut inner, key, ());
  drop(inner);
  if let Some(ov_ptr) = ov_ptr {
    // SAFETY: `sock` is a live Winsock handle owned by this value and the slot
    // still owns its inline overlay until the cancellation is reported.
    unsafe { CancelIoEx(sock.raw_handle(), ov_ptr) };
  }
  // The handle drops after the cancellation was issued, so the kernel never
  // writes through a closed handle.
  drop(sock);
}

/// Cancels every active idle probe when `WinDriver` tears down before its sets.
pub(crate) fn cancel_all_idle(owner: &Rc<RefCell<DriverInner>>) {
  let mut inner = owner.borrow_mut();
  if inner.idle_map.is_empty() {
    return;
  }
  let entry_li: Vec<(SlotKey, HANDLE)> = inner
    .idle_map
    .drain()
    .map(|(key, entry)| (key, entry.handle))
    .collect();
  let mut cancel_li = Vec::with_capacity(entry_li.len());
  for (key, handle) in entry_li {
    if let Some(ov_ptr) = orphan_slot(&mut inner, key, ()) {
      cancel_li.push((handle, ov_ptr));
    }
  }
  drop(inner);
  for (handle, ov_ptr) in cancel_li {
    // SAFETY: `handle` belongs to a parked socket in a still-live `WinIdleSet`,
    // and `ov_ptr` stays valid in the orphaned slot until cancellation settles.
    unsafe { CancelIoEx(handle, ov_ptr) };
  }
}

/// Settles the probes dropped while `driver` held the cell.
///
/// Only entries naming this loop are taken, so a later turn of another loop
/// keeps its own deferrals.
pub(crate) fn drain_defer_abandon(driver: &WinDriver) {
  let owner = driver.inner();
  let me = Rc::downgrade(owner);
  // `try_with` reports a slot the thread teardown already destroyed instead of
  // panicking, which matters because a drain can run from a destructor.
  let Ok(deferred_li) = DEFER_ABANDON.try_with(|queue| queue.take_all()) else {
    return;
  };
  if deferred_li.is_empty() {
    return;
  }
  let mut put_back = Vec::new();
  for (entry_owner, entry) in deferred_li {
    // This loop's entries are taken first, because during its own drop the
    // strong count is already zero while the port is still open.
    if entry_owner.ptr_eq(&me) {
      abandon_probe(owner, entry.key, entry.sock);
      continue;
    }
    if entry_owner.strong_count() > 0 {
      put_back.push((entry_owner, entry));
    }
    // A loop that is gone can never harvest the cancellation, so its socket is
    // closed here and the slot is left to the process teardown.
  }
  if !put_back.is_empty() {
    DEFER_ABANDON.with(|queue| {
      for (entry_owner, entry) in put_back {
        queue.push(entry_owner, entry);
      }
    });
  }
}

/// One parked handle, its token and its pending completion slot.
struct ParkedSock {
  /// Handle owned by the set until it is unparked or closed.
  sock: WinSock,
  /// Caller token reported with the readiness event.
  token: u64,
  /// Pending `KIND_IDLE_RECV` slot while armed on the completion port.
  armed_slot: Option<SlotKey>,
}

/// Shared inner state updated by IOCP harvest completions and `idle_wait`.
pub(crate) struct WinIdleInner {
  /// Generation-guarded table of currently parked handles.
  sock_slab: PagedGenSlab<ParkedSock>,
  /// Ready events produced by completed probes, paired with their socket keys.
  ready_li: VecDeque<(SlabKey, IdleEvent)>,
  /// Task currently waiting inside `idle_wait`.
  waiter: Option<Waker>,
  /// Removal counter used to periodically reclaim empty pages.
  remove_cnt: usize,
}

impl WinIdleInner {
  /// Creates an empty idle state.
  fn new() -> Self {
    Self {
      sock_slab: PagedGenSlab::new(),
      ready_li: VecDeque::new(),
      waiter: None,
      remove_cnt: 0,
    }
  }

  /// Appends a ready event and takes any parked waiter to wake outside borrows.
  fn push_ready(&mut self, sock_key: SlabKey, event: IdleEvent) -> Option<Waker> {
    self.ready_li.push_back((sock_key, event));
    self.waiter.take()
  }

  /// Removes a parked socket and reclaims empty pages when appropriate.
  fn remove_parked(&mut self, key: SlabKey) -> Option<ParkedSock> {
    let parked = self.sock_slab.remove(key)?;
    self.remove_cnt = self.remove_cnt.wrapping_add(1);
    if self.sock_slab.is_empty() {
      self.ready_li.clear();
      self.sock_slab.reclaim_idle();
    } else if (self.remove_cnt & RECLAIM_REMOVAL_MASK) == 0
      && self.sock_slab.page_cnt() > 1
      && self.sock_slab.len().saturating_mul(2) <= self.sock_slab.capacity()
    {
      self.sock_slab.reclaim_idle();
    }
    if self.ready_li.is_empty() && self.ready_li.capacity() > PAGE_SLOT_CNT {
      self.ready_li.shrink_to_fit();
    }
    Some(parked)
  }
}

/// Handle naming one parked connection.
///
/// The socket stays in the set's paged table, so only its 8-byte key leaves.
pub struct WinIdleSock {
  /// Generation-guarded key inside [`WinIdleInner::sock_slab`].
  key: SlabKey,
}

const _: () = assert!(size_of::<WinIdleSock>() <= 8);

/// Batch watch state of one loop.
pub struct WinIdleSet {
  /// Loop that owns every parked probe.
  owner: Weak<RefCell<DriverInner>>,
  /// Shared table and ready queue updated by IOCP completions.
  inner: Rc<RefCell<WinIdleInner>>,
}

impl Drop for WinIdleSet {
  fn drop(&mut self) {
    let Some(owner) = self.owner.upgrade() else {
      return;
    };
    let mut idle_inner = self.inner.borrow_mut();
    idle_inner.waiter = None;
    idle_inner.ready_li.clear();
    if idle_inner.sock_slab.is_empty() {
      return;
    }
    // Cancel every pending probe while its socket is still live so no handle
    // closes under an active kernel overlay.
    match owner.try_borrow_mut() {
      Ok(mut drv_inner) => {
        let mut cancel_li = Vec::new();
        for (_, parked) in idle_inner.sock_slab.iter_mut() {
          if let Some(slot_key) = parked.armed_slot.take() {
            let _ = drv_inner.idle_map.remove(&slot_key);
            if let Some(ov_ptr) = orphan_slot(&mut drv_inner, slot_key, ()) {
              cancel_li.push((parked.sock.raw_handle(), ov_ptr));
            }
          }
        }
        drop(drv_inner);
        for (handle, ov_ptr) in cancel_li {
          // SAFETY: `handle` is still owned by `idle_inner.sock_slab` until
          // `idle_inner` drops below, and `ov_ptr` is orphaned.
          unsafe { CancelIoEx(handle, ov_ptr) };
        }
      }
      Err(_) => {
        // Re-entrant drop while the driver cell is borrowed: move each armed
        // socket to `DEFER_ABANDON` so `CancelIoEx` runs before its socket drops.
        let key_li: Vec<SlabKey> = idle_inner.sock_slab.iter().map(|(key, _)| key).collect();
        for key in key_li {
          if let Some(parked) = idle_inner.sock_slab.remove(key)
            && let Some(slot_key) = parked.armed_slot
          {
            DEFER_ABANDON.with(|queue| {
              queue.push(
                Rc::downgrade(&owner),
                DeferAbandon {
                  key: slot_key,
                  sock: parked.sock,
                },
              );
            });
          }
        }
      }
    }
  }
}

/// Applies one completed `KIND_IDLE_RECV` slot to its idle set.
pub(crate) fn on_idle_complete(
  entry: IdleSlotEntry,
  slot_key: SlotKey,
  err_code: i32,
  waker_li: &mut Vec<Waker>,
) {
  let Some(set_rc) = entry.set.upgrade() else {
    return;
  };
  let mut inner = set_rc.borrow_mut();
  let Some(parked) = inner.sock_slab.get_mut(entry.sock_key) else {
    return;
  };
  if parked.armed_slot != Some(slot_key) {
    return;
  }
  parked.armed_slot = None;
  let hup = if err_code != 0 {
    true
  } else {
    queued_byte_cnt_raw(parked.sock.raw_socket()) == 0
  };
  if let Some(waker) = inner.push_ready(
    entry.sock_key,
    IdleEvent {
      token: entry.token,
      hup,
    },
  ) {
    waker_li.push(waker);
  }
}

/// Readable byte count `raw` currently holds in its socket receive buffer.
fn queued_byte_cnt_raw(raw: SOCKET) -> usize {
  let mut avail = 0u32;
  // SAFETY: `avail` is one writable `u32` and `raw` is a live socket.
  let res = unsafe { ioctlsocket(raw, FIONREAD, &raw mut avail) };
  if res == 0 { avail as usize } else { 0 }
}

/// Whether a synchronous `WSARecv` failure reports a peer disconnect rather than
/// an invalid or unconnected handle.
fn is_disconnect_err(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code)
      if code == WSAECONNRESET
        || code == WSAECONNABORTED
        || code == WSAENETRESET
        || code == WSAESHUTDOWN
  )
}

impl WinDriver {
  /// Disarms a pending probe before its handle leaves the set.
  fn disarm_probe(&self, parked: &mut ParkedSock) {
    if let Some(slot_key) = parked.armed_slot.take() {
      let _ = self.inner().borrow_mut().idle_map.remove(&slot_key);
      self.abandon_slot(
        slot_key,
        CancelTarget::Overlapped(parked.sock.raw_handle()),
        (),
      );
    }
  }
}

impl WinIdleSet {
  /// Parks `sock` as immediately ready and wakes any waiting `idle_wait`.
  fn park_ready(&self, sock: WinSock, token: u64, hup: bool) -> WinIdleSock {
    let (sock_key, waker) = {
      let mut inner = self.inner.borrow_mut();
      let sock_key = inner.sock_slab.insert(ParkedSock {
        sock,
        token,
        armed_slot: None,
      });
      let waker = inner.push_ready(sock_key, IdleEvent { token, hup });
      (sock_key, waker)
    };
    if let Some(waker) = waker {
      waker.wake();
    }
    WinIdleSock { key: sock_key }
  }
}

impl IdlePollDriver for WinDriver {
  type IdleSet = WinIdleSet;
  type IdleSock = WinIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(WinIdleSet {
      owner: Rc::downgrade(self.inner()),
      inner: Rc::new(RefCell::new(WinIdleInner::new())),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    if !set.owner.ptr_eq(&Rc::downgrade(self.inner())) {
      return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
    }
    let raw = match sock_target(self, &sock) {
      Ok(raw) => raw,
      Err(err) => return Err((sock, err)),
    };
    let (slot_key, ov) = self.alloc_slot(KIND_IDLE_RECV, 0);
    let wsabuf = WSABUF {
      len: 0,
      buf: ptr::null_mut(),
    };
    let mut got = 0u32;
    // SAFETY: `raw` is a live Winsock handle validated above, `wsabuf` has
    // length zero so the null pointer is never dereferenced, `ov` is the inline
    // overlay of the slot just allocated, and the flags land in that slot.
    let res = unsafe {
      WSARecv(
        raw,
        &raw const wsabuf,
        1,
        &raw mut got,
        recv_flag_ptr(ov),
        ov,
        None,
      )
    };
    let outcome = if res == 0 {
      Ok(got as usize)
    } else {
      Err(wsa_last_error())
    };
    match submit_sock_state(self, slot_key, outcome, sock.skip_iocp_on_success()) {
      OvState::Pending(slot_key) => {
        let handle = sock.raw_handle();
        let sock_key = set.inner.borrow_mut().sock_slab.insert(ParkedSock {
          sock,
          token,
          armed_slot: Some(slot_key),
        });
        self.inner().borrow_mut().idle_map.insert(
          slot_key,
          IdleSlotEntry {
            set: Rc::downgrade(&set.inner),
            sock_key,
            token,
            handle,
          },
        );
        Ok(WinIdleSock { key: sock_key })
      }
      OvState::Ready(Ok(_)) => {
        let hup = queued_byte_cnt_raw(raw) == 0;
        Ok(set.park_ready(sock, token, hup))
      }
      OvState::Ready(Err(err)) => {
        if is_disconnect_err(&err) {
          Ok(set.park_ready(sock, token, true))
        } else {
          Err((sock, err))
        }
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    if !set.owner.ptr_eq(&Rc::downgrade(self.inner())) {
      return Err(IoError::invalid_input(TXT_FOREIGN_SOCK));
    }
    let mut parked = set
      .inner
      .borrow_mut()
      .remove_parked(idle.key)
      .ok_or_else(|| IoError::invalid_input(TXT_NO_PARKED))?;
    self.disarm_probe(&mut parked);
    Ok(parked.sock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    if !set.owner.ptr_eq(&Rc::downgrade(self.inner())) {
      return;
    }
    let Some(mut parked) = set.inner.borrow_mut().remove_parked(idle.key) else {
      return;
    };
    self.disarm_probe(&mut parked);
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
      let mut cnt = 0usize;
      while cnt < out.len() {
        let Some((sock_key, ev)) = inner.ready_li.pop_front() else {
          break;
        };
        if inner.sock_slab.get(sock_key).is_none() {
          continue;
        }
        out[cnt] = ev;
        cnt += 1;
      }
      if cnt > 0 {
        return Poll::Ready(Ok(cnt));
      }
      let next = cx.waker();
      if !inner
        .waiter
        .as_ref()
        .is_some_and(|held| held.will_wake(next))
      {
        inner.waiter = Some(next.clone());
      }
      Poll::Pending
    })
    .await
  }
}
