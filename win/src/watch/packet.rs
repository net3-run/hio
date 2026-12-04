//! Wait-completion-packet table and wait futures.

use hio_slab::DeferQueue;

use super::*;

/// State of one wait-completion-packet association.
enum WaitSlot {
  /// A future is waiting for the packet.
  Pending {
    /// Waker to raise once the packet arrives.
    waker: Option<Waker>,
    /// The packet was already harvested.
    done: bool,
  },
  /// The future was dropped before its packet arrived, so the kernel objects
  /// stay here until the queued completion is harvested.
  Orphan {
    /// Wait completion packet owning the association.
    packet: OwnedHandle,
    /// Waitable object whose signal the packet watches.
    target: Option<OwnedHandle>,
    /// Pending overlapped pipe read and its descriptor, when the wait armed one.
    ///
    /// The kernel may still write the record until its cancellation reports
    /// through the associated event, so the record outlives the future.
    pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  },
}

/// One wait future dropped while the loop cell was borrowed.
///
/// The cell is only busy for the duration of a harvest or a future poll, so the
/// entry is applied on the next turn instead of blocking or leaking its kernel
/// handles.
struct DeferWait {
  /// Token the dropped future reserved.
  token: usize,
  /// Packet whose association may still be queued.
  packet: OwnedHandle,
  /// Waitable object kept alive across the wait.
  target: Option<OwnedHandle>,
  /// Pending overlapped pipe read, cancelled when the future dropped.
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  /// `ntdll` entry points the settlement needs.
  nt: &'static NtWaitApi,
}

/// Wait futures dropped while their loop was borrowed, per owning loop.
///
/// The shared queue owns the per-thread storage and the owner liveness check.
/// The wrapper only adds the thread-exit rule: a record still holding a pipe
/// read keeps its `OVERLAPPED` alive, because the kernel may write the
/// cancellation status after every loop that could harvest it is gone.
struct DeferWaitTls(DeferQueue<Weak<RefCell<DriverInner>>, DeferWait>);

impl Drop for DeferWaitTls {
  fn drop(&mut self) {
    for (_, entry) in self.0.take_all() {
      if entry.pipe.is_some() {
        forget(entry);
      }
    }
  }
}

thread_local! {
  /// Wait futures dropped while their loop was borrowed, per owning loop.
  static DEFER_WAIT_LI: DeferWaitTls = const { DeferWaitTls(DeferQueue::new()) };
}

/// Wait-completion-packet tokens owned by one loop.
pub(crate) struct WaitPacketTable {
  /// Dense generation-tagged slot of every live token.
  slab: GenSlab<WaitSlot>,
}

impl WaitPacketTable {
  /// Creates an empty table.
  #[inline]
  pub(crate) fn new() -> Self {
    Self {
      slab: GenSlab::new(),
    }
  }

  /// Reserves one non-zero token in [`WaitSlot::Pending`] state.
  fn reserve(&mut self) -> usize {
    let key = self.slab.insert(WaitSlot::Pending {
      waker: None,
      done: false,
    });
    GenSlab::<WaitSlot>::to_usize(key).expect("a 64-bit token holds the whole slot key")
  }

