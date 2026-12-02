//! Shared POSIX socket address, option and readiness helpers.
//!
//! Linux and Darwin encode a socket address differently: Linux writes the
//! family word and takes the length from the caller, while Darwin prefixes every
//! address with its own length. [`SockAddrBuf`] hides that difference behind one
//! encoder, and the option helpers apply the same portable integer options.

#[cfg(any(feature = "tcp", feature = "udp"))]
use std::mem::align_of;
use std::{
  io,
  mem::{offset_of, size_of, zeroed},
  net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6},
  os::fd::RawFd,
};

#[cfg(feature = "tcp")]
use hio_buf::SizeClass;
use hio_trait::{
  Domain, IoError, IoResult, SockCfg, SockType,
  text::{TXT_FAMILY, TXT_OPT_RANGE},
};
#[cfg(not(target_os = "linux"))]
use libc::getsockname;
use libc::{
  AF_INET, AF_INET6, FIONBIO, IPPROTO_IP, IPPROTO_IPV6, IPPROTO_TCP, IPV6_V6ONLY, SO_RCVBUF,
  SO_REUSEADDR, SO_REUSEPORT, SO_SNDBUF, TCP_NODELAY, c_int, c_void, getsockopt, in_addr, in6_addr,
  ioctl, sa_family_t, setsockopt, sockaddr, sockaddr_in, sockaddr_in6, sockaddr_storage, socklen_t,
};
#[cfg(any(feature = "tcp", feature = "uds"))]
use libc::{EALREADY, EINPROGRESS, EWOULDBLOCK, SO_ERROR};
#[cfg(target_os = "macos")]
use libc::{IP_DONTFRAG, IPV6_DONTFRAG};
#[cfg(target_os = "linux")]
use libc::{
  IP_MTU_DISCOVER, IP_PMTUDISC_PROBE, IPV6_DONTFRAG, IPV6_MTU_DISCOVER, IPV6_PMTUDISC_PROBE,
};
#[cfg(all(feature = "udp", target_os = "linux"))]
use libc::{IP_PMTUDISC_DO, IPV6_PMTUDISC_DO};
#[cfg(feature = "udp")]
use libc::{IP_RECVTOS, IPV6_RECVTCLASS};
#[cfg(feature = "udp")]
use libc::{IP_TOS, IPV6_TCLASS};

use crate::{
  err::{invalid_input, last_os_err},
  guard::set_cloexec,
  net_ext::MAX_IOV_CNT,
};

/// Message returned when a socket address reports a length below its variant.
const TXT_ADDR_LEN: &str = "socket address length is invalid";

/// `iovec` entries kept on the stack for a scatter/gather call.
///
/// Gated on `net` rather than `tcp`: the datagram paths of the readiness
/// engine reuse the same stack/heap split, so the constant and [`iov_dst`]
/// must exist for every socket feature, not only for streams.
#[cfg(feature = "net")]
pub const INLINE_IOV_CNT: usize = 16;

#[cfg(any(feature = "tcp", feature = "udp"))]
const _: () = assert!(size_of::<sockaddr_storage>() >= size_of::<sockaddr_in>());
#[cfg(any(feature = "tcp", feature = "udp"))]
const _: () = assert!(size_of::<sockaddr_storage>() >= size_of::<sockaddr_in6>());
#[cfg(any(feature = "tcp", feature = "udp"))]
const _: () = assert!(align_of::<sockaddr_storage>() >= align_of::<sockaddr_in>());
#[cfg(any(feature = "tcp", feature = "udp"))]
const _: () = assert!(align_of::<sockaddr_storage>() >= align_of::<sockaddr_in6>());

/// Socket address storage shared by bind, connect and the name lookups.
pub struct SockAddrBuf {
  /// Bytes the kernel reads or fills.
  storage: sockaddr_storage,
  /// Length of the address inside [`SockAddrBuf::storage`].
  len: socklen_t,
}

