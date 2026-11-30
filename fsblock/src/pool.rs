//! Lazily started disk pool shared by the readiness backends.
//!
//! A readiness loop cannot drive an ordinary file asynchronously, so file work is
//! handed to one worker thread that the pool starts on the first operation of a
//! loop and joins when the loop goes away. A pure network loop therefore owns no disk
//! thread and no ring memory at all.
//!
//! The core and the worker meet through two 128 B aligned single-producer,
//! single-consumer rings. The core pushes a job, and the worker answers with a
//! completion the core drains on its own thread: the buffers a job borrows stay
//! on the core, because only the core ever drops or recycles a slot. A job whose
//! future went away is short-circuited through its per-slot cancel flag, and the
//! payload of a dropped future is parked beside its slot so that it still drops
//! on the core that owns it, outside every state borrow.
//!
//! Ownership transfer is complete only once the worker stopped. Teardown joins
//! the worker before the core state is released, and the one path that cannot
//! wait — a blocking disk call still inside the kernel past `DROP_JOIN_WAIT` —
//! detaches the worker and deliberately leaks every parked payload instead of
//! releasing buffers, descriptors and slots that the detached worker may still
//! touch. The leak is the contract that keeps detaching safe; it is bounded to
//! that abnormal teardown path and never happens on a normal join.

#![expect(
  clippy::disallowed_types,
  reason = "the worker thread and its core share cancel flags, counters and QoS through atomics and an Arc"
)]

use core::{
  cell::UnsafeCell,
  ffi::CStr,
  future::Future,
  pin::Pin,
  sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
  task::{Context, Poll, Waker},
};
use std::{
  any::Any,
  cell::RefCell,
  collections::VecDeque,
  ffi::CString,
  io,
  mem::{forget, size_of, take},
  os::{
    fd::{OwnedFd, RawFd},
    unix::ffi::OsStrExt,
  },
  panic::{AssertUnwindSafe, catch_unwind},
  path::Path,
  ptr::{self, NonNull},
  rc::Rc,
  sync::Arc,
  thread::{self, JoinHandle},
  time::{Duration, Instant},
};

use hio_posix::{
  aux::AuxDrain,
  err::{cancelled_error, invalid_input, iov_limit_err, range_error, retry_eintr_size},
  fs::{MAX_OFF, TXT_PATH_NUL, open_file, path_to_cstring},
};
use hio_queue::{Backoff, RawQueue, SpscRing, park::Doorbell};
use hio_slab::{CompleteAction, PagedSlab, SlotKey, SlotState};
use hio_trait::{IoError, IoResult, IoSliceMutRaw, IoSliceRaw, RemoteWake};
#[cfg(target_os = "macos")]
use libc::pthread_self;
use libc::{
  ECANCELED, c_int, c_uint, c_void, off_t, pread, preadv, pwrite, pwritev, write, writev,
};

/// Object-safe view of the loop wake handle.
///
/// `RemoteWake` requires `Clone`, so it cannot be a trait object. The pool only
/// needs the wake operation, and this internal trait exposes exactly that while
/// every [`RemoteWake`] implementor gains it for free.
trait WakeSignal: Send + Sync + 'static {
  /// Interrupts the owning loop.
  fn wake(&self) -> IoResult<()>;
}

impl<T: RemoteWake> WakeSignal for T {
  #[inline]
  fn wake(&self) -> IoResult<()> {
    RemoteWake::wake(self)
  }
}

/// Job slots of one ring.
///
/// Every slot is usable at once: the free/occupied test is
/// `tail.wrapping_sub(head) < RING_CAP`, so the ring never wastes a slot on a
/// dummy empty entry, and its capacity matches the `256` bits of `ring_free`.
const RING_CAP: usize = 256;

/// `u64` words of the free-ring bitmap.
const RING_WORD_CNT: usize = RING_CAP / u64::BITS as usize;

/// Capacity an idle pool keeps before it returns a buffer to the allocator.
const IDLE_BUF_CAP: usize = 64;

/// Operation tag a pool slot carries, kept clear of the driver's own tags.
const KIND_FS: u8 = 0;

/// Capacity of the inline buffer of an open path, NUL included.
const INLINE_PATH_CAP: usize = 256;

/// Segments an inline scatter/gather table holds before spilling to the heap.
pub(crate) const INLINE_IOV_CAP: usize = 8;

/// Message returned when a count-taking job is answered with a descriptor.
const TXT_OPENED_NO_CNT: &str = "operation returned a descriptor";

/// Message returned when a disk task left no result in its slot.
const TXT_TASK_ABORTED: &str = "disk task aborted";

/// Message returned when a disk job panicked.
const TXT_WORKER_PANIC: &str = "disk worker panicked";

/// Path of an open, kept inline while it fits and on the heap otherwise.
///
/// The inline buffer spares the common short path a second allocation; the
/// value itself is boxed by the job so the ring slot only carries a pointer.
struct OpenPath {
  /// First `len` bytes form the NUL-terminated path; the tail is stale after
  /// recycling, so only `buf[..len]` may be read.
  buf: [u8; INLINE_PATH_CAP],
  /// Byte count including the NUL terminator; zero for a heap path.
  len: u16,
  /// Heap copy of a path that does not fit the inline buffer.
  heap: Option<CString>,
}

impl OpenPath {
  /// Allocates an unencoded buffer, ready for [`Self::fill`].
  const fn empty() -> Self {
    Self {
      buf: [0; INLINE_PATH_CAP],
      len: 0,
      heap: None,
    }
  }

  /// Encodes `path` into this value, reusing the storage it already owns.
  ///
  /// Only the path bytes and one NUL terminator are written, so a recycled
  /// buffer never pays to zero the unused tail of the inline table.
  fn fill(&mut self, path: &Path) -> IoResult<()> {
    let raw = path.as_os_str().as_bytes();
    if raw.len() < INLINE_PATH_CAP {
      if raw.contains(&0) {
        return Err(invalid_input(TXT_PATH_NUL));
      }
      // A recycled buffer may still own the heap copy of its previous path.
      self.heap = None;
      let end = raw.len();
      self.buf[..end].copy_from_slice(raw);
      self.buf[end] = 0;
      // The path fits and its NUL terminator occupies the byte after it.
      self.len = (end + 1) as u16;
      return Ok(());
    }
    self.heap = Some(path_to_cstring(path)?);
    self.len = 0;
    Ok(())
  }

  /// NUL-terminated view handed to `open`.
  #[inline]
  fn as_c_str(&self) -> &CStr {
    let Some(cstr) = &self.heap else {
      // SAFETY: `fill` copied a path without interior NUL into `buf[..len - 1]`
      // and wrote the terminator at index `len - 1`, so the first `len` bytes
      // form one NUL-terminated C string.
      return unsafe { CStr::from_bytes_with_nul_unchecked(&self.buf[..self.len as usize]) };
    };
    cstr.as_c_str()
  }
}

/// Segment table of a scatter/gather transfer.
enum IovSet {
  /// Up to [`INLINE_IOV_CAP`] segments stored inside the operation.
  Inline {
    /// Segment count.
    len: u8,
    /// Segment table.
    iov: [libc::iovec; INLINE_IOV_CAP],
  },
  /// More segments than the inline table holds.
  Spill(Box<[libc::iovec]>),
}

/// One empty segment, used to initialize an inline table.
const EMPTY_IOV: libc::iovec = libc::iovec {
  iov_base: ptr::null_mut(),
  iov_len: 0,
};

impl IovSet {
  /// Allocates an empty segment table, ready for [`Self::fill_mut`].
  const fn empty() -> Self {
    Self::Inline {
      len: 0,
      iov: [EMPTY_IOV; INLINE_IOV_CAP],
    }
  }

  /// Encodes writable segments for `preadv`, reusing the owned table.
  fn fill_mut(&mut self, li: &[IoSliceMutRaw]) {
    self.fill(li.iter().map(|slice| libc::iovec {
      iov_base: slice.ptr.cast::<c_void>(),
      iov_len: slice.len,
    }));
  }

