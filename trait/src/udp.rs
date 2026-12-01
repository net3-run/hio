//! Datagram contract: asynchronous transfers, batched system calls and tuning.
//!
//! A datagram stack has two very different paths. The asynchronous path parks a
//! task until the kernel makes progress, which is simple and always available.
//! The non-blocking path tries one system call and returns at once, which lets a
//! reactor drain a burst without paying a wake-up per datagram.
//!
//! Both paths appear here over the same handles. The tuning methods
//! ([`UdpDriver::set_gro`], [`UdpDriver::gso_max_seg`],
//! [`UdpDriver::set_tos_ecn`]) describe capabilities a backend may accept and
//! then ignore, so a caller can always ask and never has to probe a platform.

use core::{future::Future, net::SocketAddr};

use crate::{
  BufResult, ErrorKind, IoBuf, IoBufMut, IoError, IoResult, NetDriver, UdpBatch, UdpBatchMut,
  UdpPktMeta, text::TXT_UDP_EMPTY_CAP,
};

/// Builds the failure reported when a datagram receive offers no writable space.
///
/// A zero-length `recvfrom`/`recvmsg` is not a no-op: the kernel consumes one
/// datagram and reports a zero length, so the caller would believe the packet
/// was read while it was silently discarded. Every backend refuses the request
/// before the system call, which keeps the queued datagram available to the
/// next receive.
///
/// The text is the one [`crate::text::TXT_UDP_EMPTY_CAP`] describes;
/// [`IoError`] itself carries only the kind and the OS code.
#[inline]
pub const fn udp_empty_cap_err() -> IoError {
  IoError::invalid_input(TXT_UDP_EMPTY_CAP)
}

/// Rejects one datagram receive slot that offers no writable capacity.
#[inline]
pub fn check_udp_cap(cap: usize) -> IoResult<()> {
  if cap == 0 {
    Err(udp_empty_cap_err())
  } else {
    Ok(())
  }
}

/// Rejects a batch when any offered slot has no writable capacity.
///
/// `cap_li` yields one capacity per used slot, so the scan stops at the first
/// empty one and costs one comparison per slot. A caller that owns a batch
/// table can pass `slice_li[..cnt].iter().map(|slot| slot.len)`; a caller that
/// only has writable slices passes `buf_li[..cnt].iter().map(|buf| buf.len())`.
///
/// The check runs before the first system call, so a rejected batch leaves
/// every queued datagram untouched and consumes none of them.
#[inline]
pub fn check_udp_batch_cap<C: IntoIterator<Item = usize>>(cap_li: C) -> IoResult<()> {
  if cap_li.into_iter().any(|cap| cap == 0) {
    Err(udp_empty_cap_err())
  } else {
    Ok(())
  }
}

/// Datagram operations layered on top of [`NetDriver`].
///
/// The asynchronous methods carry no `Send` bound for the same reason as in
/// [`crate::TcpDriver`]: a single-core driver keeps its completion state on its
/// own thread.
pub trait UdpDriver: NetDriver {
  /// Binds `sock` to `addr`.
  fn udp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()>;

