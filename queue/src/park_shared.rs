//! Cross-process `SharedPark` address wait/wake across macOS, Linux, Windows,
//! bare metal and Miri.
//!
//! Each platform uses public OS futex / wait-on-address primitives directly:
//! - macOS 14.4+: `<os/os_sync_wait_on_address.h>` resolved via `dlsym` (`__ulock_wait2` is forbidden)
//! - Linux: `SYS_futex` with `FUTEX_WAIT_BITSET` + monotonic deadline to avoid `EINTR` drift
//! - Windows: `WaitOnAddress` for `ProcessLocal`; the `ShmParkTable` bucket
//!   counter plus a session-local named semaphore for `CrossProcessShared`,
//!   because `WaitOnAddress` cannot cross process address spaces
//! - bare metal: [`BareParkHook`] with `sevl` / `wfe` / `sev` short waits and a
//!   kernel `wfi` + IPI long sleep
//! - Miri: deterministic in-process table verified under Tree Borrows & Strict Provenance

#[cfg(target_arch = "aarch64")]
use core::arch::asm;
#[cfg(not(target_arch = "aarch64"))]
use core::hint::spin_loop;
use core::{
  ptr,
  sync::atomic::{AtomicU32, Ordering, fence},
  time::Duration,
};

#[cfg(all(
  feature = "std",
  not(miri),
  not(target_os = "macos"),
  not(target_os = "linux")
))]
use hio_trait::{ErrorKind, IoError};
use hio_trait::{IoResult, SharedPark, SyncScope, WaitOutcome, assert_align, assert_size};

/// Low half of a `wait_cnt_li` word: waiters registered in the current epoch.
const WAITER_CNT_MASK: u32 = 0xFFFF;
/// Shift from a `wait_cnt_li` word to its waiter epoch.
const WAITER_EPOCH_SHIFT: u32 = 16;
/// High half of a `wait_cnt_li` word: the rotating wait epoch.
const WAITER_EPOCH_MASK: u32 = 0xFFFF;
/// Named-semaphore slots per bucket; `epoch & 15` selects the current slot.
const WAITER_SLOT_CNT: u32 = 16;

/// Packs `(epoch, cnt)` into one `wait_cnt_li` word, wrapping both halves.
#[inline]
const fn waiter_word(epoch: u32, cnt: u32) -> u32 {
  ((epoch & WAITER_EPOCH_MASK) << WAITER_EPOCH_SHIFT) | (cnt & WAITER_CNT_MASK)
}

/// Splits a `wait_cnt_li` word into `(epoch, cnt)`.
#[inline]
const fn unpack_waiter(word: u32) -> (u32, u32) {
  (word >> WAITER_EPOCH_SHIFT, word & WAITER_CNT_MASK)
}

/// Stable hash of a region identifier and relative offset.
///
/// Both processes run the same fixed function over the same little-endian
/// bytes, so the bucket assignment never depends on a heap table or a random
/// seed.
#[inline]
fn region_bucket_hash(region_hash: u64, rel_offset: u64) -> u64 {
  crate::fnv1a64(
    region_hash
      .to_le_bytes()
      .into_iter()
      .chain(rel_offset.to_le_bytes()),
  )
}

/// Fixed shared-memory synchronization table header (`ShmParkTable`).
#[repr(C, align(128))]
pub struct ShmParkTable<const BUCKET: usize = 64> {
  /// Structure magic word (`"HIOPARKT"` little-endian).
  pub magic: u64,
  /// Stable 64-bit `ihash` region identifier bound by the creator.
  pub region_hash: u64,
  /// Per-bucket waiter state partitioned into `BUCKET` slots for Windows fallback.
  ///
  /// Each word packs the rotating epoch in bits `16..32` and the current-epoch
  /// waiter count in bits `0..16`; see [`Self::waiter_epoch`] and
  /// [`Self::waiter_count`].
  pub wait_cnt_li: [AtomicU32; BUCKET],
}

assert_align!(ShmParkTable, 128);
assert_size!(ShmParkTable<4>, 128);

impl<const BUCKET: usize> ShmParkTable<BUCKET> {
  /// Table header magic (`"HIOPARKT"` little-endian).
  pub const MAGIC: u64 = 0x544B_5241_504F_4951;

  /// Rotating named-semaphore slots per bucket; `epoch & 15` selects one.
  pub const SLOT_CNT: u32 = WAITER_SLOT_CNT;

  /// Packs `(epoch, cnt)` into one `wait_cnt_li` word.
  #[inline]
  pub const fn pack_waiter(epoch: u32, cnt: u32) -> u32 {
    waiter_word(epoch, cnt)
  }

