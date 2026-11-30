#![cfg(target_os = "linux")]

//! Zero-wrapper `io_uring` ring: progressive feature negotiation, shared-ring
//! memory layout and inline timed submission.

use std::{
  ffi::c_void,
  io,
  mem::size_of,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr::{null, null_mut},
  sync::{
    Arc,
    atomic::{AtomicU32, Ordering, fence},
  },
  time::Duration,
};

use hio_trait::{DriverCfg, IoError, IoResult, PollMode, SetupTier};
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
use libc::iovec;
use libc::off_t;

use super::abi::{
  Cqe, DEFAULT_PAGE_SIZE, IO_URING_OP_SUPPORTED, IORING_ENTER_EXT_ARG, IORING_ENTER_GETEVENTS,
  IORING_ENTER_NO_IOWAIT, IORING_ENTER_REGISTERED_RING, IORING_ENTER_SQ_WAKEUP,
  IORING_FEAT_CQE_SKIP, IORING_FEAT_EXT_ARG, IORING_FEAT_NO_IOWAIT, IORING_FEAT_REG_REG_RING,
  IORING_FEAT_SINGLE_MMAP, IORING_OFF_CQ_RING, IORING_OFF_SQ_RING, IORING_OFF_SQES,
  IORING_REGISTER_PROBE, IORING_REGISTER_RING_FDS, IORING_REGISTER_USE_REGISTERED_RING,
  IORING_SETUP_CLAMP, IORING_SETUP_COOP_TASKRUN, IORING_SETUP_CQSIZE, IORING_SETUP_DEFER_TASKRUN,
  IORING_SETUP_IOPOLL, IORING_SETUP_NO_MMAP, IORING_SETUP_NO_SQARRAY, IORING_SETUP_SINGLE_ISSUER,
  IORING_SETUP_SQPOLL, IORING_SETUP_SUBMIT_ALL, IORING_SETUP_TASKRUN_FLAG, IORING_SQ_CQ_OVERFLOW,
  IORING_SQ_NEED_WAKEUP, IORING_SQ_TASKRUN, IORING_UNREGISTER_RING_FDS, IOSQE_IO_LINK,
  IoUringGeteventArg, IoUringParam, IoUringProbe, IoUringRsrcUpdate, KERN_MAX_CQ_ENTRY,
  KERN_MAX_ENTRY, KRING_SIZE, KernelTimespec, PROBE_OP_MAX, Sqe, op_code, sys_io_uring_enter,
  sys_io_uring_register, sys_io_uring_setup,
};
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
use super::abi::{IORING_REGISTER_BUFFERS, IORING_UNREGISTER_BUFFERS};
use crate::wake::WakeInner;

/// Words of the probe bit map, one bit per kernel operation code.
const PROBE_WORD_CNT: usize = 4;

/// Bits of a probe bit-map word.
const PROBE_WORD_BIT: u32 = u64::BITS;

/// Support table built from `IORING_REGISTER_PROBE`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ProbeMap([u64; PROBE_WORD_CNT]);

impl ProbeMap {
  /// Marks `op` as implemented by the kernel.
  #[inline]
  fn set(&mut self, op: u8) {
    let word = usize::from(op) / PROBE_WORD_BIT as usize;
    let bit = u32::from(op) % PROBE_WORD_BIT;
    self.0[word] |= 1u64 << bit;
  }

  /// Reports whether the kernel advertises `op`.
  #[inline]
  pub(crate) fn has(&self, op: u8) -> bool {
    let word = usize::from(op) / PROBE_WORD_BIT as usize;
    let bit = u32::from(op) % PROBE_WORD_BIT;
    self.0[word] & (1u64 << bit) != 0
  }

  /// Builds the table from a filled kernel probe buffer.
  fn from_probe(probe: &IoUringProbe) -> Self {
    let mut map = Self::default();
    let len = usize::from(probe.op_len).min(PROBE_OP_MAX);
    for row in &probe.op_li[..len] {
      if row.flag & IO_URING_OP_SUPPORTED != 0 {
        map.set(row.op);
      }
    }
    map
  }
}

/// One owned memory mapping.
///
/// A zero length marks an interior region of another mapping, which its owner
/// releases instead, so no range is ever unmapped twice.
struct MapRegion {
  /// First byte of the mapping.
  base: *mut c_void,
  /// Bytes mapped, or zero for an interior region.
  len: usize,
}

impl Drop for MapRegion {
  fn drop(&mut self) {
    if self.len != 0 {
      // SAFETY: `base` and `len` are exactly the arguments of one successful
      // `mmap`, and no other live region unmaps that range because interior
      // regions carry a zero length.
      unsafe { libc::munmap(self.base, self.len) };
    }
  }
}

