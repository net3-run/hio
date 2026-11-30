#![cfg(target_os = "windows")]

//! Private completion port, batch harvest and inline-overlapped slot loop.
//!
//! One loop owns one completion port created with `Concurrency = 1`. Every
//! operation reserves a 64 B slot of the paged slab and overlays its first
//! 32 B with the `OVERLAPPED` the kernel fills, so the address the kernel hands
//! back *is* the slot address. A completion resolves that address through the
//! page-address cache of the slab, which turns a foreign or stale address into
//! a clean rejection instead of a dereference. A turn harvests up to
//! [`HARVEST_CAP`] completions in one `GetQueuedCompletionStatusEx` call, which
//! turns a burst of finished operations into a single kernel round trip.
//!
//! The loop is reference counted because it must stay on its core thread;
//! only clones of [`WinWake`] cross a thread boundary.

use std::{
  any::Any,
  cell::RefCell,
  io,
  mem::{self, MaybeUninit, align_of, size_of, take},
  os::windows::io::{FromRawHandle, OwnedHandle},
  pin::Pin,
  ptr::{self, NonNull},
  rc::{Rc, Weak},
  slice::from_raw_parts,
  sync::atomic::{AtomicU64, Ordering},
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_slab::{
  CompleteAction, InFlightSlot, Page, PagedSlab, SLOT_PER_PAGE, SlotKey, WeakHookList,
};
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
use hio_trait::BufResult;
use hio_trait::{
  AuxDrain, Cap, DriverCfg, IoDriver, IoError, IoResult, Platform, PollMode, ReactorKind,
  ReclaimHook, SignalSet, Topology,
};
use ihash::{HashMap, HashMapExt};
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
use windows_sys::Win32::Foundation::ERROR_IO_PENDING;
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
use windows_sys::Win32::System::IO::CancelIoEx;
use windows_sys::Win32::{
  Foundation::{
    ERROR_CANCELLED, ERROR_GEN_FAILURE, ERROR_INVALID_HANDLE, ERROR_MR_MID_NOT_FOUND,
    ERROR_OPERATION_ABORTED, HANDLE, INVALID_HANDLE_VALUE, NTSTATUS, RtlNtStatusToDosError,
    WAIT_TIMEOUT,
  },
  System::{
    IO::{
      CreateIoCompletionPort, GetQueuedCompletionStatusEx, OVERLAPPED, OVERLAPPED_ENTRY,
      PostQueuedCompletionStatus,
    },
    Threading::INFINITE,
  },
};

#[cfg(feature = "fs")]
use crate::fs::FsOffload;
#[cfg(feature = "fs")]
use crate::ioring::{IORING_CANCEL_USER_DATA, IoRingBridge, hresult_to_win32, queue_limit};
#[cfg(feature = "fs")]
use crate::key::IORING_KEY;
#[cfg(feature = "watch")]
use crate::key::{MOUNT_NOTIFY_KEY, WAIT_PACKET_KEY};
#[cfg(feature = "watch")]
use crate::mount::MountState;
#[cfg(feature = "net")]
use crate::net::WsaExtCache;
#[cfg(feature = "signal")]
use crate::signal::{SignalState, WIN_SUPPORTED};
#[cfg(feature = "watch")]
use crate::watch::{WaitPacketTable, drain_defer_wait};
use crate::{
  key::{SLOT_COMPLETION_KEY, WAKE_KEY},
  topo::{WinTopo, low_power, mono_now_ns, set_eco_qos, set_normal_priority},
  wake::WinWake,
};

/// Completions one harvest call asks the kernel for.
///
/// A full batch costs one system call, and the next call picks up whatever did
/// not fit, so the loop never allocates a completion buffer on the heap.
pub(crate) const HARVEST_CAP: usize = 256;

/// Bytes the slot context offers to a kernel overlay.
const OVERLAY_SIZE: usize = 32;

/// Alignment the slot context guarantees to a kernel overlay.
const OVERLAY_ALIGN: usize = 8;

/// Bytes in one in-flight slot.
const SLOT_SIZE: usize = 64;

/// Alignment of every in-flight slot.
const SLOT_ALIGN: usize = 64;

/// Bytes in one slab page holding the in-flight slots.
const PAGE_SIZE: usize = 4096;

/// A page base maps a completion address back to its slot, so the page geometry
/// of the slab and the mask used here must be the same.
const _: () = assert!(PAGE_SIZE == SLOT_PER_PAGE * SLOT_SIZE);
// The mask below only separates pages when every page is page aligned.
const _: () = assert!(align_of::<Page>() == PAGE_SIZE);

/// Operation kind of the no-op probe submitted by [`WinDriver::nop`].
const NOP_KIND: u8 = 0;

/// Auxiliary buffers a loop keeps between turns before it releases them.
const IDLE_AUX_CAP: usize = 64;

/// Longest the driver drop waits for cancelled operations to report back.
const ORPHAN_DRAIN_BOUND: Duration = Duration::from_secs(2);

/// Loops whose teardown had to leak kernel-owned state.
///
/// The counter is process-wide because the loop that incremented it is gone by
/// the time a caller reads it.
static TEARDOWN_LEAK_CNT: AtomicU64 = AtomicU64::new(0);

/// Number of loops whose teardown deliberately leaked kernel-owned state.
///
/// The leak happens at most once per loop, only when a bounded drain still finds
/// an operation the kernel refused to cancel: its slot pages and payloads stay
/// mapped for the life of the process instead of being freed under a request that
/// may still write through them. Every normal teardown leaves the counter
/// untouched, so a non-zero value names a kernel that lost a cancellation.
#[inline]
pub fn teardown_leak_cnt() -> u64 {
  TEARDOWN_LEAK_CNT.load(Ordering::Relaxed)
}

/// Reports whether a completion status names a cancelled operation.
///
/// `ERROR_OPERATION_ABORTED` (995) is what `CancelIoEx` reports, and both it
/// and `ERROR_CANCELLED` (1223) are also what the kernel reports for an
/// operation whose handle was closed under it. The only cancellation this
/// backend issues belongs to an abandoned future, whose completion is
/// discarded, so a waiter that observes either status lost its handle and
/// answers with [`IoError::closed`] like the Linux backend answers `EBADF`.
/// std reads 995 as `TimedOut`, which would hide a dead handle behind a
/// timeout, and 1223 as `Uncategorized`.
#[inline]
pub(crate) const fn cancelled_status(code: u32) -> bool {
  matches!(code, ERROR_OPERATION_ABORTED | ERROR_CANCELLED)
}

/// Signal kinds this backend promises, or none when the signal layer is absent.
#[cfg(feature = "signal")]
const SIGNAL_CAP: SignalSet = WIN_SUPPORTED;
#[cfg(not(feature = "signal"))]
const SIGNAL_CAP: SignalSet = SignalSet::EMPTY;

// The kernel writes an `OVERLAPPED` through the slot pointer, so the inline
// context must hold one whole record without overrunning the slot.
const _: () = assert!(
  size_of::<OVERLAPPED>() <= OVERLAY_SIZE,
  "the slot context must hold a whole OVERLAPPED",
);
const _: () = assert!(
  align_of::<OVERLAPPED>() <= OVERLAY_ALIGN,
  "the slot context must align an OVERLAPPED",
);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(
  size_of::<OVERLAPPED>() == OVERLAY_SIZE,
  "a 64-bit OVERLAPPED must fill the slot context exactly",
);
const _: () = assert!(
  size_of::<InFlightSlot>() == SLOT_SIZE,
  "an in-flight slot must stay one cache line",
);
const _: () = assert!(
  align_of::<InFlightSlot>() == SLOT_ALIGN,
  "an in-flight slot must be cache-line aligned",
);

/// Address of the inline `OVERLAPPED` of `slot`.
///
/// `raw_ctx_ptr` is the slot's own projection of the context at offset zero,
/// but its byte-array view carries no alignment. Re-deriving that address
/// through the slot pointer keeps the slot's 64-byte alignment and allocation
/// provenance, so the narrowing cast to `OVERLAPPED` stays sound.
#[inline]
fn overlay_ptr(slot: NonNull<InFlightSlot>) -> *mut OVERLAPPED {
  let ctx_addr = InFlightSlot::raw_ctx_ptr(slot).addr();
  slot.as_ptr().with_addr(ctx_addr).cast::<OVERLAPPED>()
}

/// Windows backend selected by the runtime assembly.
pub struct WinPlatform;

impl Platform for WinPlatform {
  type Topo = WinTopo;
  type Wake = WinWake;
  type Driver = WinDriver;

  fn probe_topo() -> IoResult<WinTopo> {
    WinTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<(Rc<WinDriver>, WinWake)> {
    WinDriver::new(cfg)
  }
}

/// Kernel operation an abandoned slot still has to cancel.
#[derive(Clone, Copy)]
pub(crate) enum CancelTarget {
  /// No kernel operation references the slot.
  None,
  /// A completion-port operation overlays the slot of this handle.
  #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
  Overlapped(HANDLE),
  /// A ring operation of this file handle is pending on the slot.
  #[cfg(feature = "fs")]
  IoRing(HANDLE),
}

/// State of one submitted overlapped operation.
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
pub(crate) enum OvState {
  /// The kernel owns the slot until the port reports the completion.
  Pending(SlotKey),
  /// The operation finished before the future was polled.
  Ready(IoResult<usize>),
}

/// Payload of one overlapped operation.
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
struct OvInner<P: 'static> {
  /// Submission state of this operation.
  state: OvState,
  /// Value the kernel may still reference until the completion arrives.
  payload: P,
}

/// Future of one submitted overlapped operation.
///
/// The payload travels with the future and, when the future is dropped before
/// the completion, with the orphan entry that the loop releases afterwards.
/// That keeps the buffer and every table the kernel was given alive across a
/// cancellation. The cancellation target names the kernel object the pending
/// operation belongs to, so a socket handle cancels through the completion port
/// and a file handle cancels through the ring that carries its operation.
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
pub(crate) struct OverlappedFuture<'a, P: 'static> {
  /// Loop that owns the slot and the port.
  driver: &'a WinDriver,
  /// Kernel operation a drop has to cancel.
  cancel: CancelTarget,
  /// State and payload, or `None` once the outcome was handed back.
  inner: Option<OvInner<P>>,
}

#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
impl<'a, P: 'static> OverlappedFuture<'a, P> {
  /// Wraps one submitted operation.
  #[inline]
  pub(crate) fn new(
    driver: &'a WinDriver,
    cancel: CancelTarget,
    state: OvState,
    payload: P,
  ) -> Self {
    Self {
      driver,
      cancel,
      inner: Some(OvInner { state, payload }),
    }
  }
}

