//! Completion-ring driver, platform and topology for bare-metal targets.
//!
//! The driver owns a lazily grown slot table, one staging queue and one
//! submission queue per device class. A caller polls an operation future, the
//! future allocates a slot and stages a descriptor, [`BareDriver::flush_submit`]
//! moves staged descriptors to the drainable submission queue, the board
//! programs the device, and the interrupt hook posts a [`BareDoneItem`] into
//! one of the two completion rings.
//!
//! Slot addresses never move: `PagedSlab` allocates one page at a time and never
//! reallocates a live page, so a descriptor written into the device ring keeps a
//! valid result buffer until the completion is harvested. Capacity grows lazily
//! up to the configured `sq_cap`; nothing is reserved at start-up.

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use alloc::boxed::Box;
#[cfg(any(feature = "watch", feature = "signal"))]
use alloc::rc::Weak;
use alloc::{rc::Rc, sync::Arc, vec::Vec};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::any::Any;
#[cfg(any(
  feature = "fs",
  feature = "watch",
  feature = "shm",
  feature = "proc",
  feature = "tty",
  feature = "signal"
))]
use core::cell::Cell;
#[cfg(feature = "fs")]
use core::cell::UnsafeCell;
#[cfg(feature = "fs")]
use core::mem::{MaybeUninit, align_of};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::mem::{forget, replace};
#[cfg(feature = "fs")]
use core::ptr::NonNull;
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::task::Poll;
use core::{
  cell::RefCell,
  marker::PhantomData,
  mem::size_of,
  sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering},
  task::Waker,
  time::Duration,
};

// The paged slot table exists only with a completion domain feature, but the
// dependency stays declared for every build; this keeps the featureless build
// from reporting it as unused.
#[cfg(not(any(feature = "fs", feature = "net", feature = "watch")))]
use hio_slab as _;
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use hio_slab::{CompleteAction, InFlightSlot, PagedSlab, SlotKey, SlotState};
#[cfg(feature = "signal")]
use hio_trait::SignalSet;
use hio_trait::{
  Cap, Clock, CoreId, CoreKind, CpuInfo, DriverCfg, DriverPair, ErrorKind, IoDriver, IoError,
  IoResult, NumaId, Platform, ReactorKind, RemoteWake, Topology, assert_align, assert_size,
};

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use crate::error::BareError;
#[cfg(any(feature = "fs", feature = "watch"))]
use crate::hook::BareBlkVolumeHook;
#[cfg(feature = "tty")]
use crate::hook::BareConsoleHook;
#[cfg(any(
  feature = "fs",
  feature = "watch",
  feature = "shm",
  feature = "proc",
  feature = "tty",
  feature = "signal"
))]
use crate::hook::BareExtHook;
#[cfg(feature = "proc")]
use crate::hook::BareProcHook;
#[cfg(feature = "shm")]
use crate::hook::BareShmHook;
#[cfg(feature = "signal")]
use crate::hook::BareSignalHook;
use crate::hook::{BareDoneItem, BareNullHook, BarePlatHook};
#[cfg(feature = "watch")]
use crate::mount::BareMountState;
#[cfg(feature = "signal")]
use crate::signal::BareSignalState;
#[cfg(feature = "tty")]
use crate::tty::BareTtyState;
#[cfg(feature = "watch")]
use crate::watch::BareWatchState;

/// Byte count of the per-slot result buffer handed to the device.
///
/// The buffer is large enough for `FileStat` and for any future fixed-size
/// metadata record; operations with a smaller result write only their prefix.
///
/// Only the filesystem slice reads a device-written record back, so the buffer
/// and this constant are gated on [`BareDriver::read_out`].
#[cfg(feature = "fs")]
pub(crate) const BARE_OUT_BYTE: usize = 128;

/// Alignment of the per-slot result buffer.
///
/// Sixteen bytes covers `FileStat` and every fixed-size metadata record a board
/// may add, so a board can write the record with one naturally aligned store.
///
/// Only the fixed-size result read checks against it, so the constant is gated
/// on the filesystem slice that owns [`BareDriver::read_out`].
#[cfg(feature = "fs")]
pub(crate) const BARE_OUT_ALIGN: usize = 16;

/// Maximum completions reaped from one ring per pass.
const BARE_REAP_MAX: usize = 32;

/// Descriptors moved by one `flush_submit` call when submit-all is disabled.
const BARE_BATCH: usize = 32;

/// Slot key reserved for fire-and-forget control descriptors.
///
/// A real key always carries a non-zero generation in its upper half, so zero
/// cannot collide with an operation slot.
pub(crate) const BARE_CTRL_KEY: u64 = 0;

/// Completion count of the logical CPU the driver reports for `Topology`.
const BARE_CPU_CNT: u16 = 1;

/// Logical CPUs the per-core pin registry tracks.
///
/// The image topology is not known to the linker, so the registry uses a fixed
/// cap: one slot per core id keeps two cores from overwriting each other's pin
/// record, and a board reporting a larger id has its pin refused instead of
/// silently aliasing a slot it does not own.
const PIN_CPU_CAP: u16 = 64;

/// Pin record of every tracked logical CPU, indexed by core id.
///
/// `u16::MAX` is the unpinned sentinel; it can never equal a tracked id
/// because the cap is smaller.
static PIN_CPU_LI: [AtomicU16; PIN_CPU_CAP as usize] =
  [const { AtomicU16::new(u16::MAX) }; PIN_CPU_CAP as usize];

/// Source of driver ids shared by every driver in the image.
///
/// A mount or signal handle carries the id of its owner, so a handle presented
/// to another driver is rejected instead of touching an unrelated slot.
#[cfg(any(feature = "watch", feature = "signal"))]
static DRIVER_SEQ: AtomicU64 = AtomicU64::new(1);