/// Raw ring state shared with the kernel through mapped pages.
pub(crate) struct RawRing {
  /// Descriptor index used by `io_uring_enter`, registered or raw.
  pub enter_fd: RawFd,
  /// Whether the ring descriptor was registered with itself.
  pub ring_registered: bool,
  /// Whether register commands may address the ring by its registered index.
  reg_reg_ring: bool,
  /// Setup flags the kernel accepted.
  pub setup_flag: u32,
  /// Setup tier whose candidate the kernel accepted.
  setup_tier: SetupTier,
  /// Feature bits the kernel reported.
  pub feat_flag: u32,
  /// Submission ring depth the kernel settled on.
  sq_entry_cnt: u32,
  /// Completion ring depth the kernel settled on.
  cq_entry_cnt: u32,
  /// Whether a blocking wait may carry `IORING_ENTER_NO_IOWAIT`.
  pub no_iowait: bool,
  /// Whether a partial submission is retried on the same call.
  submit_all: bool,
  /// Submission queue entry mapping.
  sqe_map: MapRegion,
  /// Ring region holding both queue headers.
  ring_map: MapRegion,
  /// Completion queue region, or an interior alias of `ring_map`.
  cq_map: MapRegion,
  /// First submission queue entry.
  sqe_ptr: *mut Sqe,
  /// Shared submission head cursor.
  sq_head: *const AtomicU32,
  /// Shared submission tail cursor.
  sq_tail: *const AtomicU32,
  /// Shared submission flags word.
  sq_flag: *const AtomicU32,
  /// Shared completion head cursor.
  cq_head: *const AtomicU32,
  /// Shared completion tail cursor.
  cq_tail: *const AtomicU32,
  /// First completion queue entry.
  cqe_ptr: *const Cqe,
  /// Completion ring depth minus one.
  cq_mask: u32,
  /// Submission ring depth minus one.
  sq_mask: u32,
  /// Local next submission tail.
  sq_tail_raw: u32,
  /// Tail value already published to the kernel.
  sq_published: u32,
  /// Last observed submission head cursor.
  ///
  /// The kernel advances this cursor monotonically, so a cached value below the
  /// live one only understates the free space and is refreshed on a full ring.
  cached_sq_head: u32,
  /// Local completion consumer cursor.
  ///
  /// This side is the single consumer, so it owns the cursor and only publishes
  /// it to the kernel after draining the entries it names.
  cq_head_raw: u32,
  /// Operation support table.
  pub probe: ProbeMap,
  /// Ring descriptor and wake state, shared with every wake handle.
  ///
  /// Declared after the mappings so they are released first, while the
  /// descriptor stays open for as long as any clone of the wake handle lives.
  wake_inner: Arc<WakeInner>,
}

/// Setup flags of one capability tier.
///
/// The chain is ordered by [`SetupTier::fallback_li`]; a lower tier drops the
/// newest optional flags so an older kernel still finds a ring it can build.
fn tier_flag(tier: SetupTier) -> u32 {
  match tier {
    // Newest first: every optional memory and issuer flag.
    SetupTier::Auto | SetupTier::SingleIssuer => {
      IORING_SETUP_SINGLE_ISSUER
        | IORING_SETUP_DEFER_TASKRUN
        | IORING_SETUP_TASKRUN_FLAG
        | IORING_SETUP_NO_SQARRAY
        | IORING_SETUP_NO_MMAP
    }
    // 6.5 knows `NO_MMAP` but not `NO_SQARRAY`.
    SetupTier::Taskrun => {
      IORING_SETUP_SINGLE_ISSUER
        | IORING_SETUP_DEFER_TASKRUN
        | IORING_SETUP_TASKRUN_FLAG
        | IORING_SETUP_NO_MMAP
    }
    // 6.6 without the caller-provided memory path.
    SetupTier::TaskrunNoMmap => {
      IORING_SETUP_SINGLE_ISSUER
        | IORING_SETUP_DEFER_TASKRUN
        | IORING_SETUP_TASKRUN_FLAG
        | IORING_SETUP_NO_SQARRAY
    }
    // 6.1-6.4: deferred task work without either memory flag.
    SetupTier::TaskrunNoSqarray => {
      IORING_SETUP_SINGLE_ISSUER | IORING_SETUP_DEFER_TASKRUN | IORING_SETUP_TASKRUN_FLAG
    }
    // Kernels without `DEFER_TASKRUN`: cooperative task work.
    SetupTier::Portable => IORING_SETUP_COOP_TASKRUN | IORING_SETUP_TASKRUN_FLAG,
  }
}

/// Setup flag and thread parameters of one poll mode.
///
/// `SQPOLL` leaves `IORING_SETUP_SQ_AFF` unset: the configuration carries no
/// separate polling core, and pinning the thread to the issuing executor core
/// would make the poller and the loop fight for the same CPU. A caller that
/// really wants a dedicated poller core gets it from the kernel policy, not
/// from an accidental affinity. `IOPOLL` needs no thread. The kernel field is
/// milliseconds although the configuration carries microseconds, so the idle
/// budget is rounded up. User-space busy polling and interrupt waits add no
/// kernel flag.
fn poll_setup(poll_mode: PollMode) -> (u32, u32, u32) {
  match poll_mode {
    PollMode::SqPoll { idle_us } => (IORING_SETUP_SQPOLL, 0, sq_idle_ms(idle_us)),
    PollMode::IoPoll => (IORING_SETUP_IOPOLL, 0, 0),
    PollMode::Interrupt | PollMode::BusyPoll { .. } => (0, 0, 0),
  }
}

/// Converts a microsecond idle budget to the kernel's millisecond field.
#[inline]
fn sq_idle_ms(idle_us: u32) -> u32 {
  idle_us.div_ceil(1_000).max(1)
}

/// Whether another setup candidate may fix `err` for `flag`.
fn retry_setup(err: &IoError, flag: u32) -> bool {
  match err.raw_os_error() {
    Some(libc::EINVAL) => true,
    // Dropping the caller-provided memory tier is the only reason an
    // allocation failure can be fixed by another attempt.
    Some(libc::ENOMEM) => flag & IORING_SETUP_NO_MMAP != 0,
    _ => false,
  }
}

