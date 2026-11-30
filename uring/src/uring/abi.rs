#![cfg(target_os = "linux")]

//! Raw Linux `io_uring` ABI: kernel structures, constants and syscall wrappers.
//!
//! Every structure mirrors the kernel UAPI byte for byte and is pinned with a
//! compile-time size, alignment and offset check. The wrappers go straight to
//! `libc::syscall`, so no user-space ring library sits between this backend and
//! the kernel.

use std::{ffi::c_void, io, mem::offset_of, os::fd::RawFd};

use hio_trait::{IoError, IoResult, assert_align, assert_size};
#[cfg(any(feature = "tcp", feature = "fs"))]
use libc::iovec;
use libc::{
  SYS_io_uring_enter, SYS_io_uring_register, SYS_io_uring_setup, c_int, c_uint, off_t, syscall,
};
#[cfg(any(feature = "tcp", feature = "uds"))]
use libc::{sockaddr, socklen_t};

/// Opcodes and probe values this backend and its integration tests refer to.
///
/// The module is re-exported at the crate root, so a test or a higher layer can
/// name an operation instead of a bare kernel number.
pub mod op_code {
  /// No-op request.
  pub const OP_NOP: u8 = 0;
  /// Vectored read into an `iovec` array.
  pub const OP_READV: u8 = 1;
  /// Vectored write from an `iovec` array.
  pub const OP_WRITEV: u8 = 2;
  /// Flush a file to stable storage.
  pub const OP_FSYNC: u8 = 3;
  /// Read using pre-registered fixed buffers.
  pub const OP_READ_FIXED: u8 = 4;
  /// Write using pre-registered fixed buffers.
  pub const OP_WRITE_FIXED: u8 = 5;
  /// Arm a poll on a file descriptor.
  pub const OP_POLL_ADD: u8 = 6;
  /// Send one message described by a `msghdr`.
  pub const OP_SENDMSG: u8 = 9;
  /// Receive one message into a `msghdr`.
  pub const OP_RECVMSG: u8 = 10;
  /// Arm a relative timeout.
  pub const OP_TIMEOUT: u8 = 11;
  /// Remove or update one armed standalone timeout.
  ///
  /// Number 12 in the kernel's `enum io_uring_op`
  /// (`include/uapi/linux/io_uring.h`, stable since Linux 5.5): it sits between
  /// [`OP_TIMEOUT`] (11) and [`OP_ACCEPT`] (13), which this table already
  /// carries, so a removal can never collide with an accept.
  pub const OP_TIMEOUT_REMOVE: u8 = 12;
  /// Accept an incoming socket connection.
  pub const OP_ACCEPT: u8 = 13;
  /// Cancel a matching request.
  pub const OP_ASYNC_CANCEL: u8 = 14;
  /// Deadline linked to the entry before it.
  pub const OP_LINK_TIMEOUT: u8 = 15;
  /// Connect a socket to a remote address.
  pub const OP_CONNECT: u8 = 16;
  /// Preallocate a byte range of a file.
  pub const OP_FALLOCATE: u8 = 17;
  /// Open a path relative to a directory descriptor.
  pub const OP_OPENAT: u8 = 18;
  /// Close a file descriptor.
  pub const OP_CLOSE: u8 = 19;
  /// Fetch extended file attributes.
  pub const OP_STATX: u8 = 21;
  /// Read from a file into one buffer.
  pub const OP_READ: u8 = 22;
  /// Write one buffer to a file.
  pub const OP_WRITE: u8 = 23;
  /// Advise the kernel about a file range.
  pub const OP_FADVISE: u8 = 24;
  /// Send bytes on a connected socket.
  pub const OP_SEND: u8 = 26;
  /// Receive from a socket into one buffer.
  pub const OP_RECV: u8 = 27;
  /// Move bytes between a pipe and a file or socket.
  pub const OP_SPLICE: u8 = 30;
  /// Shut down one or both halves of a full-duplex socket.
  pub const OP_SHUTDOWN: u8 = 34;
  /// Rename one path to another.
  pub const OP_RENAMEAT: u8 = 35;
  /// Remove one path.
  pub const OP_UNLINKAT: u8 = 36;
  /// Create a directory.
  pub const OP_MKDIRAT: u8 = 37;
  /// Post a message to another ring.
  pub const OP_MSG_RING: u8 = 40;
  /// Send with zero-copy semantics.
  pub const OP_SEND_ZC: u8 = 47;
  /// Truncate a file.
  pub const OP_FTRUNCATE: u8 = 55;
}

/// Bytes the kernel reserves for the SQ and CQ ring header inside a shared
/// userspace ring region.
pub(crate) const KRING_SIZE: usize = 64;

/// Largest submission queue the kernel accepts, in entries.
pub(crate) const KERN_MAX_ENTRY: u32 = 32_768;

/// Largest completion queue the kernel accepts, in entries.
pub(crate) const KERN_MAX_CQ_ENTRY: u32 = 65_536;

/// Page size used when `sysconf` cannot report one.
pub(crate) const DEFAULT_PAGE_SIZE: usize = 4096;

/// Number of operation slots an `IORING_REGISTER_PROBE` buffer describes.
pub(crate) const PROBE_OP_MAX: usize = 256;

/// `IORING_SETUP_*` flag: the completion queue is polled from the submit path.
pub(crate) const IORING_SETUP_IOPOLL: u32 = 1 << 0;
/// `IORING_SETUP_*` flag: a kernel thread polls the submission queue.
pub(crate) const IORING_SETUP_SQPOLL: u32 = 1 << 1;
/// `IORING_SETUP_*` flag: the application provides the completion depth.
pub(crate) const IORING_SETUP_CQSIZE: u32 = 1 << 3;
/// `IORING_SETUP_*` flag: clamp oversized queue depths instead of failing.
pub(crate) const IORING_SETUP_CLAMP: u32 = 1 << 4;
/// `IORING_SETUP_*` flag: keep submitting after one request fails.
pub(crate) const IORING_SETUP_SUBMIT_ALL: u32 = 1 << 7;
/// `IORING_SETUP_*` flag: run task work when the task transitions anyway.
pub(crate) const IORING_SETUP_COOP_TASKRUN: u32 = 1 << 8;
/// `IORING_SETUP_*` flag: report pending task work in the SQ flags.
pub(crate) const IORING_SETUP_TASKRUN_FLAG: u32 = 1 << 9;
/// `IORING_SETUP_*` flag: only one task submits on this ring.
pub(crate) const IORING_SETUP_SINGLE_ISSUER: u32 = 1 << 12;
/// `IORING_SETUP_*` flag: run task work just before it is needed.
pub(crate) const IORING_SETUP_DEFER_TASKRUN: u32 = 1 << 13;
/// `IORING_SETUP_*` flag: the application provides the ring memory.
pub(crate) const IORING_SETUP_NO_MMAP: u32 = 1 << 14;
/// `IORING_SETUP_*` flag: skip the SQ index array indirection.
pub(crate) const IORING_SETUP_NO_SQARRAY: u32 = 1 << 16;