impl SockAddrBuf {
  /// Empty buffer sized for the kernel to fill one address.
  #[inline]
  pub fn empty() -> Self {
    Self {
      // SAFETY: `sockaddr_storage` is a plain C byte buffer that is valid when
      // zeroed, and the kernel overwrites it before it is read back.
      storage: unsafe { zeroed() },
      len: size_of::<sockaddr_storage>() as socklen_t,
    }
  }

  /// Overwrites the active variant bytes of this buffer for `addr` without
  /// zeroing the unused trailing bytes of [`sockaddr_storage`].
  #[inline]
  pub fn write_addr(&mut self, addr: SocketAddr) {
    let len = match addr {
      SocketAddr::V4(v4) => {
        // SAFETY: an all-zero `sockaddr_in` is a valid value, and every field
        // the kernel reads is assigned below.
        let mut sin: sockaddr_in = unsafe { zeroed() };
        #[cfg(target_os = "macos")]
        {
          sin.sin_len = size_of::<sockaddr_in>() as u8;
        }
        sin.sin_family = AF_INET as sa_family_t;
        sin.sin_port = v4.port().to_be();
        sin.sin_addr = in_addr {
          s_addr: u32::from(*v4.ip()).to_be(),
        };
        // SAFETY: the size and alignment bounds asserted above make `storage` a
        // valid destination for one `sockaddr_in`.
        unsafe { (&raw mut self.storage).cast::<sockaddr_in>().write(sin) };
        size_of::<sockaddr_in>()
      }
      SocketAddr::V6(v6) => {
        // SAFETY: an all-zero `sockaddr_in6` is a valid value, and every field
        // the kernel reads is assigned below.
        let mut sin6: sockaddr_in6 = unsafe { zeroed() };
        #[cfg(target_os = "macos")]
        {
          sin6.sin6_len = size_of::<sockaddr_in6>() as u8;
        }
        sin6.sin6_family = AF_INET6 as sa_family_t;
        sin6.sin6_port = v6.port().to_be();
        sin6.sin6_flowinfo = v6.flowinfo();
        sin6.sin6_addr = in6_addr {
          s6_addr: v6.ip().octets(),
        };
        sin6.sin6_scope_id = v6.scope_id();
        // SAFETY: the size and alignment bounds asserted above make `storage` a
        // valid destination for one `sockaddr_in6`.
        unsafe { (&raw mut self.storage).cast::<sockaddr_in6>().write(sin6) };
        size_of::<sockaddr_in6>()
      }
    };
    self.len = len as socklen_t;
  }

  /// Buffer holding the platform encoding of `addr`.
  pub fn from_addr(addr: SocketAddr) -> Self {
    let mut out = Self {
      // SAFETY: `sockaddr_storage` is a plain C byte buffer that is valid when
      // zeroed; `write_addr` fills the active variant and sets `len`.
      storage: unsafe { zeroed() },
      len: 0,
    };
    out.write_addr(addr);
    out
  }

  /// Read-only view of the address for the kernel.
  #[inline]
  pub fn as_ptr(&self) -> *const sockaddr {
    (&raw const self.storage).cast::<sockaddr>()
  }

  /// Writable view of the address for the kernel.
  #[inline]
  pub fn as_mut_ptr(&mut self) -> *mut sockaddr {
    (&raw mut self.storage).cast::<sockaddr>()
  }

  /// Length the kernel must read for a send or must bound for a receive.
  #[inline]
  pub fn addr_len(&self) -> socklen_t {
    self.len
  }

  /// Writable view of the address length for the kernel.
  #[inline]
  pub fn len_mut(&mut self) -> *mut socklen_t {
    &raw mut self.len
  }

  /// Overwrites the address length after the kernel filled the buffer.
  #[inline]
  pub fn set_len(&mut self, len: socklen_t) {
    self.len = len;
  }

