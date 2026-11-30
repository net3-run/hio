//! Cached socket readiness and the generation-checked slot table.

mod bit;
mod sock;
mod table;
mod waker;

#[cfg(test)]
use std::{
  rc::Rc,
  task::{Context, Poll, Waker},
};

pub use bit::{
  INTEREST_ET, INTEREST_WRITE, RD_ASSUMED, RD_EOF, RD_ERR, RD_READY, READ_KERNEL_MASK, READ_MASK,
  ReadyEvent, WR_READY,
};
#[cfg(all(test, feature = "tcp"))]
use hio_buf::SizeClass;
#[cfg(test)]
use hio_slab::READY_PER_SEG;
#[cfg(test)]
use hio_trait::{Domain, SockType};
pub use sock::SockReady;
pub use table::SockReadyTable;
#[cfg(test)]
pub(crate) use waker::WakerLi;

#[cfg(test)]
mod test {
  use super::*;

  /// Stand-in readiness state bound to one table slot.
  fn sock_ready() -> Rc<SockReady> {
    Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
  }

  #[test]
  fn key_differs_across_segment() {
    // The extra two slots force a third, partial segment past the two full ones.
    let sock_cnt = READY_PER_SEG * 2 + 2;
    let mut table = SockReadyTable::new();
    let mut ready_li = Vec::with_capacity(sock_cnt);
    let mut key_li = Vec::with_capacity(sock_cnt);
    for _ in 0..sock_cnt {
      let ready = sock_ready();
      key_li.push(table.register(Rc::downgrade(&ready)));
      ready_li.push(ready);
    }
    assert_eq!(table.live_cnt(), sock_cnt, "every registration stays live");
    assert_eq!(
      table.live_seg_cnt(),
      3,
      "three segments must cover the registrations"
    );
    // A handout that also left its index in the claim list would hand the same
    // slot to the next registration and overwrite the first socket.
    let mut udata_li: Vec<u64> = key_li.iter().map(|key| key.encode()).collect();
    udata_li.sort_unstable();
    udata_li.dedup();
    assert_eq!(
      udata_li.len(),
      sock_cnt,
      "consecutive registrations must never share a slot"
    );
    for (idx, (key, ready)) in key_li.iter().zip(&ready_li).enumerate() {
      assert_eq!(key.idx as usize, idx, "slots are handed out in order");
      let bound = table.lookup(*key).expect("a live key must resolve");
      assert!(
        Rc::ptr_eq(&bound, ready),
        "a key must resolve to the socket it was handed to"
      );
    }
    for key in &key_li {
      assert!(table.unregister(*key), "a live key must be released");
    }
    assert_eq!(table.live_cnt(), 0, "every slot must be released");
    assert!(
      key_li.iter().all(|key| table.lookup(*key).is_none()),
      "a released key must never resolve again"
    );
    assert_eq!(
      table.reclaim_idle(),
      3,
      "the idle pass closes every segment"
    );
    assert_eq!(table.live_seg_cnt(), 0, "no segment stays open");
    assert!(table.slot_li.is_empty(), "the slot array is truncated");
    assert!(table.free_li.is_empty(), "no stale index stays claimable");
  }