// The future never pins the payload: a payload that is moved out is never used
// again, so the whole future may move even after it was pinned.
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
impl<P: 'static> Unpin for OverlappedFuture<'_, P> {}

#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
impl<P: 'static> Future for OverlappedFuture<'_, P> {
  type Output = BufResult<usize, P>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let pending = match &this.inner {
      None => unreachable!("an overlapped future is not polled after it completed"),
      Some(inner) => match &inner.state {
        OvState::Pending(key) => Some(*key),
        OvState::Ready(_) => None,
      },
    };
    if let Some(key) = pending {
      match this.driver.poll_slot(key, cx) {
        Poll::Ready(res) => {
          let Some(inner) = this.inner.take() else {
            unreachable!("the future held its inner state just above");
          };
          return Poll::Ready((res, inner.payload));
        }
        Poll::Pending => return Poll::Pending,
      }
    }
    let Some(inner) = this.inner.take() else {
      unreachable!("the future held its inner state just above");
    };
    let OvState::Ready(res) = inner.state else {
      unreachable!("a future with no pending slot is ready");
    };
    Poll::Ready((res, inner.payload))
  }
}

#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
impl<P: 'static> Drop for OverlappedFuture<'_, P> {
  fn drop(&mut self) {
    let Some(inner) = self.inner.take() else {
      return;
    };
    let OvState::Pending(key) = inner.state else {
      return;
    };
    // The kernel may still reference the inline overlay and the payload, so
    // both travel to the completion that releases them.
    self.driver.abandon_slot(key, self.cancel, inner.payload);
  }
}

/// Builds the state of one submitted operation from the raw submission result.
///
/// An inline success on a skip-mode handle frees its slot immediately: the
/// kernel will never post a record for it. Every other inline success keeps the
/// slot, because the completion port still receives the record, and a call that
/// failed for a reason other than "pending" frees the slot and reports the raw
/// error; a socket layer translates that error before calling here, which keeps
/// this module independent of Winsock.
#[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
pub(crate) fn submit_ov_state(
  driver: &WinDriver,
  key: SlotKey,
  outcome: IoResult<usize>,
  skip_iocp: bool,
) -> OvState {
  match outcome {
    Ok(byte_cnt) if skip_iocp => {
      driver.free_slot(key);
      OvState::Ready(Ok(byte_cnt))
    }
    Ok(_) => OvState::Pending(key),
    Err(err) if err.raw_os_error() == Some(ERROR_IO_PENDING as i32) => OvState::Pending(key),
    Err(err) => {
      driver.free_slot(key);
      OvState::Ready(Err(err))
    }
  }
}

/// Work the loop finishes after it releases the cell borrow.
struct Harvest {
  /// Completions applied in this batch.
  done: usize,
  /// Futures to wake once no slot borrow is held.
  waker_li: Vec<Waker>,
  /// Payloads of abandoned futures, dropped on the loop thread.
  dropped_li: Vec<Box<dyn Any>>,
}

/// Converts the `NTSTATUS` a completion port wrote into a Win32 error code.
///
/// A non-negative status is success. The converter returns zero for statuses
/// it cannot map, which downstream would read as success, so those and the
/// "message id not found" placeholder collapse to [`ERROR_GEN_FAILURE`].
#[inline]
pub(crate) fn ntstatus_to_win32(status: NTSTATUS) -> i32 {
  if status >= 0 {
    return 0;
  }
  // SAFETY: `status` is a kernel-written NTSTATUS, the value the documented
  // conversion accepts.
  match unsafe { RtlNtStatusToDosError(status) } {
    0 | ERROR_MR_MID_NOT_FOUND => ERROR_GEN_FAILURE as i32,
    code => code as i32,
  }
}

/// Abandoned payloads waiting for the completion that releases them.
///
/// The table is keyed by the full [`SlotKey`], so a stale completion for a
/// recycled index cannot take the payload of the slot that occupies the index
/// now. An insert, a lookup and a removal are each one hash probe; the
/// allocation tracks the number of abandoned futures instead of the highest
/// slot index.
struct OrphanTable {
  /// Payload of each abandoned future.
  entry_map: HashMap<SlotKey, Box<dyn Any>>,
}

impl OrphanTable {
  /// Creates an empty table.
  #[inline]
  fn new() -> Self {
    Self {
      entry_map: HashMap::new(),
    }
  }

  /// Stores `payload` under `key`.
  fn insert(&mut self, key: SlotKey, payload: Box<dyn Any>) {
    // A slot index holds at most one orphan, so a replaced entry means two
    // registrations disagreed about the slot. Keeping the newer payload stays
    // safe; the flag reports the broken invariant in debug builds.
    debug_assert!(
      !self.entry_map.contains_key(&key),
      "duplicate active orphan slot key"
    );
    self.entry_map.insert(key, payload);
  }

  /// Takes the payload whose entry carries `key`.
  #[inline]
  fn remove(&mut self, key: SlotKey) -> Option<Box<dyn Any>> {
    self.entry_map.remove(&key)
  }

