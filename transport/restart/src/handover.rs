//! Lossless listener handover over a Unix control channel.
//!
//! The fallback restart path, used on macOS and on Linux without `CAP_BPF`,
//! transfers the listening descriptor with `SCM_RIGHTS`. The new instance
//! adopts the exact same socket, including its pending accept queue, so clients
//! that connected during the switch are never refused. The old instance then
//! stops accepting, drains its in-flight connections and exits.
//!
//! The control message is a fixed eight-byte header followed by no payload: the
//! descriptors travel as ancillary data. An acknowledgement tells the old
//! instance that the new one owns the listener and may stop.

use std::{
  fs, io,
  net::TcpListener as StdTcpListener,
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::fs::PermissionsExt,
  },
  path::Path,
};

use fs::Permissions;
use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_net::NetCore;
use hio_tcp::TcpListener;
use hio_trait::{
  AsyncReadRent, MAX_PASS_FD, NetStdDriver, TcpDriver, UdsDriver, UdsHandlePassDriver,
};
use hio_uds::{UnixListener, UnixStream};

use crate::{RestartError, Result};

/// Control message magic.
pub const CTRL_MAGIC: [u8; 4] = *b"HIO1";
/// Control protocol version.
pub const CTRL_VER: u8 = 1;
/// Length of a control header.
pub const CTRL_MSG_LEN: usize = 8;
/// Command carried by a control header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtrlKind {
  /// The sender transfers listener descriptors.
  Handoff,
  /// The receiver owns the descriptors and the sender may drain.
  Ack,
  /// The sender transfers BPF map descriptors.
  MapFd,
}

impl CtrlKind {
  /// Wire value of the command.
  #[inline]
  const fn code(self) -> u8 {
    match self {
      Self::Handoff => 1,
      Self::Ack => 2,
      Self::MapFd => 3,
    }
  }

  /// Command for a wire value.
  #[inline]
  const fn from_code(code: u8) -> Option<Self> {
    match code {
      1 => Some(Self::Handoff),
      2 => Some(Self::Ack),
      3 => Some(Self::MapFd),
      _ => None,
    }
  }
}

/// Encodes a control header with the number of descriptors that follow.
#[must_use]
pub fn encode_ctrl(kind: CtrlKind, fd_cnt: u8) -> [u8; CTRL_MSG_LEN] {
  let mut out = [0_u8; CTRL_MSG_LEN];
  out[..4].copy_from_slice(&CTRL_MAGIC);
  out[4] = CTRL_VER;
  out[5] = kind.code();
  out[6] = fd_cnt;
  out
}

/// Decodes a control header, rejecting a foreign magic or version.
#[must_use]
pub fn decode_ctrl(buf: &[u8]) -> Option<(CtrlKind, u8)> {
  if buf.len() < CTRL_MSG_LEN || buf[..4] != CTRL_MAGIC || buf[4] != CTRL_VER {
    return None;
  }
  Some((CtrlKind::from_code(buf[5])?, buf[6]))
}

/// Sends `listener`'s descriptor to the peer and waits for its acknowledgement.
///
/// The sender keeps its own descriptor: `SCM_RIGHTS` hands the receiver a
/// duplicate, so the old instance can finish its in-flight work. The caller
/// should arm its shutdown latch only after this future returns, so no accepted
/// connection is reset while the new instance is still starting. Windows needs
/// the descriptor alive for exactly as long: it duplicates out of this process,
/// so awaiting the acknowledgement here is also what keeps the transfer valid.
///
/// # Errors
///
/// Returns a transport failure, an early close, or a malformed acknowledgement.
pub async fn handoff_listener<D>(ctrl: &mut UnixStream<D>, listener: &TcpListener<D>) -> Result<()>
where
  D: TcpDriver + UdsDriver + UdsHandlePassDriver<RawHandle = RawFd> + NetStdDriver,
  D::Sock: AsRawFd,
{
  send_fd_li(ctrl, CtrlKind::Handoff, &[listener.as_raw_fd()]).await?;
  recv_ack(ctrl).await
}