  /// Encodes readable segments for `pwritev`, reusing the owned table.
  fn fill_const(&mut self, li: &[IoSliceRaw]) {
    self.fill(li.iter().map(|slice| libc::iovec {
      iov_base: slice.ptr.cast_mut().cast::<c_void>(),
      iov_len: slice.len,
    }));
  }

  /// Packs the segments inline while they fit and on the heap otherwise.
  ///
  /// An inline table is written in place, so a recycled set neither allocates
  /// nor clears the segments beyond the ones the call uses.
  fn fill(&mut self, iter: impl ExactSizeIterator<Item = libc::iovec>) {
    let cnt = iter.len();
    if cnt > INLINE_IOV_CAP {
      *self = Self::Spill(iter.collect());
      return;
    }
    if let Self::Inline { len, iov } = self {
      for (slot, entry) in iov.iter_mut().zip(iter) {
        *slot = entry;
      }
      *len = cnt as u8;
      return;
    }
    let mut iov = [EMPTY_IOV; INLINE_IOV_CAP];
    for (slot, entry) in iov.iter_mut().zip(iter) {
      *slot = entry;
    }
    *self = Self::Inline {
      len: cnt as u8,
      iov,
    };
  }

  /// First segment of the table.
  #[inline]
  fn as_ptr(&self) -> *const libc::iovec {
    match self {
      Self::Inline { iov, .. } => iov.as_ptr(),
      Self::Spill(iov) => iov.as_ptr(),
    }
  }

  /// Number of segments.
  #[inline]
  fn len(&self) -> usize {
    match self {
      Self::Inline { len, .. } => *len as usize,
      Self::Spill(iov) => iov.len(),
    }
  }
}

// SAFETY: the inline table holds raw segment addresses that are dereferenced
// only by the worker while the operation whose owner keeps the buffers alive is
// in flight. Returning the table to the core through `DoneJob` only moves the
// addresses back; nothing reads through them until the next `fill` overwrites
// the used entries, which never happens on the worker.
unsafe impl Send for IovSet {}

/// One file operation the pool executes off the core.
///
/// The struct is opaque and deliberately neither `Copy` nor `Clone`: the raw
/// pointer variants are reachable only through their `unsafe` constructors, so
/// safe code cannot forge a dangling buffer or a stale descriptor.
pub struct FsOp {
  /// Concrete operation the worker runs.
  kind: FsOpKind,
}

/// Private shape of an [`FsOp`].
enum FsOpKind {
  /// Does nothing and reports zero, used to start the pool lazily.
  Nop,
  /// Runs a plain function with one argument.
  Callback(fn(usize) -> IoResult<usize>, usize),
  /// Runs an owned closure, whose result it leaves outside the pool.
  Task(Box<dyn FnOnce() + Send>),
  /// Opens a path and hands the descriptor back to the core.
  ///
  /// The encoded path sits behind one pointer so a job stays inside a single
  /// cache line; the box returns to the pool once the worker ran the open.
  Open {
    /// Encoded path.
    path: Box<OpenPath>,
    /// `O_*` flags of the open.
    flag: c_int,
    /// Creation mode, consulted only with a creation flag.
    mode: c_uint,
    /// Whether the descriptor must bypass the unified cache.
    direct: bool,
    /// Whether the descriptor only turns the page-cache hint off.
    no_cache: bool,
  },
  /// Closes an owned descriptor on the worker.
  Close(OwnedFd),
  /// Reads into `ptr` from `off`.
  ReadAt {
    /// Descriptor the read targets.
    fd: RawFd,
    /// Writable destination of `len` bytes.
    ptr: *mut u8,
    /// Byte count requested.
    len: usize,
    /// Absolute file offset.
    off: u64,
  },
  /// Writes from `ptr` at `off`.
  WriteAt {
    /// Descriptor the write targets.
    fd: RawFd,
    /// Readable source of `len` bytes.
    ptr: *const u8,
    /// Byte count requested.
    len: usize,
    /// Absolute file offset.
    off: u64,
  },
  /// Appends the bytes at `ptr` to the end of the file.
  WriteAppend {
    /// Descriptor the write targets.
    fd: RawFd,
    /// Readable source of `len` bytes.
    ptr: *const u8,
    /// Byte count requested.
    len: usize,
  },
  /// Scatters a read across `iov` from `off`.
  ///
  /// The segment table sits behind one pointer so a job stays inside a single
  /// cache line; the box returns to the pool once the worker ran the read.
  ReadvAt {
    /// Descriptor the read targets.
    fd: RawFd,
    /// Segments the read fills.
    iov: Box<IovSet>,
    /// Absolute file offset.
    off: u64,
  },
  /// Gathers a write from `iov` at `off`.
  WritevAt {
    /// Descriptor the write targets.
    fd: RawFd,
    /// Segments the write reads.
    iov: Box<IovSet>,
    /// Absolute file offset.
    off: u64,
  },
  /// Gathers an append write from `iov` at the end of the file.
  ///
  /// `writev` honours the `O_APPEND` flag of `fd`, unlike `pwritev`, whose
  /// offset argument makes XNU drop the append semantics.
  WritevAppend {
    /// Descriptor the write targets.
    fd: RawFd,
    /// Segments the write reads.
    iov: Box<IovSet>,
  },
}

impl FsOp {
  /// Builds the no-op operation that starts the pool lazily.
  pub const fn nop() -> Self {
    Self {
      kind: FsOpKind::Nop,
    }
  }

  /// Builds an operation that runs `f(arg)` on the worker.
  pub const fn callback(f: fn(usize) -> IoResult<usize>, arg: usize) -> Self {
    Self {
      kind: FsOpKind::Callback(f, arg),
    }
  }

  /// Builds an operation that runs `f` on the worker.
  pub fn task(f: impl FnOnce() + Send + 'static) -> Self {
    Self {
      kind: FsOpKind::Task(Box::new(f)),
    }
  }

  /// Builds an open that returns the descriptor of `path`.
  ///
  /// The path and the flags are settled here, so the caller's path lifetime
  /// never reaches the worker and a short path avoids the heap entirely. When
  /// the pool already runs, an idle path buffer is reused without starting it;
  /// the first file operation still starts the pool lazily.
  pub fn open_with_pool(
    pool: Option<&FsPool>,
    path: &Path,
    flag: c_int,
    mode: c_uint,
    direct: bool,
    no_cache: bool,
  ) -> IoResult<Self> {
    let mut slot = pool.map_or_else(|| Box::new(OpenPath::empty()), FsPool::take_path_box);
    slot.fill(path)?;
    Ok(Self {
      kind: FsOpKind::Open {
        path: slot,
        flag,
        mode,
        direct,
        no_cache,
      },
    })
  }

  /// Builds a close that releases `fd` on the worker.
  ///
  /// The worker closes the descriptor because the release can block on a
  /// network file system. A job cancelled while still staged drops the
  /// descriptor on the owning core during staging cleanup; a job already queued
  /// in the ring and skipped through the cancel flag drops it in `worker_loop`.
  /// Neither path leaks the descriptor.
  pub fn close(fd: OwnedFd) -> Self {
    Self {
      kind: FsOpKind::Close(fd),
    }
  }

  /// Builds a positional scatter read.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`], `fd` must name a
  /// live file descriptor that is not closed or reused for another file, and
  /// every segment must describe `len` writable bytes that stay valid and
  /// exclusively accessible until the matching [`FsFuture`] resolves or, when
  /// the future is cancelled early, until its orphan owner is released: a
  /// teardown that detaches the worker leaks that owner instead of freeing
  /// it, so the segments outlive the detached call.
  pub unsafe fn readv_at_with_pool(
    pool: Option<&FsPool>,
    fd: RawFd,
    slice_li: &[IoSliceMutRaw],
    off: u64,
  ) -> Self {
    let mut slot = pool.map_or_else(|| Box::new(IovSet::empty()), FsPool::take_iov_box);
    slot.fill_mut(slice_li);
    Self {
      kind: FsOpKind::ReadvAt { fd, iov: slot, off },
    }
  }