/// `IORING_FEAT_*` bit: one mapping holds both the SQ and CQ ring.
pub(crate) const IORING_FEAT_SINGLE_MMAP: u32 = 1 << 0;
/// `IORING_FEAT_*` bit: the kernel copies submission-time pointers during submit.
#[cfg(any(feature = "tcp", feature = "fs"))]
pub(crate) const IORING_FEAT_SUBMIT_STABLE: u32 = 1 << 2;
/// `IORING_FEAT_*` bit (bit 8): a blocking enter may carry an extended argument
/// with a relative timeout (`IORING_ENTER_EXT_ARG`), available since 5.11.
///
/// This is the kernel feature bit, not the enter flag: it shares its value only
/// with `IORING_FEAT_RW_CUR_POS` (bit 3), which every 5.6+ kernel advertises.
/// Using bit 3 here made 5.6–5.10 kernels look EXT_ARG-capable, so timeouts were
/// passed as an extended argument and rejected with `EINVAL`.
pub(crate) const IORING_FEAT_EXT_ARG: u32 = 1 << 8;
/// `IORING_FEAT_*` bit: an entry may skip its completion on success.
pub(crate) const IORING_FEAT_CQE_SKIP: u32 = 1 << 11;
/// `IORING_FEAT_*` bit: the ring can register its own descriptor.
pub(crate) const IORING_FEAT_REG_REG_RING: u32 = 1 << 13;
/// `IORING_FEAT_*` bit: blocking waits may carry `IORING_ENTER_NO_IOWAIT`.
pub(crate) const IORING_FEAT_NO_IOWAIT: u32 = 1 << 17;

/// `IORING_ENTER_*` flag: wait for `min_complete` completions.
pub(crate) const IORING_ENTER_GETEVENTS: u32 = 1 << 0;
/// `IORING_ENTER_*` flag: wake a sleeping kernel poll thread.
pub(crate) const IORING_ENTER_SQ_WAKEUP: u32 = 1 << 1;
/// `IORING_ENTER_*` flag: the sixth argument is an `IoUringGeteventArg`.
pub(crate) const IORING_ENTER_EXT_ARG: u32 = 1 << 3;
/// `IORING_ENTER_*` flag: `fd` is a ring descriptor index.
pub(crate) const IORING_ENTER_REGISTERED_RING: u32 = 1 << 4;
/// `IORING_ENTER_*` flag: this blocking wait must not count as iowait.
pub(crate) const IORING_ENTER_NO_IOWAIT: u32 = 1 << 7;

// The feature bit and the enter flag live in different bit namespaces. They must
// never share a value: bit 3 is `IORING_FEAT_RW_CUR_POS` on the feature side, so
// aliasing it to the enter flag makes every 5.6+ kernel claim EXT_ARG support.
const _: () = assert!(IORING_FEAT_EXT_ARG != IORING_ENTER_EXT_ARG);
const _: () = assert!(IORING_FEAT_EXT_ARG == 1 << 8);
const _: () = assert!(IORING_ENTER_EXT_ARG == 1 << 3);

/// `IORING_FSYNC_*` flag: flush only the data, not the metadata.
#[cfg(feature = "fs")]
pub(crate) const IORING_FSYNC_DATASYNC: u32 = 1 << 0;

/// `IOSQE_*` flag: post no completion when the request succeeds.
pub(crate) const IOSQE_CQE_SKIP_SUCCESS: u8 = 1 << 6;
/// `IOSQE_*` flag: chain this entry to the one after it.
pub(crate) const IOSQE_IO_LINK: u8 = 1 << 2;
/// `IOSQE_*` flag: pick a buffer from the registered buffer group.
#[cfg(feature = "tcp")]
pub(crate) const IOSQE_BUFFER_SELECT: u8 = 1 << 5;
/// `IOSQE_*` flag: `sqe::fd` holds an index into the registered file table.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IOSQE_FIXED_FILE: u8 = 1 << 0;

/// `IORING_REGISTER_*` opcode: register the user buffers fixed-buffer I/O reads
/// from and writes into.
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
pub(crate) const IORING_REGISTER_BUFFERS: u32 = 0;
/// `IORING_UNREGISTER_*` opcode: drop every registered fixed buffer.
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
pub(crate) const IORING_UNREGISTER_BUFFERS: u32 = 1;

/// `IORING_REGISTER_*` opcode: register a fixed file descriptor table.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IORING_REGISTER_FILES: u32 = 2;
/// `IORING_REGISTER_*` opcode: drop the fixed file descriptor table.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IORING_UNREGISTER_FILES: u32 = 3;
/// `IORING_REGISTER_*` opcode: replace entries of the fixed table.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IORING_REGISTER_FILES_UPDATE: u32 = 6;
/// `IORING_REGISTER_*` opcode: register a tagged resource table.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IORING_REGISTER_FILES2: u32 = 13;
/// `IoUringRsrcRegister::flag` bit: empty entries stay holes instead of failing.
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) const IORING_RSRC_REGISTER_SPARSE: u32 = 1 << 0;

/// `IORING_POLL_ADD_*` bit: keep the poll armed after the first event.
pub(crate) const IORING_POLL_ADD_MULTI: u32 = 1 << 0;

/// `ioprio` bit that keeps an accept entry reporting further connections.
///
/// The multishot flag travels in the priority word, exactly like liburing's
/// `io_uring_prep_multishot_accept`, and the accept flags keep their usual home
/// in `op_flag`.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const IORING_ACCEPT_MULTISHOT: u16 = 1;

/// `IORING_ASYNC_CANCEL_*` bit: cancel every request matching the key.
pub(crate) const IORING_ASYNC_CANCEL_ALL: u32 = 1 << 0;
/// `IORING_ASYNC_CANCEL_*` bit: match any request.
pub(crate) const IORING_ASYNC_CANCEL_ANY: u32 = 1 << 2;

/// `IORING_TIMEOUT_*` bit in `sqe::op_flag`: re-arm an armed timeout instead of
/// removing it, taking the new deadline from the `addr` timespec.
pub(crate) const IORING_TIMEOUT_UPDATE: u32 = 1 << 1;

/// `IORING_SQ_*` bit: the kernel poll thread sleeps and needs an explicit wake.
pub(crate) const IORING_SQ_NEED_WAKEUP: u32 = 1 << 0;
/// `IORING_SQ_*` bit: the completion queue overflowed and needs an enter.
pub(crate) const IORING_SQ_CQ_OVERFLOW: u32 = 1 << 1;
/// `IORING_SQ_*` bit: task work is pending and needs an enter.
pub(crate) const IORING_SQ_TASKRUN: u32 = 1 << 2;

/// `IORING_REGISTER_*` opcode: register a provided buffer ring.
#[cfg(feature = "tcp")]
pub(crate) const IORING_REGISTER_PBUF_RING: u32 = 22;
/// `IORING_UNREGISTER_*` opcode: drop a provided buffer ring.
#[cfg(feature = "tcp")]
pub(crate) const IORING_UNREGISTER_PBUF_RING: u32 = 23;

/// `IORING_REGISTER_*` opcode: enable NAPI busy polling for this ring.
#[cfg(feature = "net")]
pub(crate) const IORING_REGISTER_NAPI: u32 = 27;
/// `IORING_REGISTER_*` opcode: disable NAPI busy polling for this ring.
#[cfg(feature = "net")]
pub(crate) const IORING_UNREGISTER_NAPI: u32 = 28;

/// `IoUringNapi::opcode` value: register or unregister the tracking context.
#[cfg(feature = "net")]
pub(crate) const IO_URING_NAPI_REGISTER_OP: u8 = 0;

