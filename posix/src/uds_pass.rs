//! Atomic multi-descriptor `SCM_RIGHTS` passing shared by the POSIX backends.
//!
//! A send validates every handle before any system call, so a rejected request
//! never closes a descriptor the caller still owns. A receive walks the control
//! buffer strictly inside the bytes the kernel reported, and every extracted
//! descriptor is owned by [`RecvFdGuard`] until the message is complete, so a
//! truncated or failed receive cannot leak a kernel handle.

use std::{
  io,
  mem::{align_of, size_of, size_of_val, take, zeroed},
  os::fd::RawFd,
  ptr::{copy_nonoverlapping, null_mut, read_unaligned},
};

use hio_trait::{IoError, IoResult};
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
use libc::socklen_t;
use libc::{
  CMSG_DATA, CMSG_FIRSTHDR, CMSG_LEN, CMSG_SPACE, MSG_CTRUNC, SCM_RIGHTS, SOL_SOCKET, c_uint,
  c_void, close, cmsghdr, msghdr,
};

use crate::guard::check_raw_fd;
#[cfg(not(target_os = "linux"))]
use crate::guard::set_cloexec;

/// Maximum file descriptors transferred in one `SCM_RIGHTS` control message.
pub const MAX_PASS_FD: usize = 64;

/// Message returned when too many descriptors are offered for one message.
const TXT_TOO_MANY: &str = "exceeded maximum SCM_RIGHTS descriptor count";

/// Message returned when a handle-passing send carries no payload byte.
const TXT_ZERO_PAYLOAD: &str = "SCM_RIGHTS message requires at least 1 payload byte";

/// Message returned when a peer truncated the descriptor list.
const TXT_TRUNC: &str = "SCM_RIGHTS control message truncated";

/// Aligned stack storage large enough for [`MAX_PASS_FD`] descriptors.
#[repr(C)]
pub union CmsgPassBuf {
  /// Header view of the control buffer.
  pub hdr: cmsghdr,
  /// Word view that pins the buffer to pointer alignment.
  ///
  /// `x86_64-unknown-linux-musl` reports `align_of::<cmsghdr>() == 4`, which
  /// would leave the descriptor array under-aligned for its `RawFd` reads; a
  /// `usize` field raises the union to `size_of::<usize>()` on every target.
  _align: usize,
  /// Byte view the kernel writes into.
  pub raw: [u8; Self::CAPACITY],
}

const _: () = assert!(align_of::<CmsgPassBuf>() >= size_of::<usize>());

impl CmsgPassBuf {
  /// Writable capacity of the control buffer in bytes.
  pub const CAPACITY: usize = 512;

  /// Zeroed control buffer.
  pub fn zeroed() -> Self {
    // SAFETY: the control buffer is plain POD bytes and is filled before read.
    unsafe { zeroed() }
  }

  /// Writable base address of the control buffer.
  pub fn as_mut_ptr(&mut self) -> *mut c_void {
    (&raw mut self.raw).cast::<c_void>()
  }

  /// Writable capacity of the control buffer in bytes.
  pub const fn capacity() -> usize {
    Self::CAPACITY
  }
}

const _: () =
  assert!(CmsgPassBuf::CAPACITY >= size_of::<cmsghdr>() + MAX_PASS_FD * size_of::<RawFd>() + 32);

/// Closes descriptors materialized by a receive until the message is accepted.
pub struct RecvFdGuard {
  /// Descriptors the kernel installed for this message.
  pub fd_li: Vec<RawFd>,
  /// Whether the guard still owns `fd_li`.
  armed: bool,
}

impl RecvFdGuard {
  /// Empty armed guard.
  pub fn new() -> Self {
    Self {
      fd_li: Vec::new(),
      armed: true,
    }
  }

  /// Releases the descriptors to the caller and disarms the guard.
  pub fn disarm(mut self) -> Vec<RawFd> {
    self.armed = false;
    take(&mut self.fd_li)
  }
}