  /// Builds a positional scatter write.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`], `fd` must name a
  /// live file descriptor that is not closed or reused for another file, and
  /// every segment must describe `len` readable bytes that stay valid and
  /// exclusively accessible until the matching [`FsFuture`] resolves or, when
  /// the future is cancelled early, until its orphan owner is released: a
  /// teardown that detaches the worker leaks that owner instead of freeing
  /// it, so the segments outlive the detached call.
  pub unsafe fn writev_at_with_pool(
    pool: Option<&FsPool>,
    fd: RawFd,
    slice_li: &[IoSliceRaw],
    off: u64,
  ) -> Self {
    let mut slot = pool.map_or_else(|| Box::new(IovSet::empty()), FsPool::take_iov_box);
    slot.fill_const(slice_li);
    Self {
      kind: FsOpKind::WritevAt { fd, iov: slot, off },
    }
  }

  /// Builds an append scatter write.
  ///
  /// `writev` honours the `O_APPEND` flag of `fd`, unlike `pwritev`, whose
  /// offset argument makes XNU drop the append semantics.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`] or
  /// [`FsPool::submit_batch`], `fd` must name a live file descriptor that is
  /// not closed or reused for another file, and every segment must describe
  /// readable bytes that stay valid and exclusively accessible until the
  /// matching [`FsFuture`] resolves or, when the future is cancelled early,
  /// until its orphan owner is released: a teardown that detaches the worker
  /// leaks that owner instead of freeing it, so the segments outlive the
  /// detached call.
  pub unsafe fn writev_append_with_pool(
    pool: Option<&FsPool>,
    fd: RawFd,
    slice_li: &[IoSliceRaw],
  ) -> Self {
    let mut slot = pool.map_or_else(|| Box::new(IovSet::empty()), FsPool::take_iov_box);
    slot.fill_const(slice_li);
    Self {
      kind: FsOpKind::WritevAppend { fd, iov: slot },
    }
  }

  /// Builds a positional read.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`] or
  /// [`FsPool::submit_batch`], `fd` must name a live file descriptor that is
  /// not closed or reused for another file, and `ptr..ptr + len` must stay
  /// valid, writable and exclusively accessible (no concurrent alias) until
  /// the matching [`FsFuture`] resolves or, when the future is cancelled
  /// early, until its orphan owner is released: a teardown that detaches the
  /// worker leaks that owner instead of freeing it, so the buffer outlives the
  /// detached call.
  pub unsafe fn read_at(fd: RawFd, ptr: *mut u8, len: usize, off: u64) -> Self {
    Self {
      kind: FsOpKind::ReadAt { fd, ptr, len, off },
    }
  }

  /// Builds a positional write.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`] or
  /// [`FsPool::submit_batch`], `fd` must name a live file descriptor that is
  /// not closed or reused for another file, and `ptr..ptr + len` must stay
  /// valid, readable and exclusively accessible (no concurrent alias) until
  /// the matching [`FsFuture`] resolves or, when the future is cancelled
  /// early, until its orphan owner is released: a teardown that detaches the
  /// worker leaks that owner instead of freeing it, so the buffer outlives the
  /// detached call.
  pub unsafe fn write_at(fd: RawFd, ptr: *const u8, len: usize, off: u64) -> Self {
    Self {
      kind: FsOpKind::WriteAt { fd, ptr, len, off },
    }
  }

  /// Builds an append write.
  ///
  /// `write` honours the `O_APPEND` flag of `fd`, unlike `pwrite`, whose offset
  /// argument makes XNU drop the append semantics.
  ///
  /// # Safety
  ///
  /// Once the operation is submitted to [`FsPool::submit`] or
  /// [`FsPool::submit_batch`], `fd` must name a live file descriptor that is
  /// not closed or reused for another file, and `ptr..ptr + len` must stay
  /// valid, readable and exclusively accessible (no concurrent alias) until
  /// the matching [`FsFuture`] resolves or, when the future is cancelled
  /// early, until its orphan owner is released: a teardown that detaches the
  /// worker leaks that owner instead of freeing it, so the buffer outlives the
  /// detached call.
  pub unsafe fn write_append(fd: RawFd, ptr: *const u8, len: usize) -> Self {
    Self {
      kind: FsOpKind::WriteAppend { fd, ptr, len },
    }
  }
}

// SAFETY: the raw pointers describe buffers owned by a `!Send` payload that the
// submitting future or its in-flight slot keeps alive on the main core until
// the matching completion is drained, the worker is joined, or a detached
// teardown leaks that payload, which keeps the described bytes valid for as long
// as the worker can reach them. The worker only touches the described bytes for
// the duration of the call, so moving the operation itself to the worker moves
// no owned `!Send` value.
unsafe impl Send for FsOp {}

/// Result of one executed operation.
pub enum FsOutcome {
  /// The operation completed with a byte or element count.
  Ok(usize),
  /// The operation produced an owned descriptor.
  Opened(OwnedFd),
  /// The operation failed.
  Err(IoError),
  /// The future was dropped before the worker could start the operation.
  Cancelled,
}

impl FsOutcome {
  /// Byte or element count of a completed operation.
  ///
  /// An operation that answers with a descriptor drops it and reports a
  /// protocol error, because no count-taking caller ever submits one.
  pub fn into_cnt(self) -> IoResult<usize> {
    match self {
      Self::Ok(n) => Ok(n),
      Self::Opened(_) => Err(io::Error::other(TXT_OPENED_NO_CNT).into()),
      Self::Err(err) => Err(err),
      Self::Cancelled => Err(cancelled_error()),
    }
  }
}

/// Heap slot one blocking task writes its result into.
type SlotCell<T> = UnsafeCell<Option<IoResult<T>>>;

/// Owns the heap slot one blocking task writes its result into.
///
/// The box lives on the core and is reclaimed exactly once, either by
/// `SlotOwner::take_result` after a normal completion or by its own drop when
/// the future was cancelled and the slot was parked in the orphan list. A
/// teardown that detaches the worker leaks this owner instead: the detached call
/// still writes the pointee, so the box must outlive it.
struct SlotOwner<T>(Option<NonNull<SlotCell<T>>>);

/// `Send` view of the heap slot handed to a worker closure.
///
/// The wrapper carries no ownership: the matching `SlotOwner` on the core
/// keeps the allocation alive, and the worker is the only side that writes the
/// pointee while the core cannot observe it.
struct SlotWritePtr<T>(NonNull<SlotCell<T>>);

// SAFETY: the pointer only reaches the worker, which writes the slot while the
// core cannot observe it, and `T: Send` keeps the stored result movable across
// the thread boundary.
unsafe impl<T: Send> Send for SlotWritePtr<T> {}

impl<T> SlotWritePtr<T> {
  /// Publishes the worker's result into the slot the core keeps alive.
  ///
  /// # Safety
  /// Only the worker may call this, and only while the core cannot observe the
  /// pointee.
  unsafe fn write(self, val: IoResult<T>) {
    // SAFETY: the caller guarantees exclusive access for the duration of the
    // call, so the assignment touches no live borrow.
    unsafe { *self.0.as_ref().get() = Some(val) };
  }
}

impl<T> SlotOwner<T> {
  /// Reclaims the boxed slot and returns the result the worker stored.
  fn take_result(&mut self) -> Option<IoResult<T>> {
    let ptr = self.0.take()?;
    // SAFETY: the pointer came from `Box::into_raw` of this exact slot and is
    // reclaimed here exactly once; the worker published its result before the
    // owning future completed.
    let slot = unsafe { *Box::from_raw(ptr.as_ptr()) };
    slot.into_inner()
  }
}