  /// Number of abandoned payloads still waiting.
  #[inline]
  fn len(&self) -> usize {
    self.entry_map.len()
  }

  /// Whether no abandoned payload is waiting.
  #[inline]
  fn is_empty(&self) -> bool {
    self.entry_map.is_empty()
  }

  /// Releases an oversized idle or sparsely used allocation.
  fn trim(&mut self) {
    // A table at or below the idle cap keeps its allocation, so a small burst
    // followed by an idle pass does not hand the block back only to ask for it
    // again on the next burst.
    if self.entry_map.capacity() <= IDLE_AUX_CAP {
      return;
    }
    if self.entry_map.is_empty() {
      self.entry_map = HashMap::new();
    } else if self.entry_map.len().saturating_mul(4) <= self.entry_map.capacity() {
      self.entry_map.shrink_to_fit();
    }
  }
}

/// Resolves one completed slot exactly the same way for every completion source.
///
/// Both the completion port and the ring hand back a [`SlotKey`], so the wake,
/// orphan-payload release and slot-free steps live here instead of being
/// repeated per source.
fn apply_slot_completion(
  slab: &mut PagedSlab,
  orphan: &mut OrphanTable,
  key: SlotKey,
  err_code: i32,
  byte_cnt: u32,
  harvest: &mut Harvest,
) {
  let Some(slot) = slab.get_checked_mut(key) else {
    return;
  };
  let action = slot.complete(err_code, byte_cnt, false);
  harvest.done += 1;
  match action {
    CompleteAction::Wake(waker) => harvest.waker_li.push(waker),
    CompleteAction::ReleaseSlot => {
      if let Some(payload) = orphan.remove(key) {
        harvest.dropped_li.push(payload);
      }
      slab.free(key);
    }
    CompleteAction::None => {}
  }
}

/// Maps a page base address back to the slab page index that owns it.
///
/// A foreign completion reports only the address of the overlay it wrote, so
/// the page index cannot be derived from the slot key. The table answers the
/// address in one hash probe instead of a binary search, and a page only enters
/// or leaves when the slab opens or reclaims one, so the steady state performs
/// no insertion at all.
struct PageAddrTable {
  /// Page index that owns each live page base address.
  entry_map: HashMap<usize, u32>,
}

impl PageAddrTable {
  /// Creates an empty table.
  #[inline]
  fn new() -> Self {
    Self {
      entry_map: HashMap::new(),
    }
  }

  /// Returns the page index bound to `page_base`.
  #[inline]
  fn get(&self, page_base: usize) -> Option<u32> {
    self.entry_map.get(&page_base).copied()
  }

  /// Binds `page_base` to `page_idx`, replacing any previous owner.
  #[inline]
  fn insert(&mut self, page_base: usize, page_idx: u32) {
    self.entry_map.insert(page_base, page_idx);
  }

  /// Drops the binding of `page_base`, if any.
  #[inline]
  fn remove(&mut self, page_base: usize) {
    self.entry_map.remove(&page_base);
  }

  /// Releases an oversized idle or sparsely used allocation.
  fn trim(&mut self) {
    // A table at or below the idle cap keeps its allocation, so a small burst
    // followed by an idle pass does not hand the block back only to ask for it
    // again on the next burst.
    if self.entry_map.capacity() <= IDLE_AUX_CAP {
      return;
    }
    if self.entry_map.is_empty() {
      self.entry_map = HashMap::new();
    } else if self.entry_map.len().saturating_mul(4) <= self.entry_map.capacity() {
      self.entry_map.shrink_to_fit();
    }
  }
}

/// Reconciles the page-address cache with the live pages of the slab.
///
/// A reclaim releases whole 4KB pages, so their addresses must leave the
/// completion lookup before the allocator can hand the same block to a page of
/// another index.
fn sync_page_addr(inner: &mut DriverInner) {
  for (page_idx, addr) in inner.page_addr_li.iter_mut().enumerate() {
    let live_addr = inner.slab.page_addr(page_idx).unwrap_or(0);
    let old_addr = mem::replace(addr, live_addr);
    if old_addr == live_addr {
      continue;
    }
    if old_addr != 0 {
      inner.page_addr.remove(old_addr);
    }
    if live_addr != 0 {
      inner.page_addr.insert(live_addr, page_idx as u32);
    }
  }
  while inner.page_addr_li.last() == Some(&0) {
    inner.page_addr_li.pop();
  }
  trim_scratch(&mut inner.page_addr_li);
  inner.page_addr.trim();
}

/// Takes the scratch buffer out of its slot, leaving an empty one behind.
///
/// A slot holds an empty buffer between turns, so the clear only enforces that
/// invariant instead of discarding pending work.
#[inline]
fn take_scratch<T>(slot: &mut Vec<T>) -> Vec<T> {
  let mut buf = take(slot);
  buf.clear();
  buf
}

/// Releases the allocation of an empty scratch buffer that outgrew the idle cap.
///
/// The loop keeps small scratch buffers between turns to spare the allocator,
/// but a burst must not pin a large one for the rest of the run. A slot is
/// empty between turns, so trimming never discards a pending waker.
#[inline]
fn trim_scratch<T>(buf: &mut Vec<T>) {
  if buf.is_empty() && buf.capacity() > IDLE_AUX_CAP {
    // Taking the buffer releases its allocation instead of retaining it.
    drop(take(buf));
  }
}

/// State owned by the loop thread.
pub(crate) struct DriverInner {
  /// Worker that offloads blocking file calls, created by the file layer.
  ///
  /// It precedes the ring and the wake handle so it drops first: a worker that
  /// is still parking or joining must return before the ring and the
  /// completion port it reports to are torn down.
  #[cfg(feature = "fs")]
  pub(crate) fs_offload: Option<Rc<FsOffload>>,
  /// Ring bound to this port once the file layer probes for one.
  ///
  /// Both ring fields precede `wake` so they drop first: the bridge tears its
  /// ring down while `WinWake` still owns the completion port handle it is
  /// bound to, instead of running after that handle has closed.
  #[cfg(feature = "fs")]
  pub(crate) ioring: Option<IoRingBridge>,
  /// The ring was probed, so a missing ring is not retried.
  #[cfg(feature = "fs")]
  pub(crate) ioring_probed: bool,
  /// Drain or re-arm failure the next submission must report.
  ///
  /// A harvest cannot return an error to its caller, so it stores the first
  /// failure here instead of dropping it silently; the next turn surfaces it
  /// while the ring retries its association.
  #[cfg(feature = "fs")]
  pub(crate) ioring_err: Option<IoError>,
  /// Wait-completion-packet associations owned by this loop.
  ///
  /// It precedes `wake` so an orphaned packet closes while the completion port
  /// it reports to is still open.
  #[cfg(feature = "watch")]
  pub(crate) wait_table: WaitPacketTable,
  /// Mount watch table and its volume notification registration.
  ///
  /// It precedes `wake` so `CM_Unregister_Notification` waits for any running
  /// callback before the completion port handle closes.
  #[cfg(feature = "watch")]
  pub(crate) mount: MountState,
  /// Wake handle registered on this loop's completion port.
  pub(crate) wake: WinWake,
  /// Console-control subscriptions and their pending deliveries.
  #[cfg(feature = "signal")]
  pub(crate) signal: SignalState,
  /// Ring geometry chosen when the loop was created.
  pub(crate) cfg: DriverCfg,
  /// In-flight slots, each addressable by the kernel through its own overlay.
  pub(crate) slab: PagedSlab,
  /// Abandoned futures waiting for the completion that releases them.
  orphan: OrphanTable,
  /// Page base address per page index; zero when the entry holds no page.
  page_addr_li: Vec<usize>,
  /// Page base address back to the page index that owns it.
  page_addr: PageAddrTable,
  /// Wake records this loop has harvested.
  wake_event_cnt: u64,
  /// Idle drains of pools owned by this loop.
  aux_drain: WeakHookList<dyn AuxDrain>,
  /// Reusable scratch vector holding upgraded auxiliary drains per turn.
  aux_live_buf: Vec<Rc<dyn AuxDrain>>,
  /// Idle reclaim hooks owned by this loop.
  pub(crate) reclaim_hook: WeakHookList<dyn ReclaimHook>,
  /// Scratch waker queue kept between harvests to avoid per-turn allocations.
  waker_buf: Vec<Waker>,
  /// Scratch orphan payload queue kept between harvests to avoid allocations.
  dropped_buf: Vec<Box<dyn Any>>,
  /// Cached Winsock extension function pointers.
  #[cfg(feature = "net")]
  pub(crate) wsa_ext: WsaExtCache,
}