impl Default for RecvFdGuard {
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for RecvFdGuard {
  fn drop(&mut self) {
    if self.armed {
      for fd in self.fd_li.drain(..) {
        // SAFETY: `fd` was freshly installed by `recvmsg` and not transferred.
        unsafe {
          let _ = close(fd);
        }
      }
    }
  }
}

/// Converts one kernel control-buffer length field to `usize`.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[inline]
const fn ctrl_len(len: usize) -> usize {
  len
}

/// Converts one kernel control-buffer length field to `usize`.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
#[inline]
const fn ctrl_len(len: socklen_t) -> usize {
  len as usize
}

/// Alignment the kernel keeps between consecutive ancillary messages.
#[cfg(target_os = "macos")]
const CMSG_ALIGN_BYTE: usize = 4;
/// Alignment the kernel keeps between consecutive ancillary messages.
#[cfg(not(target_os = "macos"))]
const CMSG_ALIGN_BYTE: usize = size_of::<usize>();

/// Rounds `len` up to the alignment of the next ancillary message.
const fn cmsg_align(len: usize) -> usize {
  (len + CMSG_ALIGN_BYTE - 1) & !(CMSG_ALIGN_BYTE - 1)
}

/// Returns the ancillary message after `cmsg`, or null when none remains.
///
/// `libc` does not expose `CMSG_NXTHDR` on every Unix, so the walk is spelled
/// out with the bounds check the C macro performs.
///
/// # Safety
///
/// `hdr` must describe one control buffer the kernel filled, and `cmsg` must be
/// the message `CMSG_FIRSTHDR` or a previous call of this function returned.
unsafe fn cmsg_next(hdr: *const msghdr, cmsg: *const cmsghdr) -> *mut cmsghdr {
  // SAFETY: `cmsg` names one ancillary message the kernel wrote inside the
  // control buffer described by `hdr`, and the header is only byte-aligned, so
  // it is copied out instead of borrowed.
  let len = ctrl_len(unsafe { read_unaligned(cmsg) }.cmsg_len);
  if len < size_of::<cmsghdr>() {
    return null_mut();
  }
  // SAFETY: `hdr` is the live message header of the same control buffer.
  let base = unsafe { (*hdr).msg_control };
  // SAFETY: forwarded from the note above; the header carries its own length.
  let total = ctrl_len(unsafe { (*hdr).msg_controllen });
  let step = cmsg_align(len);
  let off = cmsg.addr().wrapping_sub(base.addr());
  if off
    .saturating_add(step)
    .saturating_add(size_of::<cmsghdr>())
    > total
  {
    return null_mut();
  }
  // SAFETY: the bounds check proves a whole header starts at that offset inside
  // the same control buffer, so the pointer stays in bounds.
  unsafe { base.byte_add(off + step).cast() }
}

/// Control-buffer bytes one message carrying `handle_cnt` descriptors needs.
///
/// The same computation serves validation and message construction, so the two
/// call sites cannot disagree about the aligned size.
fn pass_ctrl_space(handle_cnt: usize) -> IoResult<usize> {
  if handle_cnt > MAX_PASS_FD {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_TOO_MANY,
    )));
  }
  let byte_len = handle_cnt * size_of::<RawFd>();
  // SAFETY: `CMSG_SPACE` takes a byte count that fits `c_uint`; `handle_cnt` is
  // bounded by `MAX_PASS_FD`, whose descriptor array covers the control buffer.
  Ok(unsafe { CMSG_SPACE(byte_len as c_uint) } as usize)
}

/// Validates one descriptor-passing send before any kernel call.
///
/// Returns the control-buffer bytes the message needs, or zero when the send
/// carries no handle.
pub fn validate_send_pass(payload_len: usize, handle_li: &[RawFd]) -> IoResult<usize> {
  let space = pass_ctrl_space(handle_li.len())?;
  if payload_len == 0 {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_ZERO_PAYLOAD,
    )));
  }
  for &handle in handle_li {
    check_raw_fd(handle)?;
  }
  if handle_li.is_empty() {
    return Ok(0);
  }
  Ok(space)
}

/// Writes the `SCM_RIGHTS` control message of `handle_li` into `msg`.
pub fn fill_pass_cmsg(
  msg: &mut msghdr,
  cbuf: &mut CmsgPassBuf,
  handle_li: &[RawFd],
) -> IoResult<()> {
  if handle_li.is_empty() {
    msg.msg_control = null_mut();
    msg.msg_controllen = 0;
    return Ok(());
  }
  let byte_len = size_of_val(handle_li);
  let space = pass_ctrl_space(handle_li.len())?;
  msg.msg_control = cbuf.as_mut_ptr();
  msg.msg_controllen = space as _;
  // SAFETY: `msg_control` names `space` writable bytes of `cbuf`, which is
  // aligned and large enough for one `cmsghdr` plus the descriptor array.
  let hdr = unsafe { CMSG_FIRSTHDR(&raw const *msg) };
  if hdr.is_null() {
    return Err(IoError::from(io::Error::other(
      "CMSG_FIRSTHDR returned null",
    )));
  }
  // SAFETY: `hdr` points at aligned storage inside `cbuf`.
  unsafe {
    (*hdr).cmsg_level = SOL_SOCKET;
    (*hdr).cmsg_type = SCM_RIGHTS;
    (*hdr).cmsg_len = CMSG_LEN(byte_len as c_uint) as _;
    let dst = CMSG_DATA(hdr).cast::<RawFd>();
    copy_nonoverlapping(handle_li.as_ptr(), dst, handle_li.len());
  }
  Ok(())
}

