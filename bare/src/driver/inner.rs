//! Shared state of one driver.

use alloc::{sync::Arc, vec::Vec};
#[cfg(any(
  feature = "fs",
  feature = "watch",
  feature = "shm",
  feature = "proc",
  feature = "tty",
  feature = "signal"
))]
use core::cell::Cell;
use core::{
  cell::RefCell,
  sync::atomic::{AtomicU64, AtomicUsize},
};

use hio_trait::{CoreId, DriverCfg};

use super::item::BareSubmitItem;
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use super::slot::BareSlotTable;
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
#[cfg(feature = "signal")]
use crate::signal::BareSignalState;
#[cfg(feature = "tty")]
use crate::tty::BareTtyState;
#[cfg(feature = "watch")]
use crate::{mount::BareMountState, watch::BareWatchState};

/// Shared state of one driver.
pub(crate) struct BareInner {
  pub(super) hook: Arc<dyn BarePlatHook>,
  pub(super) core: CoreId,
  pub(super) cfg: DriverCfg,
  /// Domain hooks mounted by the board after construction.
  #[cfg(any(
    feature = "fs",
    feature = "watch",
    feature = "shm",
    feature = "proc",
    feature = "tty",
    feature = "signal"
  ))]
  pub(super) ext: Cell<BareExtHook>,
  /// Identity of this driver, compared by mount and signal handles.
  #[cfg(any(feature = "watch", feature = "signal"))]
  pub(super) id: u64,
  #[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
  pub(super) slot: RefCell<BareSlotTable>,
  pub(super) stage_blk_li: RefCell<Vec<BareSubmitItem>>,
  pub(super) stage_net_li: RefCell<Vec<BareSubmitItem>>,
  pub(super) submit_blk_li: RefCell<Vec<BareSubmitItem>>,
  pub(super) submit_net_li: RefCell<Vec<BareSubmitItem>>,
  pub(super) wake_gen: Arc<AtomicU64>,
  pub(super) wake_cnt: Arc<AtomicUsize>,
  pub(super) stale_cnt: AtomicUsize,
  pub(super) orphan_cnt: AtomicUsize,
  #[cfg(feature = "watch")]
  pub(crate) watch: RefCell<BareWatchState>,
  #[cfg(feature = "watch")]
  pub(super) mount: RefCell<BareMountState>,
  #[cfg(feature = "tty")]
  pub(super) tty_event: RefCell<BareTtyState>,
  #[cfg(feature = "signal")]
  pub(super) signal_event: RefCell<BareSignalState>,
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