/// Event loop driver backed by a private completion port.
pub struct WinDriver {
  /// Port, slots and wake handle of this loop.
  inner: Rc<RefCell<DriverInner>>,
}

/// Rewrites a requested configuration into the one this backend can honour.
///
/// A completion port has no in-kernel submission-polling thread and no I/O
/// polling queue, and Windows offers no NAPI registration, so those requests
/// fall back to interrupt waits with NAPI off. Battery or battery-saver mode
/// also forces interrupt waits, and the queue hints are clamped to the limits
/// the installed kernel reports for its `IoRing`.
fn effective_cfg(cfg: &DriverCfg) -> DriverCfg {
  let mut eff = *cfg;
  if matches!(eff.poll_mode, PollMode::SqPoll { .. } | PollMode::IoPoll) {
    eff.poll_mode = PollMode::Interrupt;
  }
  if low_power() {
    eff.poll_mode = PollMode::Interrupt;
  }
  eff.napi = false;
  eff.net_busy_poll_us = 0;
  eff.sq_cap = eff.sq_cap.max(1);
  eff.cq_mult = eff.cq_mult.max(1);
  #[cfg(feature = "fs")]
  if let Some((max_sq, max_cq)) = queue_limit() {
    eff.sq_cap = eff.sq_cap.min(max_sq).min(max_cq);
    eff.cq_mult = eff.cq_mult.min((max_cq / eff.sq_cap).max(1));
  }
  eff
}