  /// Fixes the default destination of `sock` to `addr`.
  ///
  /// After this call a backend may use the cheaper connected-datagram system
  /// call for [`UdpDriver::udp_send_to`] and the receive path.
  fn udp_connect(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()>;

  /// Local address of `sock`.
  fn udp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr>;

  /// Enables or disables receive-side datagram coalescing.
  ///
  /// A backend without coalescing returns `Ok(())` and keeps its current
  /// behaviour, so a caller can request the optimisation unconditionally.
  fn set_gro(&self, sock: &Self::Sock, enabled: bool) -> IoResult<()>;

  /// Largest segment size one coalesced send may use.
  ///
  /// One means coalescing is unavailable. The value is the payload size per
  /// segment, not the number of segments in a batch.
  fn gso_max_seg(&self, sock: &Self::Sock) -> u16;

  /// Sets the type-of-service or traffic-class byte carrying ECN bits.
  fn set_tos_ecn(&self, sock: &Self::Sock, tos: u8) -> IoResult<()>;

  /// Sets the IPv4 TTL or IPv6 unicast hop limit for packets sent by `sock`.
  #[inline]
  fn set_ttl(&self, _sock: &Self::Sock, _ttl: u32) -> IoResult<()> {
    Ok(())
  }

  /// Reports whether the kernel has Don't Fragment enabled on `sock`.
  #[must_use]
  #[inline]
  fn dont_frag_ok(&self, _sock: &Self::Sock) -> bool {
    false
  }

  /// Receives one datagram together with its source address.
  ///
  /// A buffer with zero capacity is rejected with [`ErrorKind::InvalidInput`]
  /// instead of being passed to the kernel: a zero-length receive is not a
  /// no-op, and would consume one datagram while reporting a zero length.
  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, Self, B>;

  /// Receives one datagram together with its source address and kernel metadata.
  ///
  /// Backends without ancillary metadata fall back to [`UdpDriver::udp_recv_from`]
  /// and report zero `gso_seg` and `ecn`. A buffer with zero capacity is
  /// rejected with [`ErrorKind::InvalidInput`] on every backend.
  #[inline]
  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, Self, B> {
    async move {
      let (res, buf) = self.udp_recv_from(sock, buf).await;
      (
        res.map(|(len, addr)| UdpPktMeta {
          addr,
          len,
          gso_seg: 0,
          ecn: 0,
          truncated: false,
        }),
        buf,
      )
    }
  }

  /// Receives one datagram into a buffer taken from `pool`, reporting kernel
  /// metadata.
  ///
  /// This is the managed counterpart of [`UdpDriver::udp_recv_meta_from`]: the
  /// block comes from the driver pool and is handed back with its payload, so a
  /// receive path allocates nothing per datagram. The default acquires one block
  /// and runs the single-shot metadata receive, which every backend already
  /// implements; a backend with a batched or multishot receive overrides this to
  /// reach its own fast path.
  ///
  /// The reported [`UdpPktMeta::len`] never exceeds the block capacity, so a
  /// datagram larger than the pool block is truncated exactly like a
  /// caller-owned buffer of that size would be.
  ///
  /// A batched backend may keep a bounded pool of kernel-selected blocks; when
  /// as many datagrams as that bound are pending at once, the ring runs dry and
  /// the kernel drops the datagram that finds no block, exactly like a socket
  /// receive buffer overflow. Such a backend falls back to the single-shot
  /// receive afterwards, so a caller that must not lose datagrams keeps a
  /// receive timeout or stays below the pool depth.
  #[inline]
  fn udp_recv_managed_from<'a>(
    &'a self,
    sock: &'a Self::Sock,
    pool: &'a Self::BufPool,
  ) -> impl Future<Output = IoResult<(UdpPktMeta, Self::ManagedBuf)>> + use<'a, Self>
  where
    Self::ManagedBuf: IoBufMut,
  {
    async move {
      let buf = self.buf_acquire(pool)?;
      let (res, buf) = self.udp_recv_meta_from(sock, buf).await;
      res.map(|meta| (meta, buf))
    }
  }

  /// Sends one datagram to `addr`.
  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Sends one datagram on a socket already fixed to its peer.
  ///
  /// The backend omits the destination, which is both cheaper and the only
  /// form a connected socket accepts on every platform. The default reports
  /// [`ErrorKind::Unsupported`] so a backend that has not opted in keeps
  /// compiling, and a caller can fall back to [`UdpDriver::udp_send_to`].
  #[inline]
  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    _sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B> {
    async move { (Err(IoError::new(ErrorKind::Unsupported)), buf) }
  }

  /// Tries one connected send without waiting.
  ///
  /// The `None` rule is the same as [`UdpDriver::try_recv_from`]: only
  /// `WouldBlock` or `EAGAIN` yields `None`. The default reports
  /// [`ErrorKind::Unsupported`] as a definite failure, never as `None`.
  #[inline]
  fn try_send_connected(&self, _sock: &Self::Sock, _buf: &[u8]) -> Option<IoResult<usize>> {
    Some(Err(IoError::new(ErrorKind::Unsupported)))
  }