/// Device class that owns a descriptor queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BareQueue {
  /// Block-device and file-system operations.
  Blk,
  /// Network, process and raw-handle operations.
  Net,
}

/// One descriptor handed to the board.
///
/// The layout is fixed because a board may copy it straight into a DMA ring.
/// Fields the operation does not use are zero.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BareSubmitItem {
  /// Slot that receives the completion, or `BARE_CTRL_KEY` for a control
  /// descriptor that posts no completion.
  pub slot_key: u64,
  /// File, socket, watch or process handle.
  pub handle: u64,
  /// File offset, or a second scalar argument.
  pub off: u64,
  /// Input buffer address, or the first path address.
  pub addr: u64,
  /// Optional output buffer address; only the filesystem slice sets one.
  pub out_addr: u64,
  /// First extra scalar argument.
  pub arg0: u64,
  /// Second extra scalar argument.
  pub arg1: u64,
  /// Operation selector; the meaning is fixed by the feature module.
  pub op: u16,
  /// Operation specific bit word.
  pub flag: u16,
  /// Input buffer length in bytes.
  pub len: u32,
  /// Output buffer length in bytes.
  pub out_len: u32,
  /// Explicit padding.
  ///
  /// The scalar tail is exactly sixteen bytes, so the C record has no implicit
  /// hole between the two narrow fields and the address fields above them.
  pub _pad: u32,
}

impl BareSubmitItem {
  /// A zeroed descriptor, usable as a fixed buffer initializer.
  pub const EMPTY: Self = Self {
    slot_key: BARE_CTRL_KEY,
    handle: 0,
    off: 0,
    addr: 0,
    out_addr: 0,
    arg0: 0,
    arg1: 0,
    op: 0,
    flag: 0,
    len: 0,
    out_len: 0,
    _pad: 0,
  };
}

assert_size!(BareSubmitItem, 72);
assert_align!(BareSubmitItem, 8);

/// The record has no implicit padding: every byte is a named field.
const _: () = assert!(
  size_of::<BareSubmitItem>() == 7 * size_of::<u64>() + 2 * size_of::<u16>() + 3 * size_of::<u32>()
);

/// Request fields shared by every operation constructor.
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BareReq {
  pub(crate) op: u16,
  pub(crate) flag: u16,
  pub(crate) handle: u64,
  pub(crate) off: u64,
  pub(crate) addr: u64,
  pub(crate) len: u32,
  pub(crate) arg0: u64,
  pub(crate) arg1: u64,
  pub(crate) out_len: u32,
}

/// Result buffer a device writes through the descriptor.
///
/// The buffer lives in its own leaked heap allocation with an explicit
/// alignment and an [`UnsafeCell`] inside, so the table keeps only a raw pointer
/// to it and the device owns the bytes. No `&[MaybeUninit<u8>]` over the
/// device's write target is ever created.
#[cfg(feature = "fs")]
#[repr(align(16))]
pub(crate) struct BareOutBuf(UnsafeCell<[MaybeUninit<u8>; BARE_OUT_BYTE]>);

#[cfg(feature = "fs")]
impl BareOutBuf {
  fn new() -> Self {
    Self(UnsafeCell::new([MaybeUninit::uninit(); BARE_OUT_BYTE]))
  }

  /// Raw pointer to the result cell the device writes.
  ///
  /// # Safety
  ///
  /// `out` must address a live buffer.
  ///
  /// [`UnsafeCell::get`] yields a pointer over the interior-mutable cell, so no
  /// intermediate shared or exclusive reference over the device-owned bytes is
  /// created while a descriptor is in flight.
  #[inline]
  unsafe fn head(out: *mut Self) -> *mut [MaybeUninit<u8>; BARE_OUT_BYTE] {
    // SAFETY: the caller guarantees `out` addresses a live buffer, and only the
    // address of the interior-mutable cell is formed.
    unsafe { (*out).0.get() }
  }
}

/// Outcome of matching one completion against the slot table.
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
enum BareMatch {
  /// The completion armed the slot and optionally retired a waker.
  Done(Option<Waker>),
  /// The slot already held a completion.
  Duplicate,
  /// No live slot owns the key.
  Stale,
  /// The completion freed an orphan left by a cancelled future.
  Orphaned,
}

/// Device slot table built on [`PagedSlab`].
///
/// `PagedSlab` owns the 64-byte in-flight slots, their generations and the
/// reclaimable 4KB pages; this table only tracks the requested capacity and the
/// result buffer every slot index hands to the device.
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
struct BareSlotTable {
  slab: PagedSlab,
  /// Result buffer of every slot index ever handed out.
  #[cfg(feature = "fs")]
  out_li: Vec<Option<NonNull<BareOutBuf>>>,
  cap: usize,
}

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
impl BareSlotTable {
  fn with_cap(cap: usize) -> Self {
    Self {
      slab: PagedSlab::new(),
      #[cfg(feature = "fs")]
      out_li: Vec::new(),
      cap,
    }
  }

  /// Returns the result buffer of `idx`, allocating it on first use.
  ///
  /// The buffer is leaked on purpose: its address reaches the device and must
  /// stay fixed while the slot is in flight. [`Drop for BareSlotTable`] rebuilds
  /// every leaked `Box` exactly once.
  #[cfg(feature = "fs")]
  fn ensure_out(&mut self, idx: u32) -> NonNull<BareOutBuf> {
    let idx = idx as usize;
    if self.out_li.len() <= idx {
      self.out_li.resize(idx + 1, None);
    }
    match self.out_li[idx] {
      Some(out) => out,
      None => {
        let out = NonNull::from(Box::leak(Box::new(BareOutBuf::new())));
        self.out_li[idx] = Some(out);
        out
      }
    }
  }

  fn alloc(&mut self) -> IoResult<u64> {
    if self.slab.live_slot_cnt() >= self.cap {
      return Err(BareError::SlotExhausted.into());
    }
    let key = self.slab.alloc(0, 0);
    Ok(key.encode())
  }