impl RawRing {
  /// Creates a ring from the configured setup tier and polling mode.
  ///
  /// Every tier of [`SetupTier::fallback_li`] is one flag set the kernel can
  /// actually accept: `COOP_TASKRUN` and `DEFER_TASKRUN` are mutually exclusive,
  /// so mixing them would make even a modern kernel reject the very first setup
  /// call. The kernel also refuses `SQPOLL` together with every taskrun flag, so
  /// a polled request uses its own minimal candidate and falls back to the tier
  /// chain when the kernel or the caller's privileges reject it. A failed
  /// `SQPOLL`/`IOPOLL` request therefore never fails the runtime.
  pub(crate) fn new(cfg: &DriverCfg) -> IoResult<Self> {
    let sq_entry_cnt = cfg
      .sq_cap
      .clamp(1, KERN_MAX_ENTRY)
      .checked_next_power_of_two()
      .unwrap_or(KERN_MAX_ENTRY);
    let cq_entry_cnt = ((u64::from(sq_entry_cnt) * u64::from(cfg.cq_mult.max(1)))
      .clamp(u64::from(sq_entry_cnt), u64::from(KERN_MAX_CQ_ENTRY)) as u32)
      .next_power_of_two();
    let geometry = IORING_SETUP_CLAMP | IORING_SETUP_CQSIZE;
    let submit_all = if cfg.submit_all {
      IORING_SETUP_SUBMIT_ALL
    } else {
      0
    };
    let (poll_flag, sq_thread_cpu, sq_thread_idle) = poll_setup(cfg.poll_mode);
    // The kernel rejects `SQPOLL` together with every taskrun flag, so an
    // `SQPOLL` ring keeps its own minimal candidates. `IOPOLL` has no such
    // conflict and tries the ordinary tier chain first, so `DEFER_TASKRUN`,
    // `NO_MMAP` and `NO_SQARRAY` survive whenever the kernel accepts them. A
    // refusal falls through to the interrupt path instead of failing the ring.
    if poll_flag != 0 {
      if cfg.poll_mode == PollMode::IoPoll {
        for &tier in cfg.setup_tier.fallback_li() {
          let flag = tier_flag(tier) | geometry | submit_all | poll_flag;
          if let Ok(mut ring) = Self::try_new(sq_entry_cnt, cq_entry_cnt, flag, 0, 0) {
            ring.setup_tier = tier;
            return Ok(ring);
          }
        }
      }
      for base in [IORING_SETUP_SINGLE_ISSUER, 0] {
        if let Ok(mut ring) = Self::try_new(
          sq_entry_cnt,
          cq_entry_cnt,
          base | geometry | submit_all | poll_flag,
          sq_thread_cpu,
          sq_thread_idle,
        ) {
          ring.setup_tier = if base == 0 {
            SetupTier::Portable
          } else {
            SetupTier::SingleIssuer
          };
          return Ok(ring);
        }
      }
    }
    let mut last_err = None;
    for &tier in cfg.setup_tier.fallback_li() {
      let base = tier_flag(tier) | geometry | submit_all;
      match Self::try_new(sq_entry_cnt, cq_entry_cnt, base, 0, 0) {
        Ok(mut ring) => {
          ring.setup_tier = tier;
          return Ok(ring);
        }
        Err(err) => {
          if !retry_setup(&err, base) {
            return Err(err);
          }
          last_err = Some(err);
        }
      }
    }
    // The plainest configurations are the last resort: cooperative task work
    // without a single issuer, then the bare setup call. Their error describes
    // how far this kernel gets.
    let coop = IORING_SETUP_COOP_TASKRUN | IORING_SETUP_TASKRUN_FLAG;
    let fallback_li = [
      IORING_SETUP_SINGLE_ISSUER | coop | geometry,
      coop | geometry,
      geometry,
    ];
    for flag in fallback_li {
      if flag == (coop | geometry) && !cfg.submit_all {
        // The portable tier already tried this exact cooperative flag set
        // without the optional submit-all hint.
        continue;
      }
      match Self::try_new(sq_entry_cnt, cq_entry_cnt, flag, 0, 0) {
        Ok(mut ring) => {
          ring.setup_tier = SetupTier::Portable;
          return Ok(ring);
        }
        Err(err) => last_err = Some(err),
      }
    }
    Err(last_err.unwrap_or_else(|| IoError::from(io::Error::from_raw_os_error(libc::EINVAL))))
  }