/// Sends `fd_li` to the peer with a control header of `kind`.
///
/// The header is small enough to stay inline, so the send allocates nothing.
/// A stream socket may accept only part of the header; the remainder is then
/// written so the peer still sees exactly one frame before the descriptors.
///
/// # Errors
///
/// Returns an empty or oversized descriptor list, a closed channel or the
/// transport failure.
pub async fn send_fd_li<D>(ctrl: &mut UnixStream<D>, kind: CtrlKind, fd_li: &[RawFd]) -> Result<()>
where
  D: UdsDriver + UdsHandlePassDriver<RawHandle = RawFd>,
{
  if fd_li.is_empty() || fd_li.len() > MAX_PASS_FD {
    return Err(RestartError::Protocol(
      "descriptor count outside protocol bounds",
    ));
  }
  let msg = encode_ctrl(kind, fd_li.len() as u8);
  let (res, back) = ctrl
    .send_with_handle(LocalBuf::copy_from_slice(&msg), fd_li)
    .await;
  let sent = res?;
  if sent == 0 {
    return Err(RestartError::Protocol("control channel closed"));
  }
  if sent < CTRL_MSG_LEN {
    let rest = back
      .as_slice()
      .get(sent..)
      .ok_or(RestartError::Protocol("control header length mismatch"))?;
    let (res, _) = ctrl.write_all(LocalBuf::copy_from_slice(rest)).await;
    res?;
  }
  Ok(())
}

/// Receives descriptors that must carry a `kind` header.
///
/// # Errors
///
/// Returns a transport failure, a foreign command, a count mismatch, or an
/// empty descriptor list.
pub async fn recv_fd_li<D>(ctrl: &mut UnixStream<D>, want: CtrlKind) -> Result<Vec<OwnedFd>>
where
  D: UdsDriver + UdsHandlePassDriver<RawHandle = RawFd>,
{
  let buf = LocalBufMut::with_cap(CTRL_MSG_LEN);
  let mut fd_li: Vec<RawFd> = Vec::new();
  let (res, back) = ctrl.recv_with_handle(buf, &mut fd_li).await;
  // Adopt every descriptor the kernel installed before any validation, so a
  // malformed header can never leak a raw descriptor out of the guard.
  let owned_li: Vec<OwnedFd> = fd_li
    .into_iter()
    .map(|fd| {
      // SAFETY: `recv_with_handle` returned each descriptor freshly installed
      // by the kernel (received on Unix, duplicated into this process on
      // Windows) and no other owner exists.
      unsafe { OwnedFd::from_raw_fd(fd) }
    })
    .collect();
  let mut msg = [0_u8; CTRL_MSG_LEN];
  let mut filled = res?;
  if filled == 0 {
    return Err(RestartError::Protocol("control channel closed"));
  }
  filled = filled.min(CTRL_MSG_LEN);
  msg[..filled].copy_from_slice(&back.as_slice()[..filled]);
  // A stream socket may deliver the header in pieces; fill it before decoding
  // so the next frame is never consumed.
  while filled < CTRL_MSG_LEN {
    let rest = LocalBufMut::with_cap(CTRL_MSG_LEN - filled);
    let (res, more) = ctrl.read(rest).await;
    let cnt = res?;
    if cnt == 0 {
      return Err(RestartError::Protocol("control channel closed"));
    }
    let take = cnt.min(CTRL_MSG_LEN - filled);
    msg[filled..filled + take].copy_from_slice(&more.as_slice()[..take]);
    filled += take;
  }
  let (kind, fd_cnt) = decode_ctrl(&msg).ok_or(RestartError::Protocol("invalid handoff header"))?;
  if kind != want {
    return Err(RestartError::Protocol("unexpected control command"));
  }
  if owned_li.is_empty() || owned_li.len() > MAX_PASS_FD || owned_li.len() != fd_cnt as usize {
    return Err(RestartError::Protocol("descriptor count mismatch"));
  }
  Ok(owned_li)
}