/// Extracts every descriptor from the control message of `msg`.
///
/// A truncated message closes every partially extracted descriptor and returns
/// [`io::ErrorKind::InvalidData`].
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
pub unsafe fn extract_pass_fd_li(msg: &msghdr, max_ctrl: usize) -> IoResult<Vec<RawFd>> {
  // SAFETY: forwarded from this function's contract.
  let guard = unsafe { walk_pass_fd(msg, max_ctrl) };
  if (msg.msg_flags & MSG_CTRUNC) != 0 {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidData,
      TXT_TRUNC,
    )));
  }
  #[cfg(not(target_os = "linux"))]
  for &recv_fd in &guard.fd_li {
    set_cloexec(recv_fd)?;
  }
  Ok(guard.disarm())
}

/// Closes every descriptor still named by the control message of `msg`.
///
/// This is the cancel path of an asynchronous receive: the kernel may have
/// installed descriptors after the future was dropped, so the buffer is walked
/// again and every handle it still names is closed.
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
pub unsafe fn close_pass_fd_li(msg: &msghdr, max_ctrl: usize) {
  // Dropping the armed guard closes every extracted descriptor.
  // SAFETY: forwarded from this function's contract.
  let _guard = unsafe { walk_pass_fd(msg, max_ctrl) };
}

/// Walks the control message of `msg` into an armed descriptor guard.
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
unsafe fn walk_pass_fd(msg: &msghdr, max_ctrl: usize) -> RecvFdGuard {
  let mut guard = RecvFdGuard::new();
  let base = msg.msg_control;
  let total = ctrl_len(msg.msg_controllen).min(max_ctrl);
  if base.is_null() || total < size_of::<cmsghdr>() {
    return guard;
  }
  let ctrl_start = base.addr();
  let ctrl_end = ctrl_start.saturating_add(total);
  // SAFETY: `msg` describes one control buffer the kernel filled.
  let mut cmsg = unsafe { CMSG_FIRSTHDR(&raw const *msg) };
  while !cmsg.is_null() {
    let cmsg_start = cmsg.addr();
    if cmsg_start < ctrl_start || cmsg_start.saturating_add(size_of::<cmsghdr>()) > ctrl_end {
      break;
    }
    // SAFETY: `[cmsg_start, cmsg_start + size_of::<cmsghdr>())` lies inside the
    // control buffer, which is only byte-aligned, so the header is copied out
    // instead of borrowed.
    let hdr = unsafe { read_unaligned(cmsg) };
    let max_cmsg_len = ctrl_end - cmsg_start;
    let total_len = ctrl_len(hdr.cmsg_len);
    if hdr.cmsg_level == SOL_SOCKET && hdr.cmsg_type == SCM_RIGHTS {
      // A truncated kernel header may still carry its untruncated length, so
      // the payload is clamped strictly to the bytes the receive reported.
      let clamped_total = total_len.min(max_cmsg_len);
      // SAFETY: `cmsg` points within the control buffer.
      let data_ptr_u8 = unsafe { CMSG_DATA(cmsg) }.cast::<u8>();
      let data_start = data_ptr_u8.addr();
      let hdr_off = data_start.saturating_sub(cmsg_start);
      if data_start >= cmsg_start && data_start <= ctrl_end && clamped_total >= hdr_off {
        let avail_byte = (clamped_total - hdr_off).min(ctrl_end - data_start);
        let fd_cnt = avail_byte / size_of::<RawFd>();
        let data_ptr = data_ptr_u8.cast::<RawFd>();
        for idx in 0..fd_cnt {
          // SAFETY: each `RawFd` is read inside `[data_start, ctrl_end)`, and the
          // payload is only byte-aligned, so the read is unaligned.
          let recv_fd = unsafe { read_unaligned(data_ptr.add(idx)) };
          if recv_fd >= 0 {
            guard.fd_li.push(recv_fd);
          }
        }
      }
    }
    if total_len == 0 || total_len > max_cmsg_len {
      break;
    }
    // SAFETY: `msg` and `cmsg` still describe the same control buffer.
    cmsg = unsafe { cmsg_next(&raw const *msg, cmsg) };
  }
  guard
}
