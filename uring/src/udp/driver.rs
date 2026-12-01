//! from the managed pool's provided buffer ring, and every completion is parsed
//! into a pooled payload with its source address and ancillary metadata. A
//! kernel that rejects the form retires it for the whole loop, and every managed
//! receive then runs the single-shot `recvmsg` entry instead. That managed
//! shape lives in a focused submodule beside this file.

use std::{
  future::Future,
  io,
  mem::{MaybeUninit, zeroed},
  net::SocketAddr,
  os::fd::AsRawFd,
};

use hio_posix::{
  err::{retry_eintr_size, would_block},
  net::{SockAddrBuf, is_dont_frag, set_sock_opt_int, set_sock_ttl, sock_name},
  net_ext::{
    BATCH_MAX, CTRL_WORD_CNT, GSO_PROBE_SEG, UDP_GRO, UDP_SEGMENT, batch_recv_cnt, batch_send_cnt,
    is_gso_err, put_seg_cmsg, same_sock_addr, sock_peer,
  },
};
use hio_slab::{BatchMutRawGuard, BatchRawGuard};
use hio_trait::{
  BufResult, Domain, ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw,
  NetDriver, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta, check_udp_batch_cap, check_udp_cap,
  net_ext::{
    GSO_MAX_PAYLOAD_V4, GSO_MAX_PAYLOAD_V6, batch_byte_cnt, gso_fit_cnt, gso_window,
    max_gso_payload,
  },
  text::TXT_SEG_ZERO,
  udp_empty_cap_err,
};
use libc::c_int;

use super::{
  batch::{RecvBatchFirstOp, SendBatchFirstOp, recv_batch_raw, send_batch_raw},
  guard::{BatchRecvTable, BatchSendTable},
  op::{RecvMsgMetaOp, RecvMsgOp, SendMsgOp},
  *,
};
use crate::{
  cancel::{MAX_RW_LEN, OpFuture},
  net::{GSO_OFF, GSO_OK, SendOp, UringBufPool, UringManagedBuf, UringSock},
  uring::UringDriver,
};

impl UringDriver {
  /// Sends `seg_li` as separate datagrams after segmentation offload failed.
  ///
  /// The kernel's accepted packet count is converted back to the payload byte
  /// count the caller of [`UdpDriver::try_send_gso`] expects.
  fn gso_fallback(
    &self,
    sock: &UringSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    match self.try_send_batch(sock, seg_li, &[addr]) {
      Some(Ok(cnt)) => Some(Ok(batch_byte_cnt(seg_li, cnt))),
      Some(Err(err)) => Some(Err(err)),
      None => None,
    }
  }
}

impl UdpDriver for UringDriver {
  fn udp_bind(&self, sock: &UringSock, addr: SocketAddr) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `fd` is a live socket descriptor this loop owns.
    let res = unsafe { libc::bind(fd, sa.as_ptr(), sa.addr_len()) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }

  fn udp_connect(&self, sock: &UringSock, addr: SocketAddr) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `fd` is a live socket descriptor this loop owns.
    let res = unsafe { libc::connect(fd, sa.as_ptr(), sa.addr_len()) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }

  fn udp_local_addr(&self, sock: &UringSock) -> IoResult<SocketAddr> {
    let (fd, _) = self.sock_target(sock)?;
    sock_name(fd, libc::getsockname)
  }