impl WinDriver {
  /// Creates a driver and a matching wake handle.
  ///
  /// The port is private to this loop and admits one concurrent thread, so the
  /// kernel never hands a completion of this driver to another worker. The
  /// calling thread is moved to the normal priority class, because the loop
  /// must not outrank the workers it starts.
  pub fn new(cfg: &DriverCfg) -> IoResult<(Rc<Self>, WinWake)> {
    // The loop keeps the normal priority class so it never outranks a worker
    // the system already throttled; a denied change leaves the inherited class.
    let _ = set_normal_priority();
    let cfg = effective_cfg(cfg);
    // SAFETY: `INVALID_HANDLE_VALUE` asks for a fresh, unassociated port, and
    // the returned handle is a new kernel object this function then owns.
    let port = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, ptr::null_mut(), 0, 1) };
    if port.is_null() {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `port` is a fresh handle owned by this function, and every later
    // error path releases it through the `OwnedHandle`.
    let iocp = unsafe { OwnedHandle::from_raw_handle(port) };
    let wake = WinWake::new(iocp);
    let inner = DriverInner {
      #[cfg(feature = "fs")]
      fs_offload: None,
      #[cfg(feature = "fs")]
      ioring: None,
      #[cfg(feature = "fs")]
      ioring_probed: false,
      #[cfg(feature = "fs")]
      ioring_err: None,
      #[cfg(feature = "watch")]
      wait_table: WaitPacketTable::new(),
      #[cfg(feature = "watch")]
      mount: MountState::new(),
      wake: wake.clone(),
      #[cfg(feature = "signal")]
      signal: SignalState::new(wake.clone()),
      cfg,
      slab: PagedSlab::with_min_keep_page(0),
      orphan: OrphanTable::new(),
      page_addr_li: Vec::new(),
      page_addr: PageAddrTable::new(),
      wake_event_cnt: 0,
      aux_drain: WeakHookList::new(),
      aux_live_buf: Vec::new(),
      reclaim_hook: WeakHookList::new(),
      waker_buf: Vec::new(),
      dropped_buf: Vec::new(),
      #[cfg(feature = "net")]
      wsa_ext: WsaExtCache::default(),
    };
    let driver = Rc::new(Self {
      inner: Rc::new(RefCell::new(inner)),
    });
    Ok((driver, wake))
  }

  /// Effective ring geometry and wait policy of this loop.
  ///
  /// The value follows what the backend can honour rather than the request:
  /// unsupported polling modes are already rewritten and queue hints are
  /// clamped to the installed kernel.
  #[inline]
  pub fn cfg(&self) -> DriverCfg {
    self.inner.borrow().cfg
  }

  /// Initializes the calling thread as a blocking or file worker of a loop.
  ///
  /// The worker receives EcoQoS so it yields performance cores to the event
  /// loop; a policy that rejects the request leaves the thread as it was.
  pub fn init_blocking_thread() {
    let _ = set_eco_qos();
  }

  /// Raw completion port handle this loop harvests.
  #[inline]
  pub fn iocp_raw(&self) -> HANDLE {
    self.inner.borrow().wake.iocp_raw()
  }

  /// Shared loop state a network, file, watch or signal layer reads and updates.
  #[cfg(any(feature = "net", feature = "fs", feature = "signal", feature = "watch"))]
  #[inline]
  pub(crate) fn inner(&self) -> &Rc<RefCell<DriverInner>> {
    &self.inner
  }

  /// Registers an idle reclaim hook owned by this loop.
  pub fn register_reclaim(&self, hook: Weak<dyn ReclaimHook>) {
    self.inner.borrow_mut().reclaim_hook.register(hook);
  }

  /// Winsock extension queries this loop has made.
  #[cfg(feature = "net")]
  #[inline]
  pub fn wsa_ext_query_cnt(&self) -> u64 {
    self.inner.borrow().wsa_ext.query_cnt()
  }

  /// Binds `handle` to this loop's port so its completions arrive here.
  #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
  pub(crate) fn associate_handle(&self, handle: HANDLE, key: usize) -> IoResult<()> {
    // SAFETY: `handle` is a live socket the caller owns, the port is live, and
    // the completion key is an integer-shaped context with no provenance.
    let res = unsafe { CreateIoCompletionPort(handle, self.iocp_raw(), key, 0) };
    if res.is_null() {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    Ok(())
  }

  /// Wake records this loop has reaped.
  #[inline]
  pub fn wake_event_cnt(&self) -> u64 {
    self.inner.borrow().wake_event_cnt
  }

  /// Slots currently owned by an operation.
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    self.inner.borrow().slab.live_slot_cnt()
  }

  /// Pages currently allocated by the slot table.
  #[inline]
  pub fn live_page_cnt(&self) -> usize {
    self.inner.borrow().slab.live_page_cnt()
  }

  /// Abandoned futures still waiting for their completion.
  #[inline]
  pub fn orphan_cnt(&self) -> usize {
    self.inner.borrow().orphan.len()
  }

  /// Registers an idle drain owned by this loop.
  pub fn register_aux_drain(&self, hook: Weak<dyn AuxDrain>) {
    self.inner.borrow_mut().aux_drain.register(hook);
  }

  /// Reserves one slot and zeroes the inline `OVERLAPPED` the kernel will use.
  ///
  /// The returned pointer stays valid, and 64-byte aligned, until the slot is
  /// freed, which is exactly what lets the completion find the slot back.
  pub(crate) fn alloc_slot(&self, kind: u8, aux: u16) -> (SlotKey, *mut OVERLAPPED) {
    self.alloc_slot_with_off(kind, aux, 0)
  }

  /// Reserves one slot whose inline `OVERLAPPED` starts at file offset `off`.
  ///
  /// The offset lives in the overlay itself because the kernel reads it from
  /// there, so operations like `TransmitFile` need no extra per-slot storage.
  pub(crate) fn alloc_slot_with_off(
    &self,
    kind: u8,
    aux: u16,
    off: u64,
  ) -> (SlotKey, *mut OVERLAPPED) {
    let mut inner = self.inner.borrow_mut();
    // The allocation already knows the address of the slot it claimed, so the
    // submission never resolves the key a second time.
    let (key, slot_nn) = inner.slab.alloc_with_ptr(kind, aux);
    let ov_ptr = overlay_ptr(slot_nn);
    let mut ov = OVERLAPPED::default();
    // SAFETY: the fresh record owns its union storage, so writing the offset
    // view initializes it without reading an uninitialized view.
    unsafe {
      ov.Anonymous.Anonymous.Offset = off as u32;
      ov.Anonymous.Anonymous.OffsetHigh = (off >> 32) as u32;
      // SAFETY: the context of the fresh slot is 32 B, 8-byte aligned and not
      // borrowed elsewhere, so one `OVERLAPPED` fits it exactly.
      ov_ptr.write(ov);
    }
    // A completion reports only the overlay address, so the page it belongs to
    // must resolve back to its slot index. The cache is only touched when a
    // page opens or moves, which keeps the steady state free of hashing.
    let page_idx = key.idx as usize / SLOT_PER_PAGE;
    let page_base = ov_ptr.addr() & !(PAGE_SIZE - 1);
    if inner.page_addr_li.get(page_idx).copied().unwrap_or(0) != page_base {
      if inner.page_addr_li.len() <= page_idx {
        inner.page_addr_li.resize(page_idx + 1, 0);
      }
      let old_base = mem::replace(&mut inner.page_addr_li[page_idx], page_base);
      if old_base != 0 {
        inner.page_addr.remove(old_base);
      }
      inner.page_addr.insert(page_base, page_idx as u32);
    }
    (key, ov_ptr)
  }

  /// Releases the slot named by `key`.
  pub(crate) fn free_slot(&self, key: SlotKey) {
    self.inner.borrow_mut().slab.free(key);
  }

  /// Polls one submitted slot and frees it once the completion arrived.
  pub(crate) fn poll_slot(&self, key: SlotKey, cx: &mut Context<'_>) -> Poll<IoResult<usize>> {
    let mut inner = self.inner.borrow_mut();
    let Some(slot) = inner.slab.get_checked_mut(key) else {
      return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(
        ERROR_INVALID_HANDLE as i32,
      ))));
    };
    let Some((res, byte_cnt)) = slot.take_result() else {
      slot.register_waker(cx.waker());
      // The slot borrow ends here, before the next poll of this table.
      return Poll::Pending;
    };
    inner.slab.free(key);
    Poll::Ready(match res {
      0 => Ok(byte_cnt as usize),
      // A cancelled operation lost its handle; the portable answer keeps the
      // same classification the Linux backend reports for `EBADF`.
      code if cancelled_status(code as u32) => Err(IoError::closed()),
      code => Err(IoError::from(io::Error::from_raw_os_error(code))),
    })
  }

  /// Hands an abandoned future to the completion that will release it.
  ///
  /// The inline overlay must survive until the kernel reports the completion,
  /// so the slot context is never overwritten here: only the payload is stored
  /// beside the slot, in the orphan table.
  pub(crate) fn abandon_slot<R: 'static>(&self, key: SlotKey, cancel: CancelTarget, payload: R) {
    {
      let mut inner = self.inner.borrow_mut();
      let completed = {
        let Some(slot) = inner.slab.get_checked_mut(key) else {
          // The slot is already gone, so the payload safely drops here.
          return;
        };
        // The exclusive slot borrow ends with this block, before the table is
        // borrowed again for the overlay address.
        slot.abandon_keep_ctx()
      };
      if completed {
        // The completion was already harvested, so no kernel reference is left.
        inner.slab.free(key);
        return;
      }
      inner.orphan.insert(key, Box::new(payload));
    }
    match cancel {
      CancelTarget::None => {}
      #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
      CancelTarget::Overlapped(handle) => {
        let ov_ptr = self
          .inner
          .borrow()
          .slab
          .get_ptr_checked(key)
          .map(overlay_ptr);
        if let Some(ov_ptr) = ov_ptr {
          // SAFETY: the slot still owns its inline overlay and the kernel keeps
          // referencing it until the cancellation is reported on this port; the
          // orphan table keeps both alive until then.
          unsafe { CancelIoEx(handle, ov_ptr) };
        }
      }
      #[cfg(feature = "fs")]
      CancelTarget::IoRing(handle) => {
        if let Some(ring) = self.inner.borrow_mut().ioring.as_mut() {
          // A ring that cannot cancel keeps the orphan until the drop deadline.
          let _ = ring.cancel_op(handle, key);
        }
      }
    }
  }

  /// Posts one completion record for the slot the no-op future reserved.
  fn post_nop(&self) -> IoResult<SlotKey> {
    let (key, ov_ptr) = self.alloc_slot(NOP_KIND, 0);
    // SAFETY: `ov_ptr` names the live inline overlay of the slot just
    // allocated, which stays pinned until this record is harvested, and the
    // port stays open for at least as long as the driver borrow lasts.
    let ok = unsafe { PostQueuedCompletionStatus(self.iocp_raw(), 0, SLOT_COMPLETION_KEY, ov_ptr) };
    if ok == 0 {
      let err = IoError::from(io::Error::last_os_error());
      self.free_slot(key);
      return Err(err);
    }
    Ok(key)
  }

  /// Submits a no-op and completes through the harvest path.
  pub fn nop(&self) -> impl Future<Output = IoResult<()>> + use<'_> {
    NopFuture(self.nop_with_buf(()))
  }

  /// Submits a no-op that hands `buf` back once the completion is harvested.
  pub fn nop_with_buf<B: 'static>(
    &self,
    buf: B,
  ) -> impl Future<Output = (IoResult<()>, B)> + use<'_, B> {
    let (slot, post_err) = match self.post_nop() {
      Ok(key) => (Some(key), None),
      Err(err) => (None, Some(err)),
    };
    NopBufFuture {
      driver: self,
      slot,
      buf: Some(buf),
      post_err,
    }
  }

  /// Raises every collected waker and drops every collected payload.
  fn finish_harvest(&self, harvest: Harvest) -> usize {
    let Harvest {
      done,
      mut waker_li,
      mut dropped_li,
    } = harvest;
    // Payloads of abandoned futures belong to this thread, so they are released
    // here rather than in the harvest that borrowed the table. Clearing instead
    // of dropping keeps the queue capacity for the next batch.
    dropped_li.clear();
    // Every future is woken outside the cell borrow, and draining keeps the
    // queue capacity for the next batch.
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    let mut inner = self.inner.borrow_mut();
    // A waker may have entered the driver and installed its own scratch queue,
    // so a queue only returns to an empty slot.
    if inner.dropped_buf.is_empty() {
      inner.dropped_buf = dropped_li;
    }
    if inner.waker_buf.is_empty() {
      inner.waker_buf = waker_li;
    }
    done
  }

  /// Applies one batch of completion records to their slots.
  ///
  /// The cell borrow starts and ends inside this call, so no waker or payload
  /// destructor can re-enter the driver while a slot is borrowed.
  fn harvest_entry_li(&self, entry_li: &[OVERLAPPED_ENTRY]) -> Harvest {
    #[cfg(feature = "fs")]
    let mut ioring_fired = false;
    let mut cell = self.inner.borrow_mut();
    let waker_li = take_scratch(&mut cell.waker_buf);
    let dropped_li = take_scratch(&mut cell.dropped_buf);
    let mut harvest = Harvest {
      done: 0,
      waker_li,
      dropped_li,
    };
    // Reborrow the contents once so the slot table and the orphan table are
    // seen as disjoint fields instead of two borrows of the whole cell.
    let inner = &mut *cell;
    // Consecutive records of a burst often target slots of one page, so the last
    // resolved page is remembered for the rest of this batch. The mapping cannot
    // change inside one harvest, because a page only leaves the cache when
    // `reclaim_idle` runs, and the slot lookup below still checks the address the
    // kernel reported.
    let mut last_page_base = 0usize;
    let mut last_page_idx = 0u32;
    for entry in entry_li {
      if entry.lpCompletionKey == WAKE_KEY && entry.lpOverlapped.is_null() {
        inner.wake_event_cnt += 1;
        continue;
      }
      #[cfg(feature = "fs")]
      if entry.lpCompletionKey == IORING_KEY && entry.lpOverlapped.is_null() {
        // The ring signalled its completion queue; drain it once after the
        // loop so one batch of records never re-enters the ring per sentinel.
        ioring_fired = true;
        continue;
      }
      #[cfg(feature = "watch")]
      if entry.lpCompletionKey == WAIT_PACKET_KEY {
        // The overlapped pointer carries the token address, not a slot, so it
        // is resolved by the wait table instead of the page cache below. A
        // record for a vanished slot wakes nobody, so it does not complete the
        // turn.
        if inner
          .wait_table
          .on_completion(
            entry.lpOverlapped.addr(),
            &mut harvest.waker_li,
            &mut harvest.dropped_li,
          )
          .is_some()
        {
          harvest.done += 1;
        }
        continue;
      }
      #[cfg(feature = "watch")]
      if entry.lpCompletionKey == MOUNT_NOTIFY_KEY && entry.lpOverlapped.is_null() {
        // A volume interface changed; every open mount watch now owes a fresh
        // snapshot diff.
        inner.mount.on_notify(&mut harvest.waker_li);
        harvest.done += 1;
        continue;
      }
      let ov_ptr = entry.lpOverlapped;
      if ov_ptr.is_null() {
        continue;
      }
      // A completion from foreign code carries only an address, so it is
      // matched against the page cache and the slot's own address before any
      // dereference. An unaligned or unknown address is ignored.
      let ov_addr = ov_ptr.addr();
      if ov_addr & (SLOT_ALIGN - 1) != 0 {
        continue;
      }
      let page_base = ov_addr & !(PAGE_SIZE - 1);
      let local_idx = ((ov_addr & (PAGE_SIZE - 1)) / SLOT_SIZE) as u32;
      let page_idx = if page_base == last_page_base && page_base != 0 {
        last_page_idx
      } else {
        let Some(page_idx) = inner.page_addr.get(page_base) else {
          continue;
        };
        last_page_base = page_base;
        last_page_idx = page_idx;
        page_idx
      };
      let Some(slot_idx) = page_idx
        .checked_mul(SLOT_PER_PAGE as u32)
        .and_then(|base| base.checked_add(local_idx))
      else {
        continue;
      };
      let Some((key, slot_nn)) = inner.slab.lookup_idx_addr(slot_idx, ov_addr) else {
        continue;
      };
      // The status is read through the slot's own raw context projection, so
      // the address never turns back into a pointer and no reference to the
      // whole slot is formed before the completion step. Routing that address
      // through the slot pointer restores the alignment the cast needs.
      let ctx_addr = InFlightSlot::raw_ctx_ptr(slot_nn).addr();
      let ctx_ov = slot_nn
        .as_ptr()
        .with_addr(ctx_addr)
        .cast::<OVERLAPPED>()
        .cast_const();
      // SAFETY: `lookup_idx_addr` proved `slot_nn` addresses a live slot that
      // owns the overlay the kernel wrote this status into, and `raw_ctx_ptr`
      // projects that context at offset zero without forming a reference.
      let status = unsafe { (*ctx_ov).Internal } as NTSTATUS;
      let err_code = ntstatus_to_win32(status);
      apply_slot_completion(
        &mut inner.slab,
        &mut inner.orphan,
        key,
        err_code,
        entry.dwNumberOfBytesTransferred,
        &mut harvest,
      );
    }
    #[cfg(feature = "fs")]
    if ioring_fired && let Some(ring) = inner.ioring.as_mut() {
      // The batch already harvested above stays applied either way; the failure
      // is kept for the next turn instead of being dropped silently, because a
      // ring whose re-arm failed would otherwise lose its completions.
      let drain_res = ring.drain_and_rearm(|cqe| {
        if cqe.UserData == IORING_CANCEL_USER_DATA {
          return;
        }
        let key = SlotKey::decode(cqe.UserData as u64);
        let err_code = hresult_to_win32(cqe.ResultCode);
        let byte_cnt = cqe.Information.min(u32::MAX as usize) as u32;
        apply_slot_completion(
          &mut inner.slab,
          &mut inner.orphan,
          key,
          err_code,
          byte_cnt,
          &mut harvest,
        );
      });
      if let Err(err) = drain_res {
        inner.ioring_err.get_or_insert(err);
      }
    }
    harvest
  }

  /// Runs every live auxiliary drain and reports how much it handled.
  ///
  /// The weak registry is upgraded and pruned into a reusable scratch buffer
  /// while the cell is borrowed, and every callback runs after the borrow ends,
  /// so a hook may enter the driver again without re-registering handles.
  fn drain_aux(&self) -> usize {
    // The common loop registers no hook at all, so this path allocates nothing.
    let mut live_li = {
      let mut inner = self.inner.borrow_mut();
      if inner.aux_drain.is_empty() {
        return 0;
      }
      let mut scratch = take_scratch(&mut inner.aux_live_buf);
      inner.aux_drain.upgrade_into(&mut scratch);
      scratch
    };
    let drained = live_li.iter().map(|hook| hook.drain()).sum();
    live_li.clear();
    let mut inner = self.inner.borrow_mut();
    if inner.aux_live_buf.is_empty() {
      inner.aux_live_buf = live_li;
    }
    drained
  }

  /// Moves raised console-control deliveries into the handles that await them.
  ///
  /// The loop cell and the process-wide registry lock are released before any
  /// waker runs, so a waker may re-enter the driver.
  #[cfg(feature = "signal")]
  fn drain_signal(&self) -> usize {
    // No handle of this loop subscribes to a console signal on the common path,
    // so the scratch list is neither taken nor restored.
    if !self.inner.borrow().signal.is_active() {
      return 0;
    }
    let (fired, mut waker_li) = {
      let mut inner = self.inner.borrow_mut();
      let mut waker_li = take_scratch(&mut inner.waker_buf);
      let fired = inner.signal.drain(&mut waker_li);
      (fired, waker_li)
    };
    // The cell borrow ended with the block above, so a waker may re-enter the
    // driver. Draining keeps the queue capacity for the next batch.
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    let mut inner = self.inner.borrow_mut();
    if inner.waker_buf.is_empty() {
      inner.waker_buf = waker_li;
    }
    fired
  }
}