impl<T> Drop for SlotOwner<T> {
  fn drop(&mut self) {
    let Some(ptr) = self.0.take() else {
      return;
    };
    // SAFETY: `take_result` did not run, so the box is still owned here and is
    // released exactly once. A staged operation that never reached the worker
    // is gen-skipped by `pump_staging` before it can touch the pointer; every
    // other path released the box only after the completion was drained or after
    // the worker was joined. A teardown that detached the worker never reaches
    // this drop at all, because the pool leaks the parked owner instead.
    drop(unsafe { Box::from_raw(ptr.as_ptr()) });
  }
}

/// Path buffer parked in the idle pool of the core.
///
/// The wrapper keeps the idle list a vector of pointers; storing the inline
/// table by value would move 256 bytes through every take and return.
struct IdlePath(Box<OpenPath>);

/// Segment table parked in the idle pool of the core.
struct IdleIov(Box<IovSet>);

/// Buffer a finished operation hands back to the core for reuse.
enum RecycleBox {
  /// Inline path buffer of an open.
  Path(Box<OpenPath>),
  /// Segment table of a scatter/gather transfer.
  Iov(Box<IovSet>),
}

/// One job waiting in the submission ring.
struct SubJob {
  /// Slot the completion belongs to.
  key: SlotKey,
  /// Ring slot whose cancel flag guards this job.
  ring_id: u8,
  /// Operation the worker runs.
  op: FsOp,
}

/// One completion waiting in the completion ring.
struct DoneJob {
  /// Slot the completion belongs to.
  key: SlotKey,
  /// Ring slot to hand back once the core drained this entry.
  ring_id: u8,
  /// Result the core stores for the future.
  outcome: FsOutcome,
  /// Buffer the worker wants back in the idle pools, `None` when it was
  /// dropped on a cancelled or panicked path.
  recycle: Option<RecycleBox>,
}

// Every ring entry must stay inside one cache line: a slot copy at enqueue and
// dequeue is otherwise the dominant cost of a synchronous file burst.
const _: () = assert!(size_of::<FsOp>() <= 48);
const _: () = assert!(size_of::<SubJob>() <= 64);
const _: () = assert!(size_of::<DoneJob>() <= 64);

/// One job that could not get a ring slot and waits for one.
struct StagedJob {
  /// Slot allocated when the job was accepted.
  key: SlotKey,
  /// Operation the worker will run.
  op: FsOp,
}

/// State shared by the core and the disk worker.
struct PoolShared {
  /// Jobs pushed by the core.
  sub_ring: SpscRing<SubJob>,
  /// Completions pushed by the worker.
  done_ring: SpscRing<DoneJob>,
  /// Cancel flag of each ring slot.
  cancel_li: [AtomicBool; RING_CAP],
  /// Set when the pool is being dropped.
  shutdown: AtomicBool,
  /// Doorbell the worker parks on and the core rings.
  doorbell: Doorbell,
  /// Jobs short-circuited by their cancel flag.
  skipped_cancel_cnt: AtomicU64,
  /// Quality-of-service class the worker reported, zero before it starts.
  worker_qos: AtomicU32,
  /// Optional worker-thread initialization hook.
  ///
  /// A backend uses it to pin the thread or to request an execution class
  /// before the first job runs.
  on_worker_start: Option<fn()>,
  /// Wake handle of the owning loop.
  wake: Arc<dyn WakeSignal>,
}

/// Main-core state of one pool.
struct PoolState {
  /// Slots and pages of the accepted operations.
  slab: PagedSlab,
  /// Outcome of each slot index, filled by the completion drain.
  outcome_li: Vec<Option<FsOutcome>>,
  /// Ring slot of each slot index, empty while the job is still staged.
  slot_ring_li: Vec<Option<u8>>,
  /// Bit set per free ring slot.
  ring_free: [u64; RING_WORD_CNT],
  /// Jobs holding a ring slot.
  in_flight_cnt: usize,
  /// Jobs waiting for a ring slot.
  staging_li: VecDeque<StagedJob>,
  /// Abandoned payload of each slot index, dropped by the completion drain.
  orphan_li: Vec<Option<Box<dyn Any>>>,
  /// Wakers collected by the completion drain.
  waker_buf: Vec<Waker>,
  /// Idle path buffers returned by finished opens.
  path_pool_li: Vec<IdlePath>,
  /// Idle segment tables returned by finished scatter/gather transfers.
  iov_pool_li: Vec<IdleIov>,
}

impl PoolState {
  /// Creates the empty core state.
  fn new() -> Self {
    Self {
      slab: PagedSlab::with_min_keep_page(0),
      outcome_li: Vec::new(),
      slot_ring_li: Vec::new(),
      ring_free: [u64::MAX; RING_WORD_CNT],
      in_flight_cnt: 0,
      staging_li: VecDeque::new(),
      orphan_li: Vec::new(),
      waker_buf: Vec::new(),
      path_pool_li: Vec::new(),
      iov_pool_li: Vec::new(),
    }
  }
}

/// Lazily started disk pool of one POSIX loop.
///
/// The pool is `!Send + !Sync`: every slot holds payloads that must drop on the
/// core that owns them. Only the ring, the cancel flags and the counters are
/// shared with the worker.
pub struct FsPool {
  /// Worker thread, joined before the core state is released; a worker that
  /// outlives `DROP_JOIN_WAIT` is detached and its parked payloads are leaked.
  worker: Option<JoinHandle<()>>,
  /// Core-side slots and staging queue.
  state: RefCell<PoolState>,
  /// State shared with the worker.
  shared: Arc<PoolShared>,
}

impl FsPool {
  /// Starts the pool and its worker thread.
  ///
  /// `worker_name` names the disk thread so a caller can account for it, and
  /// `wake` interrupts the owning loop once a completion is ready.
  pub fn start(wake: impl RemoteWake + 'static, worker_name: &'static str) -> IoResult<Rc<Self>> {
    Self::start_with_hook(wake, worker_name, None)
  }

  /// Starts the pool with an optional worker-thread initialization hook.
  ///
  /// A Windows backend passes a hook that calls its execution-class request
  /// before the first job, and a POSIX backend may use it to pin the thread.
  pub fn start_with_hook(
    wake: impl RemoteWake + 'static,
    worker_name: &'static str,
    on_worker_start: Option<fn()>,
  ) -> IoResult<Rc<Self>> {
    let shared = Arc::new(PoolShared {
      sub_ring: SpscRing::new(RING_CAP),
      done_ring: SpscRing::new(RING_CAP),
      cancel_li: [const { AtomicBool::new(false) }; RING_CAP],
      shutdown: AtomicBool::new(false),
      doorbell: Doorbell::new(),
      skipped_cancel_cnt: AtomicU64::new(0),
      worker_qos: AtomicU32::new(0),
      on_worker_start,
      wake: Arc::new(wake),
    });
    let worker_shared = Arc::clone(&shared);
    let worker = thread::Builder::new()
      .name(worker_name.into())
      .spawn(move || worker_loop(&worker_shared))?;
    Ok(Rc::new(Self {
      worker: Some(worker),
      state: RefCell::new(PoolState::new()),
      shared,
    }))
  }

  /// Takes an idle path buffer, or allocates one when the pool holds none.
  fn take_path_box(&self) -> Box<OpenPath> {
    self
      .state
      .borrow_mut()
      .path_pool_li
      .pop()
      .map_or_else(|| Box::new(OpenPath::empty()), |idle| idle.0)
  }

  /// Takes an idle segment table, or allocates one when the pool holds none.
  fn take_iov_box(&self) -> Box<IovSet> {
    self
      .state
      .borrow_mut()
      .iov_pool_li
      .pop()
      .map_or_else(|| Box::new(IovSet::empty()), |idle| idle.0)
  }