  /// Current-epoch waiter count registered on `bucket`.
  #[inline]
  pub fn waiter_count(&self, bucket: usize) -> u32 {
    unpack_waiter(self.wait_cnt_li[bucket].load(Ordering::Acquire)).1
  }

  /// Rotating epoch currently assigned to `bucket`.
  #[inline]
  pub fn waiter_epoch(&self, bucket: usize) -> u32 {
    unpack_waiter(self.wait_cnt_li[bucket].load(Ordering::Acquire)).0
  }

  /// Initializes a fresh table header tagged with `region_hash`.
  pub fn init_in_place(&mut self, region_hash: u64) {
    self.magic = Self::MAGIC;
    self.region_hash = region_hash;
    for slot in &self.wait_cnt_li {
      slot.store(0, Ordering::Release);
    }
  }

  /// True once [`Self::init_in_place`] ran on this header.
  #[inline]
  pub fn is_initialized(&self) -> bool {
    self.magic == Self::MAGIC
  }

  /// Bucket of a region-relative atom offset.
  ///
  /// The `(region_hash, rel_offset)` pair is hashed so two processes mapping
  /// the same physical page to different virtual addresses still agree on the
  /// notification bucket, while unrelated regions stay apart. A local FNV-1a
  /// word keeps the always-compiled bare fallback independent of the optional
  /// `shm` fingerprint dependency.
  #[inline]
  pub fn bucket_of(&self, rel_offset: usize) -> usize {
    (region_bucket_hash(self.region_hash, rel_offset as u64) as usize) % BUCKET
  }
}

/// Borrowed shared-memory synchronization context binding `(table, base_addr)`.
pub struct ShmParkCtx<'a, const BUCKET: usize = 64> {
  /// Pre-mapped table inside the shared region header.
  pub table: &'a ShmParkTable<BUCKET>,
  /// Base virtual address of the mapped shared region in the current process.
  pub base_addr: usize,
}

impl<const BUCKET: usize> ShmParkCtx<'_, BUCKET> {
  /// Relative byte offset of `atom` within this shared mapping.
  #[inline]
  pub fn rel_offset(&self, atom: &AtomicU32) -> Option<usize> {
    ptr::from_ref(atom).addr().checked_sub(self.base_addr)
  }
}

/// Context-bound driver: `ProcessLocal` waits on the mapped address, while on
/// Windows `CrossProcessShared` routes through the region's [`ShmParkTable`]
/// and a session-level named semaphore so unrelated virtual addresses in two
/// processes still notify the same bucket.
///
/// On POSIX and Miri every scope forwards to [`OsSharedPark`] unchanged.
#[cfg(feature = "std")]
impl<const BUCKET: usize> SharedPark for ShmParkCtx<'_, BUCKET> {
  fn wait_u32(
    &self,
    scope: SyncScope,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    if atom.load(Ordering::Acquire) != expected {
      return Ok(WaitOutcome::ValueMismatch);
    }
    if timeout == Some(Duration::ZERO) {
      return Ok(WaitOutcome::TimedOut);
    }
    #[cfg(all(target_os = "windows", not(miri)))]
    let outcome = match scope {
      SyncScope::ProcessLocal => win_impl::wait_local_u32(atom, expected, timeout),
      SyncScope::CrossProcessShared => win_impl::wait_shared_u32(self, atom, expected, timeout),
    };
    #[cfg(not(all(target_os = "windows", not(miri))))]
    let outcome = OsSharedPark.wait_u32(scope, atom, expected, timeout);
    outcome
  }

  fn wake_one(&self, scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    #[cfg(all(target_os = "windows", not(miri)))]
    let res = match scope {
      SyncScope::ProcessLocal => {
        win_impl::wake_local(atom, false);
        Ok(())
      }
      SyncScope::CrossProcessShared => win_impl::wake_shared(self, atom, false),
    };
    #[cfg(not(all(target_os = "windows", not(miri))))]
    let res = OsSharedPark.wake_one(scope, atom);
    res
  }

  fn wake_all(&self, scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    #[cfg(all(target_os = "windows", not(miri)))]
    let res = match scope {
      SyncScope::ProcessLocal => {
        win_impl::wake_local(atom, true);
        Ok(())
      }
      SyncScope::CrossProcessShared => win_impl::wake_shared(self, atom, true),
    };
    #[cfg(not(all(target_os = "windows", not(miri))))]
    let res = OsSharedPark.wake_all(scope, atom);
    res
  }
}

