//! Readiness wait and event dispatch of the epoll loop.

#[cfg(any(feature = "net", feature = "watch"))]
use super::defer::*;
use super::*;

impl EpollDriver {
  /// Waits for readiness and dispatches every event of the turn.
  pub(super) fn wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    // Deferred interest changes are applied under the borrow, then the hooks
    // are upgraded and run after it ended: a hook may drain a pool whose
    // payload destructors enter this driver again.
    // Wakers of released mount slots leave the loop borrow here, before their
    // destructors can re-enter the driver.
    #[cfg(feature = "watch")]
    let mut released_waker_li = Vec::new();
    // Wakers released by a rejected deferred interest change; they run after
    // the loop borrow so a woken task may enter the driver again.
    #[cfg(feature = "net")]
    let mut deferred_waker_li = Vec::new();
    // Queues are thread-local, so every queue entry names the loop that owns
    // it: another loop of this thread must never drain or remove its slots.
    // A clean turn owns no queued entry, so it pays no weak downgrade and no
    // queue borrow; the scan only tells whether a drain is worth entering.
    #[cfg(any(feature = "net", feature = "watch"))]
    let mut defer_pending = false;
    #[cfg(feature = "net")]
    {
      defer_pending |= !DEFER_INTEREST_LI.with(|li| li.borrow().is_empty());
      defer_pending |= !DEFER_RELEASE_LI.with(|li| li.borrow().is_empty());
    }
    #[cfg(feature = "watch")]
    {
      defer_pending |= !DEFER_MOUNT_LI.with(|li| li.borrow().is_empty());
      defer_pending |= !DEFER_WATCH_LI.with(|li| li.borrow().is_empty());
    }
    #[cfg(any(feature = "net", feature = "watch"))]
    let me = defer_pending.then(|| Rc::downgrade(&self.inner));
    let (raced, live_li) = {
      let mut inner = self.inner.borrow_mut();
      #[cfg(any(feature = "net", feature = "watch"))]
      if let Some(me) = &me {
        #[cfg(feature = "net")]
        if !DEFER_INTEREST_LI.with(|li| li.borrow().is_empty()) {
          DEFER_INTEREST_LI.with(|li| {
            let mut queue = li.borrow_mut();
            let mut keep_li = Vec::new();
            for entry in queue.drain(..) {
              if !entry.owner.ptr_eq(me) {
                keep_li.push(entry);
                continue;
              }
              // The descriptor comes from the live slot, so a change queued for a
              // socket that was released before this turn is dropped instead of
              // touching a reused descriptor number.
              if let Some(ready) = inner.reactor.ready.lookup(entry.key) {
                let fd = ready.raw_fd();
                if fd >= 0 {
                  match inner.set_write_interest(entry.key, fd, entry.on) {
                    Ok(()) => {
                      if entry.on {
                        ready.mark_write_armed();
                      } else {
                        ready.mark_write_disarmed();
                      }
                    }
                    Err(err) => {
                      // A failed arm leaves no interest behind; a failed drop
                      // keeps the armed flag so the next writable report retries
                      // the removal instead of busy-looping on an interest the
                      // kernel still holds.
                      if entry.on {
                        ready.mark_write_disarmed();
                      }
                      ready.note_interest_error(
                        err.raw_os_error().unwrap_or(EBADF),
                        &mut deferred_waker_li,
                      );
                    }
                  }
                }
              }
            }
            if !keep_li.is_empty() {
              queue.extend(keep_li);
            }
          });
        }
        #[cfg(feature = "net")]
        if !DEFER_RELEASE_LI.with(|li| li.borrow().is_empty()) {
          DEFER_RELEASE_LI.with(|li| {
            let mut queue = li.borrow_mut();
            let mut keep_li = Vec::new();
            for entry in queue.drain(..) {
              if !entry.owner.ptr_eq(me) {
                keep_li.push(entry);
                continue;
              }
              // The kernel registration and the slot leave first, and only then
              // is the descriptor dropped: its number must stay taken until no
              // stale interest points at it anymore.
              inner.unregister_sock(entry.key, entry.fd.as_raw_fd());
              drop(entry.fd);
            }
            if !keep_li.is_empty() {
              queue.extend(keep_li);
            }
          });
        }
        #[cfg(feature = "watch")]
        if !DEFER_MOUNT_LI.with(|li| li.borrow().is_empty()) {
          // A release queued by a handle of another loop stays in the queue, so
          // this loop never removes a slot that belongs to a different driver.
          let pending_li = DEFER_MOUNT_LI.with(|li| take(&mut *li.borrow_mut()));
          let mut keep_li = Vec::new();
          for (owner, slot, fd) in pending_li {
            if owner.ptr_eq(me) {
              inner.unregister_fd(fd.as_raw_fd());
              if let Some(waker) = inner.mount.remove(slot) {
                released_waker_li.push(waker);
              }
            } else {
              keep_li.push((owner, slot, fd));
            }
          }
          if !keep_li.is_empty() {
            DEFER_MOUNT_LI.with(|li| li.borrow_mut().extend(keep_li));
          }
        }
        #[cfg(feature = "watch")]
        if !DEFER_WATCH_LI.with(|li| li.borrow().is_empty()) {
          // A guard that dropped while this loop was borrowed queued its
          // registration here; the interest and the slot leave under one borrow,
          // and the waker runs after it.
          let pending_li = DEFER_WATCH_LI.with(|li| take(&mut *li.borrow_mut()));
          let mut keep_li = Vec::new();
          for (owner, token, fd) in pending_li {
            if owner.ptr_eq(me) {
              inner.unregister_fd(fd);
              if let Some(slot) = inner.watch.remove(token) {
                released_waker_li.extend(slot.waker);
              }
            } else {
              keep_li.push((owner, token, fd));
            }
          }
          if !keep_li.is_empty() {
            DEFER_WATCH_LI.with(|li| li.borrow_mut().extend(keep_li));
          }
        }
      }
      (self.wake.reset_to_idle(), inner.aux.take_live())
    };
    #[cfg(feature = "watch")]
    drop(released_waker_li);
    #[cfg(feature = "net")]
    wake_li(&mut deferred_waker_li);
    let aux_before: usize = live_li.iter().map(|hook| hook.drain()).sum();
    self.inner.borrow_mut().aux.give_back(live_li);
    // A delivery latched before this turn must not be followed by a sleep that
    // would delay the task waiting for it, so the turn ends without a kernel
    // wait. The drain runs outside the loop borrow, and the wakers run after
    // the signal state borrow ended, so a woken task may enter the loop again.
    #[cfg(feature = "signal")]
    if self.signal_armed.get() {
      let mut waker_li = Vec::new();
      let hit = self.drain_signal(&mut waker_li);
      if hit != 0 {
        wake_li(&mut waker_li);
        self.wake.set_awake();
        return Ok(hit);
      }
    }
    // A notification that raced with the idle transition must not be slept
    // through, so the turn degrades to a non-blocking harvest.
    let wait_timeout = if aux_before != 0 || raced {
      Some(Duration::ZERO)
    } else {
      timeout
    };
    // The wait needs only the descriptor and the event batch, so the loop is
    // released before the kernel parks this core instead of staying borrowed
    // for the whole sleep. The batch leaves the loop as well, so the bodies
    // that apply an event may borrow it mutably; it is put back once every
    // event of the turn has been dispatched.
    let (ep_fd, mut event_li) = {
      let mut inner = self.inner.borrow_mut();
      (inner.ep_fd.as_raw_fd(), take(&mut inner.event_li))
    };
    let cap = event_li.len();
    let n = loop {
      match self.wait_once(ep_fd, &mut event_li, wait_timeout) {
        Ok(n) => break n,
        Err(err) if err.raw_os_error() == Some(EINTR) => continue,
        Err(err) => {
          // The loop was marked idle before the call, so it must end the turn
          // running: an error must never leave the flag asleep outside the
          // `IDLE -> NOTIFIED -> AWAKE` cycle every sender relies on. The
          // event batch goes back too, so the next turn harvests into it.
          self.inner.borrow_mut().event_li = event_li;
          self.wake.set_awake();
          return Err(err);
        }
      }
    };
    // One borrow dispatches the whole batch, restores the buffer and updates
    // the wake state, so the loop is never taken three times for one turn.
    let mut inner = self.inner.borrow_mut();
    let mut waker_li = take(&mut inner.waker_li);
    let mut wake_cnt = 0usize;
    for &ev in event_li.iter().take(n) {
      if ev.u64 == WAKE_UDATA {
        wake_cnt += 1;
        continue;
      }
      #[cfg(feature = "watch")]
      if ev.u64 == MOUNT_UDATA {
        inner.mount.on_event(&mut waker_li);
        continue;
      }
      #[cfg(feature = "watch")]
      if (ev.u64 & WATCH_TAG_BIT) != 0 {
        inner.watch.on_event(ev.u64, ev.events, &mut waker_li);
        continue;
      }
      #[cfg(feature = "net")]
      if let Some(ready) = inner.reactor.ready.lookup(ReadyKey::decode(ev.u64)) {
        let report = ready_event(ev.events);
        ready.on_event(report, Self::WRITE_MASK, &mut waker_li);
        if ev.events & WRITE_INTEREST != 0
          && !ready.has_write_waiter()
          && ready.interest_mode() & INTEREST_WRITE != 0
        {
          // Nobody consumed the writable edge: park-time interest is done.
          // The mode bit gates the `EPOLL_CTL_MOD`, so a report that carries
          // no interest to drop never turns into a kernel call.
          match inner.set_write_interest(ready.key(), ready.raw_fd(), false) {
            Ok(()) => ready.mark_write_disarmed(),
            Err(err) => {
              ready.note_interest_error(err.raw_os_error().unwrap_or(EBADF), &mut waker_li);
            }
          }
        }
      }
    }
    // A saturated batch means the next turn needs every slot too, so grow the
    // buffer here, after the events were read; `reclaim_idle` shrinks it back
    // to `IDLE_EVENT_CAP` once the loop drains.
    if n == cap && cap < EVENT_BATCH_CAP {
      event_li.resize(EVENT_BATCH_CAP, epoll_event { events: 0, u64: 0 });
    }
    inner.event_li = event_li;
    // Consume the counter before re-arming. `set_awake` stores `AWAKE` and thus
    // clears a `NOTIFIED` bit set before that store, so it is only safe at this
    // point of the turn: the loop drains its source after this call, which picks
    // up any work published before the store, while a wake that sets the bit
    // after the store is seen by the next `reset_to_idle`, which then skips the
    // sleep. The wake descriptor is registered level-triggered (`EPOLLIN`
    // without `EPOLLET`), so a write racing this drain also leaves the counter
    // readable and the next wait returns immediately.
    if wake_cnt != 0 {
      self.wake.drain();
    }
    self.wake.set_awake();
    drop(inner);
    // A signal that interrupted the wait, or arrived beside the events this
    // turn harvested, is latched before the wakers run: a woken task may enter
    // the loop again as soon as the list drains, so the state borrow ends first.
    #[cfg(feature = "signal")]
    let sig_hit = if self.signal_armed.get() {
      self.drain_signal(&mut waker_li)
    } else {
      0
    };
    #[cfg(not(feature = "signal"))]
    let sig_hit = 0usize;
    wake_li(&mut waker_li);
    waker_li.clear();
    // The post-wake drain runs without the driver borrow for the same reason as
    // the pre-wait drain.
    let live_li = self.inner.borrow_mut().aux.take_live();
    let aux_cnt: usize = live_li.iter().map(|hook| hook.drain()).sum();
    self.inner.borrow_mut().aux.give_back(live_li);
    if let Ok(mut inner) = self.inner.try_borrow_mut() {
      inner.waker_li = waker_li;
    }
    Ok(n + aux_cnt + sig_hit)
  }

  /// Runs one blocking wait with the widest timeout the kernel accepts.
  ///
  /// A kernel older than 5.11 answers the nanosecond syscall with `ENOSYS`;
  /// the answer is cached so only the first turn pays the probe and every
  /// later turn reaches `epoll_wait` directly.
  pub(super) fn wait_once(
    &self,
    ep_fd: RawFd,
    event_li: &mut [epoll_event],
    timeout: Option<Duration>,
  ) -> IoResult<usize> {
    let event_cap = event_li.len() as c_int;
    if self.pwait2.get() != PWAIT2_ABSENT {
      let timeout_ts = duration_to_timespec(timeout);
      let timeout_ptr = timeout_ts.as_ref().map_or(ptr::null(), ptr::from_ref);
      // SAFETY: `ep_fd` is a live epoll descriptor, `event_li` holds
      // `event_cap` writable slots, `timeout_ptr` is either null or names one
      // initialized `KernelTimespec`, and the null signal mask with a zero
      // size makes the kernel skip the set without reading either argument.
      let rc = unsafe {
        syscall(
          SYS_epoll_pwait2,
          ep_fd,
          event_li.as_mut_ptr(),
          event_cap,
          timeout_ptr,
          ptr::null::<c_void>(),
          0usize,
        )
      };
      if rc >= 0 {
        if self.pwait2.get() == PWAIT2_UNKNOWN {
          self.pwait2.set(PWAIT2_READY);
        }
        return Ok(rc as usize);
      }
      let err = io::Error::last_os_error();
      if err.raw_os_error() != Some(ENOSYS) {
        // Any other answer proves the syscall exists, even when this call
        // failed; a later turn may still succeed with the same arguments.
        if self.pwait2.get() == PWAIT2_UNKNOWN {
          self.pwait2.set(PWAIT2_READY);
        }
        return Err(IoError::from(err));
      }
      // The kernel predates the nanosecond wait, so never probe it again.
      self.pwait2.set(PWAIT2_ABSENT);
    }
    let timeout_ms = duration_to_ms(timeout);
    // SAFETY: `ep_fd` is a live epoll descriptor and `event_li` holds
    // `event_cap` writable slots for the whole call.
    let rc = unsafe { epoll_wait(ep_fd, event_li.as_mut_ptr(), event_cap, timeout_ms) };
    if rc >= 0 {
      Ok(rc as usize)
    } else {
      Err(IoError::from(io::Error::last_os_error()))
    }
  }
}