  fn get_mut(&mut self, key: u64) -> Option<&mut InFlightSlot> {
    self.slab.get_checked_mut(SlotKey::decode(key))
  }

  fn out_addr(&self, key: u64) -> u64 {
    #[cfg(feature = "fs")]
    {
      let slot_key = SlotKey::decode(key);
      if self.slab.get_checked(slot_key).is_none() {
        BARE_CTRL_KEY
      } else {
        self
          .out_li
          .get(slot_key.idx as usize)
          .and_then(|out| *out)
          .map_or(BARE_CTRL_KEY, |out| out.as_ptr() as u64)
      }
    }
    #[cfg(not(feature = "fs"))]
    {
      // The network and watch slices stage descriptors without a result
      // record, so the descriptor carries no output buffer.
      let _ = key;
      BARE_CTRL_KEY
    }
  }

  /// Raw pointer to the result cell of the live slot behind `key`.
  #[cfg(feature = "fs")]
  fn out_head(&self, key: u64) -> Option<*mut [MaybeUninit<u8>; BARE_OUT_BYTE]> {
    let slot_key = SlotKey::decode(key);
    self.slab.get_checked(slot_key)?;
    let out = self
      .out_li
      .get(slot_key.idx as usize)
      .and_then(|out| *out)?;
    // SAFETY: `out` came from `ensure_out`, is leaked until the table drops, and
    // the key resolved to a live slot.
    Some(unsafe { BareOutBuf::head(out.as_ptr()) })
  }

  /// Matches one completion against a live slot.
  fn complete(&mut self, key: u64, res: i32, flag: u32) -> BareMatch {
    let slot_key = SlotKey::decode(key);
    let Some(slot) = self.slab.get_checked_mut(slot_key) else {
      return BareMatch::Stale;
    };
    if slot.state() == SlotState::Completed {
      return BareMatch::Duplicate;
    }
    let action = slot.complete(res, flag, false);
    match action {
      CompleteAction::Wake(waker) => BareMatch::Done(Some(waker)),
      CompleteAction::ReleaseSlot => {
        self.slab.free(slot_key);
        BareMatch::Orphaned
      }
      CompleteAction::None => BareMatch::Done(None),
    }
  }

  /// Cancels one operation, keeping its buffer when the board already took the
  /// descriptor.
  ///
  /// A descriptor still in a driver queue is removed and released at once. One
  /// already drained by the board may still be in flight, so the slot becomes an
  /// orphan that keeps the payload alive and frees the slot when the completion
  /// arrives. Every payload that is not handed to the slot is moved into
  /// `drop_li` for the caller to drop after the borrow ends.
  fn cancel(
    &mut self,
    key: u64,
    payload: Option<Box<dyn Any>>,
    in_queue: bool,
    drop_li: &mut Vec<Box<dyn Any>>,
  ) {
    let slot_key = SlotKey::decode(key);
    let Some(state) = self.slab.get_checked(slot_key).map(InFlightSlot::state) else {
      drop_li.extend(payload);
      return;
    };
    if in_queue
      || matches!(
        state,
        SlotState::Completed | SlotState::Orphan | SlotState::OrphanNotif
      )
    {
      drop_li.extend(payload);
      self.slab.free(slot_key);
      return;
    }
    let released = match self.slab.get_checked_mut(slot_key) {
      Some(slot) => match payload {
        Some(payload) => slot.abandon(payload),
        None => slot.abandon_keep_ctx(),
      },
      None => {
        drop_li.extend(payload);
        return;
      }
    };
    if released {
      self.slab.free(slot_key);
    }
  }

  fn poll(&mut self, key: u64, waker: &Waker) -> Option<Poll<(i32, u32)>> {
    let slot = self.get_mut(key)?;
    match slot.state() {
      SlotState::Completed => slot.take_result().map(Poll::Ready),
      SlotState::Free | SlotState::Orphan | SlotState::OrphanNotif => None,
      _ => {
        slot.register_waker(waker);
        Some(Poll::Pending)
      }
    }
  }

  /// Frees one slot, releasing any payload it still keeps alive.
  fn release(&mut self, key: u64) {
    self.slab.free(SlotKey::decode(key));
  }

  fn live_cnt(&self) -> usize {
    self.slab.live_slot_cnt()
  }

  /// Releases fully free pages above the current live water mark and trims the
  /// result-buffer table back to the highest live slot.
  ///
  /// Slot indices are handed out lowest-first, so no later allocation can name an
  /// index above the current live maximum plus one: the trailing buffers are safe
  /// to free, and the table stops growing with the historical peak instead of the
  /// index the busiest period reached.
  fn reclaim_idle(&mut self, now_ns: u64) {
    self.slab.reclaim_idle(now_ns);
    #[cfg(feature = "fs")]
    {
      let keep = self.slab.live_max_idx().map_or(0, |idx| idx as usize + 1);
      while self.out_li.len() > keep {
        if let Some(out) = self.out_li.pop().flatten() {
          // SAFETY: the buffer came from one `Box::leak` in `ensure_out` and its
          // slot index is above every live slot, so no device write can reach it.
          unsafe { drop(Box::from_raw(out.as_ptr())) };
        }
      }
    }
  }
}

/// Rebuilds the leaked result buffers of the filesystem slice exactly once.
#[cfg(feature = "fs")]
impl Drop for BareSlotTable {
  fn drop(&mut self) {
    for out in self.out_li.drain(..).flatten() {
      // SAFETY: every pointer came from one `Box::leak` in `ensure_out` and is
      // rebuilt here exactly once; the slot table never frees it elsewhere.
      unsafe { drop(Box::from_raw(out.as_ptr())) };
    }
  }
}