  /// Decodes the address the kernel wrote into this buffer.
  #[inline]
  pub fn to_addr(&self) -> IoResult<SocketAddr> {
    Self::decode_storage(&self.storage, self.len)
  }

  /// Decodes one address from `storage` that `len` claims was filled.
  ///
  /// The length check proves the variant the family word names was written in
  /// full, and `storage` is aligned and large enough for every variant, so the
  /// casts below stay in bounds even when the kernel filled only a prefix.
  pub fn decode_storage(storage: &sockaddr_storage, len: socklen_t) -> IoResult<SocketAddr> {
    let got = len as usize;
    // A length that does not even cover the family word is corrupt data rather
    // than an unsupported family.
    if got < offset_of!(sockaddr_storage, ss_family) + size_of::<sa_family_t>() {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidData,
        TXT_ADDR_LEN,
      )));
    }
    match i32::from(storage.ss_family) {
      AF_INET => {
        if got < size_of::<sockaddr_in>() {
          return Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidData,
            TXT_ADDR_LEN,
          )));
        }
        // SAFETY: the family word names the variant, `len` proves a whole
        // `sockaddr_in` was written, and `storage` is aligned and large enough
        // for one.
        let sin = unsafe { &*((&raw const *storage).cast::<sockaddr_in>()) };
        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
        Ok(SocketAddr::new(ip.into(), u16::from_be(sin.sin_port)))
      }
      AF_INET6 => {
        if got < size_of::<sockaddr_in6>() {
          return Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidData,
            TXT_ADDR_LEN,
          )));
        }
        // SAFETY: the family word names the variant, `len` proves a whole
        // `sockaddr_in6` was written, and `storage` is aligned and large enough
        // for one.
        let sin6 = unsafe { &*((&raw const *storage).cast::<sockaddr_in6>()) };
        let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
        Ok(SocketAddr::V6(SocketAddrV6::new(
          ip,
          u16::from_be(sin6.sin6_port),
          sin6.sin6_flowinfo,
          sin6.sin6_scope_id,
        )))
      }
      _ => Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_FAMILY,
      ))),
    }
  }
}

/// Looks up one local or peer name of `fd`.
#[cfg(any(feature = "tcp", feature = "udp"))]
pub fn sock_name(
  fd: RawFd,
  lookup: unsafe extern "C" fn(c_int, *mut sockaddr, *mut socklen_t) -> c_int,
) -> IoResult<SocketAddr> {
  let mut sa = SockAddrBuf::empty();
  // SAFETY: `sa` owns one `sockaddr_storage` and reports that capacity, so the
  // kernel writes at most one address into it and updates the length in place.
  let res = unsafe { lookup(fd, sa.as_mut_ptr(), sa.len_mut()) };
  if res < 0 {
    return Err(last_os_err());
  }
  sa.to_addr()
}

/// Applies one integer socket option.
pub fn set_sock_opt_int(fd: RawFd, level: c_int, opt: c_int, val: c_int) -> IoResult<()> {
  // SAFETY: `val` is a live `c_int`, and the kernel reads exactly one `c_int`
  // for these integer options.
  let res = unsafe {
    setsockopt(
      fd,
      level,
      opt,
      (&raw const val).cast::<c_void>(),
      size_of::<c_int>() as socklen_t,
    )
  };
  if res < 0 { Err(last_os_err()) } else { Ok(()) }
}

/// Reads one integer socket option.
pub fn get_sock_opt_int(fd: RawFd, level: c_int, opt: c_int) -> IoResult<c_int> {
  let mut val: c_int = 0;
  let mut len = size_of::<c_int>() as socklen_t;
  // SAFETY: `val` and `len` are live locals, and the kernel writes exactly one
  // `c_int` through the pointer while keeping `len` at that size.
  let res = unsafe {
    getsockopt(
      fd,
      level,
      opt,
      (&raw mut val).cast::<c_void>(),
      &raw mut len,
    )
  };
  if res < 0 { Err(last_os_err()) } else { Ok(val) }
}

