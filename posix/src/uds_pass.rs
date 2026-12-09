//! Atomic multi-descriptor `SCM_RIGHTS` passing shared by the POSIX backends.
//!
//! A send validates every handle before any system call, so a rejected request
//! never closes a descriptor the caller still owns. A receive walks the control
//! buffer strictly inside the bytes the kernel reported, and every extracted
//! descriptor stays owned by a drop guard until [`extract_pass_fd_li`]
//! succeeds, so a truncated or failed receive cannot leak a kernel handle.

use std::{
  io,
  mem::{align_of, size_of, size_of_val, take},
  os::fd::RawFd,
  ptr::{copy_nonoverlapping, null_mut, read_unaligned},
  slice,
};

use hio_trait::{IoError, IoResult};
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

/// Message returned when a receive buffer has no writable capacity.
const TXT_ZERO_CAP: &str = "receive buffer must have positive capacity";

/// Message returned when caller control storage cannot fit the descriptor array.
const TXT_CTRL_TOO_SMALL: &str = "SCM_RIGHTS control buffer too small";

/// Message returned when the descriptor array byte length overflows `c_uint`.
const TXT_CTRL_OVERFLOW: &str = "SCM_RIGHTS control message size overflow";

/// Message returned when `CMSG_FIRSTHDR` rejects an initialized control buffer.
const TXT_FIRST_HDR: &str = "CMSG_FIRSTHDR returned null";

/// Aligned stack storage large enough for [`MAX_PASS_FD`] descriptors.
///
/// `x86_64-unknown-linux-musl` reports `align_of::<cmsghdr>() == 4`, which
/// would leave the descriptor array under-aligned; backing storage by `u64`
/// with explicit 8-byte alignment satisfies every target's header alignment.
#[repr(C, align(8))]
pub struct CmsgPassBuf {
  /// Word-aligned backing storage the kernel reads and writes.
  word_li: [u64; Self::WORD_CNT],
}

impl CmsgPassBuf {
  /// Writable capacity of the control buffer in bytes.
  pub const CAPACITY: usize = 512;

  /// Number of `u64` words spanning [`Self::CAPACITY`] bytes.
  const WORD_CNT: usize = Self::CAPACITY / size_of::<u64>();

  /// Zeroed control buffer.
  #[inline]
  pub const fn zeroed() -> Self {
    Self {
      word_li: [0; Self::WORD_CNT],
    }
  }

  /// Writable base address of the control buffer.
  #[inline]
  pub fn as_mut_ptr(&mut self) -> *mut c_void {
    self.word_li.as_mut_ptr().cast::<c_void>()
  }

  /// Writable capacity of the control buffer in bytes.
  #[inline]
  pub const fn capacity() -> usize {
    Self::CAPACITY
  }
}

const _: () = assert!(CmsgPassBuf::CAPACITY.is_multiple_of(size_of::<u64>()));
const _: () = assert!(align_of::<CmsgPassBuf>() >= align_of::<cmsghdr>());
const _: () = assert!(align_of::<CmsgPassBuf>() >= size_of::<usize>());
const _: () =
  assert!(CmsgPassBuf::CAPACITY >= size_of::<cmsghdr>() + MAX_PASS_FD * size_of::<RawFd>() + 32);

/// Closes descriptors materialized by a receive unless disarmed on success.
struct RecvFdGuard(Vec<RawFd>);

impl RecvFdGuard {
  /// Empty armed guard.
  #[inline]
  fn new() -> Self {
    Self(Vec::new())
  }

  /// Releases the descriptors to the caller and disarms the guard.
  #[inline]
  fn disarm(mut self) -> Vec<RawFd> {
    take(&mut self.0)
  }
}

impl Drop for RecvFdGuard {
  fn drop(&mut self) {
    for fd in self.0.drain(..) {
      // SAFETY: `fd` was freshly installed by `recvmsg` and not transferred.
      unsafe {
        let _ = close(fd);
      }
    }
  }
}