/// Shared state of one driver.
pub(crate) struct BareInner {
  hook: Arc<dyn BarePlatHook>,
  core: CoreId,
  cfg: DriverCfg,
  /// Domain hooks mounted by the board after construction.
  #[cfg(any(
    feature = "fs",
    feature = "watch",
    feature = "shm",
    feature = "proc",
    feature = "tty",
    feature = "signal"
  ))]
  ext: Cell<BareExtHook>,
  /// Identity of this driver, compared by mount and signal handles.
  #[cfg(any(feature = "watch", feature = "signal"))]
  id: u64,
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  slot: RefCell<BareSlotTable>,
  stage_blk_li: RefCell<Vec<BareSubmitItem>>,
  stage_net_li: RefCell<Vec<BareSubmitItem>>,
  submit_blk_li: RefCell<Vec<BareSubmitItem>>,
  submit_net_li: RefCell<Vec<BareSubmitItem>>,
  wake_gen: Arc<AtomicU64>,
  wake_cnt: Arc<AtomicUsize>,
  stale_cnt: AtomicUsize,
  orphan_cnt: AtomicUsize,
  #[cfg(feature = "watch")]
  pub(crate) watch: RefCell<BareWatchState>,
  #[cfg(feature = "watch")]
  mount: RefCell<BareMountState>,
  #[cfg(feature = "tty")]
  tty_event: RefCell<BareTtyState>,
  #[cfg(feature = "signal")]
  signal_event: RefCell<BareSignalState>,
}

impl BareInner {
  /// Mount-watch state of the driver that owns this inner.
  #[cfg(feature = "watch")]
  #[inline]
  pub(crate) fn mount_state(&self) -> &RefCell<BareMountState> {
    &self.mount
  }

  /// Signal event state of the driver that owns this inner.
  #[cfg(feature = "signal")]
  #[inline]
  pub(crate) fn signal_state(&self) -> &RefCell<BareSignalState> {
    &self.signal_event
  }
}

/// Completion-based driver of a bare-metal board.
///
/// The driver belongs to the core that created it, so it is reference counted
/// with `Rc`; only [`BareWake`] clones cross a core boundary.
pub struct BareDriver {
  inner: Rc<BareInner>,
}

impl BareDriver {
  /// Creates a driver and its wake handle on logical CPU zero.
  pub fn new<H: BarePlatHook>(cfg: &DriverCfg, hook: H) -> IoResult<(Rc<Self>, BareWake)> {
    Self::new_on(cfg, hook, CoreId(0))
  }

  /// Creates a driver and its wake handle on `core`.
  pub fn new_on<H: BarePlatHook>(
    cfg: &DriverCfg,
    hook: H,
    core: CoreId,
  ) -> IoResult<(Rc<Self>, BareWake)> {
    let hook: Arc<dyn BarePlatHook> = Arc::new(hook);
    Self::with_shared_hook(cfg, hook, core)
  }

