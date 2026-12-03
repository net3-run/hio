#![cfg(all(target_os = "windows", feature = "net"))]

//! Extended Windows socket tuning, peek/available inspection and scatter-gather
//! UDP transfers implementing [`NetExtDriver`].
//!
//! The synchronous options go straight through `getsockopt` / `setsockopt` /
//! `ioctlsocket`. The asynchronous operations submit one overlapped `WSARecv`,
//! `WSARecvFrom` or `WSASendTo` and keep every pointer the kernel may touch
//! inside a boxed state, so an early drop cancels the call and releases the
//! payload only after the completion reports back.

use std::{
  cell::RefCell,
  future::Future,
  mem::size_of,
  net::{Ipv4Addr, SocketAddr},
  ptr,
  rc::Rc,
  time::Duration,
};

use hio_trait::{
  BufResult, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut,
  NetExtDriver, SockKeepAlive, udp_empty_cap_err,
};
use windows_sys::Win32::Networking::WinSock::{
  FIONREAD, IN_ADDR, IN_ADDR_0, IP_ADD_MEMBERSHIP, IP_DROP_MEMBERSHIP, IP_MREQ, IP_TTL, IPPROTO_IP,
  IPPROTO_TCP, LINGER, MSG_PEEK, SO_BROADCAST, SO_KEEPALIVE, SO_LINGER, SOCKADDR_STORAGE, SOCKET,
  SOL_SOCKET, TCP_KEEPCNT, TCP_KEEPIDLE, TCP_KEEPINTVL, WSABUF, WSAEINVAL, WSAENOPROTOOPT,
  WSAEOPNOTSUPP, WSARecv, WSARecvFrom, WSASendTo, getsockopt, ioctlsocket, setsockopt,
};

use crate::{
  iocp::WinDriver,
  net::{
    KIND_RECV, SockAddrBuf, await_sock_ov, set_sock_opt_int, sock_target, submit_sock_state,
    wsa_last_error,
  },
  op_pool::OpPool,
  raw_guard::{IoBufOwner, IoVecBufMutOwner, IoVecBufOwner, RawGuard, guard_new, guard_restore},
};

/// Message returned when a value cannot be represented in a kernel field.
const TXT_RANGE: &str = "value exceeds the kernel field width";

/// Slot kind of an extended datagram send.
const KIND_EXT_SEND: u8 = 8;

/// Error reported when a value does not fit the kernel field it is written to.
#[inline]
fn opt_range_error() -> IoError {
  IoError::invalid_input(TXT_RANGE)
}

/// Whether `err` reports that the option does not apply to this socket type.
#[inline]
fn is_opt_unsupported(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code) if code == WSAENOPROTOOPT || code == WSAEOPNOTSUPP || code == WSAEINVAL
  )
}

/// Reads one integer socket option.
fn get_sock_opt_int(sock: SOCKET, level: i32, opt: i32) -> IoResult<i32> {
  let mut val: i32 = 0;
  let mut len = size_of::<i32>() as i32;
  // SAFETY: `val` is one writable `i32` of the stated length, and these integer
  // options write at most one `i32` into it.
  let res = unsafe { getsockopt(sock, level, opt, (&raw mut val).cast::<u8>(), &raw mut len) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(val)
  }
}

