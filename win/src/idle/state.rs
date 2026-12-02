//! Shared state table, ready queue and completion routing for Windows idle watches.

use std::{cell::RefCell, collections::VecDeque, rc::Weak, task::Waker, vec::Vec};

use hio_slab::{PAGE_SLOT_CNT, PagedGenSlab, SlabKey, SlotKey};
use hio_trait::{IdleEvent, IoError};
use windows_sys::Win32::{
  Foundation::HANDLE,
  Networking::WinSock::{
    FIONREAD, SOCKET, WSAECONNABORTED, WSAECONNRESET, WSAENETRESET, WSAESHUTDOWN, ioctlsocket,
  },
};

use crate::net::WinSock;

/// Reclaim cadence for partially drained idle sets.
const RECLAIM_REMOVAL_MASK: usize = 63;

/// Registration entry stored in `DriverInner::idle_map` for a pending probe.
pub(crate) struct IdleSlotEntry {
  /// Idle set that owns the parked socket.
  pub(super) set: Weak<RefCell<WinIdleInner>>,
  /// Key of the parked socket inside `WinIdleInner::sock_slab`.
  pub(super) sock_key: SlabKey,
  /// Caller token reported when the probe completes.
  pub(super) token: u64,
  /// Kernel socket handle cancelled on driver teardown.
  pub(super) handle: HANDLE,
}

/// One parked handle and its pending completion slot.
pub(super) struct ParkedSock {
  /// Handle owned by the set until it is unparked or closed.
  pub(super) sock: WinSock,
  /// Pending `KIND_IDLE_RECV` slot while armed on the completion port.
  pub(super) armed_slot: Option<SlotKey>,
}

/// Shared inner state updated by IOCP harvest completions and `idle_wait`.
pub(crate) struct WinIdleInner {
  /// Generation-guarded table of currently parked handles.
  pub(super) sock_slab: PagedGenSlab<ParkedSock>,
  /// Ready events produced by completed probes, paired with their socket keys.
  pub(super) ready_li: VecDeque<(SlabKey, IdleEvent)>,
  /// Task currently waiting inside `idle_wait`.
  pub(super) waiter: Option<Waker>,
  /// Removal counter used to periodically reclaim empty pages.
  remove_cnt: usize,
}

impl WinIdleInner {
  /// Creates an empty idle state.
  pub(super) fn new() -> Self {
    Self {
      sock_slab: PagedGenSlab::new(),
      ready_li: VecDeque::new(),
      waiter: None,
      remove_cnt: 0,
    }
  }

  /// Appends a ready event and takes any parked waiter to wake outside borrows.
  pub(super) fn push_ready(&mut self, sock_key: SlabKey, event: IdleEvent) -> Option<Waker> {
    self.ready_li.push_back((sock_key, event));
    self.waiter.take()
  }

  /// Removes a parked socket and reclaims empty pages when appropriate.
  pub(super) fn remove_parked(&mut self, key: SlabKey) -> Option<ParkedSock> {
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
pub(super) fn queued_byte_cnt_raw(raw: SOCKET) -> usize {
  let mut avail = 0u32;
  // SAFETY: `avail` is one writable `u32` and `raw` is a live socket.
  let res = unsafe { ioctlsocket(raw, FIONREAD, &raw mut avail) };
  if res == 0 { avail as usize } else { 0 }
}

/// Whether a synchronous `WSARecv` failure reports a peer disconnect rather than
/// an invalid or unconnected handle.
pub(super) fn is_disconnect_err(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code)
      if code == WSAECONNRESET
        || code == WSAECONNABORTED
        || code == WSAENETRESET
        || code == WSAESHUTDOWN
  )
}