  /// Builds one ring with an exact flag set.
  fn try_new(
    sq_entry_cnt: u32,
    cq_entry_cnt: u32,
    flag: u32,
    sq_thread_cpu: u32,
    sq_thread_idle: u32,
  ) -> IoResult<Self> {
    let no_mmap = flag & IORING_SETUP_NO_MMAP != 0;
    let req_no_sqarray = flag & IORING_SETUP_NO_SQARRAY != 0;
    let mut param = IoUringParam {
      flag,
      cq_entry_cnt,
      sq_thread_cpu,
      sq_thread_idle,
      ..IoUringParam::default()
    };
    let anon = if no_mmap {
      let (sqe_map, ring_map) = map_anon_pair(sq_entry_cnt, cq_entry_cnt, req_no_sqarray)?;
      // Both regions are page-aligned live mappings sized above the requested
      // geometry, and they stay owned by `anon` until the ring is built or this
      // function returns.
      param.sq_off.user_addr = sqe_map.base.addr() as u64;
      param.cq_off.user_addr = ring_map.base.addr() as u64;
      Some((sqe_map, ring_map))
    } else {
      None
    };
    let fd_raw = sys_io_uring_setup(sq_entry_cnt, &raw mut param)?;
    // SAFETY: setup returned a fresh descriptor that no other owner holds.
    let fd = unsafe { OwnedFd::from_raw_fd(fd_raw) };
    // The kernel reports the flags it actually accepted, which decide how the
    // ring regions are laid out.
    let no_sqarray = param.flag & IORING_SETUP_NO_SQARRAY != 0;
    let (sqe_map, ring_map, cq_map) = if let Some((sqe_map, ring_map)) = anon {
      let cq_map = MapRegion {
        base: ring_map.base,
        len: 0,
      };
      (sqe_map, ring_map, cq_map)
    } else {
      let sq_ring_len = if no_sqarray {
        KRING_SIZE
      } else {
        param.sq_off.array as usize + param.sq_entry_cnt as usize * size_of::<u32>()
      };
      let cq_ring_len = param.cq_off.cqe as usize + param.cq_entry_cnt as usize * size_of::<Cqe>();
      if param.feat_flag & IORING_FEAT_SINGLE_MMAP != 0 {
        let ring_map = map_file(&fd, sq_ring_len.max(cq_ring_len), IORING_OFF_SQ_RING)?;
        let cq_map = MapRegion {
          base: ring_map.base,
          len: 0,
        };
        let sqe_map = map_file(
          &fd,
          param.sq_entry_cnt as usize * size_of::<Sqe>(),
          IORING_OFF_SQES,
        )?;
        (sqe_map, ring_map, cq_map)
      } else {
        let ring_map = map_file(&fd, sq_ring_len, IORING_OFF_SQ_RING)?;
        let cq_map = map_file(&fd, cq_ring_len, IORING_OFF_CQ_RING)?;
        let sqe_map = map_file(
          &fd,
          param.sq_entry_cnt as usize * size_of::<Sqe>(),
          IORING_OFF_SQES,
        )?;
        (sqe_map, ring_map, cq_map)
      }
    };
    dont_fork(&sqe_map);
    dont_fork(&ring_map);
    dont_fork(&cq_map);

    let sq_base = ring_map.base;
    let cq_base = cq_map.base;
    let sq_off = param.sq_off;
    let cq_off = param.cq_off;
    // SAFETY: every offset below is one the kernel reported inside the mapped
    // ring regions, so each computed address stays within its mapping and the
    // two mask words are immutable after setup.
    let (sq_mask, cq_mask, sq_head, sq_tail, sq_flag, cq_head, cq_tail, cqe_ptr, sq_array) = unsafe {
      (
        sq_base
          .byte_add(sq_off.ring_mask as usize)
          .cast::<u32>()
          .read(),
        cq_base
          .byte_add(cq_off.ring_mask as usize)
          .cast::<u32>()
          .read(),
        sq_base
          .byte_add(sq_off.head as usize)
          .cast::<AtomicU32>()
          .cast_const(),
        sq_base
          .byte_add(sq_off.tail as usize)
          .cast::<AtomicU32>()
          .cast_const(),
        sq_base
          .byte_add(sq_off.flag as usize)
          .cast::<AtomicU32>()
          .cast_const(),
        cq_base
          .byte_add(cq_off.head as usize)
          .cast::<AtomicU32>()
          .cast_const(),
        cq_base
          .byte_add(cq_off.tail as usize)
          .cast::<AtomicU32>()
          .cast_const(),
        cq_base
          .byte_add(cq_off.cqe as usize)
          .cast::<Cqe>()
          .cast_const(),
        if no_sqarray {
          null_mut()
        } else {
          sq_base.byte_add(sq_off.array as usize).cast::<u32>()
        },
      )
    };
    if !no_sqarray {
      for idx in 0..param.sq_entry_cnt {
        // SAFETY: the SQ index array has one `u32` per entry and `idx` stays
        // below the negotiated depth.
        unsafe { sq_array.add(idx as usize).write(idx) };
      }
    }
    let sqe_ptr = sqe_map.base.cast::<Sqe>();
    let raw_fd = fd.as_raw_fd();
    let (enter_fd, ring_registered, reg_reg_ring) = register_ring_fd(raw_fd, param.feat_flag);
    let probe = run_probe(raw_fd, enter_fd, reg_reg_ring);
    // Cross-ring messages need only the probe entry; a kernel without it keeps
    // using the event descriptor.
    let msg_ring_ok = probe.has(op_code::OP_MSG_RING);
    let wake_inner = Arc::new(WakeInner::new(fd, msg_ring_ok)?);
    Ok(Self {
      enter_fd,
      ring_registered,
      reg_reg_ring,
      setup_flag: param.flag,
      setup_tier: SetupTier::Portable,
      feat_flag: param.feat_flag,
      no_iowait: param.feat_flag & IORING_FEAT_NO_IOWAIT != 0,
      submit_all: param.flag & IORING_SETUP_SUBMIT_ALL != 0,
      sqe_map,
      ring_map,
      cq_map,
      sqe_ptr,
      sq_head,
      sq_tail,
      sq_flag,
      cq_head,
      cq_tail,
      cqe_ptr,
      sq_entry_cnt: param.sq_entry_cnt,
      cq_entry_cnt: param.cq_entry_cnt,
      cq_mask,
      sq_mask,
      sq_tail_raw: 0,
      sq_published: 0,
      cached_sq_head: 0,
      cq_head_raw: 0,
      probe,
      wake_inner,
    })
  }

  /// Runs one register command through the descriptor the kernel expects.
  pub(crate) fn register(&self, op: u32, arg: *const c_void, nr_arg: u32) -> IoResult<i32> {
    let (op, fd) = if self.reg_reg_ring {
      (op | IORING_REGISTER_USE_REGISTERED_RING, self.enter_fd)
    } else {
      (op, self.ring_raw_fd())
    };
    sys_io_uring_register(fd, op, arg, nr_arg)
  }

