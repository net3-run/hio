//! Completion reaping, the blocking wait turn and the cancel/removal queues.
//!
//! Every published completion is matched against the slot table, the internal
//! wake poll and the multishot pumps; the wait helper also stages those entries
//! so one `io_uring_enter` publishes them together.

use super::*;

/// Handles CQE side effects when the slot was abandoned by a dropped future.
#[cfg(any(feature = "net", feature = "fs", feature = "tcp", feature = "uds"))]
#[cold]
#[inline(never)]
fn handle_orphan_cqe(
  slot: &InFlightSlot,
  key: SlotKey,
  cqe: &Cqe,
  #[cfg(any(feature = "net", feature = "fs"))] close_orphan_li: &mut Vec<(SlotKey, RawFd)>,
  #[cfg(feature = "tcp")] pbuf_ring_li: &[Weak<PbufRing>],
) {
  #[cfg(not(any(feature = "net", feature = "fs", feature = "tcp", feature = "uds")))]
  let _ = (slot, key, cqe);
  #[cfg(any(feature = "net", feature = "fs"))]
  if slot.kind() == OP_CLOSE {
    // An abandoned close landed. A recoverable error means the kernel left
    // the descriptor open, so the loop closes it here instead of leaking it;
    // the tracking entry leaves the table in every outcome.
    if let Some(pos) = close_orphan_li
      .iter()
      .position(|(tracked, _)| *tracked == key)
    {
      let (_, fd) = close_orphan_li.swap_remove(pos);
      if cqe.res < 0 && close_recoverable(-cqe.res) {
        // SAFETY: the kernel reported a recoverable close error, so `fd` is
        // still open and this loop is its only owner.
        unsafe { drop(OwnedFd::from_raw_fd(fd)) };
      }
    }
    return;
  }
  #[cfg(any(feature = "tcp", feature = "uds"))]
  if slot.kind() == OP_ACCEPT && cqe.res >= 0 && cqe.flag & IORING_CQE_F_NOTIF == 0 {
    // An orphaned accept landed after its future vanished; close the fresh
    // socket descriptor instead of leaking it.
    // SAFETY: `cqe.res` was just opened by the completed accept entry and
    // has no other owner.
    unsafe { drop(OwnedFd::from_raw_fd(cqe.res)) };
    return;
  }
  #[cfg(feature = "fs")]
  if slot.kind() == OP_OPENAT && cqe.res >= 0 && cqe.flag & IORING_CQE_F_NOTIF == 0 {
    // An orphaned open landed after its future vanished; close the fresh
    // file descriptor instead of leaking it.
    // SAFETY: `cqe.res` was just opened by the completed openat entry and
    // has no other owner.
    unsafe { drop(OwnedFd::from_raw_fd(cqe.res)) };
    return;
  }
  #[cfg(feature = "tcp")]
  if slot.kind() == OP_RECV
    && cqe.flag & IORING_CQE_F_BUFFER != 0
    && cqe.flag & IORING_CQE_F_BUF_MORE == 0
    && cqe.flag & IORING_CQE_F_NOTIF == 0
  {
    // An orphaned provided-buffer receive selected a block the vanished
    // future can no longer hand back, so the block returns to its ring
    // here. A partially consumed block is still owned by the kernel and
    // must stay in the ring until its last completion.
    let bgid = slot.aux();
    let bid = (cqe.flag >> IORING_CQE_BUFFER_SHIFT) as u16;
    if let Some(pbuf) = pbuf_ring_li
      .iter()
      .filter_map(Weak::upgrade)
      .find(|pbuf| pbuf.bgid() == bgid)
    {
      pbuf.recycle_bid(bid);
    }
  }
}

/// Disjoint borrows one completion pass threads through each slot update.
struct CqeApplyCtx<'a> {
  slab: &'a mut PagedSlab,
  deferred_raw_li: &'a mut DeferredRaw,
  deferred_live_cnt: &'a mut usize,
  #[cfg(any(feature = "net", feature = "fs"))]
  close_orphan_li: &'a mut Vec<(SlotKey, RawFd)>,
  #[cfg(feature = "tcp")]
  pbuf_ring_li: &'a [Weak<PbufRing>],
  waker_li: &'a mut Vec<Waker>,
  release_raw_li: &'a mut Vec<Box<dyn Any>>,
}

