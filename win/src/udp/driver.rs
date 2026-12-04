//! `UdpDriver` implementation for the completion-port driver.

use std::{future::Future, net::SocketAddr, ptr};

use hio_slab::{BatchMutRawGuard, BatchRawGuard};
use hio_trait::{
  BufResult, Domain, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpBatch,
  UdpBatchMut, UdpDriver, UdpPktMeta, check_udp_batch_cap, check_udp_cap,
  net_ext::{
    GSO_MAX_PAYLOAD_V4, GSO_MAX_PAYLOAD_V6, batch_byte_cnt, gso_fit_cnt, gso_window,
    max_gso_payload,
  },
  text::{TXT_OPT_RANGE, TXT_SEG_ZERO},
  udp_empty_cap_err,
};
use windows_sys::Win32::Networking::WinSock::{
  IP_DONTFRAGMENT, IP_TOS, IP_TTL, IPPROTO_IP, IPPROTO_IPV6, IPPROTO_UDP, IPV6_DONTFRAG,
  IPV6_TCLASS, IPV6_UNICAST_HOPS, IPV6_V6ONLY, SOCKET, UDP_RECV_MAX_COALESCED_SIZE,
  UDP_SEND_MSG_SIZE, WSABUF, WSAMSG, bind, connect, getsockname,
};

use super::{
  batch::{
    BATCH_MAX, GSO_MAX_SEG_CNT, META_ZERO, recv_batch_raw, recv_from_raw, send_batch_raw,
    send_to_raw, try_call,
  },
  cmsg::{CTRL_WORD_CNT, put_u32_cmsg},
  offload::{get_sock_opt_u32, ignore_opt_unsupported, is_gso_err, uso_supported},
  ov::{
    SendWindow, WindowRange, recv_overlapped, send_connected_overlapped, send_connected_raw,
    send_msg_window, send_overlapped, send_window,
  },
};
use crate::{
  iocp::WinDriver,
  net::{
    SockAddrBuf, WinSock, WsaRecvMsgFn, WsaSendMsgFn, normalize_sock_err, set_sock_opt_int,
    sock_name, sock_target, wsa_last_error,
  },
  raw_guard::{IoBufOwner, guard_new, guard_restore},
};

/// Whether `sock` accepts a send-side segment size, probing once per socket.
fn uso_ok(sock: &WinSock, raw: SOCKET) -> bool {
  match sock.cached_uso() {
    Some(ok) => ok,
    None => {
      let ok = uso_supported(raw);
      sock.set_cached_uso(ok);
      ok
    }
  }
}

impl WinDriver {
  /// Message form of the receive path, when the provider implements it.
  ///
  /// Every receive keeps the message form: `configure_dgram_sock` asks the
  /// kernel for the type-of-service byte, which is the only way the ECN bits
  /// and the coalescing segment size reach the caller. A provider without the
  /// extension falls back to the plain form, which reports neither.
  fn recv_msg_fn(&self, sock: &WinSock, raw: SOCKET) -> Option<WsaRecvMsgFn> {
    self
      .inner()
      .borrow_mut()
      .wsa_ext
      .wsa_recv_msg(raw, sock.domain())
      .ok()
  }

  /// Send-side segmentation-offload entry point, when the socket has one.
  fn send_msg_fn(&self, sock: &WinSock, raw: SOCKET) -> Option<WsaSendMsgFn> {
    if !uso_ok(sock, raw) {
      return None;
    }
    self
      .inner()
      .borrow_mut()
      .wsa_ext
      .wsa_send_msg(raw, sock.domain())
      .ok()
  }

  /// Sends `seg_li` as separate datagrams after segmentation offload failed.
  ///
  /// The kernel's accepted datagram count is converted back to the payload byte
  /// count the caller of [`UdpDriver::try_send_gso`] expects.
  fn gso_batch_fallback(
    &self,
    sock: &WinSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    match self.try_send_batch(sock, seg_li, &[addr]) {
      Some(Ok(cnt)) => Some(Ok(batch_byte_cnt(seg_li, cnt))),
      other => other,
    }
  }
}