/// `IORING_RECV_MULTISHOT` bit inside `sqe::ioprio`.
#[cfg(feature = "tcp")]
pub(crate) const IORING_RECV_MULTISHOT: u16 = 1 << 1;

/// `IORING_CQE_F_*` bit: the same request will post another completion.
pub(crate) const IORING_CQE_F_MORE: u32 = 1 << 1;
/// `IORING_CQE_F_*` bit: second completion of a two-stage request.
pub(crate) const IORING_CQE_F_NOTIF: u32 = 1 << 3;
/// `IORING_CQE_F_*` bit: the selected block was only partially consumed and
/// keeps serving later completions (`IOU_PBUF_RING_INC` rings).
#[cfg(feature = "tcp")]
pub(crate) const IORING_CQE_F_BUF_MORE: u32 = 1 << 4;
/// `IORING_CQE_F_*` bit: the completion selected a buffer whose ID sits in
/// upper flag bits.
#[cfg(feature = "tcp")]
pub(crate) const IORING_CQE_F_BUFFER: u32 = 1 << 0;
/// Bit position of the selected buffer identifier inside CQE flags.
#[cfg(feature = "tcp")]
pub(crate) const IORING_CQE_BUFFER_SHIFT: u32 = 16;

/// `IORING_REGISTER_*` opcode: fill an operation support table.
pub(crate) const IORING_REGISTER_PROBE: u32 = 8;
/// `IORING_REGISTER_*` opcode: register the ring descriptor with itself.
pub(crate) const IORING_REGISTER_RING_FDS: u32 = 20;
/// `IORING_UNREGISTER_*` opcode: drop a registered ring descriptor.
pub(crate) const IORING_UNREGISTER_RING_FDS: u32 = 21;
/// High bit of a register opcode: address the ring by its registered index.
pub(crate) const IORING_REGISTER_USE_REGISTERED_RING: u32 = 1 << 31;
/// `io_uring_probe_op::flag` bit: the kernel implements this opcode.
pub(crate) const IO_URING_OP_SUPPORTED: u16 = 1 << 0;

/// `mmap` offset of the submission queue ring.
pub(crate) const IORING_OFF_SQ_RING: off_t = 0;
/// `mmap` offset of the completion queue ring.
pub(crate) const IORING_OFF_CQ_RING: off_t = 0x0800_0000;
/// `mmap` offset of the submission queue entries.
pub(crate) const IORING_OFF_SQES: off_t = 0x1000_0000;

/// Offsets of the shared submission queue words inside the ring mapping.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoSqringOffset {
  /// Shared producer-consumed head cursor.
  pub head: u32,
  /// Shared producer tail cursor.
  pub tail: u32,
  /// Mask selecting a ring slot from a cursor.
  pub ring_mask: u32,
  /// Number of submitted entries the ring can hold.
  pub ring_entry_cnt: u32,
  /// Shared flags word.
  pub flag: u32,
  /// Count of requests the kernel dropped.
  pub dropped: u32,
  /// Offset of the SQ index array.
  pub array: u32,
  /// Reserved.
  pub resv1: u32,
  /// Userspace address of the SQEs when the application provides memory.
  pub user_addr: u64,
}

assert_size!(IoSqringOffset, 40);
assert_align!(IoSqringOffset, 8);
const _: () = assert!(offset_of!(IoSqringOffset, user_addr) == 32);

/// Offsets of the shared completion queue words inside the ring mapping.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoCqringOffset {
  /// Shared consumer head cursor.
  pub head: u32,
  /// Shared producer tail cursor.
  pub tail: u32,
  /// Mask selecting a ring slot from a cursor.
  pub ring_mask: u32,
  /// Number of completion entries the ring can hold.
  pub ring_entry_cnt: u32,
  /// Count of completions that did not fit and were queued internally.
  pub overflow: u32,
  /// Offset of the CQE array.
  pub cqe: u32,
  /// Shared flags word.
  pub flag: u32,
  /// Reserved.
  pub resv1: u32,
  /// Userspace address of the ring region when the application provides it.
  pub user_addr: u64,
}

assert_size!(IoCqringOffset, 40);
assert_align!(IoCqringOffset, 8);
const _: () = assert!(offset_of!(IoCqringOffset, user_addr) == 32);

/// Parameters of `io_uring_setup`, copied back with the negotiated geometry.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringParam {
  /// Submission queue depth the kernel accepted.
  pub sq_entry_cnt: u32,
  /// Completion queue depth the kernel accepted.
  pub cq_entry_cnt: u32,
  /// Negotiated setup flags.
  pub flag: u32,
  /// CPU of an SQ poll thread.
  pub sq_thread_cpu: u32,
  /// Idle timeout of an SQ poll thread.
  pub sq_thread_idle: u32,
  /// Supported feature bits.
  pub feat_flag: u32,
  /// Ring descriptor a work queue attaches to.
  pub wq_fd: u32,
  /// Reserved.
  pub resv: [u32; 3],
  /// Submission queue ring offsets.
  pub sq_off: IoSqringOffset,
  /// Completion queue ring offsets.
  pub cq_off: IoCqringOffset,
}

assert_size!(IoUringParam, 120);
assert_align!(IoUringParam, 8);
const _: () = assert!(offset_of!(IoUringParam, feat_flag) == 20);
const _: () = assert!(offset_of!(IoUringParam, sq_off) == 40);
const _: () = assert!(offset_of!(IoUringParam, cq_off) == 80);

/// One submission queue entry, exactly one 64-byte cache line.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sqe {
  /// Operation code.
  pub opcode: u8,
  /// Per-request `IOSQE_*` flags.
  pub flag: u8,
  /// Request priority.
  pub ioprio: u16,
  /// Target file descriptor.
  pub fd: i32,
  /// Offset or secondary address argument.
  pub off: u64,
  /// Buffer or argument address.
  pub addr: u64,
  /// Buffer length or argument count.
  pub len: u32,
  /// Operation-specific flags, including the poll event mask.
  pub op_flag: u32,
  /// Opaque value returned in the completion.
  pub user_data: u64,
  /// Registered buffer index.
  pub buf_index: u16,
  /// Registered personality.
  pub personality: u16,
  /// Registered file index or splice input descriptor.
  pub splice_fd_in: u32,
  /// Third address argument.
  pub addr3: u64,
  /// Reserved.
  pub pad2: u64,
}

assert_size!(Sqe, 64);
assert_align!(Sqe, 8);
const _: () = assert!(offset_of!(Sqe, fd) == 4);
const _: () = assert!(offset_of!(Sqe, addr) == 16);
const _: () = assert!(offset_of!(Sqe, len) == 24);
const _: () = assert!(offset_of!(Sqe, op_flag) == 28);
const _: () = assert!(offset_of!(Sqe, user_data) == 32);

impl Sqe {
  /// Creates an all-zero entry.
  #[inline]
  pub(crate) const fn zeroed() -> Self {
    Self {
      opcode: 0,
      flag: 0,
      ioprio: 0,
      fd: 0,
      off: 0,
      addr: 0,
      len: 0,
      op_flag: 0,
      user_data: 0,
      buf_index: 0,
      personality: 0,
      splice_fd_in: 0,
      addr3: 0,
      pad2: 0,
    }
  }

