//! Slot reservation, polling and abandonment.

use super::*;

/// Hands an abandoned operation to the completion that will release it.
///
/// The loop reference is passed instead of the driver so a value that only
/// holds a weak loop handle, such as an idle batch set, can still orphan its
/// pending slots before its sockets close.
pub(crate) fn abandon_slot_in<R: 'static>(
  owner: &Rc<RefCell<DriverInner>>,
  key: SlotKey,
  cancel: CancelTarget,
  payload: R,
) {
  let mut inner = owner.borrow_mut();
  // The overlay address is resolved under the same borrow that orphans the
  // slot, so the cancellation never takes the cell a second time.
  let ov_ptr = orphan_slot(&mut inner, key, payload);
  drop(inner);
  match cancel {
    CancelTarget::None => {
      let _ = ov_ptr;
    }
    #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
    CancelTarget::Overlapped(handle) => {
      if let Some(ov_ptr) = ov_ptr {
        // SAFETY: the slot still owns its inline overlay and the kernel keeps
        // referencing it until the cancellation is reported on this port; the
        // orphan table keeps both alive until then.
        unsafe { CancelIoEx(handle, ov_ptr) };
      }
    }
    #[cfg(feature = "fs")]
    CancelTarget::IoRing(handle) => {
      if let Some(ring) = owner.borrow_mut().ioring.as_mut() {
        // A ring that cannot cancel keeps the orphan until the drop deadline.
        let _ = ring.cancel_op(handle, key);
      }
    }
  }
}

/// Orphans one slot inside an active driver borrow.
///
/// Returns the overlay address a cancellation must name, or `None` when the
/// completion already landed and the slot was freed. The caller owns the borrow
/// and must drop it before the cancellation syscall.
pub(crate) fn orphan_slot<R: 'static>(
  inner: &mut DriverInner,
  key: SlotKey,
  payload: R,
) -> Option<*mut OVERLAPPED> {
  let (already_orphan, completed) = {
    let Some(slot) = inner.slab.get_checked_mut(key) else {
      // The slot is already gone, so the payload safely drops here.
      return None;
    };
    let already_orphan = matches!(slot.state(), SlotState::Orphan | SlotState::OrphanNotif);
    // The exclusive slot borrow ends with this block, before the table is
    // borrowed again for the overlay address.
    (already_orphan, slot.abandon_keep_ctx())
  };
  if already_orphan {
    // Another teardown path already orphaned and cancelled this slot, so do
    // not insert a duplicate entry into `inner.orphan` or re-issue `CancelIoEx`.
    return None;
  }
  if completed {
    // The completion was already harvested, so no kernel reference is left.
    inner.slab.free(key);
    return None;
  }
  inner.orphan.insert(key, Box::new(payload));
  inner.slab.get_ptr_checked(key).map(overlay_ptr)
}

/// Polls one submitted slot in `owner` and frees it once the completion arrived.
pub(crate) fn poll_slot_in(
  owner: &Rc<RefCell<DriverInner>>,
  key: SlotKey,
  cx: &mut Context<'_>,
) -> Poll<IoResult<usize>> {
  let mut inner = owner.borrow_mut();
  let Some(slot) = inner.slab.get_checked_mut(key) else {
    return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(
      ERROR_INVALID_HANDLE as i32,
    ))));
  };
  let Some((res, byte_cnt)) = slot.take_result() else {
    slot.register_waker(cx.waker());
    // The slot borrow ends here, before the next poll of this table.
    return Poll::Pending;
  };
  inner.slab.free(key);
  Poll::Ready(match res {
    0 => Ok(byte_cnt as usize),
    // A cancelled operation lost its handle; the portable answer keeps the
    // same classification the Linux backend reports for `EBADF`.
    code if cancelled_status(code as u32) => Err(IoError::closed()),
    code => Err(IoError::from(io::Error::from_raw_os_error(code))),
  })
}

impl WinDriver {
  /// Reserves one slot and zeroes the inline `OVERLAPPED` the kernel will use.
  ///
  /// The returned pointer stays valid, and 64-byte aligned, until the slot is
  /// freed, which is exactly what lets the completion find the slot back.
  pub(crate) fn alloc_slot(&self, kind: u8, aux: u16) -> (SlotKey, *mut OVERLAPPED) {
    self.alloc_slot_with_off(kind, aux, 0)
  }

