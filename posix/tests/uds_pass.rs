#![cfg(all(unix, feature = "uds"))]
#![cfg(not(miri))]

//! `SCM_RIGHTS` control-message build, extraction, and cancellation against real descriptors.

use std::{
  io,
  mem::{size_of, size_of_val, zeroed},
  os::fd::RawFd,
  ptr::copy_nonoverlapping,
};

use hio_posix::uds_pass::{
  CmsgPassBuf, MAX_PASS_FD, close_pass_fd_li, extract_pass_fd_li, fill_pass_cmsg,
  rights_cmsg_space, validate_recv_pass, validate_send_pass, write_rights_cmsg,
};
use hio_trait::IoError;
use libc::{
  CMSG_DATA, CMSG_FIRSTHDR, CMSG_LEN, CMSG_SPACE, EINTR, F_GETFD, MSG_CTRUNC, POLLERR, POLLHUP,
  POLLOUT, SCM_RIGHTS, SOL_SOCKET, c_uint, close, cmsghdr, fcntl, msghdr, pipe, poll, pollfd,
};

/// Creates one pipe and returns its two descriptors.
fn pipe_fd() -> [RawFd; 2] {
  let mut fd_li = [0 as RawFd; 2];
  // SAFETY: `fd_li` holds two writable slots and a successful call fills both.
  assert_eq!(unsafe { pipe(fd_li.as_mut_ptr()) }, 0);
  fd_li
}

/// Whether `fd` is still an open descriptor.
fn is_open(fd: RawFd) -> bool {
  // SAFETY: `F_GETFD` only reads the descriptor flags.
  (unsafe { fcntl(fd, F_GETFD) }) >= 0
}

/// Closes `fd`, ignoring an already-closed descriptor.
fn close_fd(fd: RawFd) {
  // SAFETY: `fd` is owned by this test and closed at most once.
  unsafe {
    let _ = close(fd);
  }
}

/// Whether the pipe write end `peer_wr` reports `POLLERR` or `POLLHUP`
/// because the read end it was created with is closed in the kernel.
///
/// Linux reports `POLLERR` for that condition while Darwin reports
/// `POLLHUP`; neither flag is set while the read end stays open.
///
/// `POLLOUT` is requested because XNU skips polling pipe state entirely when
/// `events == 0`, so an empty event mask never surfaces the peer closure
/// there. Requesting `POLLOUT` does not affect the outcome when the read end
/// is still open: neither platform sets `POLLERR` or `POLLHUP`.
///
/// This survives a concurrent unit test that reuses a closed descriptor
/// number, because the peer is still owned by this test and the reported
/// error is a property of the pipe pair, not of the reused number.
fn peer_closed(peer_wr: RawFd) -> bool {
  loop {
    let mut pfd = pollfd {
      fd: peer_wr,
      events: POLLOUT,
      revents: 0,
    };
    // SAFETY: `pfd` names one descriptor this test owns and stays writable
    // for the whole call, and the zero timeout keeps the call non-blocking.
    let rc = unsafe { poll(&raw mut pfd, 1, 0) };
    if rc >= 0 {
      return (pfd.revents & (POLLERR | POLLHUP)) != 0;
    }
    if io::Error::last_os_error().raw_os_error() != Some(EINTR) {
      return false;
    }
  }
}

#[test]
fn extract_round_trip() {
  let first = pipe_fd();
  let second = pipe_fd();
  let handle_li = [first[0], first[1], second[0], second[1]];
  assert_eq!(
    validate_send_pass(1, &handle_li).expect("validation failed"),
    // SAFETY: `CMSG_SPACE` takes a byte count that fits `c_uint`.
    unsafe { CMSG_SPACE(size_of_val(&handle_li) as c_uint) } as usize
  );

  let mut cbuf = CmsgPassBuf::zeroed();
  // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
  // every field the kernel reads is assigned below.
  let mut msg: msghdr = unsafe { zeroed() };
  fill_pass_cmsg(&mut msg, &mut cbuf, &handle_li).expect("control message build failed");

  // SAFETY: `msg` names the live `cbuf` control buffer, which stays in scope
  // for the whole call.
  let got =
    unsafe { extract_pass_fd_li(&msg, CmsgPassBuf::capacity()) }.expect("extraction failed");
  assert_eq!(got, handle_li);
  for &fd in &got {
    assert!(is_open(fd), "extracted descriptor {fd} is closed");
  }
  got.iter().copied().for_each(close_fd);
}