  /// Whether this pool currently holds reclaimable capacity.
  ///
  /// Live slots and jobs in flight are active work, not idle caches: their
  /// completions wake the loop through the pool itself, so they must not keep
  /// arming the 1 Hz reclaim deadline. Only state an idle pass can release
  /// counts, which is why a pool in steady use reports clean.
  pub fn has_dirty_reclaim(&self) -> bool {
    let state = self.state.borrow();
    state.slab.has_reclaimable()
      || state.waker_buf.capacity() > IDLE_BUF_CAP
      || state.outcome_li.capacity() > IDLE_BUF_CAP
      || state.staging_li.capacity() > IDLE_BUF_CAP
      || state.orphan_li.capacity() > IDLE_BUF_CAP
      || !state.path_pool_li.is_empty()
      || !state.iov_pool_li.is_empty()
  }

  /// Releases idle pages and trims the buffers of a fully idle pool.
  pub fn reclaim_idle(&self, now_ns: u64) {
    let mut state = self.state.borrow_mut();
    state.slab.reclaim_idle(now_ns);
    // Open paths and segment tables are not addressed by slot index: a
    // finished job hands its box back and no live job can reach it again, so
    // these idle buffers are released even while other jobs are in flight. A
    // steady pool therefore stops reporting them instead of holding the 1 Hz
    // deadline until every operation drains.
    state.path_pool_li.clear();
    state.iov_pool_li.clear();
    if state.slab.live_slot_cnt() != 0 {
      return;
    }
    if state.waker_buf.capacity() > IDLE_BUF_CAP {
      state.waker_buf = Vec::new();
    } else {
      state.waker_buf.clear();
    }
    if state.outcome_li.capacity() > IDLE_BUF_CAP {
      state.outcome_li = Vec::new();
      state.slot_ring_li = Vec::new();
    }
    if state.in_flight_cnt == 0 {
      if state.staging_li.capacity() > IDLE_BUF_CAP {
        state.staging_li = VecDeque::new();
      } else {
        state.staging_li.clear();
      }
    }
    if state.orphan_li.capacity() > IDLE_BUF_CAP {
      state.orphan_li = Vec::new();
    } else {
      state.orphan_li.clear();
    }
  }

  /// Submits one operation and returns the future that yields its outcome.
  pub fn submit<R: 'static>(self: &Rc<Self>, op: FsOp, owner: R) -> FsFuture<R> {
    let (key, pushed) = {
      let mut state = self.state.borrow_mut();
      stage_job(&mut state, &self.shared, op)
    };
    if pushed {
      self.shared.doorbell.ring();
    }
    FsFuture {
      pool: Rc::clone(self),
      key,
      owner: Some(owner),
      done: false,
    }
  }

  /// Submits a burst of operations and returns their futures in order.
  pub fn submit_batch<R: 'static>(
    self: &Rc<Self>,
    job_li: impl IntoIterator<Item = (FsOp, R)>,
  ) -> Vec<FsFuture<R>> {
    // One reservation covers the common case; the iterator may still yield more.
    let job_iter = job_li.into_iter();
    let mut fut_li = Vec::with_capacity(job_iter.size_hint().0);
    let mut pushed = false;
    {
      let mut state = self.state.borrow_mut();
      for (op, owner) in job_iter {
        let (key, ringed) = stage_job(&mut state, &self.shared, op);
        pushed |= ringed;
        fut_li.push(FsFuture {
          pool: Rc::clone(self),
          key,
          owner: Some(owner),
          done: false,
        });
      }
    }
    if pushed {
      self.shared.doorbell.ring();
    }
    fut_li
  }

  /// Runs `f` on the disk worker while `owner` keeps its resources alive.
  ///
  /// The result travels through one heap slot per call: `f` writes it on the
  /// worker while the core keeps the box alive, and the completion future hands
  /// it back without an `Arc` or a lock. `owner` travels as the payload of the
  /// submitted job, so a descriptor or buffer it holds stays alive on the core
  /// until the completion is drained or, after cancellation, its orphan drops
  /// following `done_ring` drainage / `worker.join()`. A cancelled caller parks
  /// the `SlotOwner` as well, so the box and any result it holds still drop on
  /// the core that created them.
  ///
  /// When a blocking call is still inside the kernel past `DROP_JOIN_WAIT`,
  /// teardown detaches the worker instead of waiting, and both the parked
  /// `SlotOwner` and `owner` are leaked rather than released: the detached call
  /// keeps writing the slot and reading the buffer or descriptor they own.
  pub async fn run_blocking_with<R: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: R,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> IoResult<T> {
    let cell = NonNull::new(Box::into_raw(Box::new(UnsafeCell::new(
      None::<IoResult<T>>,
    ))))
    .expect("Box::into_raw never returns null");
    let slot_ptr = SlotWritePtr(cell);
    let op = FsOp::task(move || {
      let res = f();
      // SAFETY: the worker owns the pointee until it publishes the result, and
      // the core only reads it after the `FsFuture` completes or after its
      // orphan owner is released following `done_ring` drainage / `worker.join()`
      // (a detached teardown leaks that owner, so the pointee stays alive).
      unsafe { slot_ptr.write(res) };
    });
    let (outcome, (mut slot_owner, _owner)) = self.submit(op, (SlotOwner(Some(cell)), owner)).await;
    match outcome {
      FsOutcome::Cancelled => Err(cancelled_error()),
      _ => slot_owner
        .take_result()
        .unwrap_or_else(|| Err(io::Error::other(TXT_TASK_ABORTED).into())),
    }
  }

  /// Runs `f` on the disk worker and awaits its result.
  pub async fn run_blocking<T: Send + 'static>(
    self: &Rc<Self>,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> IoResult<T> {
    self.run_blocking_with((), f).await
  }

  /// Slots currently owned by a submitted operation.
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    self.state.borrow().slab.live_slot_cnt()
  }

  /// Jobs holding a ring slot.
  #[inline]
  pub fn in_flight_cnt(&self) -> usize {
    self.state.borrow().in_flight_cnt
  }

  /// Jobs short-circuited by their cancel flag.
  #[inline]
  pub fn skipped_cancel_cnt(&self) -> u64 {
    self.shared.skipped_cancel_cnt.load(Ordering::Relaxed)
  }

  /// Quality-of-service class the worker reported, zero before it starts.
  #[inline]
  pub fn worker_qos(&self) -> u32 {
    self.shared.worker_qos.load(Ordering::Relaxed)
  }
}

impl Drop for FsPool {
  fn drop(&mut self) {
    self.shared.shutdown.store(true, Ordering::SeqCst);
    self.shared.doorbell.ring();
    // The worker may still hold a completion in its own stack, so teardown waits
    // for it before the state is released: from then on the core owns the rings
    // alone, and a worker that returned leaves no payload in use, so dropping the
    // state releases every parked one here. A blocking syscall on a stuck device
    // can outlive the loop, so the wait is bounded and the worker is detached
    // past it.
    let joined = match self.worker.take() {
      Some(worker) => join_bounded(worker, DROP_JOIN_WAIT),
      // No worker ever started, so no job can outlive this call.
      None => true,
    };
    if !joined {
      DETACHED_WORKER_CNT.fetch_add(1, Ordering::Relaxed);
      // A detached worker may still be inside `exec_op` for a job whose future
      // was cancelled: it writes that job's `SlotCell` and reads the descriptor,
      // the buffer and the segments of the orphaned owner, which is exactly what
      // the parked payload of the slot owns. Releasing it here would free the slot
      // cell and the buffer under the running call, so the payloads are leaked
      // instead. The leak is the contract of detaching and is only reachable on
      // this abnormal path, where a device call already outlived
      // `DROP_JOIN_WAIT`; every other path releases an orphan when its
      // completion is drained. Nothing else needs this treatment: a staged job
      // never reached the worker, and a completion carries its own ring entry and
      // recycled buffer. The vector itself is dropped, so only the payloads leak.
      for owner in take(&mut self.state.get_mut().orphan_li)
        .into_iter()
        .flatten()
      {
        forget(owner);
      }
    }
    while self.shared.done_ring.try_pop().is_some() {}
  }
}