  /// Borrows the slot named by `token`.
  #[inline]
  fn get(&self, token: usize) -> Option<&WaitSlot> {
    self.slab.get(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Borrows the slot named by `token` mutably.
  #[inline]
  fn get_mut(&mut self, token: usize) -> Option<&mut WaitSlot> {
    self.slab.get_mut(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Removes the slot of `token` and returns it.
  #[inline]
  fn remove(&mut self, token: usize) -> Option<WaitSlot> {
    self.slab.remove(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Applies one harvested packet to its slot.
  ///
  /// An orphaned packet hands its handles to `dropped_li` so they close after
  /// the driver borrow ends, while a live future only records the outcome and
  /// hands its waker to `waker_li`. A record whose slot is already gone belongs
  /// to nobody: it reports `None` so the harvest does not count a wake-up that
  /// never happened.
  pub(crate) fn on_completion(
    &mut self,
    token: usize,
    waker_li: &mut Vec<Waker>,
    dropped_li: &mut Vec<Box<dyn Any>>,
  ) -> Option<()> {
    match self.get_mut(token) {
      Some(WaitSlot::Pending { waker, done }) => {
        *done = true;
        if let Some(waker) = waker.take() {
          waker_li.push(waker);
        }
        Some(())
      }
      Some(WaitSlot::Orphan { .. }) => {
        let Some(WaitSlot::Orphan {
          packet,
          target,
          pipe,
        }) = self.remove(token)
        else {
          return None;
        };
        dropped_li.push(Box::new((packet, target, pipe)));
        Some(())
      }
      None => None,
    }
  }

  /// Number of associations still owned by this loop.
  #[inline]
  pub(crate) fn len(&self) -> usize {
    self.slab.len()
  }

  /// Moves every parked waiter into `out`.
  ///
  /// The packet and target handles of a leaked table stay valid for the kernel,
  /// but a stored waker is owner-side state. A loop that abandons the table at
  /// teardown releases the tasks they name while the handles survive.
  pub(crate) fn take_waker_li(&mut self, out: &mut Vec<Waker>) {
    for (_, slot) in self.slab.iter_mut() {
      if let WaitSlot::Pending { waker, .. } = slot {
        out.extend(waker.take());
      }
    }
  }
}

/// Future of one wait-completion-packet association.
struct WaitPacketFuture<'a> {
  /// Loop that owns the token.
  driver: &'a WinDriver,
  /// `ntdll` entry points used by a cancellation.
  nt: &'static NtWaitApi,
  /// Token this future reserved.
  token: usize,
  /// Packet handle, released once the association delivered.
  packet: Option<OwnedHandle>,
  /// Waitable object kept open across the wait.
  target: Option<OwnedHandle>,
  /// Boxed overlapped read and its pipe, when a descriptor probe issued one.
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  /// The completion was already observed.
  completed: bool,
}

impl Future for WaitPacketFuture<'_> {
  type Output = IoResult<()>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let outcome = {
      let mut inner = this.driver.inner().borrow_mut();
      let done = match inner.wait_table.get(this.token) {
        Some(WaitSlot::Pending { done, .. }) => *done,
        // A missing slot means the watch was torn down under this future.
        None | Some(WaitSlot::Orphan { .. }) => return Poll::Ready(Err(invalid_handle())),
      };
      if done {
        let _ = inner.wait_table.remove(this.token);
      } else if let Some(WaitSlot::Pending { waker, .. }) = inner.wait_table.get_mut(this.token) {
        *waker = Some(cx.waker().clone());
      }
      done
    };
    if !outcome {
      return Poll::Pending;
    }
    this.completed = true;
    // The association fired, so the packet may close; the target and the
    // overlapped request stay with the caller.
    this.packet = None;
    Poll::Ready(Ok(()))
  }
}

impl Drop for WaitPacketFuture<'_> {
  fn drop(&mut self) {
    if self.completed {
      return;
    }
    let Some(packet) = self.packet.take() else {
      return;
    };
    let target = self.target.take();
    let pipe = self.pipe.take();
    // Stop a pending pipe read without waiting for it: the event associated
    // with the packet reports the cancellation, so the record stays alive in
    // the slot until the loop harvests that completion.
    if let Some((pipe_handle, ov)) = &pipe {
      // SAFETY: `pipe_handle` is the live handle `ov` was submitted to, and
      // cancelling one overlapped request never closes the handle.
      unsafe { CancelIoEx(*pipe_handle, &raw const **ov) };
    }
    // The loop cell is only borrowed for a harvest or a poll, never across an
    // await, so a busy cell defers the settlement to the next turn instead of
    // blocking the loop thread or leaking the kernel handles.
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        settle_dropped_wait(&mut inner, self.token, packet, target, pipe, self.nt);
      }
      Err(_) => {
        let owner = Rc::downgrade(self.driver.inner());
        DEFER_WAIT_LI.with(|li| {
          li.0.push(
            owner,
            DeferWait {
              token: self.token,
              packet,
              target,
              pipe,
              nt: self.nt,
            },
          );
        });
      }
    }
  }
}

/// Applies one dropped wait future to its slot.
///
/// An already harvested or vanished slot owns no kernel record, so its handles
/// close here. A live slot keeps them: a queued completion releases them, and a
/// non-pipe association is cancelled so it can never queue one. The pipe case
/// skips the cancellation because the event of its cancelled read is what
/// reports the completion that frees the record.
fn settle_dropped_wait(
  inner: &mut DriverInner,
  token: usize,
  packet: OwnedHandle,
  target: Option<OwnedHandle>,
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  nt: &'static NtWaitApi,
) {
  let live = match inner.wait_table.get(token) {
    Some(WaitSlot::Pending { done: false, .. }) => true,
    // A harvested or vanished slot owns no queued record.
    Some(WaitSlot::Pending { done: true, .. }) | None => {
      let _ = inner.wait_table.remove(token);
      false
    }
    // Another owner already orphaned this token; its queued completion
    // releases those handles, and only the local ones close here.
    Some(WaitSlot::Orphan { .. }) => false,
  };
  if !live {
    return;
  }
  if pipe.is_none() {
    // SAFETY: `packet` is a live wait completion packet owned by this future.
    // A success means the association was removed before it could queue a
    // record, so nothing is left to harvest.
    if unsafe { (nt.cancel)(packet.as_raw_handle(), 0) } == STATUS_SUCCESS {
      let _ = inner.wait_table.remove(token);
      return;
    }
  }
  // A completion record is already queued, or the cancelled pipe read will
  // queue one, so the objects travel to the harvest that releases them.
  let Some(slot) = inner.wait_table.get_mut(token) else {
    return;
  };
  *slot = WaitSlot::Orphan {
    packet,
    target,
    pipe,
  };
}