/// Converts kernel control-buffer length fields (`usize` or `socklen_t`) to `usize`.
trait CtrlLen {
  /// Widens the platform length value to `usize`.
  fn to_usize(self) -> usize;
}

impl CtrlLen for u32 {
  #[inline]
  fn to_usize(self) -> usize {
    self as usize
  }
}

impl CtrlLen for usize {
  #[inline]
  fn to_usize(self) -> usize {
    self
  }
}

/// Alignment the kernel keeps between consecutive ancillary messages.
#[cfg(target_vendor = "apple")]
const CMSG_ALIGN_BYTE: usize = 4;
/// Alignment the kernel keeps between consecutive ancillary messages.
#[cfg(not(target_vendor = "apple"))]
const CMSG_ALIGN_BYTE: usize = size_of::<usize>();

/// Rounds `len` up to the alignment of the next ancillary message.
#[inline]
const fn cmsg_align(len: usize) -> usize {
  (len + CMSG_ALIGN_BYTE - 1) & !(CMSG_ALIGN_BYTE - 1)
}

/// Offset of the next ancillary message within `[0, total)`, or `None` when none remains.
#[inline]
const fn next_cmsg_off(off: usize, cmsg_len: usize, total: usize) -> Option<usize> {
  if cmsg_len < size_of::<cmsghdr>() || cmsg_len > total.saturating_sub(off) {
    return None;
  }
  let step = cmsg_align(cmsg_len);
  let Some(next) = off.checked_add(step) else {
    return None;
  };
  let Some(next_end) = next.checked_add(size_of::<cmsghdr>()) else {
    return None;
  };
  if next_end > total {
    return None;
  }
  Some(next)
}

/// Control-buffer bytes required for one `SCM_RIGHTS` message carrying `handle_cnt` descriptors.
///
/// Returns `None` when the descriptor byte count overflows `CMSG_SPACE`.
pub fn rights_cmsg_space(handle_cnt: usize) -> Option<usize> {
  let byte_len = handle_cnt.checked_mul(size_of::<RawFd>())?;
  let max_byte = (c_uint::MAX as usize)
    .saturating_sub(size_of::<cmsghdr>())
    .saturating_sub(CMSG_ALIGN_BYTE * 2);
  if byte_len > max_byte {
    return None;
  }
  // SAFETY: `byte_len` is bounded so `CMSG_SPACE` neither overflows `c_uint` nor wraps.
  Some(unsafe { CMSG_SPACE(byte_len as c_uint) } as usize)
}

/// Control-buffer bytes one message carrying up to [`MAX_PASS_FD`] descriptors needs.
fn pass_ctrl_space(handle_cnt: usize) -> IoResult<usize> {
  if handle_cnt > MAX_PASS_FD {
    return Err(IoError::invalid_input(TXT_TOO_MANY));
  }
  rights_cmsg_space(handle_cnt).ok_or_else(|| IoError::invalid_input(TXT_TOO_MANY))
}

/// Validates one descriptor-passing send before any kernel call.
///
/// Returns the control-buffer bytes the message needs, or zero when the send
/// carries no handle.
pub fn validate_send_pass(payload_len: usize, handle_li: &[RawFd]) -> IoResult<usize> {
  if handle_li.len() > MAX_PASS_FD {
    return Err(IoError::invalid_input(TXT_TOO_MANY));
  }
  if payload_len == 0 {
    return Err(IoError::invalid_input(TXT_ZERO_PAYLOAD));
  }
  if handle_li.is_empty() {
    return Ok(0);
  }
  for &handle in handle_li {
    check_raw_fd(handle)?;
  }
  pass_ctrl_space(handle_li.len())
}

/// Validates receive buffer capacity before entering a handle-passing receive.
#[inline]
pub fn validate_recv_pass(cap: usize) -> IoResult<()> {
  if cap == 0 {
    return Err(IoError::invalid_input(TXT_ZERO_CAP));
  }
  Ok(())
}