  /// Creates a driver over a shared hook, so the board side keeps its own
  /// handle for interrupt injection.
  pub fn with_shared_hook(
    cfg: &DriverCfg,
    hook: Arc<dyn BarePlatHook>,
    core: CoreId,
  ) -> IoResult<(Rc<Self>, BareWake)> {
    let wake_gen = Arc::new(AtomicU64::new(0));
    let wake_cnt = Arc::new(AtomicUsize::new(0));
    let inner = BareInner {
      hook: Arc::clone(&hook),
      core,
      cfg: *cfg,
      #[cfg(any(
        feature = "fs",
        feature = "watch",
        feature = "shm",
        feature = "proc",
        feature = "tty",
        feature = "signal"
      ))]
      ext: Cell::new(BareExtHook::default()),
      #[cfg(any(feature = "watch", feature = "signal"))]
      id: DRIVER_SEQ.fetch_add(1, Ordering::Relaxed),
      #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
      slot: RefCell::new(BareSlotTable::with_cap(cfg.sq_cap.max(1) as usize)),
      stage_blk_li: RefCell::new(Vec::new()),
      stage_net_li: RefCell::new(Vec::new()),
      submit_blk_li: RefCell::new(Vec::new()),
      submit_net_li: RefCell::new(Vec::new()),
      wake_gen: Arc::clone(&wake_gen),
      wake_cnt: Arc::clone(&wake_cnt),
      stale_cnt: AtomicUsize::new(0),
      orphan_cnt: AtomicUsize::new(0),
      #[cfg(feature = "watch")]
      watch: RefCell::new(BareWatchState::new()),
      #[cfg(feature = "watch")]
      mount: RefCell::new(BareMountState::new()),
      #[cfg(feature = "tty")]
      tty_event: RefCell::new(BareTtyState::new()),
      #[cfg(feature = "signal")]
      signal_event: RefCell::new(BareSignalState::new()),
    };
    let driver = Rc::new(Self {
      inner: Rc::new(inner),
    });
    let wake = BareWake {
      hook,
      core,
      wake_gen,
      wake_cnt,
    };
    Ok((driver, wake))
  }

  /// Current board time in nanoseconds.
  #[inline]
  pub fn now_ns(&self) -> u64 {
    self.inner.hook.now_ns()
  }

  /// Domain hooks the board has mounted on this driver.
  #[cfg(any(
    feature = "fs",
    feature = "watch",
    feature = "shm",
    feature = "proc",
    feature = "tty",
    feature = "signal"
  ))]
  #[inline]
  pub(crate) fn ext_hook(&self) -> BareExtHook {
    self.inner.ext.get()
  }

  /// Identity a mount or signal handle compares against its owner.
  #[cfg(any(feature = "watch", feature = "signal"))]
  #[inline]
  pub(crate) fn id(&self) -> u64 {
    self.inner.id
  }

  /// Mounts the read-only volume hook behind bulk directory and mount calls.
  #[cfg(any(feature = "fs", feature = "watch"))]
  #[inline]
  pub fn set_blk_volume_hook(&self, hook: &'static dyn BareBlkVolumeHook) {
    let mut ext = self.inner.ext.get();
    ext.blk_vol = Some(hook);
    self.inner.ext.set(ext);
  }

  /// Mounts the reserved physical page pool behind shared memory calls.
  #[cfg(feature = "shm")]
  #[inline]
  pub fn set_shm_hook(&self, hook: &'static dyn BareShmHook) {
    let mut ext = self.inner.ext.get();
    ext.shm = Some(hook);
    self.inner.ext.set(ext);
  }

  /// Mounts the isolated task or address-space hook.
  #[cfg(feature = "proc")]
  #[inline]
  pub fn set_proc_hook(&self, hook: &'static dyn BareProcHook) {
    let mut ext = self.inner.ext.get();
    ext.proc_task = Some(hook);
    self.inner.ext.set(ext);
  }

  /// Mounts the console hook behind terminal calls.
  #[cfg(feature = "tty")]
  #[inline]
  pub fn set_console_hook(&self, hook: &'static dyn BareConsoleHook) {
    let mut ext = self.inner.ext.get();
    ext.console = Some(hook);
    self.inner.ext.set(ext);
  }

  /// Mounts the interrupt bitmap hook behind signal calls.
  #[cfg(feature = "signal")]
  #[inline]
  pub fn set_signal_hook(&self, hook: &'static dyn BareSignalHook) {
    let mut ext = self.inner.ext.get();
    ext.signal = Some(hook);
    self.inner.ext.set(ext);
  }

  /// Weak owner token a mount or signal handle keeps to release its slot when
  /// the handle is dropped without an explicit close.
  #[cfg(any(feature = "watch", feature = "signal"))]
  #[inline]
  pub(crate) fn inner_weak(&self) -> Weak<BareInner> {
    Rc::downgrade(&self.inner)
  }

  /// Mount-watch state of this driver.
  #[cfg(feature = "watch")]
  #[inline]
  pub(crate) fn mount_state(&self) -> &RefCell<BareMountState> {
    self.inner.mount_state()
  }

  /// Console event state of this driver.
  #[cfg(feature = "tty")]
  #[inline]
  pub(crate) fn tty_state(&self) -> &RefCell<BareTtyState> {
    &self.inner.tty_event
  }

  /// Signal event state of this driver.
  #[cfg(feature = "signal")]
  #[inline]
  pub(crate) fn signal_state(&self) -> &RefCell<BareSignalState> {
    self.inner.signal_state()
  }

  /// Number of slots currently owned by an operation.
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
    {
      self.inner.slot.borrow().live_cnt()
    }
    #[cfg(not(any(feature = "fs", feature = "net", feature = "watch")))]
    {
      0
    }
  }

  /// Number of completions that named no live slot.
  #[inline]
  pub fn stale_cnt(&self) -> usize {
    self.inner.stale_cnt.load(Ordering::Relaxed)
  }

  /// Number of cancelled operations whose completion released the slot.
  #[inline]
  pub fn orphan_cnt(&self) -> usize {
    self.inner.orphan_cnt.load(Ordering::Relaxed)
  }

  /// Number of descriptors still waiting for the next flush.
  #[inline]
  pub fn stage_cnt(&self) -> usize {
    self.inner.stage_blk_li.borrow().len() + self.inner.stage_net_li.borrow().len()
  }

  /// Number of descriptors waiting for the board to drain them.
  #[inline]
  pub fn submit_cnt(&self) -> usize {
    self.inner.submit_blk_li.borrow().len() + self.inner.submit_net_li.borrow().len()
  }

  /// Copies block-device descriptors into `out_li` and reports how many were
  /// written.
  ///
  /// The board calls this after [`IoDriver::flush_submit`] and before sleeping.
  /// It must copy every field and every input byte it needs before returning:
  /// a descriptor taken here may belong to an operation whose future is
  /// cancelled before the completion arrives.
  pub fn drain_blk_submit_li(&self, out_li: &mut [BareSubmitItem]) -> usize {
    drain_queue(&self.inner.submit_blk_li, out_li)
  }

  /// Copies network descriptors into `out_li` and reports how many were
  /// written.
  ///
  /// The same copy-before-return rule as [`Self::drain_blk_submit_li`] applies.
  pub fn drain_net_submit_li(&self, out_li: &mut [BareSubmitItem]) -> usize {
    drain_queue(&self.inner.submit_net_li, out_li)
  }

  /// Allocates a slot and stages one operation descriptor.
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  pub(crate) fn submit(&self, queue: BareQueue, req: BareReq) -> IoResult<u64> {
    let mut slot = self.inner.slot.borrow_mut();
    let key = slot.alloc()?;
    // Only block-device operations carry a result record, so a network or watch
    // slot never allocates one.
    #[cfg(feature = "fs")]
    if queue == BareQueue::Blk {
      slot.ensure_out(SlotKey::decode(key).idx);
    }
    let out_addr = slot.out_addr(key);
    drop(slot);
    let item = BareSubmitItem {
      slot_key: key,
      op: req.op,
      flag: req.flag,
      handle: req.handle,
      off: req.off,
      addr: req.addr,
      out_addr,
      arg0: req.arg0,
      arg1: req.arg1,
      len: req.len,
      out_len: req.out_len,
      _pad: 0,
    };
    self.queue_stage(queue, item);
    Ok(key)
  }

  /// Stages a control descriptor that posts no completion.
  ///
  /// A control descriptor owns no slot, so it is the cheapest way to release a
  /// handle that nobody will await, such as a close queued from a destructor.
  #[cfg(any(feature = "fs", feature = "net"))]
  pub(crate) fn submit_ctrl(&self, queue: BareQueue, req: BareReq) {
    let item = BareSubmitItem {
      slot_key: BARE_CTRL_KEY,
      op: req.op,
      flag: req.flag,
      handle: req.handle,
      off: req.off,
      addr: req.addr,
      out_addr: BARE_CTRL_KEY,
      arg0: req.arg0,
      arg1: req.arg1,
      len: req.len,
      out_len: 0,
      _pad: 0,
    };
    self.queue_stage(queue, item);
  }

  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  fn queue_stage(&self, queue: BareQueue, item: BareSubmitItem) {
    match queue {
      BareQueue::Blk => self.inner.stage_blk_li.borrow_mut().push(item),
      BareQueue::Net => self.inner.stage_net_li.borrow_mut().push(item),
    }
  }

  /// Polls the slot behind `key`.
  ///
  /// `None` means the key no longer names a live slot, for example because the
  /// future was dropped and the slot was recycled.
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  pub(crate) fn poll_slot(&self, key: u64, waker: &Waker) -> Poll<Option<(i32, u32)>> {
    match self.inner.slot.borrow_mut().poll(key, waker) {
      Some(Poll::Ready(done)) => Poll::Ready(Some(done)),
      Some(Poll::Pending) => Poll::Pending,
      None => Poll::Ready(None),
    }
  }

  /// Releases the slot behind `key`, ignoring a key that is already gone.
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  pub(crate) fn release_slot(&self, key: u64) {
    self.inner.slot.borrow_mut().release(key);
  }

  /// Cancels one operation and keeps its buffer alive when the board is already
  /// using the descriptor.
  ///
  /// `make` only runs when the descriptor already left the driver queues, so a
  /// cancellation that never orphaned a slot does not allocate an owner token.
  /// The payload is dropped after the slot borrow ends.
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  pub(crate) fn cancel_slot<F>(&self, key: u64, make: F)
  where
    F: FnOnce() -> Option<Box<dyn Any>>,
  {
    let in_queue = self.remove_queued(key);
    let payload = if in_queue { None } else { make() };
    let mut drop_li = Vec::new();
    {
      let mut table = self.inner.slot.borrow_mut();
      table.cancel(key, payload, in_queue, &mut drop_li);
    }
    drop(drop_li);
  }

  /// Removes every queued descriptor of `key` and reports whether one was still
  /// in a driver queue.
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  fn remove_queued(&self, key: u64) -> bool {
    let mut found = false;
    for queue in [
      &self.inner.stage_blk_li,
      &self.inner.stage_net_li,
      &self.inner.submit_blk_li,
      &self.inner.submit_net_li,
    ] {
      let mut queue = queue.borrow_mut();
      let before = queue.len();
      queue.retain(|item| item.slot_key != key);
      found |= queue.len() != before;
    }
    found
  }

  /// Directory-watch state of this driver.
  #[cfg(feature = "watch")]
  #[inline]
  pub(crate) fn watch_state(&self) -> &RefCell<BareWatchState> {
    &self.inner.watch
  }

  /// Copies the fixed-size result the device wrote into the slot.
  ///
  /// Returns `None` when the slot is gone; the caller reads only after a
  /// success completion.
  #[cfg(feature = "fs")]
  pub(crate) fn read_out<T: Copy>(&self, key: u64) -> Option<T> {
    // The buffer guarantees `BARE_OUT_ALIGN` bytes of alignment and
    // `BARE_OUT_BYTE` bytes of room, so an over-sized or over-aligned record
    // must never reach the device in the first place.
    if size_of::<T>() > BARE_OUT_BYTE || align_of::<T>() > BARE_OUT_ALIGN {
      return None;
    }
    let table = self.inner.slot.borrow();
    let head = table.out_head(key)?;
    // SAFETY: the device wrote at least `size_of::<T>()` bytes through the
    // descriptor's `out_addr` before posting a success completion. `head`
    // addresses a live `BARE_OUT_BYTE` cell aligned to
    // `BARE_OUT_ALIGN >= align_of::<T>()`, the slot cannot be reused until the
    // caller releases it after this copy, and `T: Copy` admits a bitwise read
    // of an initialized value.
    Some(unsafe { head.cast::<T>().read() })
  }

  /// Reaps both rings and wakes the futures that completed.
  ///
  /// A turn also drains the board interrupt bitmap, because a task parked on
  /// [`crate::BareDriver::signal_next`] is only polled again through its waker:
  /// the delivery therefore counts as progress and keeps `submit_wait` from
  /// sleeping on an interrupt that already arrived.
  fn reap_once(&self) -> usize {
    let mut done_buf = [BareDoneItem::EMPTY; BARE_REAP_MAX];
    let mut waker_li: Vec<Waker> = Vec::new();
    let mut done_cnt = 0usize;
    loop {
      // A hook must never report more entries than it was given room for; clamp
      // instead of trusting the value and indexing out of bounds.
      let n = self
        .inner
        .hook
        .reap_blk_done_li(&mut done_buf)
        .min(done_buf.len());
      if n == 0 {
        break;
      }
      done_cnt += self.complete_done_li(&done_buf[..n], &mut waker_li);
    }
    loop {
      let n = self
        .inner
        .hook
        .reap_net_done_li(&mut done_buf)
        .min(done_buf.len());
      if n == 0 {
        break;
      }
      done_cnt += self.complete_done_li(&done_buf[..n], &mut waker_li);
    }
    for waker in waker_li {
      waker.wake();
    }
    #[cfg(feature = "signal")]
    {
      done_cnt += self.drain_signal_hook();
    }
    done_cnt
  }

  /// Matches one reaped batch against the slot table.
  fn complete_done_li(&self, done_li: &[BareDoneItem], waker_li: &mut Vec<Waker>) -> usize {
    #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
    {
      let mut table = self.inner.slot.borrow_mut();
      let mut done_cnt = 0usize;
      for item in done_li {
        match table.complete(item.slot_key, item.res, item.flag) {
          BareMatch::Done(waker) => {
            done_cnt += 1;
            if let Some(waker) = waker {
              waker_li.push(waker);
            }
          }
          BareMatch::Duplicate => {}
          BareMatch::Stale => {
            self.inner.stale_cnt.fetch_add(1, Ordering::Relaxed);
          }
          BareMatch::Orphaned => {
            done_cnt += 1;
            self.inner.orphan_cnt.fetch_add(1, Ordering::Relaxed);
          }
        }
      }
      done_cnt
    }
    #[cfg(not(any(feature = "fs", feature = "net", feature = "watch")))]
    {
      let _ = (done_li, waker_li);
      0
    }
  }

  /// Moves staged descriptors of one class to its drainable queue.
  fn flush_queue(
    &self,
    stage: &RefCell<Vec<BareSubmitItem>>,
    submit: &RefCell<Vec<BareSubmitItem>>,
  ) -> usize {
    let mut stage = stage.borrow_mut();
    if stage.is_empty() {
      return 0;
    }
    // The mock honors `sq_cap` on every flush, so the configured board queue
    // depth bounds each batch here too, under the fixed per-call batch size.
    let cap = BARE_BATCH.min(self.inner.cfg.sq_cap.max(1) as usize);
    let take = if self.inner.cfg.submit_all {
      stage.len()
    } else {
      stage.len().min(cap)
    };
    submit.borrow_mut().extend(stage.drain(..take));
    take
  }
}

