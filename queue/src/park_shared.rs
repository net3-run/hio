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
pub(crate) mod win_impl {
  use core::{
    ffi::c_void,
    hint::spin_loop,
    ptr,
    sync::atomic::{AtomicU32, Ordering, fence},
    time::Duration,
  };
  use std::{
    io,
    sync::{Mutex, OnceLock},
    thread,
    time::Instant,
  };

  use hio_trait::{ErrorKind, IoError, IoResult, WaitOutcome};
  use ihash::{HashMap, HashMapExt};

  use super::{ShmParkCtx, WAITER_CNT_MASK, WAITER_SLOT_CNT, unpack_waiter, waiter_word};

  const ERROR_TIMEOUT: u32 = 1460;
  const INFINITE_MS: u32 = u32::MAX;
  const WAIT_OBJECT_0: u32 = 0;
  const WAIT_TIMEOUT: u32 = 258;
  const SYNCHRONIZE: u32 = 0x0010_0000;
  const SEMAPHORE_MODIFY_STATE: u32 = 0x0002;
  /// Finite span honored per deadline; absurd durations saturate here instead
  /// of collapsing into an infinite wait.
  const MAX_WAIT: Duration = Duration::from_secs(u32::MAX as u64);
  /// Room for `Local\hio_park_`, 16 hex digits, `_bucket_slot`, and the NUL.
  const NAME_BUF_LEN: usize = 64;

  #[link(name = "kernel32")]
  unsafe extern "system" {
    fn GetLastError() -> u32;
    fn CreateSemaphoreW(
      attr: *const c_void,
      initial: i32,
      max: i32,
      name: *const u16,
    ) -> *mut c_void;
    fn OpenSemaphoreW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
    fn ReleaseSemaphore(handle: *mut c_void, release: i32, prev: *mut i32) -> i32;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
  }

  #[link(name = "synchronization")]
  unsafe extern "system" {
    fn WaitOnAddress(
      address: *const c_void,
      compare_address: *const c_void,
      address_size: usize,
      dw_milliseconds: u32,
    ) -> i32;
    fn WakeByAddressSingle(address: *const c_void);
    fn WakeByAddressAll(address: *const c_void);
  }

  /// Key of one rotating semaphore: `(region hash, bucket, slot)`.
  type SemKey = (u64, usize, u8);

  /// Per-process cache of `Local\hio_park_<hash>_<bucket>_<slot>` handles.
  static SEM_CACHE: OnceLock<Mutex<HashMap<SemKey, usize>>> = OnceLock::new();

  /// Writes an ASCII decimal `value` into `out`, returning the digit count.
  fn write_dec(out: &mut [u16], mut value: u32) -> usize {
    let mut digit_buf = [0u8; 10];
    let mut digit_cnt = 0;
    loop {
      digit_buf[digit_cnt] = b'0' + (value % 10) as u8;
      digit_cnt += 1;
      value /= 10;
      if value == 0 {
        break;
      }
    }
    for (i, slot) in out.iter_mut().take(digit_cnt).enumerate() {
      *slot = u16::from(digit_buf[digit_cnt - 1 - i]);
    }
    digit_cnt
  }

  /// Writes the NUL-terminated session-local semaphore name for one slot.
  fn build_name(hash: u64, bucket: usize, slot: u8, out: &mut [u16; NAME_BUF_LEN]) {
    const PREFIX: &[u8] = b"Local\\hio_park_";
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut n = 0;
    for &b in PREFIX {
      out[n] = u16::from(b);
      n += 1;
    }
    for shift in (0..16).rev() {
      out[n] = u16::from(HEX[((hash >> (shift * 4)) & 0xf) as usize]);
      n += 1;
    }
    out[n] = u16::from(b'_');
    n += 1;
    n += write_dec(&mut out[n..], u32::try_from(bucket).unwrap_or(u32::MAX));
    out[n] = u16::from(b'_');
    n += 1;
    n += write_dec(&mut out[n..], u32::from(slot));
    out[n] = 0;
  }