/// Serializes `handle_li` as an `SCM_RIGHTS` control message into word-aligned `ctrl`.
///
/// Clears the used prefix before writing the header so padding bytes are
/// deterministic even when reusing `ctrl`. Returns the control byte length
/// written to `msg.msg_controllen`.
pub fn write_rights_cmsg(
  msg: &mut msghdr,
  ctrl: &mut [u64],
  handle_li: &[RawFd],
) -> IoResult<usize> {
  if handle_li.is_empty() {
    msg.msg_control = null_mut();
    msg.msg_controllen = 0;
    return Ok(0);
  }
  let space =
    rights_cmsg_space(handle_li.len()).ok_or_else(|| IoError::invalid_input(TXT_CTRL_OVERFLOW))?;
  if size_of_val(ctrl) < space {
    return Err(IoError::invalid_input(TXT_CTRL_TOO_SMALL));
  }
  ctrl[..space.div_ceil(size_of::<u64>())].fill(0);
  let byte_len = size_of_val(handle_li);
  msg.msg_control = ctrl.as_mut_ptr().cast::<c_void>();
  msg.msg_controllen = space as _;
  // SAFETY: `msg_control` names `space` writable word-aligned bytes inside `ctrl`.
  let hdr = unsafe { CMSG_FIRSTHDR(&raw const *msg) };
  if hdr.is_null() {
    return Err(IoError::from(io::Error::other(TXT_FIRST_HDR)));
  }
  // SAFETY: `hdr` points at aligned storage inside `ctrl`, and `CMSG_DATA(hdr)`
  // has at least `byte_len` writable bytes; copying as `u8` avoids alignment UB.
  unsafe {
    (*hdr).cmsg_level = SOL_SOCKET;
    (*hdr).cmsg_type = SCM_RIGHTS;
    (*hdr).cmsg_len = CMSG_LEN(byte_len as c_uint) as _;
    copy_nonoverlapping(handle_li.as_ptr().cast::<u8>(), CMSG_DATA(hdr), byte_len);
  }
  Ok(space)
}

/// Writes the `SCM_RIGHTS` control message of `handle_li` into `msg` via `cbuf`.
pub fn fill_pass_cmsg(
  msg: &mut msghdr,
  cbuf: &mut CmsgPassBuf,
  handle_li: &[RawFd],
) -> IoResult<()> {
  if handle_li.len() > MAX_PASS_FD {
    return Err(IoError::invalid_input(TXT_TOO_MANY));
  }
  write_rights_cmsg(msg, &mut cbuf.word_li, handle_li).map(|_| ())
}

