#![cfg(all(target_os = "linux", feature = "net"))]

//! Batch watch of idle connections on the Linux completion loop.
//!
//! Idle connections do not need a ring entry each. The set keeps one nested
//! `epoll` descriptor, parks a connection by registering it there under the
//! caller token, and waits for the nested descriptor through a single readable
//! poll on the ring. A thousand parked connections therefore cost one ring
//! entry while they wait, instead of one poll per connection.

use std::{
  io,
  mem::{MaybeUninit, size_of},
  os::fd::{AsRawFd, OwnedFd},
  rc::Rc,
};

use hio_linux_sys::idle::{create_idle_ep, del_fd, drain_idle, park_fd};
use hio_slab::SlotKey;
use hio_trait::{
  Domain, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, SockType,
  text::TXT_FOREIGN_SOCK,
};

use crate::{
  cancel::{CTX_BYTE_CNT, OpFuture, UringOp},
  net::UringSock,
  uring::{
    UringDriver,
    abi::{Sqe, op_code},
  },
};

/// One parked connection and the family it was adopted with.
pub struct UringIdleSock(OwnedFd, Domain);

impl UringIdleSock {
  /// Takes the descriptor and the family back.
  #[inline]
  fn into_parts(self) -> (OwnedFd, Domain) {
    (self.0, self.1)
  }
}

/// Batch watch state of one loop.
pub struct UringIdleSet {
  /// Nested `epoll` descriptor the ring polls for the whole batch.
  ///
  /// Wrapped in `Rc` so an in-flight `OP_POLL_ADD` operation keeps the
  /// descriptor open until its CQE completes even if the set is dropped after
  /// cancelling `idle_wait`.
  ep_fd: Rc<OwnedFd>,
}

/// Readable poll holding the nested `epoll` descriptor until completion.
struct OwnedPollInOp {
  /// Descriptor kept alive across cancellation until the kernel reports back.
  fd: Rc<OwnedFd>,
}

impl UringOp for OwnedPollInOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_POLL_ADD
  }

  #[inline]
  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    (
      Sqe::prep_poll_in(self.fd.as_raw_fd(), key.encode()),
      self.fd,
    )
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    drop(raw);
    if res < 0 {
      Err(IoError::from(io::Error::from_raw_os_error(-res)))
    } else {
      Ok(())
    }
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    Err(err)
  }
}

impl IdlePollDriver for UringDriver {
  type IdleSet = UringIdleSet;
  type IdleSock = UringIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(UringIdleSet {
      ep_fd: Rc::new(create_idle_ep()?),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    mut sock: UringSock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    if !sock.belongs_to(&self.inner) {
      return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
    }
    let fd = sock.raw_fd();
    if fd < 0 {
      return Err((sock, IoError::closed()));
    }
    let domain = sock.domain();
    let ep_fd = set.ep_fd.as_raw_fd();
    if let Err(err) = park_fd(ep_fd, fd, token) {
      return Err((sock, err));
    }
    match sock.try_detach_fd() {
      // The ring slot and fixed-table index are released, and the descriptor
      // moves into the parked handle without being closed.
      Ok(fd) => Ok(UringIdleSock(fd, domain)),
      // A descriptor still shared with an in-flight request cannot be detached,
      // so the nested entry is undone and the intact handle returns.
      Err(err) => {
        del_fd(ep_fd, fd);
        Err((sock, err))
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    del_fd(set.ep_fd.as_raw_fd(), fd.as_raw_fd());
    Ok(self.adopt_owned(fd, domain, SockType::Stream))
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    del_fd(set.ep_fd.as_raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    let ep_fd = set.ep_fd.as_raw_fd();
    loop {
      let cnt = drain_idle(ep_fd, out)?;
      if cnt > 0 || out.is_empty() {
        return Ok(cnt);
      }
      // A level poll on the nested descriptor resolves once it becomes
      // readable; the loop then harvests every queued event without blocking.
      OpFuture::new(
        &self.inner,
        OwnedPollInOp {
          fd: Rc::clone(&set.ep_fd),
        },
      )
      .await?;
    }
  }
}

const _: () = assert!(size_of::<UringIdleSock>() <= 8);
const _: () = assert!(size_of::<(OwnedFd, Domain)>() <= 8);