/// Cooperative hooks a bare-metal kernel installs so a parked core can sleep
/// and be woken by an inter-processor interrupt.
pub trait BareParkHook: Send + Sync + 'static {
  /// Index of the calling core, for IPI targeting and diagnostics.
  fn cur_core(&self) -> u16;

  /// Sleeps the calling core until an event or `timeout` elapses.
  ///
  /// A `None` timeout sleeps until [`Self::ipi_wake_all`] or a local `sev`;
  /// `Some` must return by the deadline even without an interrupt.
  fn wait_wfi(&self, timeout: Option<Duration>);

  /// Raises the cross-core wake edge (IPI on `aarch64`, fixed function on x86).
  fn ipi_wake_all(&self);
}

/// Rounds of the event-hint short wait before a bare core enters `wfi`.
const BARE_SPIN_ROUND: usize = 64;

/// `SharedPark` driver for `target_os = "none"` backed by [`BareParkHook`].
///
/// The short wait uses the `aarch64` event register (`sevl` / `wfe` / `sev`),
/// which costs no interrupt, and falls back to [`core::hint::spin_loop`] on
/// `x86_64`. Long sleeps delegate to the kernel hook's `wfi` plus IPI wake.
pub struct BarePark<'a, H: BareParkHook> {
  hook: &'a H,
}

impl<'a, H: BareParkHook> BarePark<'a, H> {
  /// Binds a bare-metal park driver to `hook`.
  #[inline]
  pub const fn new(hook: &'a H) -> Self {
    Self { hook }
  }

  /// Core index reported by the bound hook.
  #[inline]
  pub fn cur_core(&self) -> u16 {
    self.hook.cur_core()
  }

  /// Parks until `*atom != expected`, the timeout elapses, or a wake arrives.
  pub fn wait_u32(
    &self,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> WaitOutcome {
    if atom.load(Ordering::Acquire) != expected {
      return WaitOutcome::ValueMismatch;
    }
    if timeout == Some(Duration::ZERO) {
      return WaitOutcome::TimedOut;
    }
    bare_short_spin(atom, expected);
    // `SeqCst` pairs with the waker's `SeqCst` fence before `sev`: a missed
    // store must not let this core enter `wfi` past an already issued wake.
    if atom.load(Ordering::SeqCst) != expected {
      return WaitOutcome::Woken;
    }
    self.hook.wait_wfi(timeout);
    if atom.load(Ordering::SeqCst) != expected {
      WaitOutcome::Woken
    } else if timeout.is_some() {
      WaitOutcome::TimedOut
    } else {
      WaitOutcome::Woken
    }
  }

  /// Signals a cross-core event; every core rechecks its own atom.
  #[inline]
  pub fn wake_one(&self, _atom: &AtomicU32) {
    // Publish the caller's value store before the event / IPI edge.
    fence(Ordering::SeqCst);
    bare_sev();
    self.hook.ipi_wake_all();
  }

  /// Sibling of [`Self::wake_one`]; a broadcast event also wakes one core.
  #[inline]
  pub fn wake_all(&self, _atom: &AtomicU32) {
    // Publish the caller's value store before the event / IPI edge.
    fence(Ordering::SeqCst);
    bare_sev();
    self.hook.ipi_wake_all();
  }
}

impl<H: BareParkHook> SharedPark for BarePark<'_, H> {
  fn wait_u32(
    &self,
    _scope: SyncScope,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    Ok(self.wait_u32(atom, expected, timeout))
  }

  fn wake_one(&self, _scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    self.wake_one(atom);
    Ok(())
  }

  fn wake_all(&self, _scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    self.wake_all(atom);
    Ok(())
  }
}

/// Bounded event-hint wait shared by the bare-metal driver.
#[inline]
fn bare_short_spin(atom: &AtomicU32, expected: u32) {
  #[cfg(target_arch = "aarch64")]
  {
    // SAFETY: `sevl` is an unprivileged hint that sets the local event register
    // and touches no memory or stack.
    unsafe { asm!("sevl", options(nomem, nostack, preserves_flags)) };
  }
  for _ in 0..BARE_SPIN_ROUND {
    if atom.load(Ordering::Acquire) != expected {
      return;
    }
    #[cfg(target_arch = "aarch64")]
    {
      // SAFETY: `wfe` is an unprivileged hint that waits for an event and
      // touches no memory or stack.
      unsafe { asm!("wfe", options(nomem, nostack, preserves_flags)) };
    }
    #[cfg(not(target_arch = "aarch64"))]
    spin_loop();
  }
}

