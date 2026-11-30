//! Deferred interest and release queues of the epoll loop.

#[cfg(any(feature = "net", feature = "watch"))]
use super::*;

/// Read interest every adopted socket registers.
///
/// Errors and hang-ups are always reported, so only the two data directions and
/// the peer half-close need to be requested. The read side is edge-triggered
/// unless the loop opted out with `HIO_EPOLL_ET=0`.
#[cfg(feature = "net")]
#[inline]
pub(super) fn sock_interest(et_read: bool) -> u32 {
  let base = EPOLLIN as u32 | EPOLLRDHUP as u32;
  if et_read { base | EPOLLET as u32 } else { base }
}

/// Write interest, armed only while a writer is parked.
///
/// Level-triggered `EPOLLOUT` is true for almost every socket, so registering it
/// with the read interest would keep `epoll_wait` from ever sleeping. It stays
/// level-triggered even when the read side is edge-triggered.
#[cfg(feature = "net")]
pub(super) const WRITE_INTEREST: u32 = EPOLLOUT as u32;

/// Whether this loop registers socket read interests as edge-triggered.
///
/// `HIO_EPOLL_ET=0` opts out at runtime for a kernel or workload that needs the
/// level-triggered contract. The answer is read once when the loop is built, so
/// no wait or dispatch path ever consults the environment.
#[cfg(feature = "net")]
pub(super) fn read_et_enabled() -> bool {
  match env::var_os("HIO_EPOLL_ET") {
    Some(value) => value != "0",
    None => true,
  }
}

thread_local! {
  /// Interest changes that could not borrow a loop from inside its own turn.
  #[cfg(feature = "net")]
  pub(super) static DEFER_INTEREST_LI: RefCell<Vec<DeferredInterest>> = const { RefCell::new(Vec::new()) };
  /// Slot releases whose loop was borrowed when the handle dropped.
  #[cfg(feature = "net")]
  pub(super) static DEFER_RELEASE_LI: RefCell<Vec<DeferredRelease>> = const { RefCell::new(Vec::new()) };
  /// Mount watch releases whose loop was borrowed when the handle dropped.
  ///
  /// The descriptor travels with the slot, so it stays open until the queued
  /// release actually removes the interest.
  #[cfg(feature = "watch")]
  pub(super) static DEFER_MOUNT_LI: RefCell<Vec<DeferredMountRelease>> = const { RefCell::new(Vec::new()) };
  /// Watch registration releases whose loop was borrowed when the guard
  /// dropped, such as a future dropped from inside one of its completions.
  #[cfg(feature = "watch")]
  pub(super) static DEFER_WATCH_LI: RefCell<Vec<DeferredWatchRelease>> = const { RefCell::new(Vec::new()) };
}

/// One queued write-interest change: owning loop and slot.
///
/// The descriptor is looked up from the live slot when the entry is drained, so
/// a change queued for a socket that was released in the meantime is dropped
/// instead of touching a reused descriptor number.
#[cfg(feature = "net")]
pub(super) struct DeferredInterest {
  /// Loop that queued the change.
  pub(super) owner: Weak<RefCell<DriverInner>>,
  /// Slot whose interest the change addresses.
  pub(super) key: ReadyKey,
  /// Whether the writable interest is armed or dropped.
  pub(super) on: bool,
}

/// One queued slot release: owning loop, slot and descriptor.
///
/// The descriptor stays open until the kernel registration and the slot are
/// gone, so no later adoption can reuse its number under a stale interest.
#[cfg(feature = "net")]
pub(super) struct DeferredRelease {
  /// Loop that queued the release.
  pub(super) owner: Weak<RefCell<DriverInner>>,
  /// Slot the release frees.
  pub(super) key: ReadyKey,
  /// Descriptor that stays open until the release runs.
  pub(super) fd: OwnedFd,
}

/// Queues one writable-interest change for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_write_interest(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, on: bool) {
  DEFER_INTEREST_LI.with(|li| {
    li.borrow_mut().push(DeferredInterest {
      owner: owner.clone(),
      key,
      on,
    })
  });
}

/// Queues one slot release for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_release(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
  DEFER_RELEASE_LI.with(|li| {
    li.borrow_mut().push(DeferredRelease {
      owner: owner.clone(),
      key,
      fd,
    })
  });
}

/// One queued mount watch release: owning loop, slot and descriptor.
#[cfg(feature = "watch")]
type DeferredMountRelease = (Weak<RefCell<DriverInner>>, ReadyKey, Rc<OwnedFd>);

/// One queued watch registration release: owning loop, token and descriptor.
///
/// The descriptor is only a number here because the caller keeps it open for
/// the whole registration; the queued release removes the interest by token.
#[cfg(feature = "watch")]
type DeferredWatchRelease = (Weak<RefCell<DriverInner>>, u64, RawFd);

/// Queues one mount watch release for the next turn of its owning loop.
///
/// The owning loop travels with the entry, so a loop that drains the queue
/// never removes a slot of another driver that happens to share the thread.
#[cfg(feature = "watch")]
pub(crate) fn defer_mount_release(
  owner: Weak<RefCell<DriverInner>>,
  slot: ReadyKey,
  fd: Rc<OwnedFd>,
) {
  DEFER_MOUNT_LI.with(|li| li.borrow_mut().push((owner, slot, fd)));
}

/// Queues one watch registration release for the next turn of its loop.
#[cfg(feature = "watch")]
pub(crate) fn defer_watch_release(owner: Weak<RefCell<DriverInner>>, token: u64, fd: RawFd) {
  DEFER_WATCH_LI.with(|li| li.borrow_mut().push((owner, token, fd)));
}