/// Converts one optional buffer size to the kernel's integer type.
pub fn opt_int(size: Option<usize>) -> IoResult<Option<c_int>> {
  size
    .map(|size| c_int::try_from(size).map_err(|_| invalid_input(TXT_OPT_RANGE)))
    .transpose()
}

/// Makes a fresh socket non-blocking and close-on-exec.
#[cfg(target_os = "macos")]
pub fn configure_fd(fd: RawFd) -> IoResult<()> {
  set_cloexec_nonblock(fd)?;
  // `SO_NOSIGPIPE` is Darwin's replacement for the `MSG_NOSIGNAL` flag: without
  // it a write to a reset peer raises `SIGPIPE`, which the readiness loop cannot
  // mask per call.
  set_sock_opt_int(fd, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, 1)
}

/// Makes a fresh socket non-blocking and close-on-exec.
///
/// Linux has no `SO_NOSIGPIPE`; every send call passes `MSG_NOSIGNAL` instead.
#[cfg(not(target_os = "macos"))]
pub fn configure_fd(fd: RawFd) -> IoResult<()> {
  set_cloexec_nonblock(fd)
}

/// Applies close-on-exec and non-blocking mode to a live descriptor.
fn set_cloexec_nonblock(fd: RawFd) -> IoResult<()> {
  set_cloexec(fd)?;
  let mut nonblock: c_int = 1;
  // SAFETY: `fd` is a live descriptor and `nonblock` is a writable `c_int` that
  // `FIONBIO` reads in place, setting `O_NONBLOCK` in a single syscall without
  // the `F_GETFL` round trip.
  let res = unsafe { ioctl(fd, FIONBIO as _, &raw mut nonblock) };
  if res < 0 {
    return Err(last_os_err());
  }
  Ok(())
}

/// Best-effort traffic-class reception for a datagram socket.
///
/// A kernel that refuses one option simply attaches no traffic class, which the
/// receive path reads as "no ECN code point", so every failure is ignored.
#[cfg(feature = "udp")]
pub fn enable_dgram_ecn(fd: RawFd, domain: Domain) {
  match domain {
    Domain::V4 => {
      let _ = set_sock_opt_int(fd, IPPROTO_IP, IP_RECVTOS, 1);
    }
    Domain::V6 => {
      let _ = set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_RECVTCLASS, 1);
      // A dual-stack v6 socket can also deliver v4 datagrams, whose traffic
      // class only `IP_RECVTOS` exposes.
      let _ = set_sock_opt_int(fd, IPPROTO_IP, IP_RECVTOS, 1);
    }
  }
}

/// Best-effort path-MTU discovery hint for a datagram socket.
///
/// A kernel that rejects the option keeps plain fragmentation, which is why the
/// failure is ignored: the socket stays usable with its default behaviour. Linux
/// asks the stack to probe the path MTU, while Darwin disables fragmentation.
/// A dual-stack v6 socket also sends v4 datagrams, whose path-MTU probing only
/// the v4 option selects, so `dual_stack` asks for both.
#[cfg(target_os = "linux")]
fn apply_dont_frag(fd: RawFd, domain: Domain, dual_stack: bool) {
  let _ = match domain {
    Domain::V4 => set_sock_opt_int(fd, IPPROTO_IP, IP_MTU_DISCOVER, IP_PMTUDISC_PROBE),
    Domain::V6 => {
      if dual_stack {
        let _ = set_sock_opt_int(fd, IPPROTO_IP, IP_MTU_DISCOVER, IP_PMTUDISC_PROBE);
      }
      // Linux ipv6 output (`ip6_output.c`) still fragments locally unless `IPV6_DONTFRAG`
      // is enabled alongside `IPV6_PMTUDISC_PROBE`.
      let _ = set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_DONTFRAG, 1);
      set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_MTU_DISCOVER, IPV6_PMTUDISC_PROBE)
    }
  };
}