/// Applies one user completion to its slot and records a wake-up.
///
/// Reports whether the completion named a live slot; a late entry whose slot
/// was already released is not a completion this loop delivered.
fn apply_cqe(ctx: &mut CqeApplyCtx<'_>, cqe: Cqe) -> bool {
  let key = SlotKey::decode(cqe.user_data);
  let action = match ctx.slab.get_checked_mut(key) {
    Some(slot) => {
      #[cfg(any(feature = "net", feature = "fs", feature = "tcp", feature = "uds"))]
      if slot.state() == SlotState::Orphan {
        handle_orphan_cqe(
          slot,
          key,
          &cqe,
          #[cfg(any(feature = "net", feature = "fs"))]
          ctx.close_orphan_li,
          #[cfg(feature = "tcp")]
          ctx.pbuf_ring_li,
        );
      }
      if cqe.flag & IORING_CQE_F_NOTIF != 0 {
        slot.complete_notif()
      } else {
        let more = cqe.flag & IORING_CQE_F_MORE != 0;
        slot.complete(cqe.res, cqe.flag, more)
      }
    }
    None => return false,
  };
  match action {
    CompleteAction::Wake(waker) => ctx.waker_li.push(waker),
    CompleteAction::ReleaseSlot => {
      ctx.slab.free(key);
      // A token deferred while the kernel still read the slot overlay is now
      // free to drop, but only after the caller leaves the cell borrow.
      take_deferred_raw(
        ctx.deferred_raw_li,
        ctx.deferred_live_cnt,
        key,
        ctx.release_raw_li,
      );
    }
    CompleteAction::None => {}
  }
  true
}

/// Applies the internal completion of the wake poll.
///
/// Reports whether the descriptor poll fired, so the caller can count a real
/// event-descriptor wake instead of a rejected or closing poll.
fn apply_wake_cqe(wake: &UringWake, armed: &mut bool, multi: &mut bool, cqe: Cqe) -> bool {
  if cqe.res < 0 {
    // A rejected multishot poll means this kernel only knows the single-shot
    // form, which the next turn arms instead.
    if cqe.res == -libc::EINVAL {
      *multi = false;
    }
    *armed = false;
    return false;
  }
  drain_event_fd(wake.event_fd());
  // A single-shot poll ends with its one event; the multishot form stays armed.
  if cqe.flag & IORING_CQE_F_MORE == 0 {
    *armed = false;
  }
  true
}

/// Moves every deferred token of `key` into `release_raw_li`.
///
/// The caller drops `release_raw_li` only after the driver cell borrow ends, so
/// a token destructor may re-enter the driver. The live count mirrors
/// [`DriverInner::defer_raw`], which raised it when the token entered.
fn take_deferred_raw(
  deferred_raw_li: &mut DeferredRaw,
  deferred_live_cnt: &mut usize,
  key: SlotKey,
  release_raw_li: &mut Vec<Box<dyn Any>>,
) {
  if let Some(raw) = deferred_raw_li
    .get_mut(key.idx as usize)
    .and_then(Option::take)
  {
    *deferred_live_cnt -= 1;
    release_raw_li.push(raw);
  }
}