/// Applies one IPv4 multicast membership change.
fn multicast_membership(sock: SOCKET, opt: i32, group: Ipv4Addr, iface: Ipv4Addr) -> IoResult<()> {
  let req = IP_MREQ {
    imr_multiaddr: IN_ADDR {
      // The kernel reads the address as the bytes of the four-octet network
      // order value, so native-endian assembly of `octets` lays them out.
      S_un: IN_ADDR_0 {
        S_addr: u32::from_ne_bytes(group.octets()),
      },
    },
    imr_interface: IN_ADDR {
      S_un: IN_ADDR_0 {
        S_addr: u32::from_ne_bytes(iface.octets()),
      },
    },
  };
  // SAFETY: `req` is one initialized `IP_MREQ` and the option reads exactly its
  // size from the address handed over.
  let res = unsafe {
    setsockopt(
      sock,
      IPPROTO_IP,
      opt,
      (&raw const req).cast::<u8>(),
      size_of::<IP_MREQ>() as i32,
    )
  };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

thread_local! {
  /// Reusable cells for a pending `MSG_PEEK` receive.
  ///
  /// `WSARecv` keeps the entry and the flag word at one address until the
  /// completion, so a pooled cell provides them without a per-call allocation.
  static PEEK_POOL: Rc<RefCell<OpPool<PeekKernel>>> = Rc::new(RefCell::new(OpPool::new()));
}

/// Kernel state of one pending peek.
///
/// The owner of the storage stays in the payload beside the cell so the pool
/// serves every buffer type without being generic.
struct PeekKernel {
  /// Writable entry the call reads.
  wsabuf: WSABUF,
  /// Byte count the call writes on completion.
  got: u32,
  /// Flags the call reads and updates asynchronously.
  flag: u32,
}

/// Kernel state of one pending scatter-gather datagram receive.
struct VecUdpRecvState<B: IoVecBufMut> {
  /// Owner of the storage the kernel fills.
  guard: RawGuard<B::Raw>,
  /// Writable entries the call reads.
  wsa_buf_li: Vec<WSABUF>,
  /// Source address the call fills.
  from_addr: SockAddrBuf,
  /// Source address length the call updates.
  from_len: i32,
  /// Byte count the call writes on completion.
  got: u32,
  /// Flags the call reads and updates asynchronously.
  flag: u32,
}

/// Payload of one zero-length scatter-gather datagram send.
///
/// POSIX sends one empty datagram for a vector with no readable byte, while
/// Winsock rejects a zero-entry call. One zero-length entry reproduces the
/// POSIX behaviour, and the entry stays in the payload until the completion.
struct ZeroSendState<B: IoVecBuf> {
  /// Owner of the empty vector.
  buf: B,
  /// Destination the call reads.
  to_addr: SockAddrBuf,
  /// Single empty entry the call reads.
  iov: WSABUF,
  /// Byte count the call writes on completion.
  got: u32,
}

/// Kernel state of one pending scatter-gather datagram send.
struct VecUdpSendState<B: IoVecBuf> {
  /// Owner of the storage the kernel reads.
  guard: RawGuard<B::Raw>,
  /// Readable entries the call reads.
  wsa_buf_li: Vec<WSABUF>,
  /// Destination address the call reads.
  to_addr: SockAddrBuf,
  /// Byte count the call writes on completion.
  got: u32,
}

impl NetExtDriver for WinDriver {
  fn sock_keepalive(&self, sock: &Self::Sock) -> IoResult<SockKeepAlive> {
    let raw = sock_target(self, sock)?;
    let enabled = get_sock_opt_int(raw, SOL_SOCKET, SO_KEEPALIVE)? != 0;
    let idle_sec = match get_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPIDLE) {
      Ok(sec) => sec.max(0) as u32,
      Err(err) if is_opt_unsupported(&err) => 0,
      Err(err) => return Err(err),
    };
    let interval_sec = match get_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPINTVL) {
      Ok(sec) => sec.max(0) as u32,
      Err(err) if is_opt_unsupported(&err) => 0,
      Err(err) => return Err(err),
    };
    let probe_cnt = match get_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPCNT) {
      Ok(cnt) if cnt > 0 => Some(cnt as u32),
      Ok(_) => None,
      Err(err) if is_opt_unsupported(&err) => None,
      Err(err) => return Err(err),
    };
    Ok(SockKeepAlive {
      enabled,
      idle_sec,
      interval_sec,
      probe_cnt,
    })
  }

  fn set_keepalive(&self, sock: &Self::Sock, cfg: SockKeepAlive) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let idle = (cfg.idle_sec > 0)
      .then(|| i32::try_from(cfg.idle_sec).map_err(|_| opt_range_error()))
      .transpose()?;
    let interval = (cfg.interval_sec > 0)
      .then(|| i32::try_from(cfg.interval_sec).map_err(|_| opt_range_error()))
      .transpose()?;
    let probe_cnt = cfg
      .probe_cnt
      .map(|cnt| i32::try_from(cnt).map_err(|_| opt_range_error()))
      .transpose()?;
    set_sock_opt_int(raw, SOL_SOCKET, SO_KEEPALIVE, i32::from(cfg.enabled))?;
    if let Some(idle) = idle {
      set_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPIDLE, idle)?;
    }
    if let Some(interval) = interval {
      set_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPINTVL, interval)?;
    }
    if let Some(cnt) = probe_cnt {
      set_sock_opt_int(raw, IPPROTO_TCP, TCP_KEEPCNT, cnt)?;
    }
    Ok(())
  }

  fn sock_linger(&self, sock: &Self::Sock) -> IoResult<Option<Duration>> {
    let raw = sock_target(self, sock)?;
    let mut l = LINGER {
      l_onoff: 0,
      l_linger: 0,
    };
    let mut len = size_of::<LINGER>() as i32;
    // SAFETY: `l` is one writable `LINGER` of the stated length, which the
    // option fills completely on success.
    let res = unsafe {
      getsockopt(
        raw,
        SOL_SOCKET,
        SO_LINGER,
        (&raw mut l).cast::<u8>(),
        &raw mut len,
      )
    };
    if res != 0 {
      return Err(wsa_last_error());
    }
    if l.l_onoff == 0 {
      Ok(None)
    } else {
      Ok(Some(Duration::from_secs(u64::from(l.l_linger))))
    }
  }

  fn set_linger(&self, sock: &Self::Sock, dur: Option<Duration>) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let l = match dur {
      None => LINGER {
        l_onoff: 0,
        l_linger: 0,
      },
      Some(wait) => LINGER {
        l_onoff: 1,
        l_linger: u16::try_from(wait.as_secs()).map_err(|_| opt_range_error())?,
      },
    };
    // SAFETY: `l` is one initialized `LINGER` and the option reads exactly its
    // size.
    let res = unsafe {
      setsockopt(
        raw,
        SOL_SOCKET,
        SO_LINGER,
        (&raw const l).cast::<u8>(),
        size_of::<LINGER>() as i32,
      )
    };
    if res != 0 {
      Err(wsa_last_error())
    } else {
      Ok(())
    }
  }

  fn sock_broadcast(&self, sock: &Self::Sock) -> IoResult<bool> {
    let raw = sock_target(self, sock)?;
    Ok(get_sock_opt_int(raw, SOL_SOCKET, SO_BROADCAST)? != 0)
  }

  fn set_broadcast(&self, sock: &Self::Sock, enabled: bool) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    set_sock_opt_int(raw, SOL_SOCKET, SO_BROADCAST, i32::from(enabled))
  }

  fn sock_ip_ttl(&self, sock: &Self::Sock) -> IoResult<u32> {
    let raw = sock_target(self, sock)?;
    Ok(get_sock_opt_int(raw, IPPROTO_IP, IP_TTL)?.max(0) as u32)
  }

  fn set_ip_ttl(&self, sock: &Self::Sock, ttl: u32) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let ttl = i32::try_from(ttl).map_err(|_| opt_range_error())?;
    set_sock_opt_int(raw, IPPROTO_IP, IP_TTL, ttl)
  }

  fn sock_join_multicast_v4(
    &self,
    sock: &Self::Sock,
    group: Ipv4Addr,
    iface: Ipv4Addr,
  ) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    multicast_membership(raw, IP_ADD_MEMBERSHIP, group, iface)
  }

  fn sock_leave_multicast_v4(
    &self,
    sock: &Self::Sock,
    group: Ipv4Addr,
    iface: Ipv4Addr,
  ) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    multicast_membership(raw, IP_DROP_MEMBERSHIP, group, iface)
  }

  fn sock_fionread(&self, sock: &Self::Sock) -> IoResult<usize> {
    let raw = sock_target(self, sock)?;
    let mut avail: u32 = 0;
    // SAFETY: `FIONREAD` writes one readable byte count into `avail`.
    let res = unsafe { ioctlsocket(raw, FIONREAD, &raw mut avail) };
    if res != 0 {
      Err(wsa_last_error())
    } else {
      Ok(avail as usize)
    }
  }

  fn sock_recv_peek<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      if buf.buf_cap() == 0 {
        return (Ok(0), buf);
      }
      let (raw_buf, ptr, cap) = buf.into_raw_mut();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let cell = OpPool::lend(
        &PEEK_POOL,
        PeekKernel {
          wsabuf: WSABUF {
            len: cap.min(u32::MAX as usize) as u32,
            buf: ptr,
          },
          got: 0,
          flag: MSG_PEEK as u32,
        },
      );
      let base = cell.ptr();
      let (key, ov) = self.alloc_slot(KIND_RECV, 0);
      // SAFETY: `base` addresses the pooled cell, whose address never moves
      // while the operation owns it, so every pointer the call reads or writes
      // stays valid after the payload travels to the completion; `ov` is the
      // inline overlay of the slot just allocated.
      let res = unsafe {
        WSARecv(
          raw,
          &raw const (*base).wsabuf,
          1,
          &raw mut (*base).got,
          &raw mut (*base).flag,
          ov,
          None,
        )
      };
      let outcome = if res == 0 {
        // SAFETY: `base` still addresses the live pooled cell the call filled.
        Ok(unsafe { (*base).got } as usize)
      } else {
        Err(wsa_last_error())
      };
      let ov_state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, (cell, guard)) =
        await_sock_ov(self, sock.raw_handle(), ov_state, (cell, guard)).await;
      drop(cell);
      let mut out_buf = guard_restore::<IoBufOwner<B>>(guard);
      match res {
        Ok(n) => {
          // SAFETY: the kernel initialized exactly `n` bytes of the storage it
          // was offered, and `n` cannot exceed the capacity.
          unsafe { out_buf.set_len(n) };
          (Ok(n), out_buf)
        }
        Err(err) => (Err(err), out_buf),
      }
    }
  }

  fn udp_recv_vec_from<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let vec_len = buf.vec_len();
      if vec_len == 0 || buf.total_cap() == 0 {
        // A zero-capacity receive would consume a datagram the caller never
        // reads, and a synthetic empty datagram would make a readiness driven
        // caller spin, so the impossible request is rejected instead.
        return (Err(udp_empty_cap_err()), buf);
      }
      let mut raw_slot_li = vec![IoSliceMutRaw::EMPTY; vec_len];
      let (raw_buf, wrote) = buf.into_raw_mut_vec(&mut raw_slot_li);
      raw_slot_li.truncate(wrote);
      let guard = guard_new::<IoVecBufMutOwner<B>>(raw_buf);
      let mut wsa_buf_li = Vec::with_capacity(raw_slot_li.len());
      for slot in &raw_slot_li {
        let Ok(len) = u32::try_from(slot.len) else {
          return (
            Err(opt_range_error()),
            guard_restore::<IoVecBufMutOwner<B>>(guard),
          );
        };
        wsa_buf_li.push(WSABUF { len, buf: slot.ptr });
      }
      let Ok(buf_cnt) = u32::try_from(wsa_buf_li.len()) else {
        return (
          Err(opt_range_error()),
          guard_restore::<IoVecBufMutOwner<B>>(guard),
        );
      };
      let mut payload = Box::new(VecUdpRecvState {
        guard,
        wsa_buf_li,
        from_addr: SockAddrBuf::empty(),
        from_len: size_of::<SOCKADDR_STORAGE>() as i32,
        got: 0,
        flag: 0,
      });
      let base: *mut VecUdpRecvState<B> = &raw mut *payload;
      let (key, ov) = self.alloc_slot(KIND_RECV, 0);
      // SAFETY: `base` addresses the boxed state, whose allocation never moves,
      // so the entry table, the source address and every out-parameter stay
      // valid after the box is handed to the completion; `ov` is the inline
      // overlay of the slot just allocated.
      let res = unsafe {
        WSARecvFrom(
          raw,
          (*base).wsa_buf_li.as_ptr(),
          buf_cnt,
          &raw mut (*base).got,
          &raw mut (*base).flag,
          (*base).from_addr.as_mut_ptr(),
          &raw mut (*base).from_len,
          ov,
          None,
        )
      };
      let outcome = if res == 0 {
        // SAFETY: `base` still addresses the live boxed state the call filled.
        Ok(unsafe { (*base).got } as usize)
      } else {
        Err(wsa_last_error())
      };
      let ov_state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, payload) = await_sock_ov(self, sock.raw_handle(), ov_state, payload).await;
      let VecUdpRecvState {
        guard,
        from_addr,
        from_len,
        ..
      } = *payload;
      let mut out_buf = guard_restore::<IoVecBufMutOwner<B>>(guard);
      let res = match res {
        Ok(n) => {
          let decoded = SockAddrBuf::decode_raw(from_addr.as_ptr(), from_len);
          match decoded {
            Ok(addr) => {
              // SAFETY: the kernel initialized `n` bytes across the slices.
              unsafe { out_buf.set_vec_len(n) };
              Ok((n, addr))
            }
            Err(err) => Err(err),
          }
        }
        Err(err) => Err(err),
      };
      (res, out_buf)
    }
  }

  fn udp_send_vec_to<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let vec_len = buf.vec_len();
      if vec_len == 0 || buf.total_len() == 0 {
        // One empty datagram is what a POSIX scatter send does for a vector with
        // no readable byte, and Winsock only accepts it with a non-zero entry
        // count, so one zero-length entry stands in for the empty vector.
        let mut payload = Box::new(ZeroSendState {
          buf,
          to_addr: SockAddrBuf::from_addr(addr),
          iov: WSABUF {
            len: 0,
            // A zero-length entry still carries a valid dangling base; some
            // providers reject a null pointer even when no byte is read.
            buf: ptr::NonNull::<u8>::dangling().as_ptr(),
          },
          got: 0,
        });
        let base = &raw mut *payload;
        let (key, ov) = self.alloc_slot(KIND_EXT_SEND, 0);
        // SAFETY: `base` addresses the boxed state, whose allocation never
        // moves, so the entry, the destination and the byte count stay valid
        // after the box is handed to the completion; `ov` is the inline overlay
        // of the slot just allocated.
        let res = unsafe {
          WSASendTo(
            raw,
            &raw const (*base).iov,
            1,
            &raw mut (*base).got,
            0,
            (*base).to_addr.as_ptr(),
            (*base).to_addr.len(),
            ov,
            None,
          )
        };
        let outcome = if res == 0 {
          Ok(0)
        } else {
          Err(wsa_last_error())
        };
        let ov_state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
        let (res, payload) = await_sock_ov(self, sock.raw_handle(), ov_state, payload).await;
        return (res.map(|_| 0), payload.buf);
      }
      let mut raw_slot_li = vec![IoSliceRaw::EMPTY; vec_len];
      let (raw_buf, wrote) = buf.into_raw_vec(&mut raw_slot_li);
      raw_slot_li.truncate(wrote);
      let guard = guard_new::<IoVecBufOwner<B>>(raw_buf);
      let mut wsa_buf_li = Vec::with_capacity(raw_slot_li.len());
      for slot in &raw_slot_li {
        let Ok(len) = u32::try_from(slot.len) else {
          return (
            Err(opt_range_error()),
            guard_restore::<IoVecBufOwner<B>>(guard),
          );
        };
        wsa_buf_li.push(WSABUF {
          len,
          buf: slot.ptr.cast_mut(),
        });
      }
      let Ok(buf_cnt) = u32::try_from(wsa_buf_li.len()) else {
        return (
          Err(opt_range_error()),
          guard_restore::<IoVecBufOwner<B>>(guard),
        );
      };
      let mut payload = Box::new(VecUdpSendState {
        guard,
        wsa_buf_li,
        to_addr: SockAddrBuf::from_addr(addr),
        got: 0,
      });
      let base: *mut VecUdpSendState<B> = &raw mut *payload;
      let (key, ov) = self.alloc_slot(KIND_EXT_SEND, 0);
      // SAFETY: `base` addresses the boxed state, whose allocation never moves,
      // so the entry table, the destination and the byte-count out-parameter
      // stay valid after the box is handed to the completion; `ov` is the inline
      // overlay of the slot just allocated.
      let res = unsafe {
        WSASendTo(
          raw,
          (*base).wsa_buf_li.as_ptr(),
          buf_cnt,
          &raw mut (*base).got,
          0,
          (*base).to_addr.as_ptr(),
          (*base).to_addr.len(),
          ov,
          None,
        )
      };
      let outcome = if res == 0 {
        // SAFETY: `base` still addresses the live boxed state the call filled.
        Ok(unsafe { (*base).got } as usize)
      } else {
        Err(wsa_last_error())
      };
      let ov_state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, payload) = await_sock_ov(self, sock.raw_handle(), ov_state, payload).await;
      let VecUdpSendState { guard, .. } = *payload;
      (res, guard_restore::<IoVecBufOwner<B>>(guard))
    }
  }
}
