//! Cross-core wake handle.

use alloc::sync::Arc;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use hio_trait::{CoreId, IoResult, RemoteWake};

use crate::hook::BarePlatHook;

/// Wake handle that interrupts one driver from another core or thread.
#[derive(Clone)]
pub struct BareWake {
  pub(super) hook: Arc<dyn BarePlatHook>,
  pub(super) core: CoreId,
  pub(super) wake_gen: Arc<AtomicU64>,
  pub(super) wake_cnt: Arc<AtomicUsize>,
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