/// Reports whether the kernel has Don't Fragment enabled on datagram socket `fd`.
#[cfg(all(feature = "udp", target_os = "linux"))]
#[must_use]
pub fn is_dont_frag(fd: RawFd, domain: Domain) -> bool {
  let v4_ok = || {
    get_sock_opt_int(fd, IPPROTO_IP, IP_MTU_DISCOVER)
      .is_ok_and(|val| val == IP_PMTUDISC_PROBE || val == IP_PMTUDISC_DO)
  };
  match domain {
    Domain::V4 => v4_ok(),
    Domain::V6 => {
      let dual_stack = get_sock_opt_int(fd, IPPROTO_IPV6, IPV6_V6ONLY).is_ok_and(|val| val == 0);
      let v6_ok = get_sock_opt_int(fd, IPPROTO_IPV6, IPV6_MTU_DISCOVER)
        .is_ok_and(|val| val == IPV6_PMTUDISC_PROBE || val == IPV6_PMTUDISC_DO)
        && get_sock_opt_int(fd, IPPROTO_IPV6, IPV6_DONTFRAG).is_ok_and(|val| val != 0);
      v6_ok && (!dual_stack || v4_ok())
    }
  }
}

/// Reports whether the kernel has Don't Fragment enabled on datagram socket `fd`.
#[cfg(all(feature = "udp", target_os = "macos"))]
#[must_use]
pub fn is_dont_frag(fd: RawFd, domain: Domain) -> bool {
  match domain {
    Domain::V4 => get_sock_opt_int(fd, IPPROTO_IP, IP_DONTFRAG).is_ok_and(|val| val != 0),
    Domain::V6 => get_sock_opt_int(fd, IPPROTO_IPV6, IPV6_DONTFRAG).is_ok_and(|val| val != 0),
  }
}

/// Fallback Don't Fragment query on unsupported POSIX targets.
#[cfg(all(feature = "udp", not(any(target_os = "linux", target_os = "macos"))))]
#[must_use]
#[inline]
pub fn is_dont_frag(_fd: RawFd, _domain: Domain) -> bool {
  false
}

/// Best-effort no-fragmentation hint for a datagram socket.
///
/// A kernel that rejects the option keeps plain fragmentation, which is why the
/// failure is ignored: the socket stays usable with its default behaviour. XNU
/// rejects `IP_DONTFRAG` on `AF_INET6` sockets even when dual-stack, so `V6`
/// only requests `IPV6_DONTFRAG`.
#[cfg(target_os = "macos")]
fn apply_dont_frag(fd: RawFd, domain: Domain, _dual_stack: bool) {
  let _ = match domain {
    Domain::V4 => set_sock_opt_int(fd, IPPROTO_IP, IP_DONTFRAG, 1),
    Domain::V6 => set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_DONTFRAG, 1),
  };
}

/// Applies one socket option, treating a rejection as best effort when asked.
#[inline]
fn opt_step(res: IoResult<()>, best_effort: bool) -> IoResult<()> {
  match res {
    Err(_) if best_effort => Ok(()),
    other => other,
  }
}

/// Converts one optional buffer size, treating an out-of-range value as absent
/// when asked.
#[inline]
fn opt_size(size: Option<usize>, best_effort: bool) -> IoResult<Option<c_int>> {
  match opt_int(size) {
    Err(_) if best_effort => Ok(None),
    other => other,
  }
}