  /// Opens or creates the named semaphore for `(hash, bucket, slot)` and caches it.
  fn sem_handle(hash: u64, bucket: usize, slot: u8) -> Option<usize> {
    let cache = SEM_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|poison| poison.into_inner());
    let key: SemKey = (hash, bucket, slot);
    if let Some(&handle) = guard.get(&key) {
      return Some(handle);
    }
    let mut name = [0u16; NAME_BUF_LEN];
    build_name(hash, bucket, slot, &mut name);
    // SAFETY: `name` is NUL-terminated and alive for the call; null attributes
    // request the default security descriptor.
    let mut handle = unsafe { CreateSemaphoreW(ptr::null(), 0, i32::MAX, name.as_ptr()) };
    if handle.is_null() {
      // SAFETY: same live NUL-terminated name; the semaphore already exists.
      handle = unsafe { OpenSemaphoreW(SYNCHRONIZE | SEMAPHORE_MODIFY_STATE, 0, name.as_ptr()) };
    }
    if handle.is_null() {
      return None;
    }
    let cached = handle as usize;
    guard.insert(key, cached);
    Some(cached)
  }

  /// Converts a caller timeout into a deadline, saturating huge spans.
  ///
  /// A finite `Duration` that the platform `Instant` cannot hold is clamped to
  /// the largest representable span instead of degrading to `None`, which the
  /// wait loops would read as "wait forever".
  fn deadline_of(timeout: Option<Duration>) -> Option<Instant> {
    timeout.map(|dur| {
      let now = Instant::now();
      let mut cap = dur.min(MAX_WAIT);
      loop {
        if let Some(deadline) = now.checked_add(cap) {
          return deadline;
        }
        cap /= 2;
      }
    })
  }

  /// Milliseconds left until `deadline` (zero when past), or `None` when unbounded.
  fn remaining_ms(deadline: Option<Instant>) -> Option<u32> {
    deadline.map(|dl| {
      let now = Instant::now();
      if now >= dl {
        return 0;
      }
      u32::try_from(dl.duration_since(now).as_millis().max(1)).unwrap_or(INFINITE_MS - 1)
    })
  }

  /// Process-local wait on the mapped address (`WaitOnAddress`).
  pub(crate) fn wait_local_u32(
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    let addr = ptr::from_ref(atom).cast::<c_void>();
    let deadline = deadline_of(timeout);
    loop {
      if atom.load(Ordering::Acquire) != expected {
        return Ok(WaitOutcome::ValueMismatch);
      }
      if deadline.is_some_and(|dl| Instant::now() >= dl) {
        return Ok(WaitOutcome::TimedOut);
      }
      let ms = remaining_ms(deadline).unwrap_or(INFINITE_MS);
      let cmp = expected;
      // SAFETY: `addr` and `cmp` reference 4-byte live storage for the call.
      let ok = unsafe { WaitOnAddress(addr, ptr::from_ref(&cmp).cast::<c_void>(), 4, ms) };
      if ok != 0 {
        return Ok(WaitOutcome::Woken);
      }
      // SAFETY: reads the thread-local last error right after a failed wait.
      if unsafe { GetLastError() } != ERROR_TIMEOUT {
        // A failed wait cannot make progress; report it instead of spinning.
        return Err(IoError::from(io::Error::last_os_error()));
      }
      if deadline.is_some_and(|dl| Instant::now() >= dl) {
        return Ok(WaitOutcome::TimedOut);
      }
    }
  }

  /// Process-local wake of one or every waiter on the mapped address.
  pub(crate) fn wake_local(atom: &AtomicU32, all: bool) {
    let addr = ptr::from_ref(atom).cast::<c_void>();
    if all {
      // SAFETY: `addr` stays valid for the call.
      unsafe { WakeByAddressAll(addr) };
    } else {
      // SAFETY: `addr` stays valid for the call.
      unsafe { WakeByAddressSingle(addr) };
    }
  }

  /// Bucket of `atom` inside the bound shared region.
  fn bucket_of<const BUCKET: usize>(
    ctx: &ShmParkCtx<'_, BUCKET>,
    atom: &AtomicU32,
  ) -> IoResult<usize> {
    if !ctx.table.is_initialized() {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    let rel = ctx
      .rel_offset(atom)
      .ok_or_else(|| IoError::new(ErrorKind::InvalidInput))?;
    Ok(ctx.table.bucket_of(rel))
  }

  /// Registers this waiter in the current epoch and returns that epoch.
  ///
  /// The count and epoch live in one word, so the CAS either observes the
  /// registration in epoch `E` or retries after a waker advanced to `E + 1`.
  fn register_waiter(cnt_atom: &AtomicU32) -> u32 {
    let mut spin_cnt = 0u32;
    loop {
      let cur = cnt_atom.load(Ordering::SeqCst);
      let (epoch, cnt) = unpack_waiter(cur);
      if cnt == WAITER_CNT_MASK {
        // A full bucket cannot take another waiter; yield until the waker drains it.
        if spin_cnt < 64 {
          spin_cnt += 1;
          spin_loop();
        } else {
          thread::yield_now();
        }
        continue;
      }
      let next = waiter_word(epoch, cnt + 1);
      if cnt_atom
        .compare_exchange_weak(cur, next, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
      {
        return epoch;
      }
    }
  }

  /// Drops this waiter's registration while its epoch is still current.
  ///
  /// Returns `true` when this call decremented the count. A waker that already
  /// advanced the epoch cleared the whole batch, so it must not be decremented
  /// again and this returns `false`.
  fn release_waiter(cnt_atom: &AtomicU32, my_epoch: u32) -> bool {
    let mut cur = cnt_atom.load(Ordering::SeqCst);
    loop {
      let (epoch, cnt) = unpack_waiter(cur);
      if epoch != my_epoch || cnt == 0 {
        return false;
      }
      let next = waiter_word(epoch, cnt - 1);
      match cnt_atom.compare_exchange_weak(cur, next, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => return true,
        Err(observed) => cur = observed,
      }
    }
  }

  /// Leaves a wait without consuming a permit: de-registers in the current
  /// epoch, or reclaims the permit a waker released for a superseded one.
  fn leave_wait(cnt_atom: &AtomicU32, my_epoch: u32, handle: usize) {
    let current = unpack_waiter(cnt_atom.load(Ordering::SeqCst)).0 == my_epoch;
    if current && release_waiter(cnt_atom, my_epoch) {
      return;
    }
    // Either the epoch had already advanced, or it advanced between the check
    // and the CAS. Both mean the waker counted this registration and owes it a
    // permit on `handle`, so take back at most that one.
    // SAFETY: `handle` is a live cached semaphore handle.
    unsafe { WaitForSingleObject(handle as *mut c_void, 0) };
  }

  /// Cross-process shared wait through the region counter plus named semaphore.
  ///
  /// Each `(hash, bucket)` rotates [`ShmParkTable::SLOT_CNT`] semaphores keyed
  /// by `epoch & 15`. A waker first advances the epoch and clears the batch
  /// count, then releases one permit per old-batch waiter on the old slot. Once
  /// a waiter wakes from a superseded slot it always re-registers on the newest
  /// slot, so it can never consume a second permit owed to a same-batch peer.
  pub(crate) fn wait_shared_u32<const BUCKET: usize>(
    ctx: &ShmParkCtx<'_, BUCKET>,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    let bucket = bucket_of(ctx, atom)?;
    let hash = ctx.table.region_hash;
    let cnt_atom = &ctx.table.wait_cnt_li[bucket];
    let deadline = deadline_of(timeout);
    loop {
      let my_epoch = register_waiter(cnt_atom);
      let slot = (my_epoch & (WAITER_SLOT_CNT - 1)) as u8;
      let Some(handle) = sem_handle(hash, bucket, slot) else {
        let _ = release_waiter(cnt_atom, my_epoch);
        return Err(IoError::new(ErrorKind::Unsupported));
      };
      // Recheck after registration: a waker that published before the count
      // increment sees a positive count and releases a permit, so no wake is lost.
      if atom.load(Ordering::SeqCst) != expected {
        leave_wait(cnt_atom, my_epoch, handle);
        return Ok(WaitOutcome::ValueMismatch);
      }
      if deadline.is_some_and(|dl| Instant::now() >= dl) {
        leave_wait(cnt_atom, my_epoch, handle);
        return Ok(WaitOutcome::TimedOut);
      }
      let ms = remaining_ms(deadline).unwrap_or(INFINITE_MS);
      // Wait once on this epoch's slot: re-entering the same semaphore after a
      // spurious wake could steal a permit from a still-parking same-batch peer.
      // SAFETY: `handle` is a live cached semaphore handle.
      let rc = unsafe { WaitForSingleObject(handle as *mut c_void, ms) };
      match rc {
        WAIT_OBJECT_0 => {
          // Still in `my_epoch` means a surplus permit from an earlier round.
          // If the epoch moved on, the waker already cleared this batch.
          let _ = release_waiter(cnt_atom, my_epoch);
          if atom.load(Ordering::Acquire) != expected {
            return Ok(WaitOutcome::Woken);
          }
          // Bucket collision: another address consumed the wake. Re-register on
          // the newest epoch slot instead of draining the old semaphore.
        }
        WAIT_TIMEOUT => {
          let expired = deadline.is_some_and(|dl| Instant::now() >= dl);
          leave_wait(cnt_atom, my_epoch, handle);
          if expired {
            return Ok(WaitOutcome::TimedOut);
          }
        }
        _ => {
          // A failed wait cannot make progress; report it instead of spinning.
          leave_wait(cnt_atom, my_epoch, handle);
          return Err(IoError::from(io::Error::last_os_error()));
        }
      }
    }
  }

  /// Cross-process shared wake of the waiters registered on `atom`'s bucket.
  ///
  /// `wake_one` and `wake_all` advance the bucket epoch and release one permit
  /// per registered waiter rather than a single permit, because two unrelated
  /// addresses can hash into the same bucket: a lone permit could wake the
  /// wrong waiter and strand the target. Waiters that only received a peer's
  /// permit recheck their own value and re-park on the new epoch slot.
  pub(crate) fn wake_shared<const BUCKET: usize>(
    ctx: &ShmParkCtx<'_, BUCKET>,
    atom: &AtomicU32,
    _all: bool,
  ) -> IoResult<()> {
    let bucket = bucket_of(ctx, atom)?;
    let hash = ctx.table.region_hash;
    let cnt_atom = &ctx.table.wait_cnt_li[bucket];
    // Order the caller's value store before the waiter-count transition.
    fence(Ordering::SeqCst);
    loop {
      let cur = cnt_atom.load(Ordering::SeqCst);
      let (epoch, cnt) = unpack_waiter(cur);
      if cnt == 0 {
        return Ok(());
      }
      // Resolve the old slot before the CAS so a failed create cannot lose the wake.
      let Some(handle) = sem_handle(hash, bucket, (epoch & (WAITER_SLOT_CNT - 1)) as u8) else {
        return Err(IoError::new(ErrorKind::Unsupported));
      };
      // Clear the batch and advance the epoch in one step, then release the
      // permits on the superseded slot.
      let next = waiter_word(epoch.wrapping_add(1), 0);
      if cnt_atom
        .compare_exchange_weak(cur, next, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
      {
        continue;
      }
      let release = i32::try_from(cnt).unwrap_or(i32::MAX);
      // SAFETY: `handle` is a live cached semaphore handle with modify access.
      let rc = unsafe { ReleaseSemaphore(handle as *mut c_void, release, ptr::null_mut()) };
      if rc == 0 {
        return Err(IoError::from(io::Error::last_os_error()));
      }
      return Ok(());
    }
  }
}

#[cfg(all(feature = "std", target_os = "macos", not(miri)))]
pub(crate) mod mac_impl {
  use core::{
    ffi::c_void,
    mem::transmute,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
  };
  use std::{io, sync::OnceLock};

  use hio_trait::{ErrorKind, IoError, IoResult, SyncScope, WaitOutcome};
  use libc::{EINTR, ENOENT, ETIMEDOUT, RTLD_DEFAULT, c_char, c_int, dlsym};

  const OS_SYNC_WAIT_ON_ADDRESS_NONE: u32 = 0x0000_0000;
  const OS_SYNC_WAIT_ON_ADDRESS_SHARED: u32 = 0x0000_0001;
  const OS_SYNC_WAKE_BY_ADDRESS_NONE: u32 = 0x0000_0000;
  const OS_SYNC_WAKE_BY_ADDRESS_SHARED: u32 = 0x0000_0001;
  const OS_CLOCK_MACH_ABSOLUTE_TIME: u32 = 32;

  type WaitFn = unsafe extern "C" fn(*mut c_void, u64, usize, u32) -> c_int;
  type WaitDeadlineFn = unsafe extern "C" fn(*mut c_void, u64, usize, u32, u32, u64) -> c_int;
  type WakeFn = unsafe extern "C" fn(*mut c_void, usize, u32) -> c_int;

  #[repr(C)]
  struct MachTimebaseInfo {
    numer: u32,
    denom: u32,
  }

  unsafe extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_timebase_info(info: *mut MachTimebaseInfo) -> c_int;
  }

  #[derive(Clone, Copy)]
  struct ApiTable {
    wait: WaitFn,
    wait_deadline: WaitDeadlineFn,
    wake_any: WakeFn,
    wake_all: WakeFn,
  }

  static API_TABLE: OnceLock<Option<ApiTable>> = OnceLock::new();
  static TIMEBASE: OnceLock<(u32, u32)> = OnceLock::new();

  #[inline]
  fn resolve_sym(name: &[u8]) -> *mut c_void {
    // SAFETY: `name` is static NUL-terminated ASCII resolved from `RTLD_DEFAULT`.
    unsafe { dlsym(RTLD_DEFAULT, name.as_ptr().cast::<c_char>()) }
  }

  fn load_api() -> Option<ApiTable> {
    *API_TABLE.get_or_init(|| {
      let w = resolve_sym(b"os_sync_wait_on_address\0");
      let wd = resolve_sym(b"os_sync_wait_on_address_with_deadline\0");
      let wa = resolve_sym(b"os_sync_wake_by_address_any\0");
      let wal = resolve_sym(b"os_sync_wake_by_address_all\0");
      if w.is_null() || wd.is_null() || wa.is_null() || wal.is_null() {
        return None;
      }
      // SAFETY: pointers returned by `dlsym` preserve function provenance and match `<os/os_sync_wait_on_address.h>`.
      unsafe {
        Some(ApiTable {
          wait: transmute::<*mut c_void, WaitFn>(w),
          wait_deadline: transmute::<*mut c_void, WaitDeadlineFn>(wd),
          wake_any: transmute::<*mut c_void, WakeFn>(wa),
          wake_all: transmute::<*mut c_void, WakeFn>(wal),
        })
      }
    })
  }

  fn timebase_numer_denom() -> (u32, u32) {
    *TIMEBASE.get_or_init(|| {
      let mut info = MachTimebaseInfo { numer: 1, denom: 1 };
      // SAFETY: writable stack struct passed to XNU `mach_timebase_info`.
      let _ = unsafe { mach_timebase_info(&raw mut info) };
      (info.numer.max(1), info.denom.max(1))
    })
  }

  fn compute_abs_deadline(dur: Duration) -> u64 {
    let (numer, denom) = timebase_numer_denom();
    // SAFETY: `mach_absolute_time` reads monotonic CPU tick counter cleanly.
    let now = unsafe { mach_absolute_time() };
    let ns = dur.as_nanos();
    let tick_cnt = (ns.saturating_mul(u128::from(denom)) / u128::from(numer)).max(1);
    let tick_u64 = u64::try_from(tick_cnt).unwrap_or(u64::MAX);
    now.saturating_add(tick_u64).max(1)
  }

  #[inline]
  fn wait_flag(scope: SyncScope) -> u32 {
    match scope {
      SyncScope::ProcessLocal => OS_SYNC_WAIT_ON_ADDRESS_NONE,
      SyncScope::CrossProcessShared => OS_SYNC_WAIT_ON_ADDRESS_SHARED,
    }
  }

  #[inline]
  fn wake_flag(scope: SyncScope) -> u32 {
    match scope {
      SyncScope::ProcessLocal => OS_SYNC_WAKE_BY_ADDRESS_NONE,
      SyncScope::CrossProcessShared => OS_SYNC_WAKE_BY_ADDRESS_SHARED,
    }
  }

  pub(crate) fn has_support() -> bool {
    load_api().is_some()
  }

  pub(crate) fn wait_u32(
    scope: SyncScope,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    let Some(api) = load_api() else {
      return Err(IoError::new(ErrorKind::Unsupported));
    };
    let flag = wait_flag(scope);
    let addr = atom.as_ptr().cast::<c_void>();
    let deadline = timeout.map(compute_abs_deadline);

    loop {
      if atom.load(Ordering::Acquire) != expected {
        return Ok(WaitOutcome::ValueMismatch);
      }
      if let Some(dl) = deadline {
        // SAFETY: monotonic clock query takes no pointers.
        if unsafe { mach_absolute_time() } >= dl {
          return Ok(WaitOutcome::TimedOut);
        }
      }
      let ret = match deadline {
        Some(dl) => {
          // SAFETY: `addr` points to a 4-byte aligned `AtomicU32` alive during wait.
          unsafe {
            (api.wait_deadline)(
              addr,
              u64::from(expected),
              4,
              flag,
              OS_CLOCK_MACH_ABSOLUTE_TIME,
              dl,
            )
          }
        }
        None => {
          // SAFETY: `addr` points to a 4-byte aligned `AtomicU32` alive during wait.
          unsafe { (api.wait)(addr, u64::from(expected), 4, flag) }
        }
      };
      if ret >= 0 {
        return Ok(WaitOutcome::Woken);
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.raw_os_error() {
        Some(ETIMEDOUT) => return Ok(WaitOutcome::TimedOut),
        Some(EINTR) => continue,
        _ => return Err(err),
      }
    }
  }

  pub(crate) fn wake_one(scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    let Some(api) = load_api() else {
      return Err(IoError::new(ErrorKind::Unsupported));
    };
    let addr = atom.as_ptr().cast::<c_void>();
    // SAFETY: `addr` names a live 4-byte aligned `AtomicU32`.
    let ret = unsafe { (api.wake_any)(addr, 4, wake_flag(scope)) };
    if ret == 0 {
      return Ok(());
    }
    let err = IoError::from(io::Error::last_os_error());
    if err.raw_os_error() == Some(ENOENT) {
      return Ok(());
    }
    Err(err)
  }

  pub(crate) fn wake_all(scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    let Some(api) = load_api() else {
      return Err(IoError::new(ErrorKind::Unsupported));
    };
    let addr = atom.as_ptr().cast::<c_void>();
    // SAFETY: `addr` names a live 4-byte aligned `AtomicU32`.
    let ret = unsafe { (api.wake_all)(addr, 4, wake_flag(scope)) };
    if ret == 0 {
      return Ok(());
    }
    let err = IoError::from(io::Error::last_os_error());
    if err.raw_os_error() == Some(ENOENT) {
      return Ok(());
    }
    Err(err)
  }
}

#[cfg(all(feature = "std", target_os = "linux", not(miri)))]
pub(crate) mod linux_impl {
  use core::{
    mem::size_of_val,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
  };
  use std::io;

  use hio_trait::{IoError, IoResult, SyncScope, WaitOutcome};
  use libc::{
    CLOCK_MONOTONIC, EAGAIN, EINTR, ETIMEDOUT, FUTEX_BITSET_MATCH_ANY, FUTEX_WAIT_BITSET,
    FUTEX_WAKE, SYS_futex, c_int, c_long, clock_gettime, syscall, timespec,
  };

  const FUTEX_PRIVATE_FLAG: c_int = 128;
  const FUTEX_WAIT_BITSET_PRIVATE: c_int = FUTEX_WAIT_BITSET | FUTEX_PRIVATE_FLAG;
  const FUTEX_WAKE_PRIVATE: c_int = FUTEX_WAKE | FUTEX_PRIVATE_FLAG;
  const NS_PER_SEC: u64 = 1_000_000_000;

  fn abs_deadline(timeout: Duration) -> timespec {
    let mut ts = timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    // SAFETY: writable stack `timespec` populated from monotonic clock.
    unsafe { clock_gettime(CLOCK_MONOTONIC, &raw mut ts) };
    // `time_t` is 32-bit on some ABIs and 64-bit on others, and `tv_nsec` is a
    // `c_long`; compute in `u64` so the arithmetic is identical on every ABI,
    // then saturate into the platform `time_t` width instead of wrapping.
    // `CLOCK_MONOTONIC` is never negative, so the unsigned view is exact.
    let add_sec = timeout.as_secs();
    let add_nsec = u64::from(timeout.subsec_nanos());
    let base_sec = ts.tv_sec as u64;
    let base_nsec = ts.tv_nsec as u64;
    let sum_nsec = base_nsec.saturating_add(add_nsec);
    let sec = base_sec
      .saturating_add(add_sec)
      .saturating_add(sum_nsec / NS_PER_SEC);
    // `libc::time_t` is deprecated on musl (libc #1848), so derive the signed
    // maximum of the field's own type instead of naming the alias.
    let sec_max = (1_u64 << (size_of_val(&ts.tv_sec) * 8 - 1)) - 1;
    timespec {
      tv_sec: sec.min(sec_max) as _,
      // The remainder is always in `0..NS_PER_SEC`, which fits every `c_long`.
      tv_nsec: (sum_nsec % NS_PER_SEC) as c_long,
    }
  }

  pub(crate) fn wait_u32(
    scope: SyncScope,
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    let op = match scope {
      SyncScope::ProcessLocal => FUTEX_WAIT_BITSET_PRIVATE,
      SyncScope::CrossProcessShared => FUTEX_WAIT_BITSET,
    };
    let dl = timeout.map(abs_deadline);
    loop {
      if atom.load(Ordering::Acquire) != expected {
        return Ok(WaitOutcome::ValueMismatch);
      }
      let ts_ptr = dl.as_ref().map_or(ptr::null(), ptr::from_ref);
      // SAFETY: `SYS_futex` `FUTEX_WAIT_BITSET` inspects `atom` and `ts_ptr`
      // cleanly. Every argument is widened to `c_long` because musl's `syscall`
      // always consumes six `long` values from its `va_list`: passing a pointer
      // or an `i32` where it reads a `long` is undefined behaviour.
      let ret = unsafe {
        syscall(
          SYS_futex,
          atom.as_ptr().addr() as c_long,
          c_long::from(op),
          // `as` rather than `From`: `c_long` is `i32` on 32-bit Linux, and
          // the kernel compares the raw bits, so the signed view is exact.
          expected as c_long,
          ts_ptr.addr() as c_long,
          0 as c_long,
          c_long::from(FUTEX_BITSET_MATCH_ANY),
        )
      };
      if ret == 0 {
        return Ok(WaitOutcome::Woken);
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.raw_os_error() {
        Some(EAGAIN) => return Ok(WaitOutcome::ValueMismatch),
        Some(ETIMEDOUT) => return Ok(WaitOutcome::TimedOut),
        Some(EINTR) => continue,
        _ => return Err(err),
      }
    }
  }

  pub(crate) fn wake_one(scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    let op = match scope {
      SyncScope::ProcessLocal => FUTEX_WAKE_PRIVATE,
      SyncScope::CrossProcessShared => FUTEX_WAKE,
    };
    // SAFETY: wakes up to 1 waiter parked on `atom`; all six arguments are
    // widened to `c_long` so musl's variadic wrapper reads matching slots.
    let ret = unsafe {
      syscall(
        SYS_futex,
        atom.as_ptr().addr() as c_long,
        c_long::from(op),
        1 as c_long,
        0 as c_long,
        0 as c_long,
        0 as c_long,
      )
    };
    if ret < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    Ok(())
  }

  pub(crate) fn wake_all(scope: SyncScope, atom: &AtomicU32) -> IoResult<()> {
    let op = match scope {
      SyncScope::ProcessLocal => FUTEX_WAKE_PRIVATE,
      SyncScope::CrossProcessShared => FUTEX_WAKE,
    };
    // SAFETY: wakes all waiters parked on `atom`; all six arguments are widened
    // to `c_long` so musl's variadic wrapper reads matching slots.
    let ret = unsafe {
      syscall(
        SYS_futex,
        atom.as_ptr().addr() as c_long,
        c_long::from(op),
        c_long::from(c_int::MAX),
        0 as c_long,
        0 as c_long,
        0 as c_long,
      )
    };
    if ret < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    Ok(())
  }
}

#[cfg(all(
  feature = "std",
  any(
    miri,
    target_os = "macos",
    not(any(target_os = "linux", target_os = "windows"))
  )
))]
pub(crate) mod fallback_impl {
  use core::{
    ptr,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
  };
  use std::sync::{Condvar, Mutex};