  /// Registers the `cnt` `iovec` entries at `buf_li` as fixed buffers.
  ///
  /// The file layer registers its scatter/gather pool, while TCP and UDP use
  /// the same table for `SEND_ZC` when it is already registered.
  #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
  pub(crate) fn register_buf_li(&self, buf_li: *const iovec, cnt: u32) -> IoResult<i32> {
    self.register(IORING_REGISTER_BUFFERS, buf_li.cast::<c_void>(), cnt)
  }

  /// Drops every registered fixed buffer.
  #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
  pub(crate) fn unregister_buf_li(&self) -> IoResult<i32> {
    self.register(IORING_UNREGISTER_BUFFERS, null(), 0)
  }

  /// Copies one entry into the submission ring.
  ///
  /// Returns the entry back when the ring has no room, so the caller can retry
  /// after a submission instead of losing the request.
  pub(crate) fn push_sqe(&mut self, sqe: Sqe) -> Result<(), Sqe> {
    // The cached head only moves forward, so a ring that looks full against it
    // may still have room; the shared cursor is read again only in that case.
    if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
      self.cached_sq_head = self.sq_head_load();
      if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
        return Err(sqe);
      }
    }
    let idx = (self.sq_tail_raw & self.sq_mask) as usize;
    // SAFETY: `idx` is inside the SQEs mapping and the slot is free because the
    // distance to the shared head is below the depth. The SQ index array was
    // filled with its identity mapping once at setup, so the slot already
    // points at this entry.
    unsafe { self.sqe_ptr.add(idx).write(sqe) };
    self.sq_tail_raw = self.sq_tail_raw.wrapping_add(1);
    Ok(())
  }

  /// Clears the `IOSQE_IO_LINK` flag of the last staged entry.
  ///
  /// A guarded request whose follower never entered the queue must not chain
  /// onto the next unrelated entry, so a failed deadline push strips the link
  /// flag from the entry it just queued.
  pub(crate) fn clear_last_link_flag(&mut self) {
    debug_assert!(
      self.sq_tail_raw != self.sq_published,
      "no staged entry carries a link flag"
    );
    let idx = (self.sq_tail_raw.wrapping_sub(1) & self.sq_mask) as usize;
    // SAFETY: `idx` names the entry `push_sqe` just staged; it is not published
    // yet and this side is the only writer until the tail is flushed.
    unsafe { (*self.sqe_ptr.add(idx)).flag &= !IOSQE_IO_LINK };
  }

  /// Publishes every staged entry and reports how many were published.
  fn flush_sq(&mut self) -> u32 {
    let pending = self.sq_tail_raw.wrapping_sub(self.sq_published);
    if pending == 0 {
      return 0;
    }
    // SAFETY: `sq_tail` points at the shared tail word for the whole ring
    // lifetime; the Release store makes the entry writes above visible to the
    // kernel before the new tail.
    unsafe { &*self.sq_tail }.store(self.sq_tail_raw, Ordering::Release);
    self.sq_published = self.sq_tail_raw;
    pending
  }

  /// Loads the shared submission head cursor.
  fn sq_head_load(&self) -> u32 {
    // SAFETY: `sq_head` points at the shared head word for the whole ring
    // lifetime; the Acquire load observes the kernel's consumption updates.
    unsafe { &*self.sq_head }.load(Ordering::Acquire)
  }

  /// Reads the shared submission head and keeps it as the local cursor.
  #[inline]
  fn refresh_sq_head(&mut self) -> u32 {
    let head = self.sq_head_load();
    self.cached_sq_head = head;
    head
  }

  /// Number of published entries the kernel has not consumed yet.
  ///
  /// The cached head is never ahead of the kernel head, so the answer is a
  /// conservative upper bound and needs no per-call acquire load. A caller
  /// that submits again rechecks the live cursor before it publishes.
  #[inline]
  pub(crate) fn sq_pending(&self) -> u32 {
    #[cfg(debug_assertions)]
    self.debug_check_cached_head();
    self.sq_published.wrapping_sub(self.cached_sq_head)
  }

  /// Asserts that the cached head never passed the kernel head.
  ///
  /// Only a debug build pays the acquire load; it catches a wrapping comparison
  /// that would otherwise hand out a submission slot the kernel still owns.
  #[cfg(debug_assertions)]
  #[inline]
  fn debug_check_cached_head(&self) {
    let live = self.sq_head_load();
    debug_assert!(
      self.cached_sq_head.wrapping_sub(live) as i32 <= 0,
      "cached submission head passed the kernel head"
    );
  }

  /// Reports whether the kernel asked for an enter to flush task work or an
  /// overflowed completion queue.
  pub(crate) fn needs_cq_flush(&self) -> bool {
    Self::flag_needs_enter(self.sq_flag_load(Ordering::Acquire))
  }

  /// Loads the shared submission flags word with the given ordering.
  #[inline]
  fn sq_flag_load(&self, order: Ordering) -> u32 {
    // SAFETY: `sq_flag` points at the shared submission flags word for the
    // whole ring lifetime.
    unsafe { &*self.sq_flag }.load(order)
  }

  /// Reports whether a submission flags word asks the issuer to enter.
  #[inline]
  fn flag_needs_enter(flag: u32) -> bool {
    flag & (IORING_SQ_CQ_OVERFLOW | IORING_SQ_TASKRUN) != 0
  }

  /// Number of completions the kernel has published but not been consumed.
  pub(crate) fn cq_ready(&self) -> u32 {
    // SAFETY: `cq_tail` addresses the shared completion tail for the whole ring
    // lifetime, and the Acquire load observes the kernel's publication. The
    // local cursor is at most the head the kernel knows because this side is
    // the single consumer and publishes every advance.
    let tail = unsafe { &*self.cq_tail }.load(Ordering::Acquire);
    tail.wrapping_sub(self.cq_head_raw)
  }

  /// Submission entries the kernel has not taken yet.
  #[inline]
  pub(crate) fn sq_free(&self) -> u32 {
    #[cfg(debug_assertions)]
    self.debug_check_cached_head();
    // A cached head below the live one only makes this answer smaller, and the
    // caller still rechecks `push_sqe`, so no submission is ever lost.
    let head = if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
      self.sq_head_load()
    } else {
      self.cached_sq_head
    };
    self
      .sq_entry_cnt
      .wrapping_sub(self.sq_tail_raw.wrapping_sub(head))
  }

  /// Negotiated submission depth.
  #[inline]
  pub(crate) fn sq_cap(&self) -> u32 {
    self.sq_entry_cnt
  }

  /// Negotiated completion depth.
  #[inline]
  pub(crate) fn cq_cap(&self) -> u32 {
    self.cq_entry_cnt
  }

  /// Completion depth as a multiple of the submission depth.
  #[inline]
  pub(crate) fn cq_mult(&self) -> u32 {
    self.cq_cap().div_ceil(self.sq_entry_cnt).max(1)
  }

  /// Setup tier whose candidate the kernel accepted.
  #[inline]
  pub(crate) fn setup_tier(&self) -> SetupTier {
    self.setup_tier
  }

  /// Wait policy the accepted setup flags can honour.
  ///
  /// A rejected kernel poll mode reports `Interrupt`, while user-space busy
  /// polling survives because it only drains completions already in the ring.
  #[inline]
  pub(crate) fn effective_poll_mode(&self, requested: PollMode) -> PollMode {
    if self.setup_flag & IORING_SETUP_SQPOLL != 0 {
      return match requested {
        PollMode::SqPoll { .. } => requested,
        _ => PollMode::Interrupt,
      };
    }
    if self.setup_flag & IORING_SETUP_IOPOLL != 0 {
      return PollMode::IoPoll;
    }
    match requested {
      PollMode::BusyPoll { .. } => requested,
      _ => PollMode::Interrupt,
    }
  }

  /// Entries staged in the ring but not published to the kernel.
  #[inline]
  pub(crate) fn sq_unflushed(&self) -> u32 {
    self.sq_tail_raw.wrapping_sub(self.sq_published)
  }

  /// Whether a successful entry can suppress its own completion.
  #[inline]
  pub(crate) fn cqe_skip(&self) -> bool {
    self.feat_flag & IORING_FEAT_CQE_SKIP != 0
  }

  /// Wake state this ring shares with every handle.
  #[inline]
  pub(crate) fn wake_inner(&self) -> &Arc<WakeInner> {
    &self.wake_inner
  }

  /// Real ring descriptor, even when `io_uring_enter` addresses an index.
  #[inline]
  pub(crate) fn ring_raw_fd(&self) -> RawFd {
    self.wake_inner.ring_fd.as_raw_fd()
  }

  /// Submits what is queued, optionally waits, and reports how many entries the
  /// kernel accepted.
  ///
  /// `wait_nr` zero makes the call non-blocking. A positive relative `timeout`
  /// rides on the same enter through `IORING_ENTER_EXT_ARG` when the kernel
  /// advertises [`IORING_FEAT_EXT_ARG`]; a kernel from before 5.11 instead
  /// submits with a zero-timeout enter and honors the same deadline by polling
  /// the ring descriptor, which costs one extra system call but never returns
  /// `EINVAL` for an argument it does not know. `ETIME` reports an expired
  /// deadline in both forms, so the semantics are identical.
  pub(crate) fn submit_and_wait(
    &mut self,
    wait_nr: u32,
    timeout: Option<Duration>,
  ) -> IoResult<usize> {
    self.flush_sq();
    // A cached head equal to the published tail proves the kernel consumed
    // everything, because the live head lies between the two.
    if self.sq_published == self.cached_sq_head && wait_nr == 0 && !self.needs_cq_flush() {
      return Ok(0);
    }
    let mut submitted = 0usize;
    loop {
      let before_head = self.refresh_sq_head();
      let to_submit = self.sq_published.wrapping_sub(before_head);
      match self.enter_once(to_submit, wait_nr, timeout) {
        Ok(_) => {}
        Err(err) if err.raw_os_error() == Some(libc::ETIME) => {
          // A timeout only ends the wait; the shared head records exactly what
          // the kernel consumed before it started waiting.
          let after_head = self.refresh_sq_head();
          submitted += after_head.wrapping_sub(before_head) as usize;
          return Ok(submitted);
        }
        // The shared head already reflects whatever the kernel consumed, so a
        // failed enter leaves the next call perfectly in sync.
        Err(err) => return Err(err),
      }
      let after_head = self.refresh_sq_head();
      let accepted = after_head.wrapping_sub(before_head) as usize;
      submitted += accepted;
      let pending_now = self.sq_published.wrapping_sub(after_head);
      // A partial submit is retried only when this turn must not wait; with a
      // wait the remaining entries stay published for the next call.
      if wait_nr > 0 || !self.submit_all || pending_now == 0 || accepted == 0 {
        break;
      }
    }
    Ok(submitted)
  }

  /// Issues one `io_uring_enter` with the flags matching the current wait.
  fn enter_once(
    &mut self,
    to_submit: u32,
    wait_nr: u32,
    timeout: Option<Duration>,
  ) -> IoResult<usize> {
    let sqpoll = self.setup_flag & IORING_SETUP_SQPOLL != 0;
    // A polled ring has its own kernel thread watching the shared tail, so an
    // enter only wakes a sleeping thread or waits for completions. The full
    // fence orders the tail store from `flush_sq` before the flags read, which
    // is the sequence liburing relies on to catch a thread that just parked.
    let sq_flag = if sqpoll {
      fence(Ordering::SeqCst);
      self.sq_flag_load(Ordering::Relaxed)
    } else {
      self.sq_flag_load(Ordering::Acquire)
    };
    let cq_flush = Self::flag_needs_enter(sq_flag);
    let mut flag = 0u32;
    if self.ring_registered {
      flag |= IORING_ENTER_REGISTERED_RING;
    }
    if wait_nr > 0 || cq_flush {
      flag |= IORING_ENTER_GETEVENTS;
    }
    if wait_nr > 0 && self.no_iowait {
      flag |= IORING_ENTER_NO_IOWAIT;
    }
    if sqpoll {
      // A sleeping thread only has to be woken when entries are waiting for it;
      // with nothing to submit the tail store above is all the kernel needs.
      if sq_flag & IORING_SQ_NEED_WAKEUP != 0 && to_submit > 0 {
        flag |= IORING_ENTER_SQ_WAKEUP;
      } else if wait_nr == 0 && !cq_flush {
        return Ok(0);
      }
    }
    let timed_wait = timeout.filter(|dur| !dur.is_zero()).filter(|_| wait_nr > 0);
    let Some(dur) = timed_wait else {
      return sys_io_uring_enter(self.enter_fd, to_submit, wait_nr, flag, null(), 0);
    };
    // A kernel from before 5.11 builds the ring fine but rejects every extended
    // argument with `EINVAL`; it advertises its support through
    // `IORING_FEAT_EXT_ARG`, so a timed wait must not carry the argument
    // unconditionally. Without the feature the submission goes in with a
    // zero-timeout enter and the wait moves to the ring descriptor, which is
    // pollable exactly when a completion is queued: same deadline, one extra
    // system call, no capability change for the caller.
    if self.feat_flag & IORING_FEAT_EXT_ARG == 0 {
      // The submit-only enter keeps the flags built above, so a pending
      // completion-queue flush still happens; only the wait moves to the poll.
      let submitted = sys_io_uring_enter(self.enter_fd, to_submit, 0, flag, null(), 0)?;
      // `ETIME` on expiry is exactly what the extended form reports, so the
      // caller maps both results alike.
      Self::poll_ring_fd(self.wake_inner.ring_fd.as_raw_fd(), dur)?;
      return Ok(submitted);
    }
    let mut ts = KernelTimespec::default();
    let mut arg = IoUringGeteventArg::default();
    // A relative timeout may exceed the signed kernel field; clamp instead of
    // wrapping into a negative (and therefore invalid) value.
    ts.tv_sec = dur.as_secs().min(i64::MAX as u64) as i64;
    ts.tv_nsec = i64::from(dur.subsec_nanos());
    arg.ts = (&raw const ts).cast::<c_void>().addr() as u64;
    flag |= IORING_ENTER_EXT_ARG;
    sys_io_uring_enter(
      self.enter_fd,
      to_submit,
      wait_nr,
      flag,
      (&raw const arg).cast::<c_void>(),
      size_of::<IoUringGeteventArg>(),
    )
  }

  /// Waits up to `dur` for a completion on the pollable ring descriptor.
  ///
  /// This is the timed-wait fallback for a kernel without `IORING_FEAT_EXT_ARG`.
  /// The ring descriptor reports readable exactly when a completion is queued, so
  /// `poll(2)` honors the same relative deadline the extended enter argument
  /// would. `ETIME` reports the expiry, exactly like the extended enter, so the
  /// caller maps both results alike.
  fn poll_ring_fd(fd: RawFd, dur: Duration) -> IoResult<()> {
    // A sub-millisecond deadline rounds up instead of degenerating into a
    // non-blocking probe the caller would have to spin on, and a 1.x ms
    // deadline must not truncate down to 1 ms.
    let ms = dur
      .as_nanos()
      .div_ceil(1_000_000)
      .max(1)
      .min(i32::MAX as u128) as libc::c_int;
    let mut pfd = libc::pollfd {
      fd,
      events: libc::POLLIN,
      revents: 0,
    };
    // SAFETY: `pfd` is one initialized poll record for the duration of the call,
    // and the timeout is a plain scalar.
    let rc = unsafe { libc::poll(&raw mut pfd, 1, ms) };
    if rc > 0 {
      return Ok(());
    }
    if rc == 0 {
      return Err(IoError::from(io::Error::from_raw_os_error(libc::ETIME)));
    }
    Err(IoError::from(io::Error::last_os_error()))
  }

  /// Consumes every published completion, passing each entry to `f`.
  pub(crate) fn drain_cqe(&mut self, mut f: impl FnMut(Cqe)) -> usize {
    // The local cursor already equals the head the kernel last saw, so the
    // drain never rereads it from the shared page.
    let head = self.cq_head_raw;
    // SAFETY: `cq_tail` addresses the shared completion tail for the whole ring
    // lifetime, and the Acquire load observes the kernel's publication.
    let tail = unsafe { &*self.cq_tail }.load(Ordering::Acquire);
    let cnt = tail.wrapping_sub(head) as usize;
    for offset in 0..cnt {
      let idx = head.wrapping_add(offset as u32) & self.cq_mask;
      // SAFETY: `idx` is inside the CQ ring and the tail proves the kernel
      // published this entry before the Acquire load above.
      let cqe = unsafe { self.cqe_ptr.add(idx as usize).read() };
      f(cqe);
    }
    if cnt > 0 {
      // SAFETY: the pointer addresses the shared completion head cursor for the
      // whole ring lifetime; the Release store publishes that the entries above
      // were consumed and their slots are reusable.
      unsafe { &*self.cq_head }.store(tail, Ordering::Release);
      self.cq_head_raw = tail;
    }
    cnt
  }
}