/// Board-owned descriptors that outlived their driver.
///
/// The counter is image-wide because the driver that incremented it is gone by
/// the time a caller reads it.
static SLOT_LEAK_CNT: AtomicU64 = AtomicU64::new(0);

/// Number of drivers whose slot table was deliberately leaked at teardown.
///
/// A table is leaked only when the driver drops while a descriptor is still with
/// the board: the device may write through the slot and its result buffer after
/// the driver is gone, so freeing them would be a use-after-free. A board that
/// drains every descriptor before dropping its driver never raises this counter.
#[inline]
pub fn slot_leak_cnt() -> u64 {
  SLOT_LEAK_CNT.load(Ordering::Relaxed)
}

impl Drop for BareDriver {
  fn drop(&mut self) {
    #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
    {
      // A descriptor handed to the board keeps writing through the slot and its
      // result buffer until the board posts the completion. Teardown cannot wait
      // for a device, so a table that still owns a slot, or one that a queue has
      // not drained yet, is leaked deliberately: the payloads stay valid for the
      // board and the counter makes the trade observable. A board that drains
      // every queue before dropping the driver pays nothing.
      let pending = {
        let stage = self.inner.stage_blk_li.borrow().len()
          + self.inner.stage_net_li.borrow().len()
          + self.inner.submit_blk_li.borrow().len()
          + self.inner.submit_net_li.borrow().len();
        self.inner.slot.borrow().live_cnt() + stage != 0
      };
      if pending {
        SLOT_LEAK_CNT.fetch_add(1, Ordering::Relaxed);
        let table = {
          let mut slot = self.inner.slot.borrow_mut();
          replace(&mut *slot, BareSlotTable::with_cap(0))
        };
        forget(table);
      }
    }
  }
}

