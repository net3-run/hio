//! Cancel and deadline-removal queues drained before each wait turn.

use super::*;

/// Moves queued cancellation identifiers into the submission ring.
pub(crate) fn queue_cancel_li(inner: &mut DriverInner) {
  // Cancellations have no ordering dependency, so the queue is consumed from
  // the back in place; the vector keeps its capacity for the next burst.
  while inner.ring.sq_free() > 0 {
    let Some(udata) = inner.cancel_li.pop() else {
      break;
    };
    let sqe = Sqe::prep_cancel_user_data(udata, UDATA_CANCEL, inner.ring.cqe_skip());
    inner.ring.push_sqe_known(sqe);
  }
}

/// Moves queued standalone-deadline removals into the submission ring.
///
/// Mirrors [`queue_cancel_li`]: every removal names the armed entry by its
/// `user_data`, and an entry that does not fit stays queued for the next flush
/// instead of being dropped.
pub(crate) fn queue_timeout_remove_li(inner: &mut DriverInner) {
  // Removals are independent too, so the queue is drained in place from the
  // back and keeps its allocation between bursts.
  while inner.ring.sq_free() > 0 {
    let Some(tag) = inner.timeout_remove_li.pop() else {
      break;
    };
    let sqe = Sqe::prep_timeout_remove(tag, UDATA_CANCEL);
    inner.ring.push_sqe_known(sqe);
  }
}

/// Pushes the cancel backlog and submits until the queue drains.
///
/// Returns how many entries the kernel accepted. A ring that stops accepting
/// entries keeps the remainder queued for the next turn instead of spinning.
pub(crate) fn flush_cancel_li(inner: &mut DriverInner) -> IoResult<usize> {
  let mut submitted = 0;
  loop {
    queue_cancel_li(inner);
    if inner.cancel_li.is_empty() {
      break;
    }
    let pushed = inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
    if pushed == 0 {
      return Ok(submitted);
    }
    submitted += pushed;
  }
  // Entries that fit in the free slots are only staged above, so this final
  // submission is what puts every queued cancel and every staged user entry
  // into the kernel instead of leaving them in the userspace queue.
  submitted += inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
  Ok(submitted)
}

/// Submits a blanket cancel after making room for it.
///
/// Reports whether the entry was queued, so teardown can send at most one and
/// never resubmit it after every completion it already covers.
pub(crate) fn push_cancel_any(inner: &mut DriverInner) -> bool {
  if (inner.slab.live_slot_cnt() == 0 && !inner.has_armed_recv()) || inner.ring.sq_free() == 0 {
    return false;
  }
  if inner
    .ring
    .push_sqe(Sqe::prep_cancel_any(UDATA_CANCEL))
    .is_err()
  {
    return false;
  }
  let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
  true
}