  #[test]
  fn slot_reuse_advances_the_generation() {
    let mut table = SockReadyTable::new();
    let ready = sock_ready();
    let first = table.register(Rc::downgrade(&ready));
    assert_eq!(first.idx, 0, "the first handout is the segment base");
    assert_eq!(first.r#gen, 1, "the first key carries generation one");
    table.unregister(first);
    let second = sock_ready();
    let next = table.register(Rc::downgrade(&second));
    assert_eq!(next.idx, first.idx, "the freed slot is reused first");
    assert_ne!(next.r#gen, first.r#gen, "reuse must advance the generation");
    assert!(
      table.lookup(first).is_none(),
      "a stale key must not resolve to the new socket"
    );
    assert!(
      Rc::ptr_eq(
        &table.lookup(next).expect("the fresh key must resolve"),
        &second
      ),
      "the fresh key must resolve to its own socket"
    );
    assert!(
      !table.unregister(first),
      "a stale key must not free a live slot"
    );
    assert_eq!(table.live_cnt(), 1, "the stale release changes nothing");
  }

  #[test]
  #[cfg(feature = "tcp")]
  fn event_bit_follows_the_report() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.clear(!0);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: false,
        eof: true,
        err: false,
        hint: Some(12),
      },
      0,
      &mut waker_li,
    );
    assert!(waker_li.is_empty(), "no waiter was parked");
    assert!(ready.has(READ_KERNEL_MASK), "the read side must be cached");
    assert!(ready.has(RD_EOF), "the half-close must be cached");
    assert_eq!(ready.take_rd_hint(), 12, "the hint must be stored");
    assert_eq!(ready.take_rd_hint(), 0, "the hint must be taken once");
  }

  #[test]
  fn rejected_change_wakes_reader_and_writer() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.rd_waker.borrow_mut().park(Waker::noop());
    ready.wr_waker.borrow_mut().park(Waker::noop());
    let mut waker_li = Vec::new();
    ready.on_error(&mut waker_li);
    assert_eq!(waker_li.len(), 2);
    assert!(ready.has(RD_ERR), "the error must be cached");
  }

  #[test]
  fn interest_mode_tracks_the_kernel_registration() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.set_interest_mode(INTEREST_ET);
    ready.mark_write_armed();
    assert_eq!(
      ready.interest_mode(),
      INTEREST_ET | INTEREST_WRITE,
      "arming the write side must keep the edge-triggered read bit"
    );
    ready.mark_write_disarmed();
    assert_eq!(
      ready.interest_mode(),
      INTEREST_ET,
      "dropping the write interest must leave the read mode alone"
    );
  }

  #[test]
  fn rejected_interest_clears_ready_bits_and_reports_the_error() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: true,
        eof: true,
        err: false,
        hint: None,
      },
      0,
      &mut waker_li,
    );
    assert!(
      ready.has(RD_READY | WR_READY | RD_EOF),
      "the report must be cached"
    );
    ready.set_interest_mode(INTEREST_ET);
    ready.rd_waker.borrow_mut().park(Waker::noop());
    ready.note_interest_error(libc::EPERM, &mut waker_li);
    assert_eq!(waker_li.len(), 1, "only the parked reader was released");
    assert!(
      !ready.has(RD_READY | WR_READY | RD_ASSUMED | RD_EOF),
      "a rejected change must drop every cached ready bit"
    );
    assert_eq!(
      ready.interest_mode(),
      0,
      "an unknown kernel interest must be forgotten so the next arm re-issues it"
    );
    let mut cx = Context::from_waker(Waker::noop());
    match ready.poll_read(&mut cx, READ_MASK) {
      Poll::Ready(Err(err)) => assert_eq!(
        err.raw_os_error(),
        Some(libc::EPERM),
        "the next poll must report the rejected change"
      ),
      _ => panic!("a rejected interest must fail the next poll"),
    }
    assert!(
      ready.poll_read(&mut cx, READ_MASK).is_pending(),
      "the failure is reported exactly once"
    );
  }

  #[cfg(feature = "tcp")]
  #[test]
  fn size_class_upgrades_on_a_full_block_and_saturates() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K4,
      "a fresh socket starts at 4 KiB"
    );
    ready.note_recv_class(SizeClass::K4.block_size(), SizeClass::K4.block_size());
    assert_eq!(ready.rd_size_class(), SizeClass::K16);
    ready.note_recv_class(SizeClass::K16.block_size(), SizeClass::K16.block_size());
    assert_eq!(ready.rd_size_class(), SizeClass::K64);
    ready.note_recv_class(SizeClass::K64.block_size(), SizeClass::K64.block_size());
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K64,
      "the largest class must saturate instead of wrapping"
    );
  }

  #[cfg(feature = "tcp")]
  #[test]
  fn size_class_downgrades_after_consecutive_short_reads() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let short = 64;
    let cap = SizeClass::K4.block_size();
    // Two short reads are not yet a run.
    ready.note_recv_class(short, cap);
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K4);
    // The third short read steps one tier down.
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K2);
    // A middle-sized read breaks the run without changing the tier.
    ready.note_recv_class(SizeClass::K1.block_size() + 1, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K2);
    ready.note_recv_class(short, cap);
    ready.note_recv_class(short, cap);
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K2,
      "the run must restart after a middle-sized read"
    );
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K1);
    for _ in 0..8 {
      ready.note_recv_class(short, cap);
    }
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K1,
      "the smallest class must saturate instead of wrapping"
    );
  }

  /// Re-parks of one task under the executor's poll vtable collapse onto one
  /// entry, and a genuinely different task keeps its own.
  #[test]
  fn park_merges_only_handles_that_name_one_task() {
    use core::task::{RawWaker, RawWakerVTable};

    // Two stand-in task identities plus the two vtable shapes of the executor.
    // The identities are two live allocations, so their addresses are guaranteed
    // to differ: two zero-initialized `static`s may be merged into one address,
    // which would make the fixture prove nothing. They are boxes rather than
    // leaked ones because the waker vtables below never dereference `data`, so
    // the boxes may drop at the end of the test and Miri's leak check stays
    // meaningful.
    let task = Box::new(0u8);
    let other = Box::new(0u8);
    let task_ptr: *const u8 = &raw const *task;
    let other_ptr: *const u8 = &raw const *other;
    assert_ne!(
      task_ptr, other_ptr,
      "the two task identities must not share an address"
    );
    static VT_LOCAL: RawWakerVTable =
      RawWakerVTable::new(clone_local, wake, wake_by_ref, drop_none);
    static VT_REMOTE: RawWakerVTable =
      RawWakerVTable::new(clone_remote, wake, wake_by_ref, drop_none);

    unsafe fn clone_local(data: *const ()) -> RawWaker {
      RawWaker::new(data, &VT_LOCAL)
    }
    unsafe fn clone_remote(data: *const ()) -> RawWaker {
      RawWaker::new(data, &VT_REMOTE)
    }
    unsafe fn wake(_data: *const ()) {}
    unsafe fn wake_by_ref(_data: *const ()) {}
    unsafe fn drop_none(_data: *const ()) {}

    // SAFETY: the vtables never dereference `data` and free nothing, so every
    // handle built from one of the two stand-in tokens is inert.
    let local = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: same identity, cloned fresh so its handle differs.
    let local_again = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: same as above, with the second stand-in task.
    let foreign = unsafe { Waker::from_raw(RawWaker::new(other_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: the payload of one task under the executor's other vtable shape.
    let remote = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_REMOTE)) };
    assert!(
      local.will_wake(&local_again),
      "re-clones of one handle must will_wake"
    );
    assert!(
      !local.will_wake(&remote),
      "the two vtable shapes must differ in RawWaker identity"
    );

    let mut li = WakerLi::default();
    for _ in 0..8 {
      li.park(&local);
      li.park(&local_again);
    }
    assert_eq!(li.rest_li.len(), 0, "one task must hold one entry");
    let mut out = Vec::new();
    li.take_all(&mut out);
    assert_eq!(out.len(), 1, "the same task must be woken once");

    // A genuinely different task still gets its own entry.
    li.park(&local);
    li.park(&foreign);
    assert_eq!(li.rest_li.len(), 1, "a second task must be kept");

    // The payload of one task under a foreign vtable proves nothing: the
    // handles stay separate instead of merging over the shared `data`.
    let mut li = WakerLi::default();
    li.park(&local);
    li.park(&remote);
    assert_eq!(
      li.rest_li.len(),
      1,
      "same payload under different vtables must not merge"
    );
  }
}