/// Consumes every published completion and reports the user completions seen.
pub(super) fn reap(
  inner: &mut DriverInner,
  waker_li: &mut Vec<Waker>,
  release_raw_li: &mut Vec<Box<dyn Any>>,
) -> usize {
  #[cfg(feature = "tcp")]
  let pbuf_ring_li = &inner.pbuf_ring_li;
  let DriverInner {
    ring,
    slab,
    deferred_raw_li,
    deferred_live_cnt,
    wake,
    wake_armed,
    wake_poll_multi,
    msg_wake_cnt,
    event_wake_cnt,
    #[cfg(any(feature = "tcp", feature = "uds"))]
    accept_slab,
    #[cfg(any(feature = "tcp", feature = "uds"))]
    accept_need_arm_li,
    #[cfg(any(feature = "tcp", feature = "uds"))]
    cancel_li,
    #[cfg(feature = "tcp")]
    recv_slab,
    #[cfg(feature = "tcp")]
    recv_need_arm_li,
    #[cfg(all(feature = "udp", feature = "tcp"))]
    recvmsg_slab,
    #[cfg(all(feature = "udp", feature = "tcp"))]
    recvmsg_need_arm_li,
    #[cfg(all(feature = "udp", feature = "tcp"))]
    recvmsg_multi_off,
    #[cfg(feature = "tcp")]
    fd_slab,
    link_ts,
    #[cfg(any(feature = "net", feature = "fs"))]
    close_orphan_li,
    ..
  } = inner;
  let mut ctx = CqeApplyCtx {
    slab,
    deferred_raw_li,
    deferred_live_cnt,
    #[cfg(any(feature = "net", feature = "fs"))]
    close_orphan_li,
    #[cfg(feature = "tcp")]
    pbuf_ring_li,
    waker_li,
    release_raw_li,
  };
  let mut done = 0usize;
  ring.drain_cqe(|cqe| {
    // Dispatch is ordered so a tag below the linked-deadline base always
    // resolves through the slot table first: the internal tags and the accept
    // range sit below every packed slot key, while the deadline and multishot
    // receive ranges live above it (the disjointness is pinned by the
    // assertions in `wake`).
    let udata = cqe.user_data;
    if udata < UDATA_LINK_BASE {
      match udata {
        UDATA_WAKE_POLL => {
          if apply_wake_cqe(wake, wake_armed, wake_poll_multi, cqe) {
            *event_wake_cnt += 1;
          }
        }
        UDATA_MSG_RING_DST => *msg_wake_cnt += 1,
        // Internal entries carry no slot and never count as user completions.
        UDATA_CANCEL | UDATA_MSG_RING_SRC => {}
        #[cfg(any(feature = "tcp", feature = "uds"))]
        udata if (UDATA_ACCEPT_BASE..=UDATA_ACCEPT_MAX).contains(&udata) => {
          if apply_completion(
            accept_slab,
            accept_need_arm_li,
            cancel_li,
            cqe,
            ctx.waker_li,
          ) {
            done += 1;
          }
        }
        _ => {
          if apply_cqe(&mut ctx, cqe) {
            done += 1;
          }
        }
      }
    } else if udata <= UDATA_LINK_MAX {
      // A deadline entry reports only that the kernel finished with its
      // timespec. An expiry is recorded so the request it cancelled can report a
      // timeout instead of a bare cancellation, and the slot stays reserved
      // until that request consumes the record; every other result releases the
      // slot right away.
      link_ts.complete(udata, deadline_expired(cqe.res));
    } else {
      #[cfg(feature = "tcp")]
      if (UDATA_RECV_BASE..=UDATA_RECV_MAX).contains(&udata)
        && apply_recv_completion(
          recv_slab,
          recv_need_arm_li,
          cancel_li,
          fd_slab,
          cqe,
          ctx.waker_li,
        )
      {
        done += 1;
      }
      #[cfg(all(feature = "udp", feature = "tcp"))]
      if (UDATA_RECVMSG_BASE..=UDATA_RECVMSG_MAX).contains(&udata)
        && apply_recvmsg_completion(
          recvmsg_slab,
          RecvmsgQueue {
            need_arm_li: recvmsg_need_arm_li,
            cancel_li,
          },
          fd_slab,
          recvmsg_multi_off,
          cqe,
          ctx.waker_li,
        )
      {
        done += 1;
      }
    }
  });
  done
}

/// Wakes every task whose operation completed, emptying the scratch list.
pub(super) fn wake_task_li(waker_li: &mut Vec<Waker>) {
  for waker in waker_li.drain(..) {
    waker.wake();
  }
}

/// Latches pending signal deliveries, skipping the scan when no handle watches.
#[cfg(feature = "signal")]
pub(super) fn drain_signal(inner: &mut DriverInner, waker_li: &mut Vec<Waker>) -> usize {
  // A loop without a watch pays no state borrow on its hot turn; the cache is
  // refreshed whenever a watch is armed or released and revalidated here.
  if !inner.signal_armed {
    return 0;
  }
  let mut state = inner.signal.borrow_mut();
  let hit = if state.is_armed() {
    state.drain(waker_li)
  } else {
    0
  };
  let armed = state.is_armed();
  // The borrow must end before the cache field is assigned.
  drop(state);
  inner.signal_armed = armed;
  hit
}