/// Time teardown waits for the disk worker before detaching it.
///
/// The unit tests shorten it, so the detach path stays reachable without
/// stalling the suite for half a second.
const DROP_JOIN_WAIT: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 500 });

/// Poll interval of the bounded teardown join.
const DROP_JOIN_POLL: Duration = Duration::from_millis(1);

/// Disk workers detached because a blocking call outlived the teardown wait.
static DETACHED_WORKER_CNT: AtomicU64 = AtomicU64::new(0);

/// Number of `FsPool` workers detached instead of joined at teardown.
///
/// A non-zero value reports a blocking disk call that outlived its loop past
/// `DROP_JOIN_WAIT`; the worker keeps running until the kernel call returns and
/// then exits on the shutdown flag it already observed. That call keeps the
/// payload of its cancelled job alive, so the descriptor, the buffer and the
/// result slot of that one job are leaked with it.
#[inline]
pub fn detached_worker_cnt() -> u64 {
  DETACHED_WORKER_CNT.load(Ordering::Relaxed)
}

/// Joins `worker` with a bound, reporting whether it finished in time.
///
/// `JoinHandle::join` has no timeout, so the wait polls `is_finished` up to the
/// deadline and detaches past it. Detaching is only sound because the caller
/// leaks every payload the detached worker can still reach; a worker that
/// returned in time leaves no such payload and the core state is released
/// normally.
fn join_bounded(worker: JoinHandle<()>, wait: Duration) -> bool {
  let deadline = Instant::now() + wait;
  loop {
    if worker.is_finished() {
      let _ = worker.join();
      return true;
    }
    if Instant::now() >= deadline {
      // Dropping the handle detaches the thread instead of blocking the loop on
      // a device call that may never return.
      drop(worker);
      return false;
    }
    thread::sleep(DROP_JOIN_POLL);
  }
}

impl AuxDrain for FsPool {
  fn drain(&self) -> usize {
    // Abandoned payloads are moved out of the state so their destructors run
    // after the `RefCell` borrow is released: a `!Send` owner may call back
    // into the pool, which a live borrow would turn into `BorrowMutError`.
    let mut release_li: Vec<Box<dyn Any>> = Vec::new();
    // One borrow drains the ring, pumps the staging queue and takes the wakers
    // out, so nothing is released or resumed while the state is still borrowed.
    let (drained, pushed, mut waker_buf) = {
      let mut guard = self.state.borrow_mut();
      // One deref of the guard keeps the slot, outcome and waker fields as
      // disjoint borrows of the same state.
      let state: &mut PoolState = &mut guard;
      let mut drained = 0;
      while let Some(done) = self.shared.done_ring.try_pop() {
        drained += 1;
        release_ring(&mut state.ring_free, done.ring_id);
        state.in_flight_cnt -= 1;
        if let Some(boxed) = done.recycle {
          recycle_box(state, boxed);
        }
        let idx = done.key.idx as usize;
        if let Some(ring) = state.slot_ring_li.get_mut(idx) {
          *ring = None;
        }
        let orphan = {
          let Some(slot) = state.slab.get_checked_mut(done.key) else {
            // The slot was already released; nothing owns the outcome.
            continue;
          };
          let orphan = matches!(slot.state(), SlotState::Orphan | SlotState::OrphanNotif);
          if !orphan {
            let code = outcome_code(&done.outcome);
            if let Some(outcome) = state.outcome_li.get_mut(idx) {
              *outcome = Some(done.outcome);
            }
            if let CompleteAction::Wake(waker) = slot.complete(code, 0, false) {
              state.waker_buf.push(waker);
            }
          }
          orphan
        };
        if orphan {
          // The abandoned payload is parked beside the slot; move it out so it
          // drops on the core that created it, but outside the state borrow.
          if let Some(owner) = state.orphan_li.get_mut(idx).and_then(Option::take) {
            release_li.push(owner);
          }
          if let Some(slot) = state.slab.get_checked_mut(done.key) {
            slot.complete(0, 0, false);
          }
          state.slab.free(done.key);
        }
      }
      let pushed = pump_staging(state, &self.shared);
      (drained, pushed, take(&mut state.waker_buf))
    };
    if pushed {
      self.shared.doorbell.ring();
    }
    // Destructors of abandoned payloads may re-enter the pool, so they run
    // before any waker is resumed and after the state borrow ended.
    drop(release_li);
    // Wakers run after the borrow ends, so a woken task can enter the pool
    // again; the emptied buffer keeps its allocation for the next burst.
    for waker in waker_buf.drain(..) {
      waker.wake();
    }
    // The buffer goes back only when it still owns capacity; the borrow is
    // taken after every waker ran, so a resumed task never sees a live one.
    if waker_buf.capacity() != 0 {
      let mut state = self.state.borrow_mut();
      if state.waker_buf.is_empty() {
        state.waker_buf = waker_buf;
      }
    }
    drained
  }
}

/// Future of one submitted operation.
#[must_use = "dropping the future cancels the operation"]
pub struct FsFuture<R: 'static> {
  /// Pool the slot belongs to.
  pool: Rc<FsPool>,
  /// Slot reserved for this operation.
  key: SlotKey,
  /// Payload the caller keeps alive until the operation completes.
  owner: Option<R>,
  /// Set once the outcome was handed out.
  done: bool,
}

impl<R: 'static> Unpin for FsFuture<R> {}

impl<R: 'static> Future for FsFuture<R> {
  type Output = (FsOutcome, R);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let idx = this.key.idx as usize;
    let ready = {
      let mut state = this.pool.state.borrow_mut();
      let completed = state
        .slab
        .get_checked(this.key)
        .is_some_and(|slot| slot.take_result().is_some());
      if completed {
        let outcome = state
          .outcome_li
          .get_mut(idx)
          .and_then(Option::take)
          .unwrap_or(FsOutcome::Cancelled);
        if let Some(ring) = state.slot_ring_li.get_mut(idx) {
          *ring = None;
        }
        state.slab.free(this.key);
        Some(outcome)
      } else {
        if let Some(slot) = state.slab.get_checked_mut(this.key) {
          slot.register_waker(cx.waker());
        }
        None
      }
    };
    match ready {
      Some(outcome) => {
        this.done = true;
        let owner = this.owner.take().expect("the owner leaves only once");
        Poll::Ready((outcome, owner))
      }
      None => Poll::Pending,
    }
  }
}

impl<R: 'static> Drop for FsFuture<R> {
  fn drop(&mut self) {
    if self.done {
      return;
    }
    let mut state = self.pool.state.borrow_mut();
    let idx = self.key.idx as usize;
    let slot_state = state.slab.get_checked(self.key).map(|slot| slot.state());
    let ring_id = state.slot_ring_li.get(idx).copied().flatten();
    match slot_state {
      // The slot was already released, so only the payload is left to drop.
      None => {}
      Some(SlotState::Completed) => {
        if let Some(outcome) = state.outcome_li.get_mut(idx) {
          *outcome = None;
        }
        if let Some(ring) = state.slot_ring_li.get_mut(idx) {
          *ring = None;
        }
        if let Some(entry) = state.orphan_li.get_mut(idx) {
          *entry = None;
        }
        state.slab.free(self.key);
      }
      Some(_) => match ring_id {
        Some(ring_id) => {
          // The worker may already hold the job. The flag makes it skip the
          // call when it has not started yet.
          self.pool.shared.cancel_li[ring_id as usize].store(true, Ordering::Release);
          // The slot is still in flight, so the worker owns it: mark it
          // orphaned and park the payload beside it, where the completion
          // drain drops it on this core.
          if let Some(slot) = state.slab.get_checked_mut(self.key) {
            slot.abandon_keep_ctx();
          }
          if let Some(owner) = self.owner.take() {
            if state.orphan_li.len() <= idx {
              state.orphan_li.resize_with(idx + 1, || None);
            }
            state.orphan_li[idx] = Some(Box::new(owner));
          }
        }
        None => {
          // Still staged: no worker can reach the slot, so it is freed at once
          // and the staging pump skips the now stale key.
          state.slab.free(self.key);
          if let Some(entry) = state.orphan_li.get_mut(idx) {
            *entry = None;
          }
          self
            .pool
            .shared
            .skipped_cancel_cnt
            .fetch_add(1, Ordering::Relaxed);
        }
      },
    }
    // The payload drops only after the borrow is gone, so a re-entrant
    // destructor can enter the pool again.
    drop(state);
  }
}