/// Settles the wait futures dropped while `driver` was borrowed.
///
/// Only entries naming this loop are taken, so a release queued by another loop
/// of the same thread stays for its own turn. Entries of a loop that is gone
/// are released here instead of waiting for a turn that can never run.
pub(crate) fn drain_defer_wait(driver: &WinDriver) {
  let me = Rc::downgrade(driver.inner());
  // `try_with` reports a slot the thread teardown already destroyed instead of
  // panicking, which matters because a drain can run from a destructor.
  let Ok(deferred_li) = DEFER_WAIT_LI.try_with(|li| li.0.take_all()) else {
    return;
  };
  if deferred_li.is_empty() {
    return;
  }
  let mut mine = Vec::new();
  let mut put_back = Vec::new();
  // The vector is consumed in place, so the entries of the other loops move
  // back without a second copy.
  for (owner, entry) in deferred_li {
    // This loop's entries are taken first, because during its own drop the
    // strong count is already zero while the port is still open.
    if owner.ptr_eq(&me) {
      mine.push(entry);
      continue;
    }
    if owner.strong_count() > 0 {
      put_back.push((owner, entry));
      continue;
    }
    // A pipe record of a loop that is gone can no longer report its
    // cancellation, so it is leaked instead of freeing an `OVERLAPPED` the
    // kernel may still write through.
    if entry.pipe.is_some() {
      forget(entry);
    }
  }
  if !put_back.is_empty() {
    DEFER_WAIT_LI.with(|li| {
      for (owner, entry) in put_back {
        li.0.push(owner, entry);
      }
    });
  }
  if mine.is_empty() {
    return;
  }
  let Ok(mut inner) = driver.inner().try_borrow_mut() else {
    // The cell became busy again; put the entries back for the next turn.
    DEFER_WAIT_LI.with(|li| {
      for entry in mine {
        li.0.push(me.clone(), entry);
      }
    });
    return;
  };
  for entry in mine {
    settle_dropped_wait(
      &mut inner,
      entry.token,
      entry.packet,
      entry.target,
      entry.pipe,
      entry.nt,
    );
  }
}

/// Turns `target` into one completion-port signal and awaits it.
///
/// `hold` keeps the waitable object alive across the wait, and `pipe` carries a
/// pending overlapped request whose `OVERLAPPED` must outlive the kernel
/// reference. Both are returned once the wait ends, so the caller can read the
/// final state of the object it kept.
pub(super) async fn await_wait_packet(
  driver: &WinDriver,
  target: HANDLE,
  hold: Option<OwnedHandle>,
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
) -> IoResult<(Option<OwnedHandle>, Option<Box<OVERLAPPED>>)> {
  let Some(nt) = nt_wait_api() else {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::Unsupported,
      TXT_NO_NT_WAIT,
    )));
  };
  let mut packet_raw: HANDLE = ptr::null_mut();
  // SAFETY: `packet_raw` is a writable out-parameter, the access mask matches
  // the one the ring bridge uses, and no object attributes are requested.
  let status = unsafe {
    (nt.create)(
      &raw mut packet_raw,
      GENERIC_READ | GENERIC_WRITE,
      ptr::null_mut(),
    )
  };
  if status < 0 {
    return Err(ntstatus_error(status));
  }
  if packet_raw.is_null() {
    return Err(gen_failure());
  }
  // SAFETY: the packet handle is fresh and owned by this function.
  let packet = unsafe { OwnedHandle::from_raw_handle(packet_raw) };
  let token = driver.inner().borrow_mut().wait_table.reserve();
  let mut signaled = 0u8;
  // SAFETY: every handle is live, the key context is an integer-shaped sentinel
  // and the packet context is an integer-shaped token, both without provenance;
  // `signaled` is a writable `BOOLEAN`.
  let status = unsafe {
    (nt.associate)(
      packet.as_raw_handle(),
      driver.iocp_raw(),
      target,
      without_provenance_mut(WAIT_PACKET_KEY),
      without_provenance_mut(token),
      0,
      0,
      &raw mut signaled,
    )
  };
  if status < 0 {
    let _ = driver.inner().borrow_mut().wait_table.remove(token);
    return Err(ntstatus_error(status));
  }
  if signaled != 0 {
    // The object was already signaled, so the association queues its completion
    // immediately. Remove that stale record before the packet closes, otherwise
    // the harvest would count a wake-up whose slot is already gone.
    // SAFETY: `packet` is a live wait completion packet owned by this function.
    let _ = unsafe { (nt.cancel)(packet.as_raw_handle(), 1) };
    let _ = driver.inner().borrow_mut().wait_table.remove(token);
    return Ok((hold, pipe.map(|(_, ov)| ov)));
  }
  let mut future = WaitPacketFuture {
    driver,
    nt,
    token,
    packet: Some(packet),
    target: hold,
    pipe,
    completed: false,
  };
  poll_fn(|cx| Pin::new(&mut future).poll(cx)).await?;
  Ok((future.target.take(), future.pipe.take().map(|(_, ov)| ov)))
}