/// Runs one submit-and-wait turn while the caller holds the cell borrow.
///
/// Splitting this out of [`IoDriver::submit_wait`] keeps every early error
/// inside the borrow, so the collected wakers and deferred tokens are still
/// released after the borrow ends.
pub(super) fn submit_wait_inner(
  inner: &mut DriverInner,
  timeout: Option<Duration>,
  waker_li: &mut Vec<Waker>,
  release_raw_li: &mut Vec<Box<dyn Any>>,
) -> IoResult<usize> {
  let wake_before = inner.msg_wake_cnt + inner.event_wake_cnt;
  // Only enter when a cancel or a removal actually needs the kernel, so a wait
  // without pending work pays no extra submission.
  if !inner.cancel_li.is_empty() || !inner.timeout_remove_li.is_empty() {
    queue_cancel_li(inner);
    queue_timeout_remove_li(inner);
    while !inner.cancel_li.is_empty() || !inner.timeout_remove_li.is_empty() {
      let pushed = inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
      if pushed == 0 {
        break;
      }
      queue_cancel_li(inner);
      queue_timeout_remove_li(inner);
    }
  }
  // A listener or managed pool may have parked on its multishot entry since
  // the last turn, so the entry is staged here and submitted by the same enter
  // that blocks.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  inner.pump_multi_accept();
  #[cfg(feature = "tcp")]
  inner.pump_multi_recv();
  #[cfg(all(feature = "udp", feature = "tcp"))]
  inner.pump_multi_recvmsg(waker_li);
  let mut done = reap(inner, waker_li, release_raw_li);
  // A delivery already latched before this turn must not be followed by a
  // sleep that would delay the task waiting for it.
  #[cfg(feature = "signal")]
  let sig_hit_pre = drain_signal(inner, waker_li);
  #[cfg(not(feature = "signal"))]
  let sig_hit_pre = 0usize;
  let zero_timeout = timeout.is_some_and(|dur| dur.is_zero());
  // Stage the wake poll without its own enter: the blocking enter below
  // submits it together with every staged user entry in one syscall.
  if !zero_timeout && done == 0 && !inner.wake_armed {
    arm_wake_poll(inner);
  }
  // A wake that landed while reaping must turn the sleep into a non-blocking
  // turn, as must any already-published completion.
  let wake_fired = inner.msg_wake_cnt + inner.event_wake_cnt > wake_before;
  let can_block = done == 0
    && !wake_fired
    && !zero_timeout
    && inner.ring.cq_ready() == 0
    && inner.wake_armed
    && sig_hit_pre == 0;
  // Only a turn that may sleep needs the idle transition, and a notification
  // that raced with it forces this turn to stay awake.
  let notified = can_block && inner.wake.reset_to_idle();
  // A turn may publish new entries or sleep, so a final reap is only skipped
  // when the branch below proved that no completion can have appeared since
  // its own reap.
  let mut tail_reap = true;
  if can_block && !notified {
    let res = inner.ring.submit_and_wait(1, timeout);
    // Senders that see the loop awake skip the descriptor entirely.
    inner.wake.set_awake();
    if let Err(err) = res {
      // No enter error cancels the wake poll: a consumed entry is armed in the
      // kernel or already completed (its completion is reaped on a later turn,
      // always before the next arm), and an unconsumed one stays staged in the
      // submission queue for the next flush. Clearing the flag here could stage
      // a second poll on the same descriptor and deliver duplicate wakes, so
      // the flag survives every error, like the interrupted case.
      if err.raw_os_error() != Some(libc::EINTR) {
        return Err(err);
      }
    }
    done += reap(inner, waker_li, release_raw_li);
    // A kernel without multishot rejected the armed poll with `-EINVAL`
    // instead of blocking; the single-shot form is armed and blocked on so a
    // single blocking call still waits. A real wake is not a rejection, so a
    // poll that fired during the wait never seeds a duplicate.
    if done == 0
      && inner.msg_wake_cnt + inner.event_wake_cnt == wake_before
      && !inner.wake_armed
      && !inner.wake_poll_multi
    {
      arm_wake_poll(inner);
      // A delivery that landed during the fallback wait must not be followed
      // by a second sleep, so harvest it before deciding to block again.
      #[cfg(feature = "signal")]
      let sig_hit_fb = drain_signal(inner, waker_li);
      #[cfg(not(feature = "signal"))]
      let sig_hit_fb = 0usize;
      done += sig_hit_fb;
      // Only an armed single-shot poll with no delivered signal may block; a
      // raced notification turns the idle transition into a no-sleep turn.
      let may_block = sig_hit_fb == 0 && inner.wake_armed;
      let notified_fb = may_block && inner.wake.reset_to_idle();
      if may_block && !notified_fb {
        let res = inner.ring.submit_and_wait(1, timeout);
        inner.wake.set_awake();
        if let Err(err) = res {
          // As above: the armed poll survives the failed enter, whether it is
          // still staged or already live in the kernel.
          if err.raw_os_error() != Some(libc::EINTR) {
            return Err(err);
          }
        }
      } else {
        if notified_fb {
          // A notification raced with the retry; keep the newly armed poll and
          // publish it without sleeping.
          inner.wake.set_awake();
        }
        // Flush the armed single-shot poll or staged entries without sleeping.
        if inner.ring.sq_unflushed() > 0
          || inner.ring.sq_pending() > 0
          || inner.ring.needs_cq_flush()
        {
          inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
        }
      }
    } else {
      // The blocking enter and the reap above drained every completion, and
      // this branch submits nothing afterwards, so a second scan would only
      // walk an empty queue.
      tail_reap = false;
    }
  } else {
    if can_block {
      // A notification raced with the idle transition, so this turn must
      // handle it without sleeping.
      inner.wake.set_awake();
    }
    // A non-blocking turn still publishes staged entries and flushes an
    // overflowed completion queue the kernel asked about, whatever the timeout.
    if inner.ring.sq_unflushed() > 0
      || inner.ring.sq_pending() > 0
      || (zero_timeout || inner.ring.needs_cq_flush())
    {
      inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
    }
  }
  let reaped = if tail_reap {
    done + reap(inner, waker_li, release_raw_li)
  } else {
    done
  };
  // The blocking wait may have been interrupted by a signal, so latch it
  // before the wakers leave the cell borrow.
  #[cfg(feature = "signal")]
  let tail_hit = drain_signal(inner, waker_li);
  #[cfg(not(feature = "signal"))]
  let tail_hit = 0usize;
  // Every delivery this turn latched counts as harvested work, so a caller
  // waiting on signal alone does not treat the turn as idle.
  Ok(reaped + sig_hit_pre + tail_hit)
}

