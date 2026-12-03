//! RFC 8305 Happy Eyeballs v2 dual-stack resolution and connection racing.
//!
//! Resolution runs `AAAA` and `A` at the same time. A successful family is used
//! at once; when `A` answers first the other family gets [`AAAA_HEAD_START`] to
//! catch up before its task is cancelled, while a family that failed first keeps
//! the race waiting for the other one under its own query timeout.
//!
//! Connection attempts start at [`CONNECT_DELAY`] intervals over an interleaved
//! IPv6/IPv4 list. One coordinator task owns the single stagger timer and spawns
//! one racer per address; a failure with no sibling attempt in flight starts the
//! next address immediately. The first success aborts the coordinator and every
//! pending racer, so a cancelled attempt drops its socket instead of leaving a
//! background probe behind.

use core::{
  cell::{Cell, RefCell},
  future::Future,
};
use std::{
  net::{IpAddr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_exec::{JoinHandle, spawn_local, timeout};
#[cfg(feature = "tcp")]
use hio_net::{OwnedSock, SockOpt};
use hio_sync::Notify;
use hio_trait::{Clock, IoError, IoResult, UdpDriver};
#[cfg(feature = "tcp")]
use hio_trait::{Domain, SockType, TcpDriver};

#[cfg(feature = "tcp")]
use crate::conf::CONNECT_DELAY;
use crate::{
  AddrList,
  codec::QType,
  conf::AAAA_HEAD_START,
  error::{DnsError, Result},
  resolver::Resolver,
};

/// Builds the attempt list by alternating IPv6 and IPv4 addresses.
pub fn interleave_addr_li(v6_li: &[IpAddr], v4_li: &[IpAddr], port: u16) -> Vec<SocketAddr> {
  let mut out = Vec::with_capacity(v6_li.len() + v4_li.len());
  let mut idx = 0usize;
  loop {
    let mut pushed = false;
    if let Some(addr) = v6_li.get(idx) {
      out.push(SocketAddr::new(*addr, port));
      pushed = true;
    }
    if let Some(addr) = v4_li.get(idx) {
      out.push(SocketAddr::new(*addr, port));
      pushed = true;
    }
    if !pushed {
      return out;
    }
    idx += 1;
  }
}

/// Shared state of one connection race.
struct RaceState<Conn> {
  /// First successful connection.
  out: RefCell<Option<Conn>>,
  /// Last failure, reported when only one address was raced.
  err: RefCell<Option<IoError>>,
  /// Set once a connection succeeded.
  done: Cell<bool>,
  /// Set once the coordinator spawned every attempt.
  coord_done: Cell<bool>,
  /// Attempts that have not finished yet.
  live_cnt: Cell<usize>,
  /// Wakes the waiting [`race_connect`] call.
  notify: Notify,
  /// Wakes the coordinator when its only live attempt already failed.
  wake: Notify,
}

impl<Conn> RaceState<Conn> {
  /// Creates an idle race state.
  fn new() -> Self {
    Self {
      out: RefCell::new(None),
      err: RefCell::new(None),
      done: Cell::new(false),
      coord_done: Cell::new(false),
      live_cnt: Cell::new(0),
      notify: Notify::new(),
      wake: Notify::new(),
    }
  }
}

/// Aborts every task of one race when it ends or is cancelled.
///
/// A connection race owns a coordinator that appends its racers to the shared
/// slot, while a dual-stack resolution only owns the two query tasks. Both
/// shapes reduce to a set of handles that must be aborted exactly once, so one
/// guard covers them and dropping it is the cancellation path.
struct TaskGuard {
  /// Coordinator that spawns the racers, when the race has one.
  coord: Option<JoinHandle<()>>,
  /// Handles appended by the coordinator or by the caller.
  task_li: Rc<RefCell<Vec<JoinHandle<()>>>>,
}

impl TaskGuard {
  /// Creates an empty guard for a race with no coordinator.
  fn new() -> Self {
    Self {
      coord: None,
      task_li: Rc::new(RefCell::new(Vec::new())),
    }
  }

  /// Takes ownership of the coordinator handle and the slot it fills.
  fn with_coord(coord: JoinHandle<()>, task_li: Rc<RefCell<Vec<JoinHandle<()>>>>) -> Self {
    Self {
      coord: Some(coord),
      task_li,
    }
  }

  /// Takes ownership of one spawned task.
  fn push(&mut self, handle: JoinHandle<()>) {
    self.task_li.borrow_mut().push(handle);
  }

  /// Aborts every task once, whether the race won, lost or was cancelled.
  fn stop(&mut self) {
    if let Some(handle) = self.coord.take() {
      handle.abort();
    }
    for handle in self.task_li.borrow_mut().drain(..) {
      handle.abort();
    }
  }
}

impl Drop for TaskGuard {
  fn drop(&mut self) {
    self.stop();
  }
}

/// Spawns one racer for `addr` and records it in `task_li`.
fn spawn_attempt<Conn, F, Fut>(
  addr: SocketAddr,
  dial: Rc<RefCell<F>>,
  state: Rc<RaceState<Conn>>,
  task_li: Rc<RefCell<Vec<JoinHandle<()>>>>,
) where
  Conn: 'static,
  F: FnMut(SocketAddr) -> Fut + 'static,
  Fut: Future<Output = IoResult<Conn>> + 'static,
{
  state.live_cnt.set(state.live_cnt.get().saturating_add(1));
  let handle = spawn_local(async move {
    let fut = {
      let mut dial = dial.borrow_mut();
      dial(addr)
    };
    let res = fut.await;
    let mut failed = false;
    if !state.done.get() {
      match res {
        Ok(conn) => {
          *state.out.borrow_mut() = Some(conn);
          state.done.set(true);
        }
        Err(err) => {
          *state.err.borrow_mut() = Some(err);
          failed = true;
        }
      }
    }
    state.live_cnt.set(state.live_cnt.get().saturating_sub(1));
    state.notify.notify_one();
    // RFC 8305 §5: when the only live attempt failed, the next address starts
    // at once instead of waiting out the stagger delay.
    if failed && state.live_cnt.get() == 0 && !state.done.get() {
      state.wake.notify_one();
    }
  });
  task_li.borrow_mut().push(handle);
}

/// Races `dial` over `addr_li`, starting one attempt every `delay`.
///
/// The first successful attempt wins and every pending racer is cancelled, which
/// drops its socket. A name with one address reports that address's error; a
/// longer list reports [`DnsError::AllConnectFailed`] once every attempt failed.
///
/// # Panics
///
/// Polling the returned future outside a core context panics, because the racers
/// are spawned on the entered executor.
pub async fn race_connect<Conn, F, Fut>(
  addr_li: Vec<SocketAddr>,
  delay: Duration,
  dial: F,
) -> Result<Conn>
where
  Conn: 'static,
  F: FnMut(SocketAddr) -> Fut + 'static,
  Fut: Future<Output = IoResult<Conn>> + 'static,
{
  let addr_cnt = addr_li.len();
  if addr_cnt == 0 {
    return Err(DnsError::AllConnectFailed);
  }
  let state = Rc::new(RaceState::new());
  let dial = Rc::new(RefCell::new(dial));
  let task_li = Rc::new(RefCell::new(Vec::new()));
  let coord = {
    let state = Rc::clone(&state);
    let dial = Rc::clone(&dial);
    let task_li = Rc::clone(&task_li);
    spawn_local(async move {
      for (idx, addr) in addr_li.into_iter().enumerate() {
        if state.done.get() {
          break;
        }
        spawn_attempt(
          addr,
          Rc::clone(&dial),
          Rc::clone(&state),
          Rc::clone(&task_li),
        );
        if idx + 1 < addr_cnt {
          // The stagger ends early when the only live attempt failed first.
          let _ = timeout(delay, state.wake.notified()).await;
        }
      }
      state.coord_done.set(true);
      state.notify.notify_one();
    })
  };
  let mut guard = TaskGuard::with_coord(coord, Rc::clone(&task_li));
  loop {
    if state.done.get() {
      break;
    }
    if state.coord_done.get() && state.live_cnt.get() == 0 {
      break;
    }
    state.notify.notified().await;
  }
  guard.stop();
  if let Some(conn) = state.out.borrow_mut().take() {
    return Ok(conn);
  }
  if addr_cnt == 1
    && let Some(err) = state.err.borrow_mut().take()
  {
    return Err(err.into());
  }
  Err(DnsError::AllConnectFailed)
}

/// Whether `slot` already holds at least one address.
fn has_addr(slot: &RefCell<Option<Result<AddrList>>>) -> bool {
  matches!(slot.borrow().as_ref(), Some(Ok(li)) if !li.is_empty())
}

/// Waits until `slot` holds a result.
async fn wait_slot(notify: &Notify, slot: &RefCell<Option<Result<AddrList>>>) {
  while slot.borrow().is_none() {
    notify.notified().await;
  }
}

/// Runs both family queries and returns `(v6_li, v4_li)`.
///
/// `A` and `AAAA` run at once. An `A` answer ends the initial wait after the
/// `AAAA` head start; an `AAAA` answer does not cancel the `A` query, because the
/// IPv4 list is the fallback once every IPv6 attempt failed. A family that fails
/// simply contributes an empty list.
async fn race_resolve_with<F6, Fut6, F4, Fut4>(
  host: &str,
  query6: F6,
  query4: F4,
) -> Result<(AddrList, AddrList)>
where
  F6: Fn(String) -> Fut6 + 'static,
  Fut6: Future<Output = Result<AddrList>> + 'static,
  F4: Fn(String) -> Fut4 + 'static,
  Fut4: Future<Output = Result<AddrList>> + 'static,
{
  let notify = Rc::new(Notify::new());
  let slot6: Rc<RefCell<Option<Result<AddrList>>>> = Rc::new(RefCell::new(None));
  let slot4 = Rc::new(RefCell::new(None));
  let mut guard = TaskGuard::new();
  guard.push({
    let notify = Rc::clone(&notify);
    let slot = Rc::clone(&slot6);
    let host = host.to_string();
    spawn_local(async move {
      let out = query6(host).await;
      *slot.borrow_mut() = Some(out);
      notify.notify_one();
    })
  });
  guard.push({
    let notify = Rc::clone(&notify);
    let slot = Rc::clone(&slot4);
    let host = host.to_string();
    spawn_local(async move {
      let out = query4(host).await;
      *slot.borrow_mut() = Some(out);
      notify.notify_one();
    })
  });
  // An `A` answer ends the wait after the head start for the preferred family.
  // An `AAAA` answer alone must not end it: RFC 8305 §3 keeps the `A` query alive
  // because the IPv4 addresses are the only fallback when every IPv6 attempt
  // fails, so the race continues until both queries finished.
  loop {
    if has_addr(&slot4) {
      let _ = timeout(AAAA_HEAD_START, wait_slot(&notify, &slot6)).await;
      break;
    }
    if slot6.borrow().is_some() && slot4.borrow().is_some() {
      break;
    }
    notify.notified().await;
  }
  guard.stop();
  let out6 = slot6.borrow_mut().take();
  let out4 = slot4.borrow_mut().take();
  let mut err = None;
  let v6_li = match out6 {
    Some(Ok(addr_li)) => addr_li,
    Some(Err(fail)) => {
      err = Some(fail);
      AddrList::new()
    }
    None => AddrList::new(),
  };
  let v4_li = match out4 {
    Some(Ok(addr_li)) => addr_li,
    Some(Err(fail)) => {
      if err.is_none() {
        err = Some(fail);
      }
      AddrList::new()
    }
    None => AddrList::new(),
  };
  if v6_li.is_empty() && v4_li.is_empty() {
    return Err(err.unwrap_or(DnsError::NoRecord));
  }
  Ok((v6_li, v4_li))
}

/// Resolves `AAAA` and `A` together over the datagram path.
///
/// When `A` returns first the `AAAA` query gets [`AAAA_HEAD_START`] to catch up.
/// When `AAAA` returns first the `A` query keeps running, so its addresses stay
/// available as the IPv4 fallback if every IPv6 attempt fails. A family that
/// fails simply contributes an empty list, and an error is returned only when
/// both fail.
///
/// # Panics
///
/// Polling the returned future outside a core context panics, because the two
/// queries are spawned on the entered executor.
pub async fn race_resolve<D: UdpDriver + 'static, C: Clock + 'static>(
  resolver: &Resolver<D, C>,
  host: &str,
) -> Result<(AddrList, AddrList)> {
  race_resolve_pair(
    resolver,
    host,
    |resolver, host| async move { resolver.resolve(&host, QType::Aaaa).await },
    |resolver, host| async move { resolver.resolve(&host, QType::A).await },
  )
  .await
}

/// Runs one family query pair over [`race_resolve_with`].
///
/// The only difference between the datagram-only and the TCP-retrying race is
/// the method each family calls, so the clone-and-spawn shape lives here once.
async fn race_resolve_pair<D, C, Q6, Q4, Fut6, Fut4>(
  resolver: &Resolver<D, C>,
  host: &str,
  query6: Q6,
  query4: Q4,
) -> Result<(AddrList, AddrList)>
where
  D: UdpDriver + 'static,
  C: Clock + 'static,
  Q6: Fn(Resolver<D, C>, String) -> Fut6 + 'static,
  Fut6: Future<Output = Result<AddrList>> + 'static,
  Q4: Fn(Resolver<D, C>, String) -> Fut4 + 'static,
  Fut4: Future<Output = Result<AddrList>> + 'static,
{
  let resolver6 = resolver.clone();
  let resolver4 = resolver.clone();
  race_resolve_with(
    host,
    move |host: String| query6(resolver6.clone(), host),
    move |host: String| query4(resolver4.clone(), host),
  )
  .await
}

/// Resolves `AAAA` and `A` together with a TCP retry for truncated replies.
///
/// The dual-stack race is identical to [`race_resolve`]; each family only uses
/// [`Resolver::resolve_auto`] so a `TC=1` datagram retries the question over
/// TCP instead of losing the answer.
///
/// # Panics
///
/// Polling the returned future outside a core context panics.
#[cfg(feature = "tcp")]
pub async fn race_resolve_auto<D: UdpDriver + TcpDriver + 'static, C: Clock + 'static>(
  resolver: &Resolver<D, C>,
  host: &str,
) -> Result<(AddrList, AddrList)> {
  race_resolve_pair(
    resolver,
    host,
    |resolver, host| async move { resolver.resolve_auto(&host, QType::Aaaa).await },
    |resolver, host| async move { resolver.resolve_auto(&host, QType::A).await },
  )
  .await
}

/// Resolves `host` and races the resulting addresses with a caller-supplied
/// dial.
///
/// Both families are resolved at once, a truncated datagram reply retries over
/// TCP, the addresses are interleaved and `dial` runs once per address at
/// [`CONNECT_DELAY`] intervals. The first success wins and every pending attempt
/// is cancelled, so a losing probe drops whatever it owns instead of running in
/// the background.
///
/// # Errors
///
/// Returns the resolution failure, or the error of the race when every
/// connection attempt failed.
///
/// # Panics
///
/// Polling the returned future outside a core context panics.
#[cfg(feature = "tcp")]
pub async fn connect_happy_with<D, C, Conn, F, Fut>(
  resolver: &Resolver<D, C>,
  host: &str,
  port: u16,
  dial: F,
) -> IoResult<(Conn, SocketAddr)>
where
  D: UdpDriver + TcpDriver + 'static,
  C: Clock + 'static,
  Conn: 'static,
  F: FnMut(SocketAddr) -> Fut + 'static,
  Fut: Future<Output = IoResult<Conn>> + 'static,
{
  let (v6_li, v4_li) = race_resolve_auto(resolver, host)
    .await
    .map_err(IoError::from)?;
  // The race only returns with at least one address of one family, so the
  // interleaved list is never empty here.
  let addr_li = interleave_addr_li(&v6_li, &v4_li, port);
  // The winning attempt is the one that produced the connection, so pairing the
  // two here saves every caller from encoding the address in `Conn`.
  let mut dial = dial;
  race_connect(addr_li, CONNECT_DELAY, move |addr| {
    let attempt = dial(addr);
    async move { attempt.await.map(|conn| (conn, addr)) }
  })
  .await
  .map_err(IoError::from)
}

/// Resolves `host` and connects with Happy Eyeballs v2.
///
/// The name is resolved for both families, retrying a truncated UDP reply over
/// TCP, the addresses are interleaved and the winning stream is returned together
/// with the address that produced it.
///
/// # Errors
///
/// Returns the resolution failure, or the error of the race when every
/// connection attempt failed.
///
/// # Panics
///
/// Polling the returned future outside a core context panics.
#[cfg(feature = "tcp")]
pub async fn connect_happy<D: UdpDriver + TcpDriver + 'static, C: Clock + 'static>(
  resolver: &Resolver<D, C>,
  host: &str,
  port: u16,
) -> IoResult<(D::Sock, SocketAddr)> {
  let core = resolver.core().clone();
  // Return the owned wrapper from `dial` so a losing or cancelled racer drops it
  // and releases its probe socket through `OwnedSock::drop`; the winning handle
  // is unwrapped only after the race settles.
  let (sock, peer) = connect_happy_with(resolver, host, port, move |addr| {
    let core = core.clone();
    async move {
      let unbound =
        core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
      let sock = OwnedSock::new(core.clone(), unbound.adopt(core.driver())?);
      core.driver().tcp_connect(sock.sock(), addr).await?;
      Ok(sock)
    }
  })
  .await?;
  Ok((sock.into_parts().1, peer))
}