/// Receives one listening descriptor and adopts it on `core`.
///
/// # Errors
///
/// Returns a transport failure, a message that does not carry exactly one
/// descriptor, or the driver adoption failure.
pub async fn recv_listener<D>(ctrl: &mut UnixStream<D>, core: NetCore<D>) -> Result<TcpListener<D>>
where
  D: TcpDriver + UdsDriver + UdsHandlePassDriver<RawHandle = RawFd> + NetStdDriver,
{
  let mut listener_li = recv_listener_li(ctrl, core).await?;
  if listener_li.len() != 1 {
    return Err(RestartError::Protocol("expected exactly one listener"));
  }
  Ok(listener_li.pop().expect("length checked above"))
}

/// Receives every listening descriptor and adopts each on `core`.
///
/// # Errors
///
/// Returns a transport failure, a message without descriptors, or the first
/// driver adoption failure. Already adopted listeners close on the error path.
pub async fn recv_listener_li<D>(
  ctrl: &mut UnixStream<D>,
  core: NetCore<D>,
) -> Result<Vec<TcpListener<D>>>
where
  D: TcpDriver + UdsDriver + UdsHandlePassDriver<RawHandle = RawFd> + NetStdDriver,
{
  // From here on every descriptor is owned, so an adoption failure closes the
  // rest instead of leaking them.
  let owned_li = recv_fd_li(ctrl, CtrlKind::Handoff).await?;
  let mut listener_li = Vec::with_capacity(owned_li.len());
  for owned in owned_li {
    let std_sock = StdTcpListener::from(owned);
    listener_li.push(TcpListener::from_std(core.clone(), std_sock)?);
  }
  Ok(listener_li)
}

/// Acknowledges a handoff.
///
/// # Errors
///
/// Returns the transport failure.
pub async fn send_ack<D: UdsDriver>(ctrl: &mut UnixStream<D>) -> Result<()> {
  let msg = encode_ctrl(CtrlKind::Ack, 0);
  let (res, _) = ctrl.write_all(LocalBuf::copy_from_slice(&msg)).await;
  res?;
  Ok(())
}

/// Waits for the peer's acknowledgement.
///
/// # Errors
///
/// Returns the transport failure, an early close, or a malformed header.
pub async fn recv_ack<D: UdsDriver>(ctrl: &mut UnixStream<D>) -> Result<()> {
  let mut msg = [0_u8; CTRL_MSG_LEN];
  let mut filled = 0;
  while filled < CTRL_MSG_LEN {
    // Cap the read at the header remainder so a pipelined frame stays queued.
    let buf = LocalBufMut::with_cap(CTRL_MSG_LEN - filled);
    let (res, back) = ctrl.read(buf).await;
    let cnt = res?;
    if cnt == 0 {
      return Err(RestartError::Protocol("control channel closed"));
    }
    let bytes = back.as_slice();
    let take = cnt.min(CTRL_MSG_LEN - filled);
    msg[filled..filled + take].copy_from_slice(&bytes[..take]);
    filled += take;
  }
  match decode_ctrl(&msg) {
    Some((CtrlKind::Ack, 0)) => Ok(()),
    _ => Err(RestartError::Protocol("invalid acknowledgement")),
  }
}

/// Binds a control listener at `path`, removing a stale entry first.
///
/// The descriptor carrying `SCM_RIGHTS` must stay private to the service
/// owner, so the socket node is narrowed to `0600` right after bind. The node
/// outlives the listener, which is what lets a later instance replace the old
/// one; the next bind removes the stale entry, while the caller removes the
/// final one. Run under a restrictive umask when the creation window itself
/// must not be reachable.
///
/// # Errors
///
/// Returns the stale-entry removal, bind or permission failure.
pub fn bind_ctrl<D: UdsDriver>(
  core: NetCore<D>,
  path: impl AsRef<Path>,
) -> Result<UnixListener<D>> {
  let path = path.as_ref();
  match fs::remove_file(path) {
    Ok(()) => {}
    Err(err) if err.kind() == io::ErrorKind::NotFound => {}
    Err(err) => return Err(RestartError::Io(err.into())),
  }
  let listener = UnixListener::bind(core, path)?;
  fs::set_permissions(path, Permissions::from_mode(0o600))
    .map_err(|err| RestartError::Io(err.into()))?;
  Ok(listener)
}