  /// Prepares a no-op request identified by `user_data`.
  #[inline]
  pub(crate) const fn prep_nop(user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_NOP,
      fd: -1,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a level poll that reports `mask` events on `fd`.
  #[inline]
  pub(crate) const fn prep_poll_add(fd: i32, mask: u32, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_POLL_ADD,
      fd,
      // The kernel swaps the two 16-bit halves of `poll32_events` on a
      // big-endian build, so the event mask goes in the upper half there.
      #[cfg(target_endian = "big")]
      op_flag: mask.rotate_left(16),
      #[cfg(target_endian = "little")]
      op_flag: mask,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a level poll for readable data on `fd`.
  #[inline]
  pub(crate) const fn prep_poll_in(fd: i32, user_data: u64) -> Self {
    Self::prep_poll_add(fd, libc::POLLIN as u32, user_data)
  }

  /// Prepares an asynchronous close of `fd`.
  #[cfg(any(feature = "net", feature = "fs"))]
  #[inline]
  pub(crate) const fn prep_close(fd: RawFd, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_CLOSE,
      fd,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Addresses a registered file index instead of a raw descriptor.
  #[cfg(any(feature = "net", feature = "fs"))]
  #[inline]
  pub(crate) const fn with_fixed_file(mut self, fixed_idx: u32) -> Self {
    self.fd = fixed_idx as RawFd;
    self.flag |= IOSQE_FIXED_FILE;
    self
  }

  /// Addresses a registered file index when one is available.
  #[cfg(any(
    feature = "tcp",
    feature = "udp",
    feature = "uds",
    feature = "net",
    feature = "fs"
  ))]
  #[inline]
  pub(crate) const fn with_maybe_fixed(self, fixed_idx: Option<u32>) -> Self {
    match fixed_idx {
      Some(idx) => self.with_fixed_file(idx),
      None => self,
    }
  }

  /// Prepares a multishot accept that reports one connection per completion.
  ///
  /// No address buffer is supplied: one buffer cannot hold the peer address of
  /// every connection the entry accepts, so the caller resolves the peer from
  /// the accepted descriptor instead.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn prep_accept_multi(fd: RawFd, flag: i32, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_ACCEPT,
      ioprio: IORING_ACCEPT_MULTISHOT,
      fd,
      op_flag: flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares an accept that stores the peer address in `addr`.
  ///
  /// The kernel writes the peer address and its length through the two
  /// pointers, so both must stay valid until the request completes.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn prep_accept(
    fd: RawFd,
    addr: *mut sockaddr,
    addr_len: *mut socklen_t,
    flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_ACCEPT,
      fd,
      addr: addr.addr() as u64,
      // A second address argument: the kernel reads and updates the length.
      off: addr_len.addr() as u64,
      op_flag: flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a connect to the address held in `addr`.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn prep_connect(
    fd: RawFd,
    addr: *const sockaddr,
    addr_len: socklen_t,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_CONNECT,
      fd,
      addr: addr.addr() as u64,
      off: u64::from(addr_len),
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a receive into `buf` with message flags `msg_flag`.
  #[cfg(any(feature = "tcp", feature = "uds", feature = "net"))]
  #[inline]
  pub(crate) fn prep_recv(
    fd: RawFd,
    buf: *mut u8,
    len: u32,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_RECV,
      fd,
      addr: buf.addr() as u64,
      len,
      op_flag: msg_flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a send of `len` bytes from `buf` with message flags `msg_flag`.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn prep_send(
    fd: RawFd,
    buf: *const u8,
    len: u32,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_SEND,
      fd,
      addr: buf.addr() as u64,
      len,
      op_flag: msg_flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a receive of up to `len` bytes that takes its buffer from buffer
  /// group `bgid`.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) const fn prep_recv_select(
    fd: RawFd,
    bgid: u16,
    len: u32,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_RECV,
      flag: IOSQE_BUFFER_SELECT,
      fd,
      len,
      op_flag: msg_flag as u32,
      user_data,
      buf_index: bgid,
      ..Self::zeroed()
    }
  }

  /// Prepares a multishot receive that keeps selecting blocks from `bgid`.
  ///
  /// The multishot bit travels in the priority word, exactly like liburing's
  /// `io_uring_prep_recv_multishot`, while `IOSQE_BUFFER_SELECT` stays in the
  /// per-entry flags.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) const fn prep_recv_select_multi(
    fd: RawFd,
    bgid: u16,
    len: u32,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    let mut sqe = Self::prep_recv_select(fd, bgid, len, msg_flag, user_data);
    sqe.ioprio |= IORING_RECV_MULTISHOT;
    sqe
  }

  /// Prepares a zero-copy send of `len` bytes from `buf`.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn prep_send_zc(
    fd: RawFd,
    buf: *const u8,
    len: u32,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_SEND_ZC,
      fd,
      addr: buf.addr() as u64,
      len,
      op_flag: msg_flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a zero-copy send whose payload lies in registered slot `buf_index`.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn prep_send_zc_fixed(
    fd: RawFd,
    buf: *const u8,
    len: u32,
    msg_flag: i32,
    buf_index: u16,
    user_data: u64,
  ) -> Self {
    let mut sqe = Self::prep_send_zc(fd, buf, len, msg_flag, user_data);
    sqe.ioprio |= IORING_RECVSEND_FIXED_BUF;
    sqe.buf_index = buf_index;
    sqe
  }