  fn set_gro(&self, sock: &UringSock, enabled: bool) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    match set_sock_opt_int(fd, libc::SOL_UDP, UDP_GRO, c_int::from(enabled)) {
      // A kernel without coalescing keeps its current behaviour, which is what
      // the contract promises to a caller that always asks.
      Err(err)
        if matches!(
          err.raw_os_error(),
          Some(libc::ENOPROTOOPT | libc::EOPNOTSUPP)
        ) =>
      {
        Ok(())
      }
      other => other,
    }
  }

  fn gso_max_seg(&self, sock: &UringSock) -> u16 {
    let Ok((fd, _)) = self.sock_target(sock) else {
      return 1;
    };
    match sock.gso_state() {
      GSO_OFF => return 1,
      GSO_OK => {}
      _ => {
        // Toggling the option is the probe: the socket layer accepts it exactly
        // when it implements segmentation offload.
        if set_sock_opt_int(fd, libc::SOL_UDP, UDP_SEGMENT, GSO_PROBE_SEG).is_err()
          || set_sock_opt_int(fd, libc::SOL_UDP, UDP_SEGMENT, 0).is_err()
        {
          sock.disable_gso();
          return 1;
        }
        sock.enable_gso();
      }
    }
    // The contract reports the payload bytes of one segment, not a segment
    // count, so an IPv4 socket advertises its whole per-packet payload budget.
    match sock.domain() {
      Domain::V4 => GSO_MAX_PAYLOAD_V4,
      Domain::V6 => GSO_MAX_PAYLOAD_V6,
    }
  }

  fn set_tos_ecn(&self, sock: &UringSock, tos: u8) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    match sock.domain() {
      Domain::V4 => set_sock_opt_int(fd, libc::IPPROTO_IP, libc::IP_TOS, c_int::from(tos)),
      Domain::V6 => {
        set_sock_opt_int(fd, libc::IPPROTO_IPV6, libc::IPV6_TCLASS, c_int::from(tos))?;
        // A dual-stack socket routes v4-mapped peers through the IPv4 option
        // too; a v6-only socket rejects it, which is why this is best effort.
        let _ = set_sock_opt_int(fd, libc::IPPROTO_IP, libc::IP_TOS, c_int::from(tos));
        Ok(())
      }
    }
  }

  fn set_ttl(&self, sock: &UringSock, ttl: u32) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    set_sock_ttl(fd, sock.domain(), ttl)
  }

  fn dont_frag_ok(&self, sock: &UringSock) -> bool {
    self
      .sock_target(sock)
      .is_ok_and(|(fd, _)| is_dont_frag(fd, sock.domain()))
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      // A zero-length receive would consume a datagram the caller never reads.
      if buf.buf_cap() == 0 {
        return (Err(udp_empty_cap_err()), buf);
      }
      OpFuture::new(
        &self.inner,
        RecvMsgOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
        },
      )
      .await
    }
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      // A zero-length receive would consume a datagram the caller never reads.
      if buf.buf_cap() == 0 {
        return (Err(udp_empty_cap_err()), buf);
      }
      OpFuture::new(
        &self.inner,
        RecvMsgMetaOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
        },
      )
      .await
    }
  }

  async fn udp_recv_managed_from<'a>(
    &'a self,
    sock: &'a UringSock,
    pool: &'a UringBufPool,
  ) -> IoResult<(UdpPktMeta, UringManagedBuf)> {
    // The multishot entry needs the provided buffer ring that the managed pool
    // owns; a pool without one, or a kernel that rejected it, keeps the
    // single-shot managed receive.
    #[cfg(feature = "tcp")]
    {
      if let Some(res) = udp_recvmsg_managed(self, sock, pool).await {
        return res;
      }
    }
    let buf = self.buf_acquire(pool)?;
    let (res, buf) = self.udp_recv_meta_from(sock, buf).await;
    res.map(|meta| (meta, buf))
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(MAX_RW_LEN);
      OpFuture::new(
        &self.inner,
        SendMsgOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
          addr: Some(addr),
          off: 0,
          len,
          seg: None,
        },
      )
      .await
    }
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      // Use direct `IORING_OP_SEND` so connected datagrams skip `MsgSlotGuard` TLS borrow and `msghdr` setup.
      OpFuture::new(
        &self.inner,
        SendOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
        },
      )
      .await
    }
  }

  fn try_send_connected(&self, sock: &UringSock, buf: &[u8]) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    match retry_eintr_size(|| {
      // SAFETY: `buf` owns its readable range and the socket is already fixed
      // to a peer, so no address buffer is needed.
      unsafe {
        libc::send(
          fd,
          buf.as_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
        )
      }
    }) {
      Ok(n) => Some(Ok(n)),
      Err(err) if would_block(&err) => None,
      Err(err) => Some(Err(err)),
    }
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a UringSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      // The table comes from the core's pool, so a steady-state batch pays no
      // allocation; the guard returns them once the call is done.
      let mut table = BatchRecvTable::new(want);
      let (raw, cnt) = batch.into_raw_mut_batch(&mut table.slice_li);
      // SAFETY: `raw` is the token of the matching `into_raw_mut_batch` call and is un-restored.
      let guard = unsafe { BatchMutRawGuard::new(raw) };
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (Ok(0), batch);
      }
      // One empty slot would consume a datagram without delivering it, so the
      // whole batch is refused before the first system call.
      if let Err(err) = check_udp_batch_cap(table.slice_li[..cnt].iter().map(|slot| slot.len)) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (Err(err), batch);
      }
      // The burst is often already queued, so one non-blocking call avoids a
      // trip through the ring entirely.
      match recv_batch_raw(
        fd.as_raw_fd(),
        &mut table.slice_li[..cnt],
        &mut table.meta_li[..cnt],
      ) {
        Some(Ok(n)) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let mut batch = unsafe { guard.into_batch() };
          // SAFETY: `n` datagrams were written into the first `n` slots, and
          // their reported lengths cannot exceed the capacities offered.
          unsafe { batch.set_batch_len(&table.meta_li[..n]) };
          return (Ok(n), batch);
        }
        Some(Err(err)) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          return (Err(err), batch);
        }
        None => {}
      }
      let first = RecvBatchFirstOp {
        fd: fd.clone(),
        fixed_idx,
        guard,
        ptr: table.slice_li[0].ptr,
        len: table.slice_li[0].len,
      };
      let (res, guard) = OpFuture::new(&self.inner, first).await;
      match res {
        Ok((_, meta)) => {
          table.meta_li[0] = meta;
          let mut total = 1;
          if cnt > 1 {
            // The burst is drained opportunistically; a would-block here only
            // ends the drain and leaves the first datagram counted. The drain
            // runs before the batch reclaims unique ownership, so no raw slot
            // pointer is written once `from_raw_mut_batch` rebuilt the slots.
            if let Some(Ok(extra)) = recv_batch_raw(
              fd.as_raw_fd(),
              &mut table.slice_li[1..cnt],
              &mut table.meta_li[1..cnt],
            ) {
              total += extra;
            }
          }
          // SAFETY: `guard` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let mut batch = unsafe { guard.into_batch() };
          // SAFETY: the first slot holds the datagram the completion reported
          // and the drain filled `total - 1` more with their own lengths.
          unsafe { batch.set_batch_len(&table.meta_li[..total]) };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a UringSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      // The table comes from the core's pool, so a steady-state batch pays no
      // allocation; the guard returns them once the call is done.
      let mut table = BatchSendTable::new(want);
      let (raw, cnt) = batch.into_raw_batch(&mut table.slice_li, &mut table.addr_li);
      // SAFETY: `raw` is the token of the matching `into_raw_batch` call and is un-restored.
      let guard = unsafe { BatchRawGuard::new(raw) };
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (Ok(0), batch);
      }
      if let Some(res) = send_batch_raw(
        fd.as_raw_fd(),
        &table.slice_li[..cnt],
        &table.addr_li[..cnt],
      ) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (res, batch);
      }
      let first = SendBatchFirstOp {
        fd: fd.clone(),
        fixed_idx,
        guard,
        pkt: table.slice_li[0],
        addr: table.addr_li[0],
      };
      let (res, guard) = OpFuture::new(&self.inner, first).await;
      match res {
        Ok(_) => {
          let mut total = 1;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted as accepted. The drain runs before the
            // batch reclaims unique ownership, so no raw packet pointer is read
            // once `from_raw_batch` rebuilt the payloads.
            if let Some(Ok(extra)) = send_batch_raw(
              fd.as_raw_fd(),
              &table.slice_li[1..cnt],
              &table.addr_li[1..cnt],
            ) {
              total += extra;
            }
          }
          // SAFETY: `guard` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let batch = unsafe { guard.into_batch() };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      if seg_size == 0 {
        return (Err(IoError::invalid_input(TXT_SEG_ZERO)), buf);
      }
      let total_len = buf.buf_len();
      let seg = usize::from(seg_size);
      if total_len <= seg {
        // A single segment travels as one plain datagram, offload or not.
        let len = total_len.min(MAX_RW_LEN);
        return OpFuture::new(
          &self.inner,
          SendMsgOp {
            fd_slot,
            raw_fd,
            fixed_idx,
            buf,
            addr: Some(addr),
            off: 0,
            len,
            seg: None,
          },
        )
        .await;
      }
      let max_payload = max_gso_payload(addr);
      let mut cur = buf;
      let mut off = 0usize;
      let mut total = 0usize;
      while off < total_len {
        let gso_on = !sock.gso_disabled();
        let window = if gso_on {
          // One coalesced packet cannot exceed the IP/UDP payload budget.
          gso_window(seg, max_payload, GSO_MAX_SEG_CNT)
        } else {
          seg
        };
        let chunk = (total_len - off).min(window).min(MAX_RW_LEN);
        let seg_opt = (gso_on && chunk > seg).then_some(seg_size);
        let op = SendMsgOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf: cur,
          addr: Some(addr),
          off,
          len: chunk,
          seg: seg_opt,
        };
        let (res, back) = OpFuture::new(&self.inner, op).await;
        cur = back;
        match res {
          Ok(n) => {
            total += n;
            off += chunk;
          }
          // The kernel rejected the offload, so the rest of the buffer is
          // retried as one datagram per segment on the same window.
          Err(err) if seg_opt.is_some() && is_gso_err(&err) => sock.disable_gso(),
          Err(err) => return (Err(err), cur),
        }
      }
      (Ok(total), cur)
    }
  }

  fn try_recv_from(
    &self,
    sock: &UringSock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    // A zero-length receive would consume a datagram the caller never reads.
    if let Err(err) = check_udp_cap(buf.len()) {
      return Some(Err(err));
    }
    let mut sa = SockAddrBuf::empty();
    match retry_eintr_size(|| {
      // SAFETY: `buf` owns its writable range and `sa` owns one address buffer
      // that reports its capacity, so the kernel writes at most that much.
      unsafe {
        libc::recvfrom(
          fd,
          buf.as_mut_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT,
          sa.as_mut_ptr(),
          sa.len_mut(),
        )
      }
    }) {
      Ok(n) => Some(sa.to_addr().map(|addr| (n, addr))),
      Err(err) if would_block(&err) => None,
      Err(err) => Some(Err(err)),
    }
  }

  fn try_send_to(&self, sock: &UringSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    let sa = SockAddrBuf::from_addr(addr);
    match retry_eintr_size(|| {
      // SAFETY: `buf` owns its readable range and `sa` owns the destination
      // bytes with their exact length.
      unsafe {
        libc::sendto(
          fd,
          buf.as_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
          sa.as_ptr(),
          sa.addr_len(),
        )
      }
    }) {
      Ok(n) => Some(Ok(n)),
      Err(err) if would_block(&err) => None,
      Err(err) => Some(Err(err)),
    }
  }

  fn try_recv_batch(
    &self,
    sock: &UringSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    let cnt = batch_recv_cnt(buf_li.len(), meta_li.len());
    if cnt == 0 {
      return Some(Ok(0));
    }
    // One empty slot would consume a datagram without delivering it, so the
    // whole batch is refused before the first system call.
    if let Err(err) = check_udp_batch_cap(buf_li.iter().take(cnt).map(|buf| buf.len())) {
      return Some(Err(err));
    }
    // Only the used prefix of the stack table is initialized.
    let mut slice_buf = [const { MaybeUninit::<IoSliceMutRaw>::uninit() }; BATCH_MAX];
    for (slot, buf) in slice_buf[..cnt].iter_mut().zip(buf_li.iter_mut()) {
      slot.write(IoSliceMutRaw {
        ptr: buf.as_mut_ptr(),
        len: buf.len(),
      });
    }
    // SAFETY: the first `cnt` slots were just initialized.
    let slice_li = unsafe { init_prefix(&mut slice_buf, cnt) };
    recv_batch_raw(fd.as_raw_fd(), slice_li, &mut meta_li[..cnt])
  }

  fn try_send_batch(
    &self,
    sock: &UringSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    // Packets without any destination would silently disappear, so the queue
    // shape is rejected instead of reporting a bogus zero-send.
    let cnt = match batch_send_cnt(pkt_li.len(), addr_li.len()) {
      Ok(cnt) => cnt,
      Err(err) => return Some(Err(err)),
    };
    // Only the used prefix of the stack table is initialized.
    let mut slice_buf = [const { MaybeUninit::<IoSliceRaw>::uninit() }; BATCH_MAX];
    for (slot, pkt) in slice_buf[..cnt].iter_mut().zip(pkt_li) {
      slot.write(IoSliceRaw {
        ptr: pkt.as_ptr(),
        len: pkt.len(),
      });
    }
    // SAFETY: the first `cnt` slots were just initialized.
    let slice_li = unsafe { init_prefix(&mut slice_buf, cnt) };
    send_batch_raw(fd, slice_li, addr_li)
  }

  fn try_send_gso(
    &self,
    sock: &UringSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    if seg_li.is_empty() {
      return Some(Ok(0));
    }
    if seg_size == 0 {
      return Some(Err(IoError::invalid_input(TXT_SEG_ZERO)));
    }
    // A table wider than one syscall cannot be split transparently: the caller
    // would never learn that the tail stayed behind, so the shape is rejected.
    if let Err(err) = check_gso_cap(seg_li.len()) {
      return Some(Err(err));
    }
    let max_cnt = seg_li.len();
    if sock.gso_disabled() {
      return self.gso_fallback(sock, &seg_li[..max_cnt], addr);
    }
    // One `sendmsg` may not exceed the IP/UDP payload budget, so only the
    // longest fitting prefix of the batch is coalesced; a single oversized
    // segment still travels alone through the plain datagram path.
    let max_payload = max_gso_payload(addr);
    let cnt = gso_fit_cnt(&seg_li[..max_cnt], max_payload);
    if cnt == 1 {
      return self.try_send_to(sock, seg_li[0], addr);
    }
    match sock_peer(fd) {
      Ok(Some(peer)) if !same_sock_addr(peer, addr) => {
        return Some(Err(IoError::from(io::Error::from_raw_os_error(
          libc::EISCONN,
        ))));
      }
      Ok(_) => {}
      Err(err) => return Some(Err(err)),
    }
    let sa = SockAddrBuf::from_addr(addr);
    let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
    for (slot, seg) in iov_li.iter_mut().zip(seg_li).take(cnt) {
      slot.write(libc::iovec {
        iov_base: seg.as_ptr().cast_mut().cast(),
        iov_len: seg.len(),
      });
    }
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let control = put_seg_cmsg(&mut ctrl, seg_size);
    // SAFETY: `msghdr` is a plain C structure that is valid when zeroed; every
    // field the kernel reads is assigned below.
    let mut msg: libc::msghdr = unsafe { zeroed() };
    msg.msg_name = sa.as_ptr().cast_mut().cast();
    msg.msg_namelen = sa.addr_len();
    msg.msg_iov = iov_li.as_mut_ptr().cast();
    msg.msg_iovlen = cnt as _;
    msg.msg_control = ctrl.as_mut_ptr().cast();
    msg.msg_controllen = control as _;
    loop {
      // SAFETY: the header names `cnt` live segments and one live control
      // buffer for the duration of this call.
      let n = unsafe { libc::sendmsg(fd, &raw const msg, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL) };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => return None,
        _ => {}
      }
      if is_gso_err(&err) {
        sock.disable_gso();
        return self.gso_fallback(sock, &seg_li[..max_cnt], addr);
      }
      return Some(Err(err));
    }
  }
}
