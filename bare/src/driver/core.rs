//! Driver handle, its queue plumbing and teardown.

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
use core::mem::{align_of, size_of};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::mem::{forget, replace};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::task::Poll;
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::task::Waker;
use core::{
  cell::RefCell,
  sync::atomic::{AtomicU64, AtomicUsize, Ordering},
};

#[cfg(feature = "fs")]
use hio_slab::SlotKey;
use hio_trait::{CoreId, DriverCfg, IoResult};

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use super::item::BareReq;
#[cfg(feature = "fs")]
use super::item::{BARE_OUT_ALIGN, BARE_OUT_BYTE};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use super::slot::BareSlotTable;
use super::{
  inner::BareInner,
  item::{BARE_CTRL_KEY, BareQueue, BareSubmitItem},
  wake::BareWake,
};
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
use crate::hook::BarePlatHook;
#[cfg(feature = "proc")]
use crate::hook::BareProcHook;
#[cfg(feature = "shm")]
use crate::hook::BareShmHook;
#[cfg(feature = "signal")]
use crate::hook::BareSignalHook;
#[cfg(feature = "watch")]
use crate::mount::BareMountState;
#[cfg(feature = "signal")]
use crate::signal::BareSignalState;
#[cfg(feature = "tty")]
use crate::tty::BareTtyState;
#[cfg(feature = "watch")]
use crate::watch::BareWatchState;

/// Source of driver ids shared by every driver in the image.
///
/// A mount or signal handle carries the id of its owner, so a handle presented
/// to another driver is rejected instead of touching an unrelated slot.
#[cfg(any(feature = "watch", feature = "signal"))]
static DRIVER_SEQ: AtomicU64 = AtomicU64::new(1);

/// Completion-based driver of a bare-metal board.
///
/// The driver belongs to the core that created it, so it is reference counted
/// with `Rc`; only [`BareWake`] clones cross a core boundary.
pub struct BareDriver {
  pub(super) inner: Rc<BareInner>,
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

/// Copies queued descriptors into `out_li`.
fn drain_queue(queue: &RefCell<Vec<BareSubmitItem>>, out_li: &mut [BareSubmitItem]) -> usize {
  let mut queue = queue.borrow_mut();
  let n = queue.len().min(out_li.len());
  for (dst, src) in out_li.iter_mut().zip(queue.drain(..n)) {
    *dst = src;
  }
  n
}