  /// Prepares a vectored read from the `iov_cnt` entries at `iov`.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn prep_readv(fd: RawFd, iov: *const iovec, iov_cnt: u32, user_data: u64) -> Self {
    Self::prep_readv_at(fd, iov, iov_cnt, 0, user_data)
  }

  /// Prepares a positional vectored read at `off` into the `iov_cnt` entries at `iov`.
  #[cfg(any(feature = "tcp", feature = "fs"))]
  #[inline]
  pub(crate) fn prep_readv_at(
    fd: RawFd,
    iov: *const iovec,
    iov_cnt: u32,
    off: u64,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_READV,
      fd,
      addr: iov.addr() as u64,
      len: iov_cnt,
      off,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a vectored write from the `iov_cnt` entries at `iov`.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn prep_writev(fd: RawFd, iov: *const iovec, iov_cnt: u32, user_data: u64) -> Self {
    Self::prep_writev_at(fd, iov, iov_cnt, 0, user_data)
  }

  /// Prepares a positional vectored write at `off` from the `iov_cnt` entries at `iov`.
  #[cfg(any(feature = "tcp", feature = "fs"))]
  #[inline]
  pub(crate) fn prep_writev_at(
    fd: RawFd,
    iov: *const iovec,
    iov_cnt: u32,
    off: u64,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_WRITEV,
      fd,
      addr: iov.addr() as u64,
      len: iov_cnt,
      off,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a positional read into registered buffer slot `buf_index`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_read_fixed(
    fd: RawFd,
    buf: *mut u8,
    len: u32,
    off: u64,
    buf_index: u16,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_READ_FIXED,
      fd,
      addr: buf.addr() as u64,
      len,
      off,
      buf_index,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a positional write from registered buffer slot `buf_index`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_write_fixed(
    fd: RawFd,
    buf: *const u8,
    len: u32,
    off: u64,
    buf_index: u16,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_WRITE_FIXED,
      fd,
      addr: buf.addr() as u64,
      len,
      off,
      buf_index,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a shutdown of the `how` half of a socket.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) const fn prep_shutdown(fd: RawFd, how: i32, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_SHUTDOWN,
      fd,
      len: how as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a receive of one `msghdr` from `fd`.
  ///
  /// The kernel reads and writes the message header, which must stay valid
  /// until the request completes.
  #[cfg(any(feature = "udp", feature = "net"))]
  #[inline]
  pub(crate) fn prep_recvmsg(
    fd: RawFd,
    msg: *mut libc::msghdr,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_RECVMSG,
      fd,
      addr: msg.addr() as u64,
      // One message header.
      len: 1,
      off: 0,
      op_flag: msg_flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a send of one `msghdr` on `fd`.
  ///
  /// The kernel reads the message header and every buffer it names until the
  /// request completes.
  #[cfg(any(feature = "udp", feature = "net"))]
  #[inline]
  pub(crate) fn prep_sendmsg(
    fd: RawFd,
    msg: *const libc::msghdr,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_SENDMSG,
      fd,
      addr: msg.addr() as u64,
      // One message header.
      len: 1,
      off: 0,
      op_flag: msg_flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a multishot `recvmsg` that keeps selecting blocks from buffer
  /// group `bgid`.
  ///
  /// The multishot bit travels in the priority word and
  /// [`IOSQE_BUFFER_SELECT`] stays in the per-entry flags, exactly like
  /// liburing's `io_uring_prep_recvmsg_multishot`. The header still names the
  /// user `msghdr`, whose `msg_namelen` and `msg_controllen` reserve space at
  /// the head of every selected block; the kernel then writes one
  /// [`IoUringRecvmsgOut`], the peer address, the ancillary data and the
  /// payload into the block and reports the total through the completion, so
  /// one entry serves a whole datagram burst without a fresh submission per
  /// datagram.
  #[cfg(all(feature = "udp", feature = "tcp"))]
  #[inline]
  pub(crate) fn prep_recvmsg_multishot(
    fd: RawFd,
    msg: *mut libc::msghdr,
    bgid: u16,
    msg_flag: i32,
    user_data: u64,
  ) -> Self {
    let mut sqe = Self::prep_recvmsg(fd, msg, msg_flag, user_data);
    sqe.ioprio |= IORING_RECV_MULTISHOT;
    sqe.flag |= IOSQE_BUFFER_SELECT;
    // The buffer group rides the registered-buffer-index word, exactly like
    // `prep_recv_select` names it.
    sqe.buf_index = bgid;
    sqe
  }

  /// Prepares an open of `path` relative to `dfd`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_openat(
    dfd: RawFd,
    path: *const libc::c_char,
    flag: i32,
    mode: libc::mode_t,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_OPENAT,
      fd: dfd,
      addr: path.addr() as u64,
      len: mode,
      off: 0,
      op_flag: flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a read of `len` bytes into `buf` at file offset `off`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_read(fd: RawFd, buf: *mut u8, len: u32, off: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_READ,
      fd,
      addr: buf.addr() as u64,
      len,
      off,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a write of `len` bytes from `buf` at file offset `off`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_write(fd: RawFd, buf: *const u8, len: u32, off: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_WRITE,
      fd,
      addr: buf.addr() as u64,
      len,
      off,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a flush of `fd` with `IORING_FSYNC_*` flags.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) const fn prep_fsync(fd: RawFd, fsync_flag: u32, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_FSYNC,
      fd,
      op_flag: fsync_flag,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a truncation of `fd` to `len` bytes.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) const fn prep_ftruncate(fd: RawFd, len: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_FTRUNCATE,
      fd,
      off: len,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a preallocation of `[off, off + len)` in `fd` with `mode`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) const fn prep_fallocate(
    fd: RawFd,
    mode: i32,
    off: u64,
    len: u64,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_FALLOCATE,
      fd,
      addr: len,
      len: mode as u32,
      off,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares an advice of `advice` for the `len` bytes at `off` in `fd`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) const fn prep_fadvise(
    fd: RawFd,
    off: u64,
    len: u32,
    advice: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_FADVISE,
      fd,
      len,
      off,
      op_flag: advice as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a statx of `path` relative to `dfd` into `statx`.
  ///
  /// The kernel writes the attributes through `statx`, which must stay valid
  /// until the request completes.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_statx(
    dfd: RawFd,
    path: *const libc::c_char,
    flag: i32,
    mask: u32,
    statx: *mut Statx,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_STATX,
      fd: dfd,
      addr: path.addr() as u64,
      len: mask,
      off: statx.addr() as u64,
      op_flag: flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a creation of directory `path` relative to `dfd`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_mkdirat(
    dfd: RawFd,
    path: *const libc::c_char,
    mode: libc::mode_t,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_MKDIRAT,
      fd: dfd,
      addr: path.addr() as u64,
      len: mode,
      off: 0,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a removal of `path` relative to `dfd` with `flag`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_unlinkat(
    dfd: RawFd,
    path: *const libc::c_char,
    flag: i32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_UNLINKAT,
      fd: dfd,
      addr: path.addr() as u64,
      op_flag: flag as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a rename of `old_path` to `new_path` with `flag`.
  #[cfg(feature = "fs")]
  #[inline]
  pub(crate) fn prep_renameat(
    old_dfd: RawFd,
    old_path: *const libc::c_char,
    new_dfd: RawFd,
    new_path: *const libc::c_char,
    flag: u32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_RENAMEAT,
      fd: old_dfd,
      addr: old_path.addr() as u64,
      len: new_dfd as u32,
      off: new_path.addr() as u64,
      op_flag: flag,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a splice from `fd_in` to `fd_out` with `splice_flag`.
  ///
  /// Either endpoint must be a pipe; a negative offset means the descriptor's
  /// current file position is used and advanced.
  #[cfg(all(feature = "fs", feature = "tcp"))]
  #[expect(
    clippy::too_many_arguments,
    reason = "mirrors the io_uring splice entry one kernel field at a time"
  )]
  #[inline]
  pub(crate) const fn prep_splice(
    fd_in: RawFd,
    off_in: i64,
    fd_out: RawFd,
    off_out: i64,
    len: u32,
    splice_flag: u32,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_SPLICE,
      fd: fd_out,
      addr: off_in as u64,
      len,
      off: off_out as u64,
      op_flag: splice_flag,
      splice_fd_in: fd_in as u32,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a multishot poll that stays armed after every event.
  #[inline]
  pub(crate) const fn prep_poll_in_multi(fd: i32, user_data: u64) -> Self {
    let mut sqe = Self::prep_poll_in(fd, user_data);
    sqe.len = IORING_POLL_ADD_MULTI;
    sqe
  }

  /// Prepares a message that posts one completion on another ring.
  ///
  /// The target ring receives `target_user_data` in the completion, while this
  /// entry reports through `src_user_data`. `cqe_skip` suppresses the source
  /// completion when the message is delivered.
  #[inline]
  pub(crate) const fn prep_msg_ring(
    target_fd: i32,
    target_user_data: u64,
    src_user_data: u64,
    cqe_skip: bool,
  ) -> Self {
    Self {
      opcode: op_code::OP_MSG_RING,
      flag: Self::cqe_skip_flag(cqe_skip),
      fd: target_fd,
      // `off` becomes the target completion's `user_data`; `len` becomes its
      // `res`, and a zero message carries no payload.
      off: target_user_data,
      len: 0,
      user_data: src_user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a cancel that matches the request carrying `target_user_data`.
  #[inline]
  pub(crate) const fn prep_cancel_user_data(
    target_user_data: u64,
    cancel_user_data: u64,
    cqe_skip: bool,
  ) -> Self {
    Self {
      opcode: op_code::OP_ASYNC_CANCEL,
      flag: Self::cqe_skip_flag(cqe_skip),
      fd: -1,
      addr: target_user_data,
      user_data: cancel_user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a cancel that matches every in-flight request.
  #[inline]
  pub(crate) const fn prep_cancel_any(cancel_user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_ASYNC_CANCEL,
      fd: -1,
      op_flag: IORING_ASYNC_CANCEL_ANY | IORING_ASYNC_CANCEL_ALL,
      user_data: cancel_user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a relative timeout whose deadline lives at `addr`.
  ///
  /// The deadline may sit in a byte-typed slot context, so the caller passes
  /// the already-known address instead of forcing a more-aligned Rust view of
  /// those bytes; the kernel only ever reads the address.
  #[inline]
  pub(crate) fn prep_timeout(addr: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_TIMEOUT,
      fd: -1,
      addr,
      // One timespec, and a zero event count so the entry acts as a pure timer
      // that only the deadline or a cancellation can finish.
      len: 1,
      off: 0,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a deadline linked to the entry immediately before it.
  ///
  /// The preceding entry must carry [`IOSQE_IO_LINK`] so the kernel ties the two
  /// together; when the deadline expires first, the kernel cancels the linked
  /// request and reports `-ECANCELED` for it. `addr` names one `KernelTimespec`
  /// with a relative deadline, which must stay valid until the request ends.
  #[inline]
  pub(crate) fn prep_link_timeout(addr: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_LINK_TIMEOUT,
      fd: -1,
      addr,
      // One timespec, and no flags in the offset word.
      len: 1,
      off: 0,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares a removal of the armed timeout whose entry carries
  /// `target_user_data`.
  ///
  /// The kernel matches the removal against `addr`, the target entry's
  /// `user_data` (`io_uring/timeout.c` reads `tr->addr` from `sqe->addr`), and
  /// reports `-ENOENT` when that entry already ended, which is the normal
  /// outcome of a wait finished early. `user_data` names the removal entry
  /// itself, so its completion can be reaped as an internal one.
  #[inline]
  pub(crate) const fn prep_timeout_remove(target_user_data: u64, user_data: u64) -> Self {
    Self {
      opcode: op_code::OP_TIMEOUT_REMOVE,
      fd: -1,
      addr: target_user_data,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Prepares an update that re-arms the armed timeout whose entry carries
  /// `target_user_data` to the relative deadline at `ts_addr`.
  ///
  /// `IORING_TIMEOUT_UPDATE` turns the removal opcode into an update. The kernel
  /// reads the target tag from `addr`, exactly like a plain removal, and the new
  /// timespec from `addr2`, which shares the offset of `off`; `len` stays zero.
  /// The timespec is copied during prep, so the driver may release it once the
  /// entry is accepted. A kernel without the update form rejects the entry with
  /// `-EINVAL`, which leaves the old deadline in force instead of cancelling it.
  #[inline]
  pub(crate) const fn prep_timeout_update(
    ts_addr: u64,
    target_user_data: u64,
    user_data: u64,
  ) -> Self {
    Self {
      opcode: op_code::OP_TIMEOUT_REMOVE,
      fd: -1,
      addr: target_user_data,
      len: 0,
      off: ts_addr,
      op_flag: IORING_TIMEOUT_UPDATE,
      user_data,
      ..Self::zeroed()
    }
  }

  /// Per-entry flag that suppresses a successful completion.
  #[inline]
  const fn cqe_skip_flag(cqe_skip: bool) -> u8 {
    if cqe_skip { IOSQE_CQE_SKIP_SUCCESS } else { 0 }
  }
}

/// One timestamp of `struct statx`, in whole seconds plus nanoseconds.
#[cfg(feature = "fs")]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StatxTimestamp {
  /// Whole seconds since the Unix epoch.
  pub tv_sec: i64,
  /// Nanoseconds below one second.
  pub tv_nsec: u32,
  /// Reserved.
  pub resv: i32,
}

#[cfg(feature = "fs")]
assert_size!(StatxTimestamp, 16);
#[cfg(feature = "fs")]
assert_align!(StatxTimestamp, 8);

/// Extended file attributes returned by the kernel, byte for byte from
/// `<linux/stat.h>`.
#[cfg(feature = "fs")]
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Statx {
  /// Fields the kernel filled.
  pub stx_mask: u32,
  /// Preferred block size for I/O.
  pub stx_blksize: u32,
  /// Inode attribute bits.
  pub stx_attributes: u64,
  /// Hard link count.
  pub stx_nlink: u32,
  /// Owner user identifier.
  pub stx_uid: u32,
  /// Owner group identifier.
  pub stx_gid: u32,
  /// File type and permission bits.
  pub stx_mode: u16,
  /// Reserved.
  pub pad0: u16,
  /// Inode number.
  pub stx_ino: u64,
  /// File size in bytes.
  pub stx_size: u64,
  /// Allocated blocks, in 512-byte units.
  pub stx_blocks: u64,
  /// Which attribute bits the kernel supports.
  pub stx_attributes_mask: u64,
  /// Last access time.
  pub stx_atime: StatxTimestamp,
  /// Creation time, when the filesystem records one.
  pub stx_btime: StatxTimestamp,
  /// Last status change time.
  pub stx_ctime: StatxTimestamp,
  /// Last modification time.
  pub stx_mtime: StatxTimestamp,
  /// Device major number for a special file.
  pub stx_rdev_major: u32,
  /// Device minor number for a special file.
  pub stx_rdev_minor: u32,
  /// Device major number holding the file.
  pub stx_dev_major: u32,
  /// Device minor number holding the file.
  pub stx_dev_minor: u32,
  /// Mount identifier.
  pub stx_mnt_id: u64,
  /// Required alignment of a direct-I/O buffer.
  pub stx_dio_mem_align: u32,
  /// Required alignment of a direct-I/O file offset.
  pub stx_dio_offset_align: u32,
  /// Subvolume identifier.
  pub stx_subvol: u64,
  /// Smallest atomic write unit, in bytes.
  pub stx_atomic_write_unit_min: u32,
  /// Largest atomic write unit, in bytes.
  pub stx_atomic_write_unit_max: u32,
  /// Largest segment count of one atomic write.
  pub stx_atomic_write_segments_max: u32,
  /// Required alignment of a direct-I/O read offset.
  pub stx_dio_read_offset_align: u32,
  /// Optional atomic write unit ceiling.
  pub stx_atomic_write_unit_max_opt: u32,
  /// Reserved.
  pub pad1: u32,
  /// Reserved for future fields.
  pub spare: [u64; 8],
}

#[cfg(feature = "fs")]
assert_size!(Statx, 256);
#[cfg(feature = "fs")]
assert_align!(Statx, 8);
#[cfg(feature = "fs")]
const _: () = assert!(offset_of!(Statx, stx_mode) == 28);
#[cfg(feature = "fs")]
const _: () = assert!(offset_of!(Statx, stx_size) == 40);
#[cfg(feature = "fs")]
const _: () = assert!(offset_of!(Statx, stx_mtime) == 112);

#[cfg(feature = "fs")]
impl Statx {
  /// Creates an all-zero buffer for the kernel to fill.
  #[inline]
  pub(crate) const fn zeroed() -> Self {
    Self {
      stx_mask: 0,
      stx_blksize: 0,
      stx_attributes: 0,
      stx_nlink: 0,
      stx_uid: 0,
      stx_gid: 0,
      stx_mode: 0,
      pad0: 0,
      stx_ino: 0,
      stx_size: 0,
      stx_blocks: 0,
      stx_attributes_mask: 0,
      stx_atime: StatxTimestamp {
        tv_sec: 0,
        tv_nsec: 0,
        resv: 0,
      },
      stx_btime: StatxTimestamp {
        tv_sec: 0,
        tv_nsec: 0,
        resv: 0,
      },
      stx_ctime: StatxTimestamp {
        tv_sec: 0,
        tv_nsec: 0,
        resv: 0,
      },
      stx_mtime: StatxTimestamp {
        tv_sec: 0,
        tv_nsec: 0,
        resv: 0,
      },
      stx_rdev_major: 0,
      stx_rdev_minor: 0,
      stx_dev_major: 0,
      stx_dev_minor: 0,
      stx_mnt_id: 0,
      stx_dio_mem_align: 0,
      stx_dio_offset_align: 0,
      stx_subvol: 0,
      stx_atomic_write_unit_min: 0,
      stx_atomic_write_unit_max: 0,
      stx_atomic_write_segments_max: 0,
      stx_dio_read_offset_align: 0,
      stx_atomic_write_unit_max_opt: 0,
      pad1: 0,
      spare: [0; 8],
    }
  }
}

/// `STATX_*` mask bit: the file type is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_TYPE: u32 = 0x0001;
/// `STATX_*` mask bit: `stx_mode` permission bits are valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_MODE: u32 = 0x0002;
/// `STATX_*` mask bit: `stx_nlink` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_NLINK: u32 = 0x0004;
/// `STATX_*` mask bit: `stx_atime` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_ATIME: u32 = 0x0020;
/// `STATX_*` mask bit: `stx_mtime` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_MTIME: u32 = 0x0040;
/// `STATX_*` mask bit: `stx_ctime` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_CTIME: u32 = 0x0080;
/// `STATX_*` mask bit: `stx_ino` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_INO: u32 = 0x0100;
/// `STATX_*` mask bit: `stx_size` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_SIZE: u32 = 0x0200;
/// `STATX_*` mask bit: `stx_btime` is valid.
#[cfg(feature = "fs")]
pub(crate) const STATX_BTIME: u32 = 0x0800;
/// Standard statx mask requesting type, mode, link, timestamps, inode and size.
#[cfg(feature = "fs")]
pub(crate) const STATX_BASIC_MASK: u32 = STATX_TYPE
  | STATX_MODE
  | STATX_NLINK
  | STATX_ATIME
  | STATX_MTIME
  | STATX_CTIME
  | STATX_INO
  | STATX_SIZE;

/// One completion queue entry.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cqe {
  /// Opaque value copied from the submission.
  pub user_data: u64,
  /// Result of the operation, negative errno on failure.
  pub res: i32,
  /// `IORING_CQE_F_*` flags.
  pub flag: u32,
}

assert_size!(Cqe, 16);
assert_align!(Cqe, 8);

/// Relative timeout passed to an extended enter.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct KernelTimespec {
  /// Whole seconds.
  pub tv_sec: i64,
  /// Nanoseconds below one second.
  pub tv_nsec: i64,
}

assert_size!(KernelTimespec, 16);
assert_align!(KernelTimespec, 8);

/// Head of one multishot `recvmsg` block, byte for byte from
/// `struct io_uring_recvmsg_out` in `<linux/io_uring.h>`.
///
/// The kernel writes this header, the peer address it received and the
/// ancillary data at the start of every block a multishot entry selected, then
/// the payload; the completion reports the whole length, so the payload offset
/// follows from the reservation the submission made.
#[cfg(all(feature = "udp", feature = "tcp"))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringRecvmsgOut {
  /// Peer address bytes the kernel copied, before any truncation.
  pub namelen: u32,
  /// Ancillary bytes the kernel wrote inside the reserved region.
  pub controllen: u32,
  /// Payload bytes behind the reserved header region.
  pub payloadlen: u32,
  /// `MSG_*` flags the receive reported.
  pub flag: u32,
}

#[cfg(all(feature = "udp", feature = "tcp"))]
assert_size!(IoUringRecvmsgOut, 16);
#[cfg(all(feature = "udp", feature = "tcp"))]
assert_align!(IoUringRecvmsgOut, 4);

/// Sixth argument of `io_uring_enter` when `IORING_ENTER_EXT_ARG` is set.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringGeteventArg {
  /// Optional signal mask address.
  pub sigmask: u64,
  /// Size of the signal mask.
  pub sigmask_sz: u32,
  /// Minimum wait before the kernel returns early, in microseconds.
  pub min_wait_usec: u32,
  /// Address of an optional `KernelTimespec`.
  pub ts: u64,
}

assert_size!(IoUringGeteventArg, 24);
assert_align!(IoUringGeteventArg, 8);
const _: () = assert!(offset_of!(IoUringGeteventArg, ts) == 16);

/// One resource update record used by the ring descriptor registration.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringRsrcUpdate {
  /// Slot index to update, or `u32::MAX` to append.
  pub offset: u32,
  /// Reserved.
  pub resv: u32,
  /// Resource value, a file descriptor here.
  pub data: u64,
}

assert_size!(IoUringRsrcUpdate, 16);
assert_align!(IoUringRsrcUpdate, 8);

/// NAPI busy-polling description used by `IORING_REGISTER_NAPI`.
///
/// The kernel grew the structure over releases: 6.2 shipped only the timeout and
/// the preference byte, while 6.9 added the operation selector and its
/// parameter. The full layout is declared and the trailing words stay zero, so a
/// kernel that reads only the older prefix sees the same request as one that
/// reads every field.
#[cfg(feature = "net")]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringNapi {
  /// Busy-polling budget in microseconds.
  pub busy_poll_to: u32,
  /// Whether busy polling is preferred over sleeping.
  pub prefer_busy_poll: u8,
  /// `IO_URING_NAPI_*` operation selector.
  pub opcode: u8,
  /// Padding up to the parameter word.
  pub pad: [u8; 2],
  /// Operation parameter; zero selects dynamic tracking.
  pub op_param: u32,
  /// Reserved.
  pub resv: u32,
}

#[cfg(feature = "net")]
assert_size!(IoUringNapi, 16);
#[cfg(feature = "net")]
assert_align!(IoUringNapi, 4);
#[cfg(feature = "net")]
const _: () = assert!(offset_of!(IoUringNapi, prefer_busy_poll) == 4);
#[cfg(feature = "net")]
const _: () = assert!(offset_of!(IoUringNapi, opcode) == 5);
#[cfg(feature = "net")]
const _: () = assert!(offset_of!(IoUringNapi, op_param) == 8);
#[cfg(feature = "net")]
const _: () = assert!(offset_of!(IoUringNapi, resv) == 12);

/// One tagged resource table description used by `IORING_REGISTER_FILES2`.
#[cfg(any(feature = "net", feature = "fs"))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringRsrcRegister {
  /// Number of resources to register.
  pub nr: u32,
  /// `IORING_RSRC_REGISTER_*` flags.
  pub flag: u32,
  /// Reserved.
  pub resv2: u64,
  /// Address of the resource array.
  pub data: u64,
  /// Resource tag.
  pub tag: u64,
}

#[cfg(any(feature = "net", feature = "fs"))]
assert_size!(IoUringRsrcRegister, 32);
#[cfg(any(feature = "net", feature = "fs"))]
assert_align!(IoUringRsrcRegister, 8);
#[cfg(any(feature = "net", feature = "fs"))]
const _: () = assert!(offset_of!(IoUringRsrcRegister, data) == 16);
#[cfg(any(feature = "net", feature = "fs"))]
const _: () = assert!(offset_of!(IoUringRsrcRegister, tag) == 24);

/// One entry of a provided buffer ring.
#[cfg(feature = "tcp")]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringBuf {
  /// Address of the buffer.
  pub addr: u64,
  /// Bytes the kernel may use at `addr`.
  pub len: u32,
  /// Identifier reported back in the completion flags.
  pub bid: u16,
  /// Reserved; the shared tail cursor of the ring lives at this offset.
  pub resv: u16,
}

#[cfg(feature = "tcp")]
assert_size!(IoUringBuf, 16);
#[cfg(feature = "tcp")]
assert_align!(IoUringBuf, 8);
#[cfg(feature = "tcp")]
const _: () = assert!(offset_of!(IoUringBuf, addr) == 0);
#[cfg(feature = "tcp")]
const _: () = assert!(offset_of!(IoUringBuf, bid) == 12);
#[cfg(feature = "tcp")]
const _: () = assert!(offset_of!(IoUringBuf, resv) == 14);

/// `IOU_PBUF_RING_*` flag: blocks are consumed incrementally, so a completion
/// may report `IORING_CQE_F_BUF_MORE` and keep the block for later data.
#[cfg(feature = "tcp")]
pub(crate) const IOU_PBUF_RING_INC: u16 = 1 << 1;

/// `IORING_RECVSEND_*` flag: the payload lies in a registered fixed buffer.
#[cfg(feature = "tcp")]
pub(crate) const IORING_RECVSEND_FIXED_BUF: u16 = 1 << 2;

/// Description of one provided buffer ring registration.
///
/// Byte for byte from `struct io_uring_buf_reg` in `<linux/io_uring.h>`: the
/// header has no `min_left` field, only the three reserved words the kernel
/// requires to be zero.
#[cfg(feature = "tcp")]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringBufReg {
  /// Base address of the shared ring mapping.
  pub ring_addr: u64,
  /// Number of entries in the ring, a power of two.
  pub ring_entry_cnt: u32,
  /// Buffer group identifier.
  pub bgid: u16,
  /// `IOU_PBUF_RING_*` flags.
  pub flag: u16,
  /// Reserved words. Every mainline kernel requires all three to be zero; a
  /// vendor 6.8 build inverts that check and accepts only a one in the last
  /// word, so the driver probes both shapes and keeps the accepted one.
  pub resv: [u64; 3],
}

#[cfg(feature = "tcp")]
assert_size!(IoUringBufReg, 40);
#[cfg(feature = "tcp")]
assert_align!(IoUringBufReg, 8);
#[cfg(feature = "tcp")]
const _: () = assert!(offset_of!(IoUringBufReg, bgid) == 12);
#[cfg(feature = "tcp")]
const _: () = assert!(offset_of!(IoUringBufReg, resv) == 16);

/// One row of an operation support table.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IoUringProbeOp {
  /// Operation code.
  pub op: u8,
  /// Reserved.
  pub resv: u8,
  /// `IO_URING_OP_*` flags.
  pub flag: u16,
  /// Reserved.
  pub resv2: u32,
}

assert_size!(IoUringProbeOp, 8);

impl IoUringProbeOp {
  /// All-zero row.
  pub(crate) const ZERO: Self = Self {
    op: 0,
    resv: 0,
    flag: 0,
    resv2: 0,
  };
}

/// Operation support table filled by `IORING_REGISTER_PROBE`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct IoUringProbe {
  /// Highest operation code the kernel knows.
  pub last_op: u8,
  /// Number of filled rows.
  pub op_len: u8,
  /// Reserved.
  pub resv: u16,
  /// Reserved.
  pub resv2: [u32; 3],
  /// One row per candidate operation.
  pub op_li: [IoUringProbeOp; PROBE_OP_MAX],
}

assert_size!(IoUringProbe, 16 + PROBE_OP_MAX * 8);
assert_align!(IoUringProbe, 4);
const _: () = assert!(offset_of!(IoUringProbe, op_li) == 16);

impl IoUringProbe {
  /// Creates an empty table for the kernel to fill.
  #[inline]
  pub(crate) const fn zeroed() -> Self {
    Self {
      last_op: 0,
      op_len: 0,
      resv: 0,
      resv2: [0; 3],
      op_li: [IoUringProbeOp::ZERO; PROBE_OP_MAX],
    }
  }
}

/// Creates a ring and returns its descriptor.
///
/// `param` is read and written by the kernel; the caller keeps it alive and
/// writable for the duration of the call.
pub(crate) fn sys_io_uring_setup(entry_cnt: u32, param: *mut IoUringParam) -> IoResult<RawFd> {
  // SAFETY: `param` points at a live, writable `IoUringParam`, and the kernel
  // only copies the fixed `IoUringParam` layout in and out.
  let res = unsafe { syscall(SYS_io_uring_setup, entry_cnt as c_uint, param) };
  if res < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(res as RawFd)
}

/// Submits queued entries and optionally waits for completions.
///
/// `arg` and `arg_sz` describe the extended enter argument when
/// `IORING_ENTER_EXT_ARG` is present; otherwise both are zero. The kernel may
/// write through `arg`, as the opcode requires.
pub(crate) fn sys_io_uring_enter(
  fd: RawFd,
  to_submit: u32,
  wait_nr: u32,
  flag: u32,
  arg: *const c_void,
  arg_sz: usize,
) -> IoResult<usize> {
  // SAFETY: all scalar arguments are plain integers; `arg` is either null or
  // points at the argument structure named by `flag` and kept alive by the
  // caller, and the kernel reads or writes exactly that structure.
  let res = unsafe {
    syscall(
      SYS_io_uring_enter,
      fd as c_uint,
      to_submit as c_uint,
      wait_nr as c_uint,
      flag as c_uint,
      arg,
      arg_sz,
    )
  };
  if res < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(res as usize)
}

/// Runs one register or unregister command on the ring.
///
/// `arg` points at the structure the opcode requires and is kept alive by the
/// caller; the kernel may write through it for commands that return a value.
pub(crate) fn sys_io_uring_register(
  fd: RawFd,
  op: u32,
  arg: *const c_void,
  nr_arg: u32,
) -> IoResult<i32> {
  // SAFETY: `arg` is either null or points at the structure selected by `op`,
  // which the caller keeps alive for the call, and the kernel honours `nr_arg`
  // as the number of elements there.
  let res = unsafe {
    syscall(
      SYS_io_uring_register,
      fd as c_uint,
      op as c_uint,
      arg,
      nr_arg as c_uint,
    )
  };
  if res < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(res as c_int)
}
