//! Process-local and cross-process tests for `OsSharedPark`, `ShmParkTable`
//! and the bare-metal `BareParkHook` driver.
//!
//! The table bucketing and bare-metal hook state machine are platform
//! independent and run everywhere. The real OS wait-on-address cases run on
//! macOS and Linux, while the Windows tests drive `WaitOnAddress` and the named
//! semaphore bucket path, including the two-address bucket collision case.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real parker threads across cores and spawns a child process for the cross-process case"
)]
use core::{
  ptr,
  sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use std::{
  sync::Arc,
  thread,
  time::{Duration, Instant},
};

#[cfg(any(target_os = "linux", target_os = "macos"))]
use hio_queue::OsSharedPark;
use hio_queue::{BarePark, BareParkHook, ShmParkCtx, ShmParkTable};
use hio_trait::WaitOutcome;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use hio_trait::{SharedPark, SyncScope};

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn shared_park_local_and_timeout() {
  let park = OsSharedPark;
  let atom = Arc::new(AtomicU32::new(1));

  assert_eq!(
    park
      .wait_u32(SyncScope::ProcessLocal, &atom, 99, None)
      .expect("mismatch"),
    WaitOutcome::ValueMismatch
  );
  assert_eq!(
    park
      .wait_u32(SyncScope::ProcessLocal, &atom, 1, Some(Duration::ZERO))
      .expect("zero timeout"),
    WaitOutcome::TimedOut
  );
  assert_eq!(
    park
      .wait_u32(
        SyncScope::ProcessLocal,
        &atom,
        1,
        Some(Duration::from_millis(5))
      )
      .expect("short timeout"),
    WaitOutcome::TimedOut
  );

  let atom_w = Arc::clone(&atom);
  let waker = thread::spawn(move || {
    thread::sleep(Duration::from_millis(10));
    atom_w.store(2, Ordering::Release);
    OsSharedPark
      .wake_all(SyncScope::ProcessLocal, &atom_w)
      .expect("wake_all");
  });

  let outcome = park
    .wait_u32(
      SyncScope::ProcessLocal,
      &atom,
      1,
      Some(Duration::from_secs(2)),
    )
    .expect("woken wait");
  assert!(matches!(
    outcome,
    WaitOutcome::Woken | WaitOutcome::ValueMismatch
  ));
  assert_eq!(atom.load(Ordering::Acquire), 2);
  waker.join().expect("waker thread");
}

#[test]
fn park_table_header_init() {
  let mut tbl: ShmParkTable<4> = ShmParkTable {
    magic: 0,
    region_hash: 0,
    wait_cnt_li: [
      AtomicU32::new(5),
      AtomicU32::new(6),
      AtomicU32::new(7),
      AtomicU32::new(8),
    ],
  };
  tbl.init_in_place(0x1234_5678);
  assert_eq!(tbl.magic, ShmParkTable::<4>::MAGIC);
  assert_eq!(tbl.region_hash, 0x1234_5678);
  for slot in &tbl.wait_cnt_li {
    assert_eq!(slot.load(Ordering::Acquire), 0);
  }
}

#[test]
fn park_table_bucket_and_ctx_rel_offset() {
  let mut tbl: ShmParkTable<8> = ShmParkTable {
    magic: 0,
    region_hash: 0,
    wait_cnt_li: [
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
      AtomicU32::new(0),
    ],
  };
  assert!(!tbl.is_initialized());
  tbl.init_in_place(0xDEAD_BEEF_1234_5678);
  assert!(tbl.is_initialized());
  // The same region-relative offset always maps to one bucket, and every
  // bucket index stays inside the table.
  for rel in [0usize, 4, 64, 4096, 0x1_0000] {
    let bucket = tbl.bucket_of(rel);
    assert_eq!(bucket, tbl.bucket_of(rel), "bucket must be stable");
    assert!(bucket < 8, "bucket out of range");
  }

  let word_li = [
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
  ];
  let base = ptr::from_ref(&word_li[0]).addr();
  let ctx = ShmParkCtx::<8> {
    table: &tbl,
    base_addr: base,
  };
  assert_eq!(ctx.rel_offset(&word_li[0]), Some(0));
  assert_eq!(ctx.rel_offset(&word_li[1]), Some(4));
  assert_eq!(ctx.rel_offset(&word_li[3]), Some(12));
}

/// The per-bucket word packs `(epoch, cnt)` and rotates the semaphore slot, so a
/// spuriously woken waiter re-parks on a fresh slot instead of draining a
/// same-batch peer's permit from the superseded one.
#[test]
fn park_waiter_word_epoch_rotation() {
  const BUCKET: usize = 4;
  let mut tbl: ShmParkTable<BUCKET> = ShmParkTable {
    magic: 0,
    region_hash: 0,
    wait_cnt_li: [const { AtomicU32::new(0) }; BUCKET],
  };
  tbl.init_in_place(0x5A5A_1234_5678_9ABC);

  // Low half carries the count, high half the epoch; out-of-range halves wrap.
  for (epoch, cnt) in [(0, 0), (0, 3), (1, 0xFFFF), (0xFFFF, 7)] {
    let word = ShmParkTable::<BUCKET>::pack_waiter(epoch, cnt);
    tbl.wait_cnt_li[0].store(word, Ordering::Release);
    assert_eq!(tbl.waiter_epoch(0), epoch);
    assert_eq!(tbl.waiter_count(0), cnt);
  }
  let masked = ShmParkTable::<BUCKET>::pack_waiter(0x1_0001, 0x1_0002);
  assert_eq!(masked >> 16, 1);
  assert_eq!(masked & 0xFFFF, 2);
  // Epoch `0xFFFF` wraps to zero while the slot keeps rotating.
  let wrapped = ShmParkTable::<BUCKET>::pack_waiter(0xFFFF_u32.wrapping_add(1), 5);
  assert_eq!(wrapped >> 16, 0);
  assert_eq!(wrapped & 0xFFFF, 5);

  // Two waiters register in epoch 5 and share its slot; the waker clears the
  // batch and advances to epoch 6 before releasing their two permits.
  let slot_cnt = ShmParkTable::<BUCKET>::SLOT_CNT;
  tbl.wait_cnt_li[0].store(ShmParkTable::<BUCKET>::pack_waiter(5, 2), Ordering::Release);
  let old_slot = tbl.waiter_epoch(0) % slot_cnt;
  tbl.wait_cnt_li[0].store(ShmParkTable::<BUCKET>::pack_waiter(6, 0), Ordering::Release);
  assert_eq!(tbl.waiter_count(0), 0);
  let new_slot = tbl.waiter_epoch(0) % slot_cnt;
  assert_ne!(
    old_slot, new_slot,
    "a superseded waiter must move to a new slot"
  );

  // The first woken waiter re-registers in epoch 6; the peer's stale
  // de-registration cannot decrement it because the epochs no longer match.
  tbl.wait_cnt_li[0].store(ShmParkTable::<BUCKET>::pack_waiter(6, 1), Ordering::Release);
  assert_eq!(tbl.waiter_count(0), 1);
  assert_eq!(tbl.waiter_epoch(0), 6);
}

/// Bare-metal hook mock: `wfi` polls the event latch with a real deadline.
struct TestBareHook {
  event: AtomicBool,
}

impl BareParkHook for TestBareHook {
  fn cur_core(&self) -> u16 {
    3
  }

  fn wait_wfi(&self, timeout: Option<Duration>) {
    let start = Instant::now();
    loop {
      if self.event.swap(false, Ordering::AcqRel) {
        return;
      }
      if let Some(dur) = timeout
        && start.elapsed() >= dur
      {
        return;
      }
      thread::sleep(Duration::from_millis(1));
    }
  }

  fn ipi_wake_all(&self) {
    self.event.store(true, Ordering::Release);
  }
}

// The bare wait hint issues the aarch64 `sevl`/`wfe` instructions, which Miri
// cannot interpret; the real-hardware run covers this path.
#[cfg(not(miri))]
#[test]
fn bare_park_wait_wake_and_timeout() {
  let hook = Arc::new(TestBareHook {
    event: AtomicBool::new(false),
  });
  let park = BarePark::new(hook.as_ref());
  assert_eq!(park.cur_core(), 3);

  let atom = Arc::new(AtomicU32::new(1));
  assert_eq!(park.wait_u32(&atom, 99, None), WaitOutcome::ValueMismatch);
  assert_eq!(
    park.wait_u32(&atom, 1, Some(Duration::ZERO)),
    WaitOutcome::TimedOut
  );
  assert_eq!(
    park.wait_u32(&atom, 1, Some(Duration::from_millis(2))),
    WaitOutcome::TimedOut
  );

  let atom_w = Arc::clone(&atom);
  let hook_w = Arc::clone(&hook);
  let waker = thread::spawn(move || {
    thread::sleep(Duration::from_millis(10));
    atom_w.store(2, Ordering::Release);
    BarePark::new(hook_w.as_ref()).wake_all(&atom_w);
  });
  assert_eq!(
    park.wait_u32(&atom, 1, Some(Duration::from_secs(2))),
    WaitOutcome::Woken
  );
  assert_eq!(atom.load(Ordering::Acquire), 2);
  waker.join().expect("bare waker thread");
}

#[cfg(all(any(target_os = "linux", target_os = "macos"), not(miri)))]
#[test]
fn shared_park_cross_process_mmap_wakeup() {
  use core::{ptr, slice::from_raw_parts};
  use std::{
    env,
    fs::{OpenOptions, remove_file},
    os::fd::AsRawFd,
    process::{self, Command},
  };

  use libc::{MAP_FAILED, MAP_SHARED, PROT_READ, PROT_WRITE, mmap, munmap};

  const CHILD_ENV: &str = "HIO_PARK_CHILD_FILE";
  if let Ok(child_path) = env::var(CHILD_ENV) {
    let f = OpenOptions::new()
      .read(true)
      .write(true)
      .open(&child_path)
      .expect("child open shm");
    // SAFETY: maps shared 4KB header owned by parent test process.
    let ptr = unsafe {
      mmap(
        ptr::null_mut(),
        4096,
        PROT_READ | PROT_WRITE,
        MAP_SHARED,
        f.as_raw_fd(),
        0,
      )
    };
    assert_ne!(ptr, MAP_FAILED);
    // SAFETY: mapped region begins with two shared `AtomicU32` words.
    let word_li = unsafe { from_raw_parts(ptr.cast::<AtomicU32>(), 2) };
    // Signal child ready (`word[0] = 1`), wait for parent ping (`word[1] == 0 -> 1`).
    word_li[0].store(1, Ordering::Release);
    let _ = OsSharedPark.wake_all(SyncScope::CrossProcessShared, &word_li[0]);
    let res = OsSharedPark
      .wait_u32(
        SyncScope::CrossProcessShared,
        &word_li[1],
        0,
        Some(Duration::from_secs(3)),
      )
      .expect("child wait");
    assert!(matches!(
      res,
      WaitOutcome::Woken | WaitOutcome::ValueMismatch
    ));
    assert_eq!(word_li[1].load(Ordering::Acquire), 77);
    // Acknowledge completion on `word[0] = 2`.
    word_li[0].store(2, Ordering::Release);
    OsSharedPark
      .wake_all(SyncScope::CrossProcessShared, &word_li[0])
      .expect("child wake parent");
    // SAFETY: unmap shared region before child exit.
    unsafe {
      let _ = munmap(ptr, 4096);
    }
    return;
  }

  let path = env::temp_dir().join(format!("hio_park_xproc_{}", process::id()));
  let f = OpenOptions::new()
    .read(true)
    .write(true)
    .create(true)
    .truncate(true)
    .open(&path)
    .expect("parent open shm");
  f.set_len(4096).expect("set_len");
  // SAFETY: maps 4KB page shared with child subprocess.
  let ptr = unsafe {
    mmap(
      ptr::null_mut(),
      4096,
      PROT_READ | PROT_WRITE,
      MAP_SHARED,
      f.as_raw_fd(),
      0,
    )
  };
  assert_ne!(ptr, MAP_FAILED);
  // SAFETY: mapped region stores shared `[AtomicU32; 2]`.
  let word_li = unsafe { from_raw_parts(ptr.cast::<AtomicU32>(), 2) };
  word_li[0].store(0, Ordering::Release);
  word_li[1].store(0, Ordering::Release);

  let exe = env::current_exe().expect("current_exe");
  let mut child = Command::new(exe)
    .env(CHILD_ENV, &path)
    .arg("--exact")
    .arg("shared_park_cross_process_mmap_wakeup")
    .spawn()
    .expect("spawn child");

  let w_ready = OsSharedPark
    .wait_u32(
      SyncScope::CrossProcessShared,
      &word_li[0],
      0,
      Some(Duration::from_secs(3)),
    )
    .expect("wait child ready");
  assert!(matches!(
    w_ready,
    WaitOutcome::Woken | WaitOutcome::ValueMismatch
  ));
  assert!(word_li[0].load(Ordering::Acquire) >= 1);

  word_li[1].store(77, Ordering::Release);
  OsSharedPark
    .wake_all(SyncScope::CrossProcessShared, &word_li[1])
    .expect("wake child");

  let w_done = OsSharedPark
    .wait_u32(
      SyncScope::CrossProcessShared,
      &word_li[0],
      1,
      Some(Duration::from_secs(3)),
    )
    .expect("wait child done");
  assert!(matches!(
    w_done,
    WaitOutcome::Woken | WaitOutcome::ValueMismatch
  ));
  assert_eq!(word_li[0].load(Ordering::Acquire), 2);

  let status = child.wait().expect("wait child exit");
  assert!(status.success());

  // SAFETY: unmap shared region before removing file.
  unsafe {
    let _ = munmap(ptr, 4096);
  }
  let _ = remove_file(path);
}

#[cfg(windows)]
mod win_park {
  use core::{
    ptr,
    sync::atomic::{AtomicU32, Ordering},
  };
  use std::{
    thread,
    time::{Duration, Instant},
  };

  use hio_queue::{ShmParkCtx, ShmParkTable};
  use hio_trait::{SharedPark, SyncScope, WaitOutcome};

  /// Bucket count of the default [`ShmParkTable`] layout.
  const BUCKET: usize = 64;
  /// Addressable words, comfortably more than four per bucket.
  const WORD_CNT: usize = 256;
  /// Generous bound for a waiter to register or complete.
  const WAIT_BUDGET: Duration = Duration::from_secs(5);

  /// Table plus addressable words laid out like a mapped shared region.
  struct WinRegion {
    table: ShmParkTable<BUCKET>,
    word_li: Box<[AtomicU32; WORD_CNT]>,
  }

  impl WinRegion {
    fn new(region_hash: u64) -> Self {
      let mut table = ShmParkTable::<BUCKET> {
        magic: 0,
        region_hash: 0,
        wait_cnt_li: [const { AtomicU32::new(0) }; BUCKET],
      };
      table.init_in_place(region_hash);
      Self {
        table,
        word_li: Box::new([const { AtomicU32::new(0) }; WORD_CNT]),
      }
    }

    fn word(&self, idx: usize) -> &AtomicU32 {
      &self.word_li[idx]
    }

    fn base_addr(&self) -> usize {
      ptr::from_ref(&self.word_li[0]).addr()
    }

    fn ctx(&self) -> ShmParkCtx<'_, BUCKET> {
      ShmParkCtx {
        table: &self.table,
        base_addr: self.base_addr(),
      }
    }

    fn bucket_index(&self, idx: usize) -> usize {
      let rel = ptr::from_ref(&self.word_li[idx]).addr() - self.base_addr();
      self.table.bucket_of(rel)
    }

    /// First pair of distinct word indices that share one bucket.
    fn collision_pair(&self) -> (usize, usize) {
      let mut first = [usize::MAX; BUCKET];
      for idx in 0..WORD_CNT {
        let bucket = self.bucket_index(idx);
        if first[bucket] == usize::MAX {
          first[bucket] = idx;
        } else {
          return (first[bucket], idx);
        }
      }
      unreachable!("more words than buckets always yields a collision")
    }

    /// Spins until `want` waiters are registered on `bucket`.
    fn wait_registered(&self, bucket: usize, want: u32) {
      let start = Instant::now();
      while self.table.waiter_count(bucket) < want {
        assert!(start.elapsed() < WAIT_BUDGET, "waiter never registered");
        thread::sleep(Duration::from_millis(1));
      }
    }
  }

  #[test]
  fn win_park_local_wait_wake_and_timeout() {
    let reg = WinRegion::new(0x5717_0001_0000_0001);
    let ctx = reg.ctx();
    let atom = reg.word(0);
    assert_eq!(
      ctx
        .wait_u32(SyncScope::ProcessLocal, atom, 9, None)
        .expect("mismatch"),
      WaitOutcome::ValueMismatch
    );
    assert_eq!(
      ctx
        .wait_u32(SyncScope::ProcessLocal, atom, 0, Some(Duration::ZERO))
        .expect("zero timeout"),
      WaitOutcome::TimedOut
    );
    assert_eq!(
      ctx
        .wait_u32(
          SyncScope::ProcessLocal,
          atom,
          0,
          Some(Duration::from_millis(5))
        )
        .expect("short timeout"),
      WaitOutcome::TimedOut
    );

    thread::scope(|scope| {
      scope.spawn(|| {
        thread::sleep(Duration::from_millis(10));
        atom.store(1, Ordering::Release);
        ctx
          .wake_all(SyncScope::ProcessLocal, atom)
          .expect("local wake");
      });
      let outcome = ctx
        .wait_u32(SyncScope::ProcessLocal, atom, 0, Some(WAIT_BUDGET))
        .expect("woken wait");
      assert!(matches!(
        outcome,
        WaitOutcome::Woken | WaitOutcome::ValueMismatch
      ));
    });
    assert_eq!(atom.load(Ordering::Acquire), 1);
  }

  #[test]
  fn win_park_shared_wait_wake_and_timeout() {
    let reg = WinRegion::new(0x5717_0002_0000_0002);
    let ctx = reg.ctx();
    let atom = reg.word(1);
    assert_eq!(
      ctx
        .wait_u32(SyncScope::CrossProcessShared, atom, 7, None)
        .expect("mismatch"),
      WaitOutcome::ValueMismatch
    );
    assert_eq!(
      ctx
        .wait_u32(SyncScope::CrossProcessShared, atom, 0, Some(Duration::ZERO))
        .expect("zero timeout"),
      WaitOutcome::TimedOut
    );
    assert_eq!(
      ctx
        .wait_u32(
          SyncScope::CrossProcessShared,
          atom,
          0,
          Some(Duration::from_millis(10))
        )
        .expect("short timeout"),
      WaitOutcome::TimedOut
    );

    thread::scope(|scope| {
      scope.spawn(|| {
        thread::sleep(Duration::from_millis(10));
        atom.store(1, Ordering::Release);
        ctx
          .wake_one(SyncScope::CrossProcessShared, atom)
          .expect("shared wake");
      });
      let outcome = ctx
        .wait_u32(SyncScope::CrossProcessShared, atom, 0, Some(WAIT_BUDGET))
        .expect("shared woken wait");
      assert!(matches!(
        outcome,
        WaitOutcome::Woken | WaitOutcome::ValueMismatch
      ));
    });
    assert_eq!(atom.load(Ordering::Acquire), 1);
  }

  #[test]
  fn win_park_shared_bucket_collision_keeps_wake() {
    let reg = WinRegion::new(0x5717_0003_0000_0003);
    let ctx = reg.ctx();
    let (decoy_idx, target_idx) = reg.collision_pair();
    let decoy = reg.word(decoy_idx);
    let target = reg.word(target_idx);
    let bucket = reg.bucket_index(target_idx);
    assert_eq!(bucket, reg.bucket_index(decoy_idx));

    thread::scope(|scope| {
      // The decoy parks first, so a lone bucket permit would wake it instead
      // of the target and strand the target's wake.
      let decoy_thread = scope.spawn(|| {
        ctx
          .wait_u32(SyncScope::CrossProcessShared, decoy, 0, Some(WAIT_BUDGET))
          .expect("decoy wait")
      });
      reg.wait_registered(bucket, 1);
      thread::sleep(Duration::from_millis(20));

      let target_thread = scope.spawn(|| {
        ctx
          .wait_u32(SyncScope::CrossProcessShared, target, 0, Some(WAIT_BUDGET))
          .expect("target wait")
      });
      reg.wait_registered(bucket, 2);
      thread::sleep(Duration::from_millis(20));

      target.store(1, Ordering::Release);
      ctx
        .wake_one(SyncScope::CrossProcessShared, target)
        .expect("target wake");
      assert_eq!(
        target_thread.join().expect("target thread"),
        WaitOutcome::Woken,
        "colliding bucket must not lose the target's wake"
      );

      // Release the decoy so the scope can join it within the budget. It may
      // still be re-registering after the target's wake, in which case its
      // post-registration recheck reports the already changed value.
      decoy.store(1, Ordering::Release);
      ctx
        .wake_one(SyncScope::CrossProcessShared, decoy)
        .expect("decoy wake");
      assert!(matches!(
        decoy_thread.join().expect("decoy thread"),
        WaitOutcome::Woken | WaitOutcome::ValueMismatch
      ));
    });
    assert_eq!(target.load(Ordering::Acquire), 1);
    assert_eq!(decoy.load(Ordering::Acquire), 1);
  }
}