  use hio_trait::{IoResult, WaitOutcome};

  use crate::pad::CachePad;

  const BUCKET_CNT: usize = 64;
  const BUCKET_MASK: usize = BUCKET_CNT - 1;

  struct ParkBucket {
    waiter_cnt: Mutex<usize>,
    cv: Condvar,
  }

  impl ParkBucket {
    #[expect(
      clippy::disallowed_methods,
      reason = "the macOS/miri fallback has no wait-on-address primitive and parks on a std condvar"
    )]
    const fn new() -> Self {
      Self {
        waiter_cnt: Mutex::new(0),
        cv: Condvar::new(),
      }
    }
  }

  static BUCKET_TBL: [CachePad<ParkBucket>; BUCKET_CNT] =
    [const { CachePad::new(ParkBucket::new()) }; BUCKET_CNT];

  #[inline]
  fn bucket_of(atom: &AtomicU32) -> &'static ParkBucket {
    let idx = (ptr::from_ref(atom).addr() >> 2) & BUCKET_MASK;
    &BUCKET_TBL[idx].0
  }

  pub(crate) fn wait_u32(
    atom: &AtomicU32,
    expected: u32,
    timeout: Option<Duration>,
  ) -> IoResult<WaitOutcome> {
    let entry = bucket_of(atom);
    let mut guard = entry.waiter_cnt.lock().unwrap_or_else(|p| p.into_inner());
    if atom.load(Ordering::Acquire) != expected {
      return Ok(WaitOutcome::ValueMismatch);
    }
    *guard += 1;
    let outcome = match timeout {
      Some(dur) => {
        let (next_g, wait_res) = entry
          .cv
          .wait_timeout(guard, dur)
          .unwrap_or_else(|p| p.into_inner());
        guard = next_g;
        if wait_res.timed_out() {
          WaitOutcome::TimedOut
        } else {
          WaitOutcome::Woken
        }
      }
      None => {
        guard = entry.cv.wait(guard).unwrap_or_else(|p| p.into_inner());
        WaitOutcome::Woken
      }
    };
    *guard -= 1;
    Ok(outcome)
  }

  pub(crate) fn wake_one(atom: &AtomicU32) -> IoResult<()> {
    let entry = bucket_of(atom);
    let guard = entry.waiter_cnt.lock().unwrap_or_else(|p| p.into_inner());
    if *guard > 0 {
      entry.cv.notify_one();
    }
    Ok(())
  }

  pub(crate) fn wake_all(atom: &AtomicU32) -> IoResult<()> {
    let entry = bucket_of(atom);
    let guard = entry.waiter_cnt.lock().unwrap_or_else(|p| p.into_inner());
    if *guard > 0 {
      entry.cv.notify_all();
    }
    Ok(())
  }
}

#[cfg(all(feature = "std", miri))]
pub(crate) use fallback_impl as miri_impl;