/// Applies every option of `cfg`, stopping at the first rejection unless the
/// caller asked for best effort.
fn apply_sock_cfg_with(
  fd: RawFd,
  domain: Domain,
  ty: SockType,
  cfg: &SockCfg,
  best_effort: bool,
) -> IoResult<()> {
  if cfg.reuse_addr {
    opt_step(
      set_sock_opt_int(fd, libc::SOL_SOCKET, SO_REUSEADDR, 1),
      best_effort,
    )?;
  }
  if cfg.reuse_port {
    opt_step(
      set_sock_opt_int(fd, libc::SOL_SOCKET, SO_REUSEPORT, 1),
      best_effort,
    )?;
  }
  if cfg.nodelay && ty == SockType::Stream {
    opt_step(
      set_sock_opt_int(fd, IPPROTO_TCP, TCP_NODELAY, 1),
      best_effort,
    )?;
  }
  // `TCP_DEFER_ACCEPT` only exists on Linux and Android; a listener there
  // waits for the first payload before it reports the connection, so an idle
  // connection does not wake the loop on its own SYN.
  #[cfg(any(target_os = "linux", target_os = "android"))]
  if let Some(sec) = cfg.tcp_defer_accept
    && ty == SockType::Stream
  {
    // The kernel option is a signed integer; a larger request clamps instead of
    // being reported as an option-range error on the best-effort path.
    let sec = sec.min(c_int::MAX as u32) as c_int;
    opt_step(
      set_sock_opt_int(fd, IPPROTO_TCP, libc::TCP_DEFER_ACCEPT, sec),
      best_effort,
    )?;
  }
  if let Some(size) = opt_size(cfg.snd_buf, best_effort)? {
    opt_step(
      set_sock_opt_int(fd, libc::SOL_SOCKET, SO_SNDBUF, size),
      best_effort,
    )?;
  }
  if let Some(size) = opt_size(cfg.rcv_buf, best_effort)? {
    opt_step(
      set_sock_opt_int(fd, libc::SOL_SOCKET, SO_RCVBUF, size),
      best_effort,
    )?;
  }
  if domain == Domain::V6
    && let Some(only) = cfg.v6_only
  {
    opt_step(
      set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_V6ONLY, c_int::from(only)),
      best_effort,
    )?;
  }
  #[cfg(any(target_os = "linux", target_os = "macos"))]
  if cfg.dont_frag && ty == SockType::Dgram {
    // A v6 socket stays dual-stack unless `v6_only` is explicitly requested, so
    // it also needs the v4 option for the datagrams it sends over IPv4.
    let dual_stack = domain == Domain::V6 && cfg.v6_only != Some(true);
    apply_dont_frag(fd, domain, dual_stack);
  }
  Ok(())
}

/// Applies every option of `cfg` to a freshly opened descriptor.
///
/// Datagram traffic-class reception is not enabled here; a datagram caller
/// enables it separately for the socket it creates.
pub fn apply_sock_cfg(fd: RawFd, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<()> {
  apply_sock_cfg_with(fd, domain, ty, cfg, false)
}

/// Applies options from `cfg` on a best-effort basis to an already-bound adopted descriptor,
/// ignoring options the kernel rejects after binding while enabling ECN metadata reception on UDP.
pub fn apply_sock_cfg_best_effort(fd: RawFd, domain: Domain, ty: SockType, cfg: &SockCfg) {
  let _ = apply_sock_cfg_with(fd, domain, ty, cfg, true);
  #[cfg(feature = "udp")]
  if ty == SockType::Dgram {
    enable_dgram_ecn(fd, domain);
  }
}

/// Sets IPv4 `IP_TTL` or IPv6 `IPV6_UNICAST_HOPS` on `fd` (valid hop range `1..=255`).
#[cfg(feature = "udp")]
pub fn set_sock_ttl(fd: RawFd, domain: Domain, ttl: u32) -> IoResult<()> {
  if !(1..=255).contains(&ttl) {
    return Err(invalid_input(TXT_OPT_RANGE));
  }
  let val = ttl as c_int;
  match domain {
    Domain::V4 => set_sock_opt_int(fd, IPPROTO_IP, libc::IP_TTL, val),
    Domain::V6 => set_sock_opt_int(fd, IPPROTO_IPV6, libc::IPV6_UNICAST_HOPS, val),
  }
}

/// Sets the IPv4 type-of-service or IPv6 traffic-class byte on `fd`.
///
/// An IPv6 dual-stack socket also carries the byte through the IPv4 option for
/// its v4-mapped peers, while a v6-only socket rejects that spelling, so the
/// second write stays best effort.
#[cfg(feature = "udp")]
pub fn set_sock_tos(fd: RawFd, domain: Domain, tos: u8) -> IoResult<()> {
  match domain {
    Domain::V4 => set_sock_opt_int(fd, IPPROTO_IP, IP_TOS, c_int::from(tos)),
    Domain::V6 => {
      set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_TCLASS, c_int::from(tos))?;
      let _ = set_sock_opt_int(fd, IPPROTO_IP, IP_TOS, c_int::from(tos));
      Ok(())
    }
  }
}