impl Drop for WinDriver {
  fn drop(&mut self) {
    // Wait futures dropped while the cell was borrowed still own kernel
    // handles; settle them while the port is open so a cancelled pipe read
    // reports the completion that releases its record.
    #[cfg(feature = "watch")]
    drain_defer_wait(self);
    // Wake handles may outlive the loop; a later wake must not touch the port
    // once this loop is gone.
    self.inner.borrow().wake.close();
    // Console subscriptions die with the loop, so the process-wide registry
    // stops waking it. Any waker handed back is dropped after the cell borrow.
    #[cfg(feature = "signal")]
    {
      let signal_waker_li = self.inner.borrow_mut().signal.shutdown();
      drop(signal_waker_li);
    }
    // An offload worker may still push a completion record or park until it is
    // told to stop, so it is taken out and joined before the drain loop: the
    // join then runs on this thread while the port is still open, and the drop
    // happens outside the cell borrow so the worker may re-enter the driver on
    // its exit path. Doing this first also keeps the worker from outliving the
    // slot table when the drain below times out and leaks it.
    #[cfg(feature = "fs")]
    let fs_offload = self.inner.borrow_mut().fs_offload.take();
    #[cfg(feature = "fs")]
    drop(fs_offload);
    // Every abandoned operation was cancelled when its future was dropped, so
    // only the completions of those cancellations are still owed. A ring entry
    // queued but not yet submitted must reach the kernel once so its
    // completion can arrive during the drain.
    #[cfg(feature = "fs")]
    if let Some(ring) = self.inner.borrow_mut().ioring.as_mut() {
      let _ = ring.flush_submit();
    }
    let deadline = Instant::now() + ORPHAN_DRAIN_BOUND;
    let mut entry_buf = [MaybeUninit::<OVERLAPPED_ENTRY>::uninit(); HARVEST_CAP];
    loop {
      let (iocp, pending_cnt) = {
        let inner = self.inner.borrow();
        #[cfg(feature = "watch")]
        let watch_cnt = inner.wait_table.len();
        #[cfg(not(feature = "watch"))]
        let watch_cnt = 0usize;
        (inner.wake.iocp_raw(), inner.orphan.len() + watch_cnt)
      };
      if pending_cnt == 0 {
        break;
      }
      let left = deadline.saturating_duration_since(Instant::now());
      if left.is_zero() {
        break;
      }
      let mut recv_cnt = 0u32;
      // SAFETY: `iocp` is the live port of this driver, `entry_buf` holds
      // `HARVEST_CAP` writable entries for the duration of the call, and the
      // wait is clamped below `INFINITE`.
      let ok = unsafe {
        GetQueuedCompletionStatusEx(
          iocp,
          entry_buf.as_mut_ptr().cast(),
          HARVEST_CAP as u32,
          &raw mut recv_cnt,
          wait_ms(Some(left), true),
          0,
        )
      };
      if ok == 0 {
        let err = IoError::from(io::Error::last_os_error());
        if err.raw_os_error() != Some(WAIT_TIMEOUT as i32) {
          break;
        }
        continue;
      }
      let cnt = (recv_cnt as usize).min(HARVEST_CAP);
      // SAFETY: the kernel initialized the first `cnt` entries of `entry_buf`,
      // reported no more than the slots it was given, and the buffer lives
      // until every entry has been inspected.
      let entry_li = unsafe { from_raw_parts(entry_buf.as_ptr().cast::<OVERLAPPED_ENTRY>(), cnt) };
      // A waker installed by a future must not run while the driver is being
      // dropped, so the batch is harvested with both lists dropped instead of
      // being woken.
      let harvest = self.harvest_entry_li(entry_li);
      drop(harvest.dropped_li);
      drop(harvest.waker_li);
    }
    // An operation the kernel refuses to cancel would write through its overlay
    // after this driver is gone, so the slots and their payloads are leaked
    // deliberately instead of being released under the kernel. The leak runs at
    // most once per loop and is counted, so a kernel that lost a cancellation is
    // observable instead of silently costing memory.
    let mut inner = self.inner.borrow_mut();
    #[cfg(feature = "watch")]
    let watch_pending = inner.wait_table.len() != 0;
    #[cfg(not(feature = "watch"))]
    let watch_pending = false;
    if inner.orphan.is_empty() && inner.slab.live_slot_cnt() == 0 && !watch_pending {
      return;
    }
    TEARDOWN_LEAK_CNT.fetch_add(1, Ordering::Relaxed);
    // The leaked pages must stay valid for the kernel, but the wakers parked in
    // them belong to tasks, which are owner-side state. They leave the pages
    // here and drop after the borrow, so those tasks are released even though
    // their slots survive. `TEARDOWN_LEAK_CNT` counts leaked loops, not wakers:
    // one loop increments it at most once however many tasks were parked.
    let mut leaked_waker_li = Vec::new();
    let mut slab = mem::replace(&mut inner.slab, PagedSlab::with_min_keep_page(0));
    slab.take_waker_li(&mut leaked_waker_li);
    let orphan = mem::replace(&mut inner.orphan, OrphanTable::new());
    // A pipe read whose cancellation never reported still owns its boxed
    // `OVERLAPPED`, so the wait table is leaked with it instead of being
    // freed under the kernel.
    #[cfg(feature = "watch")]
    let mut wait_table = mem::replace(&mut inner.wait_table, WaitPacketTable::new());
    #[cfg(feature = "watch")]
    wait_table.take_waker_li(&mut leaked_waker_li);
    // A ring that still has an operation in flight must not close its handle
    // either, so it is leaked alongside the slots it may still write through.
    #[cfg(feature = "fs")]
    let ioring = inner.ioring.take();
    drop(inner);
    mem::forget(slab);
    mem::forget(orphan);
    #[cfg(feature = "watch")]
    mem::forget(wait_table);
    #[cfg(feature = "fs")]
    mem::forget(ioring);
    // Dropped rather than woken: the loop is gone, so a wake could only make the
    // task observe a dead driver, while dropping releases its handle and the
    // task ends with its own cancellation.
    drop(leaked_waker_li);
  }
}