/// Releases an oversized scratch buffer once idle reclamation runs.
pub(super) fn shrink_scratch(inner: &mut DriverInner) {
  #[cfg(any(feature = "fs", feature = "tcp"))]
  inner.scratch.borrow_mut().trim();
  #[cfg(feature = "fs")]
  if inner.aux_live_li.is_empty() && inner.aux_live_li.capacity() > SCRATCH_KEEP {
    inner.aux_live_li = Vec::new();
  }
  // The deferral table grows to the highest slot index ever used; once no token
  // waits in it, the whole allocation can go.
  if inner.deferred_raw_li.capacity() > SCRATCH_KEEP && inner.deferred_live_cnt == 0 {
    inner.deferred_raw_li = Vec::new();
  }
}

/// Moves queued cancellation identifiers into the submission ring.
pub(crate) fn queue_cancel_li(inner: &mut DriverInner) {
  if inner.cancel_li.is_empty() {
    return;
  }
  let key_li = take(&mut inner.cancel_li);
  let mut tail = Vec::new();
  let mut full = false;
  for udata in key_li {
    if full || inner.ring.sq_free() == 0 {
      tail.push(udata);
      continue;
    }
    let sqe = Sqe::prep_cancel_user_data(udata, UDATA_CANCEL, inner.ring.cqe_skip());
    if inner.ring.push_sqe(sqe).is_err() {
      full = true;
      tail.push(udata);
    }
  }
  inner.cancel_li = tail;
}

/// Moves queued standalone-deadline removals into the submission ring.
///
/// Mirrors [`queue_cancel_li`]: every removal names the armed entry by its
/// `user_data`, and an entry that does not fit stays queued for the next flush
/// instead of being dropped.
pub(super) fn queue_timeout_remove_li(inner: &mut DriverInner) {
  if inner.timeout_remove_li.is_empty() {
    return;
  }
  let tag_li = take(&mut inner.timeout_remove_li);
  let mut tail = Vec::new();
  let mut full = false;
  for tag in tag_li {
    if full || inner.ring.sq_free() == 0 {
      tail.push(tag);
      continue;
    }
    let sqe = Sqe::prep_timeout_remove(tag, UDATA_CANCEL);
    if inner.ring.push_sqe(sqe).is_err() {
      full = true;
      tail.push(tag);
    }
  }
  inner.timeout_remove_li = tail;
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

/// Arms the internal poll on the event descriptor when it is not armed.
fn arm_wake_poll(inner: &mut DriverInner) {
  if inner.wake_armed {
    return;
  }
  if inner.ring.sq_free() == 0 {
    let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
  }
  if inner.ring.sq_free() == 0 {
    return;
  }
  let fd = inner.wake.event_fd();
  let sqe = if inner.wake_poll_multi {
    Sqe::prep_poll_in_multi(fd, UDATA_WAKE_POLL)
  } else {
    Sqe::prep_poll_in(fd, UDATA_WAKE_POLL)
  };
  if inner.ring.push_sqe(sqe).is_ok() {
    inner.wake_armed = true;
  }
}

/// Submits a blanket cancel after making room for it.
///
/// Reports whether the entry was queued, so teardown can send at most one and
/// never resubmit it after every completion it already covers.
pub(super) fn push_cancel_any(inner: &mut DriverInner) -> bool {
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