impl Clock for BareDriver {
  #[inline]
  fn now_ns(&self) -> u64 {
    self.now_ns()
  }
}

impl IoDriver for BareDriver {
  type Wake = BareWake;

  const CAP: Cap = {
    let cap = Cap::new(ReactorKind::Bare);
    #[cfg(feature = "fs")]
    let cap = cap.with_direct_io(true);
    #[cfg(feature = "watch")]
    let cap = cap.with_watch(true).with_mount_watch(true);
    #[cfg(feature = "shm")]
    let cap = cap.with_shm(true);
    #[cfg(feature = "proc")]
    let cap = cap.with_proc_spawn(true);
    #[cfg(feature = "tty")]
    let cap = cap.with_tty(true);
    #[cfg(feature = "signal")]
    let cap = cap.with_signal(SignalSet::ALL);
    cap
  };

  /// Reports the compile-time promise minus every capability whose board hook
  /// is not mounted, so a caller never attempts a domain a bare image lacks.
  fn cap(&self) -> Cap {
    let cap = Self::CAP;
    #[cfg(feature = "watch")]
    let cap = if self.ext_hook().blk_vol.is_some() {
      cap
    } else {
      cap.with_mount_watch(false)
    };
    #[cfg(feature = "shm")]
    let cap = cap.with_shm(self.ext_hook().shm.is_some());
    #[cfg(feature = "proc")]
    let cap = cap.with_proc_spawn(self.ext_hook().proc_task.is_some());
    #[cfg(feature = "tty")]
    let cap = cap.with_tty(self.ext_hook().console.is_some());
    #[cfg(feature = "signal")]
    let cap = cap.with_signal(
      self
        .ext_hook()
        .signal
        .map_or(SignalSet::EMPTY, |hook| hook.supported()),
    );
    cap
  }

  fn flush_submit(&self) -> IoResult<usize> {
    let moved = self.flush_queue(&self.inner.stage_blk_li, &self.inner.submit_blk_li);
    Ok(moved + self.flush_queue(&self.inner.stage_net_li, &self.inner.submit_net_li))
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    let _ = self.flush_submit()?;
    let start_ns = self.inner.hook.now_ns();
    let deadline = timeout.map(|dur| start_ns.saturating_add(dur_ns(dur)));
    let mut done_cnt = 0usize;
    loop {
      done_cnt += self.reap_once();
      if done_cnt > 0 {
        return Ok(done_cnt);
      }
      // A wake consumed here belongs to this turn; the loop returns without
      // pretending a completion arrived.
      if self.inner.wake_cnt.swap(0, Ordering::AcqRel) > 0 {
        return Ok(0);
      }
      if let Some(until) = deadline
        && self.inner.hook.now_ns() >= until
      {
        return Ok(0);
      }
      let observed = self.inner.wake_gen.load(Ordering::Acquire);
      // Re-check after reading the generation: a completion or an interrupt
      // that landed in between must not be lost under the following sleep.
      done_cnt += self.reap_once();
      if done_cnt > 0 {
        return Ok(done_cnt);
      }
      if self.inner.wake_gen.load(Ordering::Acquire) != observed {
        // The generation moved between the snapshot and the sleep, so this turn
        // observed the wake. Consume its count as well, otherwise the next turn
        // would return immediately on a wake that was already handled.
        self.inner.wake_cnt.swap(0, Ordering::AcqRel);
        return Ok(0);
      }
      match deadline {
        Some(until) => self.inner.hook.long_sleep_wfi(self.inner.core, Some(until)),
        None => self.inner.hook.long_sleep_wfi(self.inner.core, None),
      }
    }
  }