impl UdpDriver for WinDriver {
  fn udp_bind(&self, sock: &WinSock, addr: SocketAddr) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `raw` is a live socket descriptor this loop owns.
    let res = unsafe { bind(raw, sa.as_ptr(), sa.len()) };
    if res != 0 {
      return Err(normalize_sock_err(wsa_last_error()));
    }
    sock.mark_bound();
    Ok(())
  }

  fn udp_connect(&self, sock: &WinSock, addr: SocketAddr) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `raw` is a live socket descriptor this loop owns.
    let res = unsafe { connect(raw, sa.as_ptr(), sa.len()) };
    if res != 0 {
      return Err(normalize_sock_err(wsa_last_error()));
    }
    sock.mark_bound();
    Ok(())
  }

  fn udp_local_addr(&self, sock: &WinSock) -> IoResult<SocketAddr> {
    let raw = sock_target(self, sock)?;
    sock_name(raw, getsockname)
  }

  fn set_gro(&self, sock: &WinSock, enabled: bool) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let val = if enabled { i32::from(u16::MAX) } else { 0 };
    ignore_opt_unsupported(set_sock_opt_int(
      raw,
      IPPROTO_UDP,
      UDP_RECV_MAX_COALESCED_SIZE,
      val,
    ))
  }

  fn gso_max_seg(&self, sock: &WinSock) -> u16 {
    let Ok(raw) = sock_target(self, sock) else {
      return 1;
    };
    // Reading the option back succeeds exactly when the provider implements
    // send-side segmentation offload.
    if !uso_ok(sock, raw) {
      return 1;
    }
    // The contract reports the payload bytes of one segment, not a segment
    // count, so a socket advertises its whole per-packet payload budget.
    match sock.domain() {
      Domain::V4 => GSO_MAX_PAYLOAD_V4,
      Domain::V6 => GSO_MAX_PAYLOAD_V6,
    }
  }

  fn set_tos_ecn(&self, sock: &WinSock, tos: u8) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    match sock.domain() {
      Domain::V4 => {
        ignore_opt_unsupported(set_sock_opt_int(raw, IPPROTO_IP, IP_TOS, i32::from(tos)))
      }
      Domain::V6 => {
        ignore_opt_unsupported(set_sock_opt_int(
          raw,
          IPPROTO_IPV6,
          IPV6_TCLASS,
          i32::from(tos),
        ))?;
        // A dual-stack socket routes v4-mapped peers through the IPv4 option
        // too; a v6-only socket rejects it, which is why this is best effort.
        let _ = ignore_opt_unsupported(set_sock_opt_int(raw, IPPROTO_IP, IP_TOS, i32::from(tos)));
        Ok(())
      }
    }
  }

  fn set_ttl(&self, sock: &WinSock, ttl: u32) -> IoResult<()> {
    if !(1..=255).contains(&ttl) {
      return Err(IoError::invalid_input(TXT_OPT_RANGE));
    }
    let raw = sock_target(self, sock)?;
    let val = ttl as i32;
    match sock.domain() {
      Domain::V4 => set_sock_opt_int(raw, IPPROTO_IP, IP_TTL, val),
      Domain::V6 => set_sock_opt_int(raw, IPPROTO_IPV6, IPV6_UNICAST_HOPS, val),
    }
  }

  fn dont_frag_ok(&self, sock: &WinSock) -> bool {
    let Ok(raw) = sock_target(self, sock) else {
      return false;
    };
    let v4_ok = || get_sock_opt_u32(raw, IPPROTO_IP, IP_DONTFRAGMENT).is_ok_and(|val| val != 0);
    match sock.domain() {
      Domain::V4 => v4_ok(),
      Domain::V6 => {
        let dual_stack = get_sock_opt_u32(raw, IPPROTO_IPV6, IPV6_V6ONLY).is_ok_and(|val| val == 0);
        let v6_ok = get_sock_opt_u32(raw, IPPROTO_IPV6, IPV6_DONTFRAG).is_ok_and(|val| val != 0);
        v6_ok && (!dual_stack || v4_ok())
      }
    }
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      // A zero-length receive would consume a datagram the caller never reads.
      if buf.buf_cap() == 0 {
        return (Err(udp_empty_cap_err()), buf);
      }
      let cap = buf.buf_cap();
      let (raw_buf, ptr, _cap) = buf.into_raw_mut();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      if let Some(res) = recv_from_raw(raw, ptr, cap) {
        let mut buf = guard_restore::<IoBufOwner<B>>(guard);
        return match res {
          Ok((len, addr)) => {
            // SAFETY: `recv_from_raw` wrote `len <= cap` bytes into `buf`.
            unsafe { buf.set_len(len) };
            (Ok((len, addr)), buf)
          }
          Err(err) => (Err(err), buf),
        };
      }
      // The address-only form discards the metadata, so it never pays for the
      // control buffer of the message call.
      let (res, owner) = recv_overlapped(self, sock, raw, (ptr, cap), None, guard).await;
      let mut buf = guard_restore::<IoBufOwner<B>>(owner);
      match res {
        // A zero-length result is a valid empty datagram, so the address is
        // still decoded instead of being treated as end of stream.
        Ok((len, meta)) => {
          // SAFETY: the kernel initialized exactly `len` bytes of the offered
          // capacity, and `len` cannot exceed it.
          unsafe { buf.set_len(len) };
          (Ok((len, meta.addr)), buf)
        }
        Err(err) => (Err(err), buf),
      }
    }
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      // A zero-length receive would consume a datagram the caller never reads.
      if buf.buf_cap() == 0 {
        return (Err(udp_empty_cap_err()), buf);
      }
      let cap = buf.buf_cap();
      let (raw_buf, ptr, _cap) = buf.into_raw_mut();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let fun = self.recv_msg_fn(sock, raw);
      let (res, owner) = recv_overlapped(self, sock, raw, (ptr, cap), fun, guard).await;
      let mut buf = guard_restore::<IoBufOwner<B>>(owner);
      match res {
        Ok((len, meta)) => {
          // SAFETY: the kernel initialized exactly `len` bytes of the offered
          // capacity, and `len` cannot exceed it.
          unsafe { buf.set_len(len) };
          (Ok(meta), buf)
        }
        Err(err) => (Err(err), buf),
      }
    }
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(u32::MAX as usize) as u32;
      let (raw_buf, ptr, _len) = buf.into_raw();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let sa = SockAddrBuf::from_addr(addr);
      if let Some(res) = send_to_raw(raw, ptr, len as usize, &sa) {
        return (res, guard_restore::<IoBufOwner<B>>(guard));
      }
      // A zero-length buffer still sends one empty datagram, which UDP allows,
      // so an empty payload is never skipped here.
      let win = SendWindow {
        addr,
        ptr,
        len,
        seg: None,
      };
      let (res, owner) = send_overlapped(self, sock, raw, win, guard).await;
      (res, guard_restore::<IoBufOwner<B>>(owner))
    }
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(u32::MAX as usize) as u32;
      let (raw_buf, ptr, _len) = buf.into_raw();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let (res, owner) = send_connected_overlapped(self, sock, raw, ptr, len, guard).await;
      (res, guard_restore::<IoBufOwner<B>>(owner))
    }
  }

  fn try_send_connected(&self, sock: &WinSock, buf: &[u8]) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    send_connected_raw(raw, buf.as_ptr(), buf.len())
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a WinSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
      let mut meta_li = [META_ZERO; BATCH_MAX];
      let (raw_token, cnt) = batch.into_raw_mut_batch(&mut slice_li[..want]);
      // SAFETY: `raw_token` is the token of the matching `into_raw_mut_batch` call and is un-restored.
      let guard = unsafe { BatchMutRawGuard::<B>::new(raw_token) };
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        return (Ok(0), unsafe { guard.into_batch() });
      }
      // One empty slot would consume a datagram without delivering it, so the
      // whole batch is refused before the first system call.
      if let Err(err) = check_udp_batch_cap(slice_li[..cnt].iter().map(|slot| slot.len)) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        return (Err(err), unsafe { guard.into_batch() });
      }
      let fun = self.recv_msg_fn(sock, raw);
      // The burst is often already queued, so one non-blocking pass avoids a
      // trip through the completion port entirely.
      if let Some(res) = recv_batch_raw(raw, fun, &slice_li[..cnt], &mut meta_li[..cnt]) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let mut batch = unsafe { guard.into_batch() };
        return match res {
          Ok(n) => {
            // SAFETY: `n` datagrams were written into the first `n` slots, and
            // their reported lengths cannot exceed the capacities offered.
            unsafe { batch.set_batch_len(&meta_li[..n]) };
            (Ok(n), batch)
          }
          Err(err) => (Err(err), batch),
        };
      }
      let (res, owner) = recv_overlapped(
        self,
        sock,
        raw,
        (slice_li[0].ptr, slice_li[0].len),
        fun,
        guard,
      )
      .await;
      match res {
        Ok((_len, meta)) => {
          meta_li[0] = meta;
          let mut total = 1usize;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted. The drain runs before the batch
            // reclaims unique ownership, so no raw slot pointer is written once
            // `from_raw_mut_batch` rebuilt the slots.
            if let Some(Ok(extra)) =
              recv_batch_raw(raw, fun, &slice_li[1..cnt], &mut meta_li[1..cnt])
            {
              total += extra;
            }
          }
          // SAFETY: `owner` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let mut batch = unsafe { owner.into_batch() };
          // SAFETY: the first slot holds the datagram the completion reported
          // and the drain filled `total - 1` more with their own lengths.
          unsafe { batch.set_batch_len(&meta_li[..total]) };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `owner` owns the only token produced by the decomposition.
          let batch = unsafe { owner.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a WinSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
      let mut addr_li = [META_ZERO.addr; BATCH_MAX];
      let (raw_token, cnt) = batch.into_raw_batch(&mut slice_li[..want], &mut addr_li[..want]);
      // SAFETY: `raw_token` is the token of the matching `into_raw_batch` call and is un-restored.
      let guard = unsafe { BatchRawGuard::<B>::new(raw_token) };
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        return (Ok(0), unsafe { guard.into_batch() });
      }
      let uso = self.send_msg_fn(sock, raw);
      if let Some(res) = send_batch_raw(sock, raw, uso, &slice_li[..cnt], &addr_li[..cnt]) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (res, batch);
      }
      let win = SendWindow {
        addr: addr_li[0],
        ptr: slice_li[0].ptr,
        len: slice_li[0].len.min(u32::MAX as usize) as u32,
        seg: None,
      };
      let (res, owner) = send_overlapped(self, sock, raw, win, guard).await;
      match res {
        Ok(_) => {
          let mut total = 1usize;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted as accepted. The drain runs before the
            // batch reclaims unique ownership, so no raw packet pointer is read
            // once `from_raw_batch` rebuilt the payloads.
            let uso_drain = if sock.cached_uso() == Some(false) {
              None
            } else {
              uso
            };
            if let Some(Ok(extra)) =
              send_batch_raw(sock, raw, uso_drain, &slice_li[1..cnt], &addr_li[1..cnt])
            {
              total += extra;
            }
          }
          // SAFETY: `owner` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let batch = unsafe { owner.into_batch() };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `owner` owns the only token produced by the decomposition.
          let batch = unsafe { owner.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      if seg_size == 0 {
        return (Err(IoError::invalid_input(TXT_SEG_ZERO)), buf);
      }
      let total_len = buf.buf_len();
      let seg = usize::from(seg_size);
      if total_len <= seg {
        // A single segment travels as one plain datagram, offload or not.
        return send_window(
          self,
          sock,
          raw,
          buf,
          WindowRange {
            addr,
            off: 0,
            len: total_len,
            seg: None,
          },
        )
        .await;
      }
      let fun = self.send_msg_fn(sock, raw);
      let mut gso_on = fun.is_some();
      let max_payload = max_gso_payload(addr);
      let mut cur = buf;
      let mut off = 0usize;
      let mut total = 0usize;
      while off < total_len {
        let window = if gso_on {
          // One coalesced packet cannot exceed the IP/UDP payload budget.
          gso_window(seg, max_payload, GSO_MAX_SEG_CNT)
        } else {
          seg
        };
        let chunk = (total_len - off).min(window);
        let coalesced = if gso_on && chunk > seg { fun } else { None };
        let range = WindowRange {
          addr,
          off,
          len: chunk,
          seg: coalesced.map(|_| seg_size),
        };
        let (res, back) = match coalesced {
          Some(fun) => send_msg_window(self, sock, raw, fun, cur, range).await,
          None => send_window(self, sock, raw, cur, range).await,
        };
        cur = back;
        match res {
          Ok(n) => {
            total += n;
            off += chunk;
          }
          // The provider rejected the offload, so the rest of the buffer is
          // retried as one datagram per segment on the same window.
          Err(err) if gso_on && is_gso_err(&err) => gso_on = false,
          Err(err) => return (Err(err), cur),
        }
      }
      (Ok(total), cur)
    }
  }

  fn try_recv_from(&self, sock: &WinSock, buf: &mut [u8]) -> Option<IoResult<(usize, SocketAddr)>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    // A zero-length receive would consume a datagram the caller never reads.
    if let Err(err) = check_udp_cap(buf.len()) {
      return Some(Err(err));
    }
    recv_from_raw(raw, buf.as_mut_ptr(), buf.len())
  }

  fn try_send_to(&self, sock: &WinSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let sa = SockAddrBuf::from_addr(addr);
    send_to_raw(raw, buf.as_ptr(), buf.len(), &sa)
  }

  fn try_recv_batch(
    &self,
    sock: &WinSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let cnt = buf_li.len().min(meta_li.len()).min(BATCH_MAX);
    if cnt == 0 {
      return Some(Ok(0));
    }
    // One empty slot would consume a datagram without delivering it, so the
    // whole batch is refused before the first system call.
    if let Err(err) = check_udp_batch_cap(buf_li.iter().take(cnt).map(|buf| buf.len())) {
      return Some(Err(err));
    }
    let fun = self.recv_msg_fn(sock, raw);
    let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
    for (slot, buf) in slice_li.iter_mut().zip(buf_li.iter_mut()).take(cnt) {
      *slot = IoSliceMutRaw {
        ptr: buf.as_mut_ptr(),
        len: buf.len(),
      };
    }
    recv_batch_raw(raw, fun, &slice_li[..cnt], &mut meta_li[..cnt])
  }

  fn try_send_batch(
    &self,
    sock: &WinSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let broadcast = addr_li.len() == 1;
    let cnt = if broadcast {
      pkt_li.len()
    } else {
      pkt_li.len().min(addr_li.len())
    }
    .min(BATCH_MAX);
    if cnt == 0 {
      return Some(Ok(0));
    }
    let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
    for (slot, pkt) in slice_li.iter_mut().zip(pkt_li).take(cnt) {
      *slot = IoSliceRaw {
        ptr: pkt.as_ptr(),
        len: pkt.len(),
      };
    }
    send_batch_raw(
      sock,
      raw,
      self.send_msg_fn(sock, raw),
      &slice_li[..cnt],
      addr_li,
    )
  }

  fn try_send_gso(
    &self,
    sock: &WinSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    if seg_li.is_empty() {
      return Some(Ok(0));
    }
    if seg_size == 0 {
      return Some(Err(IoError::invalid_input(TXT_SEG_ZERO)));
    }
    let max_cnt = seg_li.len().min(BATCH_MAX);
    let fun = self.send_msg_fn(sock, raw);
    let Some(fun) = fun else {
      return self.gso_batch_fallback(sock, &seg_li[..max_cnt], addr);
    };
    // One `WSASendMsg` may not exceed the IP/UDP payload budget, so only the
    // longest fitting prefix of the batch is coalesced; a single oversized
    // segment still travels alone through the plain datagram path.
    let max_payload = max_gso_payload(addr);
    let cnt = gso_fit_cnt(&seg_li[..max_cnt], max_payload);
    if cnt == 1 {
      return self.try_send_to(sock, seg_li[0], addr);
    }
    let mut iov_li = [WSABUF::default(); BATCH_MAX];
    for (iov, seg) in iov_li.iter_mut().zip(seg_li).take(cnt) {
      iov.len = seg.len().min(u32::MAX as usize) as u32;
      iov.buf = seg.as_ptr().cast_mut();
    }
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let ctrl_len = put_u32_cmsg(
      &mut ctrl,
      IPPROTO_UDP,
      UDP_SEND_MSG_SIZE,
      u32::from(seg_size),
    );
    let sa = SockAddrBuf::from_addr(addr);
    let msg = WSAMSG {
      name: sa.as_ptr().cast_mut(),
      namelen: sa.len(),
      lpBuffers: iov_li.as_mut_ptr(),
      dwBufferCount: cnt as u32,
      Control: WSABUF {
        len: ctrl_len as u32,
        buf: ctrl.as_mut_ptr().cast(),
      },
      dwFlags: 0,
    };
    let outcome = try_call(|| {
      let mut sent = 0u32;
      // SAFETY: the header names `cnt` live segments, one live control buffer
      // and one live address for the duration of this call, and a null
      // overlapped pointer asks for the synchronous form.
      let res = unsafe { fun(raw, &raw const msg, 0, &raw mut sent, ptr::null_mut(), None) };
      if res == 0 {
        Ok(sent as usize)
      } else {
        Err(wsa_last_error())
      }
    });
    match outcome {
      Some(Err(err)) if is_gso_err(&err) => {
        sock.set_cached_uso(false);
        self.gso_batch_fallback(sock, &seg_li[..max_cnt], addr)
      }
      other => other,
    }
  }
}
