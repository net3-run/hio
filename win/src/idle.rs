#![cfg(all(target_os = "windows", feature = "tcp"))]

//! Batch watch of idle connections on the Windows completion loop.
//!
//! Every parked socket carries its own zero-byte overlapped `WSARecv` probe, so
//! the completion port reports readiness for the whole batch. A wait harvests
//! the probes that fired, maps a disconnect or a zero-byte end of stream to a
//! hang-up event, and leaves the remaining probes armed. Unparking or closing a
//! socket cancels its probe through `CancelIoEx` before the handle leaves.

use std::{
  future::poll_fn,
  ptr,
  task::Poll,
  vec::Vec,
};

use hio_slab::SlotKey;
use hio_trait::{IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult};
use windows_sys::Win32::Networking::WinSock::{FIONREAD, SOCKET, WSABUF, WSARecv, ioctlsocket};

use crate::{
  iocp::{CancelTarget, OvState, WinDriver},
  net::{
    KIND_RECV, WinSock, recv_flag_ptr, sock_target, submit_sock_state, wsa_last_error,
  },
};

/// Message reported when a parked socket cannot be resolved again.
const TXT_NO_PARKED: &str = "the socket is not parked in this idle set";

/// State of the readiness probe of one parked socket.
#[derive(Clone, Copy)]
enum ProbeState {
  /// No probe is armed.
  Idle,
  /// The kernel still owns one zero-byte receive.
  Pending(SlotKey),
  /// The probe finished and the outcome waits for a caller.
  Done(IoResult<usize>),
}

/// One parked handle, its token and its probe state.
struct ParkedSock {
  /// Handle owned by the set until it is unparked or closed.
  sock: WinSock,
  /// Caller token reported with the readiness event.
  token: u64,
  /// Readiness probe of this handle.
  probe: ProbeState,
}

/// Handle naming one parked connection.
///
/// The socket itself stays in the set, so the token is all the caller holds.
pub struct WinIdleSock {
  /// Caller token the connection was parked under.
  token: u64,
}

/// Batch watch state of one loop.
pub struct WinIdleSet {
  /// Parked handles in arrival order.
  parked: Vec<ParkedSock>,
}

impl WinDriver {
  /// Arms one zero-byte overlapped receive on `raw`.
  ///
  /// A null buffer with a buffer count of one is deliberate: `dwBufferCount = 0`
  /// is rejected with `WSAEFAULT`, while a single zero-length entry is accepted
  /// and pins no non-paged page. The slot overlay carries the completion.
  fn arm_probe(&self, sock: &WinSock, raw: SOCKET) -> ProbeState {
    let (key, ov) = self.alloc_slot(KIND_RECV, 0);
    let wsabuf = WSABUF {
      len: 0,
      buf: ptr::null_mut(),
    };
    let mut got = 0u32;
    // SAFETY: the call reads one zero-length `WSABUF`, so it never dereferences
    // the null address, `ov` is the inline overlay of the slot just allocated,
    // and the reported flags land in that slot.
    let res = unsafe {
      WSARecv(
        raw,
        &raw const wsabuf,
        1,
        &raw mut got,
        recv_flag_ptr(ov),
        ov,
        None,
      )
    };
    let outcome = if res == 0 {
      Ok(got as usize)
    } else {
      Err(wsa_last_error())
    };
    match submit_sock_state(self, key, outcome, sock.skip_iocp_on_success()) {
      OvState::Pending(key) => ProbeState::Pending(key),
      OvState::Ready(res) => ProbeState::Done(res),
    }
  }

  /// Cancels a pending probe so the socket can leave the set.
  fn disarm_probe(&self, parked: &mut ParkedSock) {
    if let ProbeState::Pending(key) = parked.probe {
      self.abandon_slot(key, CancelTarget::Overlapped(parked.sock.raw_handle()), ());
      parked.probe = ProbeState::Idle;
    }
  }

  /// Readable byte count the socket currently queues.
  fn queued_byte_cnt(&self, sock: &WinSock) -> usize {
    let Ok(raw) = sock_target(self, sock) else {
      return 0;
    };
    let mut avail = 0u32;
    // SAFETY: `avail` is one writable `u32` and `raw` is a live socket.
    let res = unsafe { ioctlsocket(raw, FIONREAD, &raw mut avail) };
    if res == 0 { avail as usize } else { 0 }
  }

  /// Maps one probe outcome to the event a caller observes.
  ///
  /// A zero-byte completion with nothing queued is end of stream, and any
  /// probe error (a reset, an abort or a lost handle) closes the connection
  /// instead of failing the whole batch wait.
  fn idle_event(&self, parked: &ParkedSock, res: IoResult<usize>) -> IdleEvent {
    let hup = match res {
      Ok(_) => self.queued_byte_cnt(&parked.sock) == 0,
      Err(_) => true,
    };
    IdleEvent {
      token: parked.token,
      hup,
    }
  }
}

impl IdlePollDriver for WinDriver {
  type IdleSet = WinIdleSet;
  type IdleSock = WinIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(WinIdleSet { parked: Vec::new() })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    let raw = match sock_target(self, &sock) {
      Ok(raw) => raw,
      Err(err) => return Err((sock, err)),
    };
    let probe = self.arm_probe(&sock, raw);
    set.parked.push(ParkedSock {
      sock,
      token,
      probe,
    });
    Ok(WinIdleSock { token })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let pos = set
      .parked
      .iter()
      .position(|parked| parked.token == idle.token)
      .ok_or_else(|| IoError::invalid_input(TXT_NO_PARKED))?;
    let mut parked = set.parked.swap_remove(pos);
    self.disarm_probe(&mut parked);
    Ok(parked.sock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    let Some(pos) = set.parked.iter().position(|parked| parked.token == idle.token) else {
      return;
    };
    let mut parked = set.parked.swap_remove(pos);
    self.disarm_probe(&mut parked);
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() || set.parked.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      // Re-polls every pending probe so one completion wakes the task for the
      // whole batch, not only for the first parked socket.
      for parked in &mut set.parked {
        if let ProbeState::Pending(key) = parked.probe
          && let Poll::Ready(res) = self.poll_slot(key, cx)
        {
          parked.probe = ProbeState::Done(res);
        }
      }
      let mut cnt = 0usize;
      for parked in &mut set.parked {
        let ProbeState::Done(res) = parked.probe else {
          continue;
        };
        if cnt >= out.len() {
          break;
        }
        parked.probe = ProbeState::Idle;
        out[cnt] = self.idle_event(parked, res);
        cnt += 1;
      }
      if cnt > 0 {
        Poll::Ready(Ok(cnt))
      } else {
        Poll::Pending
      }
    })
    .await
  }
}