/// Registers the ring descriptor with itself, best effort.
///
/// Returns the descriptor `io_uring_enter` must use, whether the registration
/// happened, and whether register commands may address the ring by its index.
fn register_ring_fd(fd: RawFd, feat_flag: u32) -> (RawFd, bool, bool) {
  let mut update = IoUringRsrcUpdate {
    offset: u32::MAX,
    resv: 0,
    data: fd as u64,
  };
  let res = sys_io_uring_register(
    fd,
    IORING_REGISTER_RING_FDS,
    (&raw mut update).cast::<c_void>().cast_const(),
    1,
  );
  if !matches!(res, Ok(1)) {
    return (fd, false, false);
  }
  // From here on register commands address the ring by its registered index,
  // but only when the kernel advertises that path.
  (
    update.offset as RawFd,
    true,
    feat_flag & IORING_FEAT_REG_REG_RING != 0,
  )
}

/// Fills the operation support table, best effort.
fn run_probe(fd: RawFd, enter_fd: RawFd, reg_reg_ring: bool) -> ProbeMap {
  let mut probe = IoUringProbe::zeroed();
  let (op, target) = if reg_reg_ring {
    (
      IORING_REGISTER_PROBE | IORING_REGISTER_USE_REGISTERED_RING,
      enter_fd,
    )
  } else {
    (IORING_REGISTER_PROBE, fd)
  };
  if sys_io_uring_register(
    target,
    op,
    (&raw mut probe).cast::<c_void>().cast_const(),
    PROBE_OP_MAX as u32,
  )
  .is_ok()
  {
    ProbeMap::from_probe(&probe)
  } else {
    ProbeMap::default()
  }
}