/// Returns one finished buffer to its idle pool, dropping it when the pool is
/// already at [`IDLE_BUF_CAP`].
fn recycle_box(state: &mut PoolState, boxed: RecycleBox) {
  match boxed {
    RecycleBox::Path(slot) => {
      if state.path_pool_li.len() < IDLE_BUF_CAP {
        state.path_pool_li.push(IdlePath(slot));
      }
    }
    RecycleBox::Iov(slot) => {
      if state.iov_pool_li.len() < IDLE_BUF_CAP {
        state.iov_pool_li.push(IdleIov(slot));
      }
    }
  }
}

/// Reserves a slot for `op` and hands it to the worker when a ring slot is free.
///
/// Returns the reserved key and whether the job reached the submission ring.
fn stage_job(state: &mut PoolState, shared: &PoolShared, op: FsOp) -> (SlotKey, bool) {
  let key = state.slab.alloc(KIND_FS, 0);
  let idx = key.idx as usize;
  if state.outcome_li.len() <= idx {
    state.outcome_li.resize_with(idx + 1, || None);
    state.slot_ring_li.resize(idx + 1, None);
  }
  // A recycled slot index must start without the outcome of its last use.
  state.outcome_li[idx] = None;
  if let Some(entry) = state.orphan_li.get_mut(idx) {
    *entry = None;
  }
  let pushed = push_to_ring(state, shared, key, op, false);
  (key, pushed)
}

/// Hands `key` to the worker, staging it when no ring room is left.
///
/// `fallback_front` keeps the order of jobs pumped from the staging queue and
/// sends fresh submissions to its back. Returns whether the job reached the
/// submission ring.
fn push_to_ring(
  state: &mut PoolState,
  shared: &PoolShared,
  key: SlotKey,
  op: FsOp,
  fallback_front: bool,
) -> bool {
  let idx = key.idx as usize;
  let Some(ring_id) = claim_ring(&mut state.ring_free) else {
    stage_back_or_front(state, StagedJob { key, op }, fallback_front);
    return false;
  };
  shared.cancel_li[ring_id as usize].store(false, Ordering::Relaxed);
  if let Some(ring) = state.slot_ring_li.get_mut(idx) {
    *ring = Some(ring_id);
  }
  state.in_flight_cnt += 1;
  match shared.sub_ring.try_push(SubJob { key, ring_id, op }) {
    Ok(()) => true,
    Err(job) => {
      // A free ring slot always leaves a free ring entry, so this fallback only
      // keeps the job staged instead of losing it.
      release_ring(&mut state.ring_free, ring_id);
      state.in_flight_cnt -= 1;
      if let Some(ring) = state.slot_ring_li.get_mut(idx) {
        *ring = None;
      }
      stage_back_or_front(
        state,
        StagedJob {
          key: job.key,
          op: job.op,
        },
        fallback_front,
      );
      false
    }
  }
}

/// Appends a staged job, or prepends it to preserve the pump order.
fn stage_back_or_front(state: &mut PoolState, job: StagedJob, front: bool) {
  if front {
    state.staging_li.push_front(job);
  } else {
    state.staging_li.push_back(job);
  }
}

/// Moves staged jobs into every ring slot the completion drain freed.
fn pump_staging(state: &mut PoolState, shared: &PoolShared) -> bool {
  let mut pushed = false;
  while let Some(staged) = state.staging_li.pop_front() {
    if state.slab.get_ptr_checked(staged.key).is_none() {
      // The future was dropped while staged; its slot is already free.
      continue;
    }
    if !push_to_ring(state, shared, staged.key, staged.op, true) {
      // No ring room is left; the job went back to the front of the queue.
      break;
    }
    pushed = true;
  }
  pushed
}

/// Claims the lowest free ring slot.
fn claim_ring(ring_free: &mut [u64; RING_WORD_CNT]) -> Option<u8> {
  let pos = ring_free.iter().position(|&word| word != 0)?;
  let word = ring_free[pos];
  ring_free[pos] = word & (word - 1);
  Some((pos * u64::BITS as usize + word.trailing_zeros() as usize) as u8)
}

/// Returns `ring_id` to the free bitmap.
fn release_ring(ring_free: &mut [u64; RING_WORD_CNT], ring_id: u8) {
  let idx = ring_id as usize;
  ring_free[idx / u64::BITS as usize] |= 1u64 << (idx % u64::BITS as usize);
}

/// Runs until the pool shuts down: take a batch, answer it, park on the bell.
fn worker_loop(shared: &PoolShared) {
  if let Some(hook) = shared.on_worker_start {
    hook();
  }
  // The user-initiated class keeps the worker on the performance cores, so a
  // synchronous burst does not pay the cross-cluster wake latency of an
  // efficiency core and keeps the disk computation at full speed.
  #[cfg(target_os = "macos")]
  probe_worker_qos(shared);
  loop {
    let mut pushed = false;
    let mut worked = false;
    while let Some(job) = shared.sub_ring.try_pop() {
      worked = true;
      // A cancelled job never ran, and a panicking one cannot report its
      // buffer: both drop the box here on the worker without a leak.
      let (outcome, recycle) = if shared.cancel_li[job.ring_id as usize].load(Ordering::Acquire) {
        shared.skipped_cancel_cnt.fetch_add(1, Ordering::Relaxed);
        (FsOutcome::Cancelled, None)
      } else {
        // A panicking operation must still publish a completion: the core only
        // reclaims a ring slot from the completion ring, so losing this entry
        // would stall every later job of the loop.
        match catch_unwind(AssertUnwindSafe(|| exec_op(job.op))) {
          Ok(done) => done,
          Err(_) => (
            FsOutcome::Err(io::Error::other(TXT_WORKER_PANIC).into()),
            None,
          ),
        }
      };
      let done = DoneJob {
        key: job.key,
        ring_id: job.ring_id,
        outcome,
        recycle,
      };
      match shared.done_ring.try_push(done) {
        Ok(()) => pushed = true,
        // A ring slot is only handed out while a completion slot is free, so
        // the completion ring never fills; a debug build rejects the loss.
        Err(_) => debug_assert!(false, "completion ring overflow"),
      }
    }
    if pushed {
      let _ = shared.wake.wake();
    }
    if shared.shutdown.load(Ordering::SeqCst) {
      break;
    }
    if worked {
      // A low-depth synchronous burst often enqueues the next job while this
      // batch still runs, so a short bounded probe avoids a park/wake round
      // trip; the loop never spins while idle, keeping its CPU at zero.
      if spin_ready(shared) {
        continue;
      }
    }
    shared.doorbell.arm();
    // `park_until` evaluates its predicate before it sleeps, so a job that
    // arrived while the bell was armed is still picked up here.
    shared
      .doorbell
      .park_until(|| !shared.sub_ring.is_empty() || shared.shutdown.load(Ordering::SeqCst));
    shared.doorbell.disarm();
  }
}

/// Probes the submission ring for a bounded time after a finished batch.
///
/// Returns `true` when the next job or the shutdown signal already arrived, so
/// the caller loops instead of parking. The probe spends the default [`Backoff`]
/// budget, which bounds the cost when the producer stays quiet.
fn spin_ready(shared: &PoolShared) -> bool {
  let mut backoff = Backoff::new();
  loop {
    if !shared.sub_ring.is_empty() || shared.shutdown.load(Ordering::Acquire) {
      return true;
    }
    if backoff.is_done() {
      return false;
    }
    backoff.snooze();
  }
}