/// Address family of an open descriptor.
pub fn sock_domain(fd: RawFd) -> IoResult<Domain> {
  #[cfg(target_os = "linux")]
  let family = get_sock_opt_int(fd, libc::SOL_SOCKET, libc::SO_DOMAIN)?;
  #[cfg(not(target_os = "linux"))]
  let family = {
    let mut sa = SockAddrBuf::empty();
    // SAFETY: `sa` holds one address-sized buffer and reports that capacity, so
    // the kernel writes at most one address into it; `fd` is a live socket.
    let res = unsafe { getsockname(fd, sa.as_mut_ptr(), sa.len_mut()) };
    if res < 0 {
      return Err(last_os_err());
    }
    i32::from(sa.storage.ss_family)
  };
  match family {
    AF_INET => Ok(Domain::V4),
    AF_INET6 => Ok(Domain::V6),
    _ => Err(IoError::from(io::Error::new(
      io::ErrorKind::Unsupported,
      TXT_FAMILY,
    ))),
  }
}

/// Whether a `connect`-family failure means the handshake is still running.
///
/// `EALREADY` is not a standard `WouldBlock` kind on every release, so the raw
/// numbers are compared directly.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[inline]
pub fn connect_in_progress(err: &IoError) -> bool {
  err
    .raw_os_error()
    .is_some_and(|code| code == EINPROGRESS || code == EALREADY || code == EWOULDBLOCK)
}

/// Reads and clears the pending socket error.
///
/// The kernel reports a failed asynchronous connect through `SO_ERROR`; a zero
/// value proves the handshake finished.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub fn take_sock_error(fd: RawFd) -> IoResult<Option<c_int>> {
  let err = get_sock_opt_int(fd, libc::SOL_SOCKET, SO_ERROR)?;
  Ok((err != 0).then_some(err))
}

/// Builds the iovec table of a scatter/gather call.
///
/// The table stays on the stack for up to [`INLINE_IOV_CNT`] entries and spills
/// into `heap_li` above that, capped at the kernel limit.
#[cfg(feature = "net")]
#[inline]
pub fn iov_dst<'a, S: Copy>(
  seg_cnt: usize,
  stack: &'a mut [S; INLINE_IOV_CNT],
  heap_li: &'a mut Vec<S>,
) -> &'a mut [S] {
  if seg_cnt <= INLINE_IOV_CNT {
    &mut stack[..seg_cnt]
  } else {
    heap_li.resize(seg_cnt.min(MAX_IOV_CNT), stack[0]);
    &mut heap_li[..]
  }
}

/// Smallest pool class that holds a receive hinted at `hint` bytes.
///
/// `FIONREAD` reports the exact readable byte count of the socket, so a
/// managed receive borrows the smallest block that covers it instead of a
/// fixed per-connection buffer.
#[cfg(feature = "tcp")]
pub const fn class_for_hint(hint: u32) -> SizeClass {
  match SizeClass::for_size(hint as usize) {
    Some(class) => class,
    // An empty hint keeps the smallest class, and a hint beyond the largest
    // block clamps to it; a managed receive still reports the real byte count.
    None if hint == 0 => SizeClass::K1,
    None => SizeClass::K64,
  }
}