  fn reclaim_idle(&self) {
    // `PagedSlab` releases only pages whose every slot is free, so an in-flight
    // descriptor can never lose its result buffer or its slot address.
    #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
    self
      .inner
      .slot
      .borrow_mut()
      .reclaim_idle(self.inner.hook.now_ns());
  }

  fn local_wake(&self) -> Self::Wake {
    BareWake {
      hook: Arc::clone(&self.inner.hook),
      core: self.inner.core,
      wake_gen: Arc::clone(&self.inner.wake_gen),
      wake_cnt: Arc::clone(&self.inner.wake_cnt),
    }
  }
}

/// Copies queued descriptors into `out_li`.
fn drain_queue(queue: &RefCell<Vec<BareSubmitItem>>, out_li: &mut [BareSubmitItem]) -> usize {
  let mut queue = queue.borrow_mut();
  let n = queue.len().min(out_li.len());
  for (dst, src) in out_li.iter_mut().zip(queue.drain(..n)) {
    *dst = src;
  }
  n
}

/// Converts a duration to whole nanoseconds, saturating at the `u64` ceiling.
#[inline]
fn dur_ns(dur: Duration) -> u64 {
  dur.as_nanos().min(u128::from(u64::MAX)) as u64
}

/// Wake handle that interrupts one driver from another core or thread.
#[derive(Clone)]
pub struct BareWake {
  hook: Arc<dyn BarePlatHook>,
  core: CoreId,
  wake_gen: Arc<AtomicU64>,
  wake_cnt: Arc<AtomicUsize>,
}

impl RemoteWake for BareWake {
  fn wake(&self) -> IoResult<()> {
    self.wake_gen.fetch_add(1, Ordering::Release);
    self.wake_cnt.fetch_add(1, Ordering::AcqRel);
    self.hook.ipi_wake(self.core);
    Ok(())
  }

  fn wake_from_core(&self, src_core: CoreId) -> IoResult<()> {
    self.wake_gen.fetch_add(1, Ordering::Release);
    self.wake_cnt.fetch_add(1, Ordering::AcqRel);
    if src_core == self.core {
      self.hook.short_wake_sev();
    } else {
      self.hook.ipi_wake(self.core);
    }
    Ok(())
  }
}

/// Topology of a homogeneous bare-metal machine.
///
/// A board with heterogeneous or non-uniform cores builds the list through
/// [`BareTopo::with_cpu_li`]; the default is one performance core, which is the
/// common unikernel image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareTopo {
  cpu_li: Vec<CpuInfo>,
}

impl BareTopo {
  /// Builds the default single-core topology.
  #[inline]
  pub fn new() -> Self {
    let mut cpu_li = Vec::with_capacity(usize::from(BARE_CPU_CNT));
    for id in 0..BARE_CPU_CNT {
      cpu_li.push(CpuInfo {
        id,
        kind: CoreKind::Perf,
        numa: NumaId(0),
        smt_group: id,
      });
    }
    Self { cpu_li }
  }

  /// Builds a topology from a board supplied processor list.
  #[inline]
  pub fn with_cpu_li(cpu_li: Vec<CpuInfo>) -> Self {
    Self { cpu_li }
  }
}

impl Default for BareTopo {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Topology for BareTopo {
  fn probe() -> IoResult<Self> {
    Ok(Self::new())
  }

  #[inline]
  fn allowed_cpu_li(&self) -> &[CpuInfo] {
    &self.cpu_li
  }

  /// Records `cpu` as the core this thread runs on.
  ///
  /// A bare-metal runtime starts one thread per core, so pinning is per-core
  /// identity: the call only publishes the id in that core's own slot for
  /// [`BareTopo::pin_verify`], and two cores pinning concurrently never
  /// overwrite each other. A core id past `PIN_CPU_CAP` has no slot, so the
  /// pin is refused instead of being recorded in the wrong place.
  fn pin_current(cpu: &CpuInfo) -> IoResult<()> {
    let idx = usize::from(cpu.id);
    if idx >= PIN_CPU_CAP as usize {
      return Err(IoError::new(ErrorKind::Unsupported));
    }
    PIN_CPU_LI[idx].store(cpu.id, Ordering::Release);
    Ok(())
  }

  #[inline]
  fn pin_verify(cpu: u16) -> bool {
    let idx = usize::from(cpu);
    idx < PIN_CPU_CAP as usize && PIN_CPU_LI[idx].load(Ordering::Acquire) == cpu
  }
}

/// `Platform` implementation over a [`BarePlatHook`] that is created on start.
///
/// A board whose hook needs runtime arguments constructs [`BareDriver`]
/// directly through [`BareDriver::new_on`] instead.
pub struct BarePlatform<H: BarePlatHook = BareNullHook> {
  _hook: PhantomData<fn() -> H>,
}

impl<H: BarePlatHook + Default> Platform for BarePlatform<H> {
  type Topo = BareTopo;
  type Wake = BareWake;
  type Driver = BareDriver;

  fn probe_topo() -> IoResult<Self::Topo> {
    BareTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<DriverPair<Self::Driver>> {
    BareDriver::new(cfg, H::default())
  }
}