/// Broadcasts an event to every core on `aarch64`; a no-op elsewhere.
#[inline]
fn bare_sev() {
  #[cfg(target_arch = "aarch64")]
  {
    // SAFETY: `dsb ish` and `sev` are unprivileged instructions that touch no
    // stack. `nomem` is deliberately absent: the barrier orders the caller's
    // shared stores before the event broadcast so a woken core observes them.
    unsafe { asm!("dsb ish", "sev", options(nostack, preserves_flags)) };
  }
}

/// Cross-platform stateless wait-on-address driver implementing [`SharedPark`].
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy, Default)]
pub struct OsSharedPark;

#[cfg(feature = "std")]
impl SharedPark for OsSharedPark {
  fn wait_u32(
    &self,
    scope: SyncScope,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    if atom.load(Ordering::Acquire) != expected {
      return Ok(WaitOutcome::ValueMismatch);
    }
    if timeout == Some(Duration::ZERO) {
      return Ok(WaitOutcome::TimedOut);
    }
    #[cfg(miri)]
    {
      let _ = scope;
      miri_impl::wait_u32(atom, expected, timeout)
    }
    #[cfg(all(target_os = "macos", not(miri)))]
    {
      mac_impl::wait_u32(scope, atom, expected, timeout)
    }
    #[cfg(all(target_os = "linux", not(miri)))]
    {
      linux_impl::wait_u32(scope, atom, expected, timeout)
    }
    #[cfg(all(target_os = "windows", not(miri)))]
    {
      match scope {
        // `WaitOnAddress` sees every thread of this process, whatever address the
        // shared page is mapped at here, so a process-local scope needs no table.
        SyncScope::ProcessLocal => win_impl::wait_local_u32(atom, expected, timeout),
        // A cross-process scope needs the region-bound [`ShmParkCtx`], which a
        // stateless driver cannot provide.
        SyncScope::CrossProcessShared => Err(IoError::new(ErrorKind::Unsupported)),
      }
    }
    #[cfg(all(
      not(miri),
      not(target_os = "macos"),
      not(target_os = "linux"),
      not(target_os = "windows")
    ))]
    {
      let _ = scope;
      Err(IoError::new(ErrorKind::Unsupported))
    }
  }

  fn wake_one(&self, scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    #[cfg(miri)]
    {
      let _ = scope;
      miri_impl::wake_one(atom)
    }
    #[cfg(all(target_os = "macos", not(miri)))]
    {
      mac_impl::wake_one(scope, atom)
    }
    #[cfg(all(target_os = "linux", not(miri)))]
    {
      linux_impl::wake_one(scope, atom)
    }
    #[cfg(all(target_os = "windows", not(miri)))]
    {
      match scope {
        SyncScope::ProcessLocal => {
          win_impl::wake_local(atom, false);
          Ok(())
        }
        SyncScope::CrossProcessShared => Err(IoError::new(ErrorKind::Unsupported)),
      }
    }
    #[cfg(all(
      not(miri),
      not(target_os = "macos"),
      not(target_os = "linux"),
      not(target_os = "windows")
    ))]
    {
      let _ = (scope, atom);
      Err(IoError::new(ErrorKind::Unsupported))
    }
  }

  fn wake_all(&self, scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    #[cfg(miri)]
    {
      let _ = scope;
      miri_impl::wake_all(atom)
    }
    #[cfg(all(target_os = "macos", not(miri)))]
    {
      mac_impl::wake_all(scope, atom)
    }
    #[cfg(all(target_os = "linux", not(miri)))]
    {
      linux_impl::wake_all(scope, atom)
    }
    #[cfg(all(target_os = "windows", not(miri)))]
    {
      match scope {
        SyncScope::ProcessLocal => {
          win_impl::wake_local(atom, true);
          Ok(())
        }
        SyncScope::CrossProcessShared => Err(IoError::new(ErrorKind::Unsupported)),
      }
    }
    #[cfg(all(
      not(miri),
      not(target_os = "macos"),
      not(target_os = "linux"),
      not(target_os = "windows")
    ))]
    {
      let _ = (scope, atom);
      Err(IoError::new(ErrorKind::Unsupported))
    }
  }
}

#[cfg(all(feature = "std", target_os = "windows", not(miri)))]
pub(crate) mod win_impl;

#[cfg(all(feature = "std", target_os = "macos", not(miri)))]
pub(crate) mod mac_impl;

#[cfg(all(feature = "std", target_os = "linux", not(miri)))]
pub(crate) mod linux_impl;

#[cfg(all(
  feature = "std",
  any(
    miri,
    target_os = "macos",
    not(any(target_os = "linux", target_os = "windows"))
  )
))]
pub(crate) mod fallback_impl;

#[cfg(all(feature = "std", miri))]
pub(crate) use fallback_impl as miri_impl;