/// Future of one posted no-op that returns the payload on completion.
///
/// Dropping the future before the completion is harvested abandons the slot:
/// the inline overlay stays with the kernel, and only the payload is carried to
/// the harvest that releases it.
struct NopBufFuture<'a, B: 'static> {
  /// Loop that owns the slot and the port.
  driver: &'a WinDriver,
  /// Slot still awaiting its completion; `None` once the future finished.
  slot: Option<SlotKey>,
  /// Payload returned on completion; `None` once it was handed back.
  buf: Option<B>,
  /// Failure to post the record, reported by the first poll.
  post_err: Option<IoError>,
}

// The future never pins the payload, a payload that is moved out is never used
// again, so the whole future may move even after it was pinned.
impl<B: 'static> Unpin for NopBufFuture<'_, B> {}

impl<B: 'static> Future for NopBufFuture<'_, B> {
  type Output = (IoResult<()>, B);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    if let Some(err) = this.post_err.take() {
      let buf = this
        .buf
        .take()
        .expect("the no-op payload is handed back exactly once");
      return Poll::Ready((Err(err), buf));
    }
    let key = this
      .slot
      .expect("a no-op future is not polled after it completed");
    match this.driver.poll_slot(key, cx) {
      Poll::Ready(res) => {
        this.slot = None;
        let buf = this
          .buf
          .take()
          .expect("the no-op payload is handed back exactly once");
        Poll::Ready((res.map(|_| ()), buf))
      }
      Poll::Pending => Poll::Pending,
    }
  }
}

impl<B: 'static> Drop for NopBufFuture<'_, B> {
  fn drop(&mut self) {
    let Some(key) = self.slot.take() else {
      return;
    };
    let Some(buf) = self.buf.take() else {
      return;
    };
    // The kernel may still reference the inline overlay, so the context stays
    // untouched and only the payload travels to the completion.
    self.driver.abandon_slot(key, CancelTarget::None, buf);
  }
}

/// Future of one posted no-op that reports only the outcome.
struct NopFuture<F>(F);

impl<F> Future for NopFuture<F>
where
  F: Future<Output = (IoResult<()>, ())> + Unpin,
{
  type Output = IoResult<()>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    match Pin::new(&mut this.0).poll(cx) {
      Poll::Ready((res, ())) => Poll::Ready(res),
      Poll::Pending => Poll::Pending,
    }
  }
}