/// Visits every complete `RawFd` byte chunk inside `SCM_RIGHTS` messages of `msg`.
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
unsafe fn visit_pass_chunk(
  msg: &msghdr,
  max_ctrl: usize,
  mut on_chunk: impl FnMut(&[[u8; size_of::<RawFd>()]]),
) {
  let base = msg.msg_control;
  let total = msg.msg_controllen.to_usize().min(max_ctrl);
  if base.is_null() || total < size_of::<cmsghdr>() {
    return;
  }
  let ctrl_start = base.addr();
  let ctrl_end = ctrl_start.saturating_add(total);
  let clamped_total = ctrl_end - ctrl_start;
  // SAFETY: `CMSG_LEN(0)` computes the header-to-data byte offset without reading memory.
  let data_off = unsafe { CMSG_LEN(0) } as usize;
  // SAFETY: `msg` describes one control buffer the kernel filled.
  let mut cmsg = unsafe { CMSG_FIRSTHDR(&raw const *msg) };
  while !cmsg.is_null() {
    let cmsg_start = cmsg.addr();
    if cmsg_start < ctrl_start || cmsg_start.saturating_add(size_of::<cmsghdr>()) > ctrl_end {
      break;
    }
    let off = cmsg_start - ctrl_start;
    // SAFETY: `[cmsg_start, cmsg_start + size_of::<cmsghdr>())` lies inside the
    // control buffer, which may be unaligned on some platforms, so copy by value.
    let hdr = unsafe { read_unaligned(cmsg) };
    let cmsg_len = hdr.cmsg_len.to_usize();
    let max_cmsg_len = ctrl_end - cmsg_start;
    if hdr.cmsg_level == SOL_SOCKET && hdr.cmsg_type == SCM_RIGHTS && max_cmsg_len >= data_off {
      // A truncated kernel header may still carry its untruncated length, so
      // the payload is clamped strictly to the bytes the receive reported.
      let clamped_len = cmsg_len.min(max_cmsg_len);
      if clamped_len > data_off {
        let avail_byte = clamped_len - data_off;
        if avail_byte >= size_of::<RawFd>() {
          // SAFETY: `[cmsg_start + data_off, cmsg_start + data_off + avail_byte)`
          // lies strictly inside the live control buffer; bounds are checked
          // before computing the payload pointer to avoid OOB pointer arithmetic.
          let data_ptr = unsafe { cmsg.cast::<u8>().add(data_off) };
          // SAFETY: `data_ptr` is readable for `avail_byte` bytes within `msg_control`.
          let byte_li = unsafe { slice::from_raw_parts(data_ptr.cast_const(), avail_byte) };
          let (chunk_li, _) = byte_li.as_chunks::<{ size_of::<RawFd>() }>();
          on_chunk(chunk_li);
        }
      }
    }
    let Some(next_off) = next_cmsg_off(off, cmsg_len, clamped_total) else {
      break;
    };
    // SAFETY: `next_cmsg_off` proved `next_off + size_of::<cmsghdr>() <= clamped_total`.
    cmsg = unsafe { base.byte_add(next_off).cast::<cmsghdr>() };
  }
}

/// Extracts every descriptor from the control message of `msg`.
///
/// A truncated message closes every partially extracted descriptor in O(1)
/// space without heap allocation and returns [`io::ErrorKind::InvalidData`].
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
pub unsafe fn extract_pass_fd_li(msg: &msghdr, max_ctrl: usize) -> IoResult<Vec<RawFd>> {
  if (msg.msg_flags & MSG_CTRUNC) != 0 {
    // SAFETY: forwarded from this function's contract.
    unsafe { close_pass_fd_li(msg, max_ctrl) };
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidData,
      TXT_TRUNC,
    )));
  }
  let mut guard = RecvFdGuard::new();
  // SAFETY: forwarded from this function's contract.
  unsafe {
    visit_pass_chunk(msg, max_ctrl, |chunk_li| {
      guard.0.reserve(chunk_li.len());
      guard.0.extend(
        chunk_li
          .iter()
          .map(|&raw| RawFd::from_ne_bytes(raw))
          .filter(|&fd| fd >= 0),
      );
    });
  }
  #[cfg(not(target_os = "linux"))]
  for &recv_fd in &guard.0 {
    set_cloexec(recv_fd)?;
  }
  Ok(guard.disarm())
}

/// Closes every descriptor still named by the control message of `msg`.
///
/// This is the cancel path of an asynchronous receive: the kernel may have
/// installed descriptors after the future was dropped, so the buffer is walked
/// in O(1) space and every handle it still names is closed directly.
///
/// # Safety
///
/// `msg.msg_control` and `msg.msg_controllen` must describe a live control
/// buffer of at least `max_ctrl` readable bytes.
pub unsafe fn close_pass_fd_li(msg: &msghdr, max_ctrl: usize) {
  // SAFETY: forwarded from this function's contract.
  unsafe {
    visit_pass_chunk(msg, max_ctrl, |chunk_li| {
      for &raw in chunk_li {
        let fd = RawFd::from_ne_bytes(raw);
        if fd >= 0 {
          // SAFETY: `fd` was freshly installed by `recvmsg` and never transferred.
          let _ = close(fd);
        }
      }
    });
  }
}
