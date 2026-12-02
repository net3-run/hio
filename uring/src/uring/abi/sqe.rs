#[cfg(any(
  feature = "net",
  feature = "fs",
  feature = "tcp",
  feature = "udp",
  feature = "uds"
))]
use std::os::fd::RawFd;

#[cfg(any(feature = "tcp", feature = "fs"))]
use libc::iovec;

use super::*;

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
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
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