  /// Reserves one slot whose inline `OVERLAPPED` starts at file offset `off`.
  ///
  /// The offset lives in the overlay itself because the kernel reads it from
  /// there, so operations like `TransmitFile` need no extra per-slot storage.
  pub(crate) fn alloc_slot_with_off(
    &self,
    kind: u8,
    aux: u16,
    off: u64,
  ) -> (SlotKey, *mut OVERLAPPED) {
    let mut inner = self.inner.borrow_mut();
    // The allocation already knows the address of the slot it claimed, so the
    // submission never resolves the key a second time.
    let (key, slot_nn) = inner.slab.alloc_with_ptr(kind, aux);
    let ov_ptr = overlay_ptr(slot_nn);
    let mut ov = OVERLAPPED::default();
    // SAFETY: the fresh record owns its union storage, so writing the offset
    // view initializes it without reading an uninitialized view.
    unsafe {
      ov.Anonymous.Anonymous.Offset = off as u32;
      ov.Anonymous.Anonymous.OffsetHigh = (off >> 32) as u32;
      // SAFETY: the context of the fresh slot is 32 B, 8-byte aligned and not
      // borrowed elsewhere, so one `OVERLAPPED` fits it exactly.
      ov_ptr.write(ov);
    }
    // A completion reports only the overlay address, so the page it belongs to
    // must resolve back to its slot index. The cache is only touched when a
    // page opens or moves, which keeps the steady state free of hashing.
    let page_idx = key.idx as usize / SLOT_PER_PAGE;
    let page_base = ov_ptr.addr() & !(PAGE_SIZE - 1);
    if inner.page_addr_li.get(page_idx).copied().unwrap_or(0) != page_base {
      if inner.page_addr_li.len() <= page_idx {
        inner.page_addr_li.resize(page_idx + 1, 0);
      }
      let old_base = mem::replace(&mut inner.page_addr_li[page_idx], page_base);
      if old_base != 0 {
        inner.page_addr.remove(old_base);
      }
      inner.page_addr.insert(page_base, page_idx as u32);
    }
    (key, ov_ptr)
  }

  /// Releases the slot named by `key`.
  pub(crate) fn free_slot(&self, key: SlotKey) {
    self.inner.borrow_mut().slab.free(key);
  }

  /// Polls one submitted slot and frees it once the completion arrived.
  pub(crate) fn poll_slot(&self, key: SlotKey, cx: &mut Context<'_>) -> Poll<IoResult<usize>> {
    poll_slot_in(&self.inner, key, cx)
  }

  /// Hands an abandoned future to the completion that will release it.
  ///
  /// The inline overlay must survive until the kernel reports the completion,
  /// so the slot context is never overwritten here: only the payload is stored
  /// beside the slot, in the orphan table.
  pub(crate) fn abandon_slot<R: 'static>(&self, key: SlotKey, cancel: CancelTarget, payload: R) {
    abandon_slot_in(&self.inner, key, cancel, payload);
  }

  /// Posts one completion record for the slot the no-op future reserved.
  fn post_nop(&self) -> IoResult<SlotKey> {
    let (key, ov_ptr) = self.alloc_slot(NOP_KIND, 0);
    // SAFETY: `ov_ptr` names the live inline overlay of the slot just
    // allocated, which stays pinned until this record is harvested, and the
    // port stays open for at least as long as the driver borrow lasts.
    let ok = unsafe { PostQueuedCompletionStatus(self.iocp_raw(), 0, SLOT_COMPLETION_KEY, ov_ptr) };
    if ok == 0 {
      let err = IoError::from(io::Error::last_os_error());
      self.free_slot(key);
      return Err(err);
    }
    Ok(key)
  }

  /// Submits a no-op and completes through the harvest path.
  pub fn nop(&self) -> impl Future<Output = IoResult<()>> + use<'_> {
    NopFuture(self.nop_with_buf(()))
  }

  /// Submits a no-op that hands `buf` back once the completion is harvested.
  pub fn nop_with_buf<B: 'static>(
    &self,
    buf: B,
  ) -> impl Future<Output = (IoResult<()>, B)> + use<'_, B> {
    let (slot, post_err) = match self.post_nop() {
      Ok(key) => (Some(key), None),
      Err(err) => (None, Some(err)),
    };
    NopBufFuture {
      driver: self,
      slot,
      buf: Some(buf),
      post_err,
    }
  }
}