  /// Receives a batch of datagrams with one system call.
  ///
  /// On success `Ok(n)` is the number of datagrams received, not a byte count.
  /// The first `n` batch slots hold the payloads and the matching metadata
  /// entries; on the non-blocking path those land in `meta_li[..n]`.
  ///
  /// A used slot with zero capacity is rejected with [`ErrorKind::InvalidInput`]
  /// before any system call, and the batch consumes no datagram, exactly like
  /// the single-shot receive.
  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a Self::Sock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Sends a batch of datagrams with one system call.
  ///
  /// On success `Ok(n)` is the number of datagrams accepted, not a byte count.
  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a Self::Sock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Sends coalesced segments of `seg_size` bytes each with one system call.
  ///
  /// The buffer is split into consecutive `seg_size`-byte segments, and only the
  /// last segment may be shorter. A backend without segmentation sends the whole
  /// buffer as one datagram.
  ///
  /// On success `Ok(n)` is the total number of payload bytes accepted by the
  /// kernel, matching the single-datagram [`UdpDriver::udp_send_to`] count; it is
  /// not the number of segments.
  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Tries one receive without waiting.
  ///
  /// Returns `None` strictly when the kernel reports `WouldBlock` or `EAGAIN`;
  /// every other outcome, including a real error, comes back as `Some`. Keeping
  /// the distinction strict lets a reactor fall through to the asynchronous path
  /// only when the socket is genuinely empty instead of retrying a hard error.
  ///
  /// An empty slice is a definite [`ErrorKind::InvalidInput`], not `None`:
  /// a zero-length receive would consume one datagram without delivering it.
  fn try_recv_from(
    &self,
    sock: &Self::Sock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>>;

  /// Tries one send without waiting.
  ///
  /// The `None` rule is the same as [`UdpDriver::try_recv_from`]: only
  /// `WouldBlock` or `EAGAIN` yields `None`.
  fn try_send_to(&self, sock: &Self::Sock, buf: &[u8], addr: SocketAddr)
  -> Option<IoResult<usize>>;

  /// Tries one batched receive without waiting.
  ///
  /// `buf_li` supplies one writable slice per slot and `meta_li` receives one
  /// metadata entry per datagram actually read. On success `Ok(n)` counts
  /// received datagrams, not bytes: `n` is at most
  /// `min(buf_li.len(), meta_li.len())`, and `meta_li[..n]` holds the metadata of
  /// exactly those datagrams. An empty slot is a definite
  /// [`ErrorKind::InvalidInput`], not `None`, and consumes no datagram. The
  /// `None` rule is the same as [`UdpDriver::try_recv_from`].
  fn try_recv_batch(
    &self,
    sock: &Self::Sock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>>;

  /// Tries one batched send without waiting.
  ///
  /// When `addr_li` holds exactly one address, every packet in `pkt_li` goes to
  /// that address (broadcast mode), which is the common case for a multiplexed
  /// path. Otherwise `addr_li` pairs one to one with `pkt_li` and the call sends
  /// `min(pkt_li.len(), addr_li.len())` datagrams. An empty `addr_li` with
  /// packets queued is rejected with `InvalidInput` instead of silently
  /// reporting a zero-send that would let the caller believe the packets
  /// travelled. On success `Ok(n)` is the number of datagrams accepted, not a
  /// byte count. The `None` rule is the same as [`UdpDriver::try_recv_from`].
  fn try_send_batch(
    &self,
    sock: &Self::Sock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>>;

  /// Tries one coalesced send without waiting.
  ///
  /// `seg_li` holds one segment per element and `seg_size` is the payload size
  /// of every segment except the last. The segment count never exceeds the
  /// per-call batch cap; a wider table is rejected with `InvalidInput` because
  /// the surplus segments would otherwise be dropped without the caller ever
  /// learning that the tail stayed behind. On success `Ok(n)` is the total
  /// number of payload bytes accepted by the kernel, matching
  /// [`UdpDriver::try_send_to`]; it is not the number of segments. The `None`
  /// rule is the same as [`UdpDriver::try_recv_from`].
  fn try_send_gso(
    &self,
    sock: &Self::Sock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>>;
}