impl Drop for RawRing {
  fn drop(&mut self) {
    if self.ring_registered {
      let update = IoUringRsrcUpdate {
        offset: self.enter_fd as u32,
        resv: 0,
        data: 0,
      };
      let _ = self.register(
        IORING_UNREGISTER_RING_FDS,
        (&raw const update).cast::<c_void>(),
        1,
      );
    }
    // The three regions are unmapped by their own drop after this body and
    // before the descriptor closes; naming their bases here keeps the mappings
    // observably part of the ring state.
    let _ = (self.sqe_map.base, self.ring_map.base, self.cq_map.base);
  }
}

/// Reports the page size the kernel maps with.
pub(crate) fn page_size() -> usize {
  // SAFETY: `sysconf` only reads a process-wide constant and has no memory
  // preconditions.
  let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
  if size <= 0 {
    DEFAULT_PAGE_SIZE
  } else {
    size as usize
  }
}

/// Rounds `len` up to a whole number of `page` bytes.
pub(crate) fn round_up_page(len: usize, page: usize) -> usize {
  len.div_ceil(page) * page
}

/// Maps one anonymous shared region the kernel uses as ring memory.
fn map_anon(len: usize) -> IoResult<MapRegion> {
  // SAFETY: an anonymous shared mapping of `len` bytes has no address
  // precondition and returns either a fresh mapping or `MAP_FAILED`.
  let base = unsafe {
    libc::mmap(
      null_mut(),
      len,
      libc::PROT_READ | libc::PROT_WRITE,
      libc::MAP_SHARED | libc::MAP_ANONYMOUS,
      -1,
      0,
    )
  };
  if base == libc::MAP_FAILED {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(MapRegion { base, len })
}

/// Allocates the SQE and ring regions for `IORING_SETUP_NO_MMAP`.
///
/// Each region is page rounded on its own and every allocation is at least one
/// page, so a combined footprint never fits a single page; the two regions are
/// always mapped separately, exactly as liburing does.
fn map_anon_pair(
  sq_entry_cnt: u32,
  cq_entry_cnt: u32,
  no_sqarray: bool,
) -> IoResult<(MapRegion, MapRegion)> {
  let page = page_size();
  let sqe_len = round_up_page(sq_entry_cnt as usize * size_of::<Sqe>(), page);
  let ring_len = round_up_page(
    KRING_SIZE
      + cq_entry_cnt as usize * size_of::<Cqe>()
      + if no_sqarray {
        0
      } else {
        sq_entry_cnt as usize * size_of::<u32>()
      },
    page,
  );
  let sqe_map = map_anon(sqe_len)?;
  let ring_map = map_anon(ring_len)?;
  Ok((sqe_map, ring_map))
}

/// Maps one ring file region.
fn map_file(fd: &OwnedFd, len: usize, offset: off_t) -> IoResult<MapRegion> {
  // SAFETY: `fd` is a live ring descriptor and `len`/`offset` describe a region
  // the kernel exposes through this descriptor; the call returns a fresh
  // mapping or `MAP_FAILED`.
  let base = unsafe {
    libc::mmap(
      null_mut(),
      len,
      libc::PROT_READ | libc::PROT_WRITE,
      libc::MAP_SHARED | libc::MAP_POPULATE,
      fd.as_raw_fd(),
      offset,
    )
  };
  if base == libc::MAP_FAILED {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(MapRegion { base, len })
}

/// Keeps ring memory out of a forked child, best effort.
fn dont_fork(region: &MapRegion) {
  if region.len == 0 {
    return;
  }
  // SAFETY: `region` describes a live mapping owned by this ring for the
  // duration of the call.
  unsafe { libc::madvise(region.base, region.len, libc::MADV_DONTFORK) };
}

#[cfg(test)]
#[path = "../../tests/unit/ring.rs"]
mod test;