/// Milliseconds `GetQueuedCompletionStatusEx` should wait.
///
/// A non-blocking turn passes zero, a blocking turn without a timeout waits
/// forever, and any other timeout is rounded up to the next millisecond so that
/// a sub-millisecond wait still sleeps, then clamped below `INFINITE` because a
/// caller timeout of `Duration::MAX` must not be mistaken for a signal.
fn wait_ms(timeout: Option<Duration>, block: bool) -> u32 {
  if !block {
    return 0;
  }
  let Some(dur) = timeout else {
    return INFINITE;
  };
  let ms = dur.as_millis().max(1);
  ms.min(u128::from(INFINITE - 1)) as u32
}

impl IoDriver for WinDriver {
  type Wake = WinWake;

  const CAP: Cap = Cap::new(ReactorKind::Iocp)
    // `FILE_FLAG_NO_BUFFERING` opens and transfers need no probe: the kernel
    // enforces the sector alignment itself.
    .with_direct_io(cfg!(feature = "fs"))
    // `TransmitFile` moves file bytes into a socket without leaving kernel
    // space.
    .with_send_file(cfg!(all(feature = "tcp", feature = "fs")))
    // USO carries the send-side offload; a provider that rejects it falls back
    // to one plain datagram per segment.
    .with_udp_gso(cfg!(feature = "udp"))
    // URO carries the receive-side coalescing; a provider that rejects
    // `UDP_RECV_MAX_COALESCED_SIZE` keeps delivering one record per datagram.
    .with_udp_gro(cfg!(feature = "udp"))
    .with_uds_pass(cfg!(feature = "uds"))
    .with_shm(cfg!(feature = "shm"))
    .with_watch(cfg!(feature = "watch"))
    .with_mount_watch(cfg!(feature = "watch"))
    .with_proc_spawn(cfg!(feature = "proc"))
    .with_tty(cfg!(feature = "tty"))
    .with_signal(SIGNAL_CAP);

  fn flush_submit(&self) -> IoResult<usize> {
    // Watches dropped during a waker or a completion callback settled their
    // kernel handles here, before the next submission.
    #[cfg(feature = "watch")]
    drain_defer_wait(self);
    // Every overlapped submission of this backend posts its own record, so a
    // flush only gives the auxiliary pools, the signal registry and the ring
    // queue their chance.
    let _ = self.drain_aux();
    #[cfg(feature = "signal")]
    let _ = self.drain_signal();
    #[cfg(feature = "fs")]
    {
      let mut inner = self.inner.borrow_mut();
      if let Some(err) = inner.ioring_err.take() {
        return Err(err);
      }
      if let Some(ring) = inner.ioring.as_mut() {
        return Ok(ring.flush_submit()? as usize);
      }
    }
    Ok(0)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    // Settle the wait futures dropped while a previous turn held the cell.
    #[cfg(feature = "watch")]
    drain_defer_wait(self);
    let zero_timeout = timeout.is_some_and(|dur| dur.is_zero());
    let mut done = self.drain_aux();
    // A delivery raised before this turn must complete the turn instead of
    // letting the loop sleep through it.
    #[cfg(feature = "signal")]
    {
      done += self.drain_signal();
    }
    #[cfg(feature = "fs")]
    {
      let mut inner = self.inner.borrow_mut();
      if let Some(err) = inner.ioring_err.take() {
        return Err(err);
      }
      if let Some(ring) = inner.ioring.as_mut() {
        // A queued ring entry must reach the kernel before the turn decides to
        // sleep, otherwise its completion could not arrive at all. The flush
        // never waits on the ring: its completions arrive at the private port
        // through the wait completion packet, so the port wait below already
        // covers IoRing, network and wake events with the caller's exact
        // timeout. Blocking here would hold a turn that an auxiliary or signal
        // event, a wake or a sub-millisecond timeout has already completed.
        ring.flush_submit()?;
      }
    }
    // A notification that raced with this reset already covers the turn, a
    // non-blocking turn must not sleep, and a turn that drained auxiliary work
    // must not sleep either. Every non-blocking path leaves the flag AWAKE so a
    // racing sender stays in user space. The handle is used through the cell
    // borrow instead of a clone, so the turn never bumps the wake reference
    // count and no borrow is held across the syscall.
    let (iocp, block) = {
      let inner = self.inner.borrow();
      let notified = done == 0 && !zero_timeout && inner.wake.reset_to_idle();
      let block = done == 0 && !zero_timeout && !notified;
      if !block {
        inner.wake.set_awake();
      }
      (inner.wake.iocp_raw(), block)
    };
    let mut entry_buf = [MaybeUninit::<OVERLAPPED_ENTRY>::uninit(); HARVEST_CAP];
    let mut recv_cnt = 0u32;
    // SAFETY: `iocp` is the live port of this driver, `entry_buf` holds
    // `HARVEST_CAP` writable entries for the duration of the call, and the wait
    // is either zero, `INFINITE` or clamped below it.
    let ok = unsafe {
      GetQueuedCompletionStatusEx(
        iocp,
        entry_buf.as_mut_ptr().cast(),
        HARVEST_CAP as u32,
        &raw mut recv_cnt,
        wait_ms(timeout, block),
        0,
      )
    };
    // The loop is running again the moment the syscall returns, so even an
    // error path must clear the idle flag before it leaves.
    self.inner.borrow().wake.set_awake();
    if ok == 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(WAIT_TIMEOUT as i32) {
        done += self.drain_aux();
        #[cfg(feature = "signal")]
        {
          done += self.drain_signal();
        }
        return Ok(done);
      }
      return Err(err);
    }
    let cnt = (recv_cnt as usize).min(HARVEST_CAP);
    // SAFETY: the kernel initialized the first `cnt` entries of `entry_buf`,
    // reported no more than the slots it was given, and the buffer lives until
    // every entry has been inspected.
    let entry_li = unsafe { from_raw_parts(entry_buf.as_ptr().cast::<OVERLAPPED_ENTRY>(), cnt) };
    done += self.finish_harvest(self.harvest_entry_li(entry_li));
    done += self.drain_aux();
    // The handler may have run while this turn was inside the kernel call.
    #[cfg(feature = "signal")]
    {
      done += self.drain_signal();
    }
    Ok(done)
  }

  fn reclaim_idle(&self) {
    let now_ns = mono_now_ns();
    let live_li = {
      let mut inner = self.inner.borrow_mut();
      if inner.slab.reclaim_idle(now_ns) > 0 {
        sync_page_addr(&mut inner);
      }
      inner.orphan.trim();
      inner.aux_drain.reclaim_idle(IDLE_AUX_CAP);
      inner.reclaim_hook.reclaim_idle(IDLE_AUX_CAP);
      trim_scratch(&mut inner.aux_live_buf);
      trim_scratch(&mut inner.waker_buf);
      trim_scratch(&mut inner.dropped_buf);
      // The hooks are upgraded while the cell is borrowed; each callback then
      // runs after the borrow ends, so a hook may enter the driver again.
      inner.reclaim_hook.upgrade_all()
    };
    for hook in &live_li {
      hook.on_reclaim(now_ns);
    }
  }

  fn has_dirty_reclaim(&self) -> bool {
    let inner = self.inner.borrow();
    // A page is only reclaimable above the keep floor the live slots and the
    // configured minimum imply; an idle table whose pages are all kept reports
    // clean. A live pool hook likewise reports clean once it returned every
    // arena, so an idle loop without timers may keep a `None` timeout.
    inner.slab.has_reclaimable()
      || inner.reclaim_hook.has_reclaim()
      || inner.aux_live_buf.capacity() > IDLE_AUX_CAP
      || inner.waker_buf.capacity() > IDLE_AUX_CAP
      || inner.dropped_buf.capacity() > IDLE_AUX_CAP
  }

  #[inline]
  fn raw_poll_handle(&self) -> Option<usize> {
    Some(self.iocp_raw() as usize)
  }

  fn local_wake(&self) -> WinWake {
    self.inner.borrow().wake.clone()
  }
}

#[cfg(test)]
#[path = "../tests/unit/iocp.rs"]
mod test;