/// Records the quality-of-service class the worker really runs with.
///
/// The class is a Darwin concept: Linux has no per-thread QoS, so the reported
/// value stays zero there and the field still exists for the shared API.
#[cfg(target_os = "macos")]
fn probe_worker_qos(shared: &PoolShared) {
  const QOS_CLASS_USER_INITIATED: c_uint = 0x19;

  unsafe extern "C" {
    fn pthread_set_qos_class_self_np(qos_class: c_uint, relative_priority: c_int) -> c_int;
    fn pthread_get_qos_class_np(
      pthread: libc::pthread_t,
      qos_class: *mut c_uint,
      relative_priority: *mut c_int,
    ) -> c_int;
  }

  // SAFETY: the call only rewrites the QoS class of the calling thread and does
  // not touch caller memory.
  let _ = unsafe { pthread_set_qos_class_self_np(QOS_CLASS_USER_INITIATED, 0) };
  let mut qos: c_uint = 0;
  // SAFETY: the calling thread is queried, `qos` is writable, and the optional
  // relative-priority out-parameter accepts a null pointer.
  let rc = unsafe { pthread_get_qos_class_np(pthread_self(), &raw mut qos, ptr::null_mut()) };
  if rc == 0 {
    shared.worker_qos.store(qos, Ordering::Relaxed);
  }
}

/// Runs one operation on the worker thread.
///
/// The returned buffer is the box the operation held, so the core can put it
/// back into its idle pools instead of allocating on the next burst.
fn exec_op(op: FsOp) -> (FsOutcome, Option<RecycleBox>) {
  match op.kind {
    FsOpKind::Nop => (FsOutcome::Ok(0), None),
    FsOpKind::Callback(callback, arg) => (
      callback(arg).map_or_else(FsOutcome::Err, FsOutcome::Ok),
      None,
    ),
    FsOpKind::Task(f) => {
      f();
      (FsOutcome::Ok(0), None)
    }
    FsOpKind::Open {
      path,
      flag,
      mode,
      direct,
      no_cache,
    } => {
      let outcome = open_file(path.as_c_str(), flag, mode, direct, no_cache)
        .map_or_else(FsOutcome::Err, FsOutcome::Opened);
      (outcome, Some(RecycleBox::Path(path)))
    }
    FsOpKind::Close(fd) => {
      // Dropping the descriptor runs the close here, where a release that
      // blocks on a network file system cannot stall the core.
      drop(fd);
      (FsOutcome::Ok(0), None)
    }
    FsOpKind::ReadAt { fd, ptr, len, off } => (
      pread_at(fd, ptr, len, off).map_or_else(FsOutcome::Err, FsOutcome::Ok),
      None,
    ),
    FsOpKind::WriteAt { fd, ptr, len, off } => (
      pwrite_at(fd, ptr, len, off).map_or_else(FsOutcome::Err, FsOutcome::Ok),
      None,
    ),
    FsOpKind::WriteAppend { fd, ptr, len } => (
      write_append_fd(fd, ptr, len).map_or_else(FsOutcome::Err, FsOutcome::Ok),
      None,
    ),
    FsOpKind::ReadvAt { fd, iov, off } => {
      let outcome = preadv_at(fd, &iov, off).map_or_else(FsOutcome::Err, FsOutcome::Ok);
      (outcome, Some(RecycleBox::Iov(iov)))
    }
    FsOpKind::WritevAt { fd, iov, off } => {
      let outcome = pwritev_at(fd, &iov, off).map_or_else(FsOutcome::Err, FsOutcome::Ok);
      (outcome, Some(RecycleBox::Iov(iov)))
    }
    FsOpKind::WritevAppend { fd, iov } => {
      let outcome = writev_append_fd(fd, &iov).map_or_else(FsOutcome::Err, FsOutcome::Ok);
      (outcome, Some(RecycleBox::Iov(iov)))
    }
  }
}

/// Positional read that retries a signal interruption.
fn pread_at(fd: RawFd, dst: *mut u8, len: usize, off: u64) -> IoResult<usize> {
  let off = checked_off(off)?;
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted and `dst` names
    // `len` writable bytes kept alive by the owner of the in-flight slot.
    unsafe { pread(fd, dst.cast::<c_void>(), len, off) }
  })
}

/// Positional write that retries a signal interruption.
fn pwrite_at(fd: RawFd, src: *const u8, len: usize, off: u64) -> IoResult<usize> {
  let off = checked_off(off)?;
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted and `src` names
    // `len` readable bytes kept alive by the owner of the in-flight slot.
    unsafe { pwrite(fd, src.cast::<c_void>(), len, off) }
  })
}

/// Positional scatter read that retries a signal interruption.
fn preadv_at(fd: RawFd, iov: &IovSet, off: u64) -> IoResult<usize> {
  let off = checked_off(off)?;
  let cnt = segment_cnt(iov)?;
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted, every segment of
    // `iov` names writable bytes kept alive and unaliased by the owner of the
    // in-flight slot, and `cnt` is the length of that table.
    unsafe { preadv(fd, iov.as_ptr(), cnt, off) }
  })
}

/// Positional scatter write that retries a signal interruption.
fn pwritev_at(fd: RawFd, iov: &IovSet, off: u64) -> IoResult<usize> {
  let off = checked_off(off)?;
  let cnt = segment_cnt(iov)?;
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted, every segment of
    // `iov` names readable bytes kept alive and unaliased by the owner of the
    // in-flight slot, and `cnt` is the length of that table.
    unsafe { pwritev(fd, iov.as_ptr(), cnt, off) }
  })
}

/// Narrows the segment count to the kernel argument type.
fn segment_cnt(iov: &IovSet) -> IoResult<c_int> {
  c_int::try_from(iov.len()).map_err(|_| iov_limit_err())
}

/// Append write that retries a signal interruption.
///
/// The call uses the shared cursor and the `O_APPEND` flag of `fd`, so the
/// kernel places the bytes at the end of the file atomically.
fn write_append_fd(fd: RawFd, src: *const u8, len: usize) -> IoResult<usize> {
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted and `src` names
    // `len` readable bytes kept alive by the owner of the in-flight slot.
    unsafe { write(fd, src.cast::<c_void>(), len) }
  })
}

/// Append scatter write that retries a signal interruption.
///
/// The call uses the shared cursor and the `O_APPEND` flag of `fd`, so the
/// kernel appends the whole vector atomically.
fn writev_append_fd(fd: RawFd, iov: &IovSet) -> IoResult<usize> {
  let cnt = segment_cnt(iov)?;
  retry_eintr_size(|| {
    // SAFETY: `fd` names the descriptor the caller submitted, every segment of
    // `iov` names readable bytes kept alive and unaliased by the owner of the
    // in-flight slot, and `cnt` is the length of that table.
    unsafe { writev(fd, iov.as_ptr(), cnt) }
  })
}

/// Converts a byte offset the kernel can represent.
fn checked_off(off: u64) -> IoResult<off_t> {
  if off > MAX_OFF {
    return Err(range_error());
  }
  Ok(off as off_t)
}

/// Status code stored in the in-flight slot of `outcome`.
fn outcome_code(outcome: &FsOutcome) -> i32 {
  match outcome {
    FsOutcome::Ok(n) => (*n).min(i32::MAX as usize) as i32,
    FsOutcome::Opened(_) => 0,
    // An error without an errno falls back to `EIO`, so a failure can never
    // collide with the success code zero.
    FsOutcome::Err(err) => -err.raw_os_error().unwrap_or(libc::EIO),
    FsOutcome::Cancelled => -ECANCELED,
  }
}

// The detach contract is a deliberate leak, so Miri's leak checker would reject
// this test even though it only exercises the intended behaviour.
#[cfg(all(test, not(miri)))]
#[path = "../tests/unit/pool.rs"]
mod test;