#[test]
fn truncation_closes_partial_handle() {
  let first = pipe_fd();
  let second = pipe_fd();
  let keep = pipe_fd();
  // Only the read ends of `first` and `second` fit the truncated control
  // message, so those two are the descriptors the extraction must close. The
  // write ends stay open and owned by this test, and `keep` proves the rest
  // of the offered list is left untouched.
  let handle_li = [first[0], second[0], keep[0], keep[1]];

  let mut cbuf = CmsgPassBuf::zeroed();
  // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
  // every field the kernel reads is assigned below.
  let mut msg: msghdr = unsafe { zeroed() };
  fill_pass_cmsg(&mut msg, &mut cbuf, &handle_li).expect("control message build failed");

  // Offer room for only two descriptors and report the truncation the kernel
  // sets when it drops the rest of the control message.
  // SAFETY: `CMSG_SPACE` takes a byte count that fits `c_uint`.
  msg.msg_controllen = unsafe { CMSG_SPACE(size_of::<RawFd>() as c_uint * 2) } as _;
  msg.msg_flags = MSG_CTRUNC;

  // Both write ends are still open and the extraction has not run yet, so
  // neither peer may report hangup or error while its read end is alive.
  // That baseline proves the report seen after extraction is caused by the
  // extraction closing the two read ends.
  assert!(
    !peer_closed(first[1]) && !peer_closed(second[1]),
    "pipe write end reported a closed peer before extraction"
  );

  // SAFETY: `msg` names the live `cbuf` control buffer, which stays in scope
  // for the whole call.
  let err = unsafe { extract_pass_fd_li(&msg, CmsgPassBuf::capacity()) }
    .expect_err("truncated control message was accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidData);

  // The closed read ends are proven through their still-open write ends: a
  // `POLLERR` (Linux) or `POLLHUP` (Darwin) report cannot come from a
  // descriptor number reused by another test thread, unlike an `F_GETFD`
  // probe of the closed number itself.
  for &peer_wr in &[first[1], second[1]] {
    assert!(
      peer_closed(peer_wr),
      "truncated descriptor peer {peer_wr} did not report hangup or error"
    );
    close_fd(peer_wr);
  }
  for &fd in &handle_li[2..] {
    assert!(is_open(fd), "descriptor {fd} was closed without extraction");
    close_fd(fd);
  }
}

#[test]
fn close_pass_fd_li_closes_all_without_extraction() {
  let first = pipe_fd();
  let second = pipe_fd();
  let handle_li = [first[0], second[0]];

  let mut cbuf = CmsgPassBuf::zeroed();
  // SAFETY: `msghdr` is valid when zeroed and fields are populated below.
  let mut msg: msghdr = unsafe { zeroed() };
  fill_pass_cmsg(&mut msg, &mut cbuf, &handle_li).expect("build cmsg");
  assert!(!peer_closed(first[1]) && !peer_closed(second[1]));

  // SAFETY: `msg` points at live `cbuf` storage.
  unsafe { close_pass_fd_li(&msg, CmsgPassBuf::capacity()) };
  for &peer_wr in &[first[1], second[1]] {
    assert!(peer_closed(peer_wr), "close_pass_fd_li left fd open");
    close_fd(peer_wr);
  }
}

#[test]
fn write_rights_cmsg_handles_empty_oversized_and_short_ctrl() {
  let first = pipe_fd();
  let mut small_ctrl = [0u64; 1];
  // SAFETY: `msghdr` is valid when zeroed.
  let mut msg: msghdr = unsafe { zeroed() };

  assert_eq!(
    write_rights_cmsg(&mut msg, &mut small_ctrl, &[]).expect("empty handles"),
    0
  );
  assert!(msg.msg_control.is_null());
  assert_eq!(msg.msg_controllen, 0);

  let err = write_rights_cmsg(&mut msg, &mut small_ctrl, &[first[0]])
    .expect_err("undersized buffer must fail");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

  let big_li = vec![first[0]; MAX_PASS_FD + 10];
  let space = rights_cmsg_space(big_li.len()).expect("space");
  let mut big_ctrl = vec![0u64; space.div_ceil(size_of::<u64>())];
  let written = write_rights_cmsg(&mut msg, &mut big_ctrl, &big_li).expect("oversized ctrl");
  assert_eq!(written, space);
  // SAFETY: `msg` points at `big_ctrl` with `space` readable bytes.
  let got = unsafe { extract_pass_fd_li(&msg, space) }.expect("extract oversized");
  assert_eq!(got, big_li);

  close_fd(first[0]);
  close_fd(first[1]);
}

#[test]
fn validate_recv_pass_rejects_zero_cap() {
  let err = validate_recv_pass(0).expect_err("zero cap must fail");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  validate_recv_pass(1).expect("positive cap must succeed");
}

#[test]
fn validate_send_pass_checks_bounds_and_handles() {
  assert_eq!(validate_send_pass(1, &[]).expect("empty handle list"), 0);
  assert_eq!(
    validate_send_pass(0, &[])
      .expect_err("zero payload must fail")
      .kind(),
    io::ErrorKind::InvalidInput
  );
  let over_li = vec![0; MAX_PASS_FD + 1];
  assert_eq!(
    validate_send_pass(1, &over_li)
      .expect_err("over MAX_PASS_FD must fail")
      .kind(),
    io::ErrorKind::InvalidInput
  );
  assert_eq!(
    validate_send_pass(1, &[-1]).expect_err("negative fd must fail"),
    IoError::closed()
  );
}

#[test]
fn extract_skips_non_rights_and_ignores_partial_tail() {
  let p = pipe_fd();
  // Build two ancillary messages: a dummy SOL_SOCKET/0 header followed by SCM_RIGHTS
  // whose `cmsg_len` has 1 extra trailing byte (`size_of::<RawFd>() + 1`).
  // SAFETY: `CMSG_SPACE` and `CMSG_LEN` compute control-message sizes without memory access.
  let first_space = unsafe { CMSG_SPACE(0) } as usize;
  // SAFETY: `size_of::<RawFd>() + 1` fits in `c_uint`.
  let second_len = unsafe { CMSG_LEN(size_of::<RawFd>() as c_uint + 1) } as usize;
  let total = first_space + second_len;
  let mut ctrl = vec![0u64; total.div_ceil(size_of::<u64>())];
  // SAFETY: `msghdr` is valid when zeroed and fields describe `ctrl`.
  let mut msg: msghdr = unsafe { zeroed() };
  msg.msg_control = ctrl.as_mut_ptr().cast();
  msg.msg_controllen = total as _;
  // SAFETY: `ctrl` has `total` writable bytes for the two headers and 1-fd payload.
  unsafe {
    let first_hdr = CMSG_FIRSTHDR(&raw const msg);
    assert!(!first_hdr.is_null());
    (*first_hdr).cmsg_level = SOL_SOCKET;
    (*first_hdr).cmsg_type = 0;
    (*first_hdr).cmsg_len = CMSG_LEN(0) as _;

    let second_hdr = ctrl.as_mut_ptr().byte_add(first_space).cast::<cmsghdr>();
    (*second_hdr).cmsg_level = SOL_SOCKET;
    (*second_hdr).cmsg_type = SCM_RIGHTS;
    (*second_hdr).cmsg_len = second_len as _;
    let data = CMSG_DATA(second_hdr);
    copy_nonoverlapping(p.as_ptr().cast::<u8>(), data, size_of::<RawFd>());
  }

  // SAFETY: `msg` points at live `ctrl` with `total` readable bytes.
  let got = unsafe { extract_pass_fd_li(&msg, total) }.expect("extract second cmsg");
  assert_eq!(got, vec![p[0]]);
  close_fd(p[0]);
  close_fd(p[1]);
}
