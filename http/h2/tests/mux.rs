//! Shared stream-identifier space and flow-control accounting.

use core::ops::Range;
use std::rc::Rc;

use hio_buf::LocalBuf;
use hio_h2::{
  frame::{CODE_CALM, FRAME_GOAWAY, FRAME_PING, Frame, read_u32},
  mux::{
    conn::{Conn, Fail, Role, Slot},
    id::StreamId,
    out::{MAX_PENDING_CTRL, Out},
  },
};

#[test]
fn ids_alternate_from_the_first_odd_identifier() {
  let mut ids = StreamId::new();
  assert_eq!(ids.alloc(), Some(1));
  assert_eq!(ids.alloc(), Some(3));
  assert_eq!(ids.last(), 3);
  assert!(ids.is_used(1));
  assert!(ids.is_used(3));
  assert!(!ids.is_used(5));
}

#[test]
fn even_and_future_ids_stay_idle() {
  let mut ids = StreamId::new();
  assert!(ids.is_idle(2));
  assert!(ids.is_idle(1));
  ids.alloc();
  assert!(!ids.is_idle(1));
  assert!(ids.is_idle(3));
  assert!(ids.is_idle(4));
}

#[test]
fn accepted_ids_move_the_frontier_and_goaway_last() {
  let mut ids = StreamId::new();
  ids.accept(5);
  assert_eq!(ids.last(), 5);
  assert!(ids.is_used(3));
  assert!(!ids.is_idle(5));
  assert!(ids.is_idle(7));
}

use hio_h2::mux::flow::{ConnFlow, StreamFlow};

#[test]
fn connection_credit_acknowledges_once_half_a_window_arrived() {
  let mut flow = ConnFlow::new();
  assert!(flow.spend(1024));
  assert!(!flow.due());
  assert_eq!(flow.take(), Some(1024));
  assert_eq!(flow.recv, INITIAL_WINDOW_I64);
  assert!(flow.spend(INITIAL_WINDOW_I64 / 2 + 1));
  assert!(flow.due());
  assert_eq!(flow.take(), Some(32_768));
  assert_eq!(flow.recv, INITIAL_WINDOW_I64);
}

#[test]
fn overrun_leaves_both_windows_untouched() {
  let mut conn = ConnFlow::new();
  assert!(!conn.spend(INITIAL_WINDOW_I64 + 1));
  assert_eq!(conn.recv, INITIAL_WINDOW_I64);
  let flow = StreamFlow::new(INITIAL_WINDOW_I64);
  assert!(!flow.spend(INITIAL_WINDOW_I64 + 1));
  assert_eq!(flow.recv.get(), INITIAL_WINDOW_I64);
}

#[test]
fn grants_stop_at_the_31_bit_ceiling() {
  let mut conn = ConnFlow::new();
  assert!(!conn.grant(u32::MAX));
  assert_eq!(conn.send, INITIAL_WINDOW_I64);
  let flow = StreamFlow::new(INITIAL_WINDOW_I64);
  assert!(!flow.grant(u32::MAX));
  assert_eq!(flow.send.get(), INITIAL_WINDOW_I64);
}

#[test]
fn stream_credit_folds_consumed_bytes_into_the_window() {
  let flow = StreamFlow::new(INITIAL_WINDOW_I64);
  assert_eq!(flow.consume(1024), None);
  assert_eq!(flow.recv.get(), INITIAL_WINDOW_I64);
  assert_eq!(flow.consume(32_767), Some(33_791));
  assert_eq!(flow.recv.get(), INITIAL_WINDOW_I64 + 33_791);
  assert_eq!(flow.credit.get(), 0);
}

const INITIAL_WINDOW_I64: i64 = 65_535;

use hio_http_base::field::{FieldErr, scan_pseudo};

/// One field name and value pair.
type Field<'a> = (&'a [u8], &'a [u8]);

#[test]
fn pseudo_scan_collects_request_headers_in_order() {
  let li: [Field<'_>; 4] = [
    (b":method", b"GET"),
    (b":scheme", b"https"),
    (b":path", b"/a"),
    (b"accept", b"*/*"),
  ];
  let mut regular = 0;
  let pseudo = scan_pseudo(li, |name, _val| {
    assert_eq!(name, b"accept");
    regular += 1;
    Ok::<(), ()>(())
  })
  .expect("legal head");
  assert_eq!(pseudo.method, Some(&b"GET"[..]));
  assert_eq!(pseudo.path, Some(&b"/a"[..]));
  assert_eq!(pseudo.authority, None);
  assert_eq!(regular, 1);
}

#[test]
fn pseudo_scan_rejects_order_duplicate_and_unknown() {
  let order: [Field<'_>; 2] = [(b"x", b"1"), (b":path", b"/")];
  assert!(matches!(
    scan_pseudo(order, |_, _| Ok::<(), ()>(())),
    Err(FieldErr::Order)
  ));
  let dup: [Field<'_>; 2] = [(b":path", b"/a"), (b":path", b"/b")];
  assert!(matches!(
    scan_pseudo(dup, |_, _| Ok::<(), ()>(())),
    Err(FieldErr::Duplicate)
  ));
  let unknown: [Field<'_>; 1] = [(b":status", b"200")];
  assert!(matches!(
    scan_pseudo(unknown, |_, _| Ok::<(), ()>(())),
    Err(FieldErr::Unknown)
  ));
}

/// Role with no endpoint state, enough to drive the shared state machine.
struct TestRole;

impl Role<(), ()> for TestRole {
  const HEAD_OPENS_STREAM: bool = true;

  fn on_data(
    &mut self,
    _conn: &mut Conn<(), ()>,
    _frame: Frame,
    _full: i64,
    _range: Range<usize>,
  ) -> bool {
    true
  }

  fn on_head(&mut self, _conn: &mut Conn<(), ()>, _id: u32, _block: LocalBuf, _end: bool) -> bool {
    true
  }

  fn reset(
    &mut self,
    _conn: &mut Conn<(), ()>,
    _slot: &Rc<Slot<()>>,
    _code: u32,
    _detail: &'static str,
  ) {
  }

  fn abort(&mut self, _conn: &mut Conn<(), ()>, _slot: &Rc<Slot<()>>, _code: u32) {}

  fn fail_all(&mut self, _conn: &mut Conn<(), ()>, _fail: Fail) {}

  fn wake_send(&self) {}

  fn wake_write(&self) {}
}

fn ping() -> Frame {
  Frame {
    kind: FRAME_PING,
    flag: 0,
    id: 0,
    payload: LocalBuf::copy_from_slice(&[1u8; 8]),
  }
}

#[test]
fn control_flood_fails_the_connection_and_drops_the_backlog() {
  let mut conn = Conn::<(), ()>::new(());
  let mut role = TestRole;
  // The writer never runs, so every PING leaves one ACK queued.
  for _ in 0..MAX_PENDING_CTRL {
    assert!(conn.handle_frame(ping(), &mut role));
  }
  assert_eq!(conn.out.ctrl_pending(), MAX_PENDING_CTRL);
  assert!(!conn.handle_frame(ping(), &mut role));
  assert!(conn.closed);
  // Only the closing GOAWAY survives the dropped backlog.
  assert_eq!(conn.out.ctrl_pending(), 1);
  let goaway = conn.out.pop().expect("queued GOAWAY");
  let raw = goaway.as_slice();
  assert_eq!(raw[3], FRAME_GOAWAY);
  assert_eq!(read_u32(&raw[13..17]), CODE_CALM);
  assert!(conn.out.pop().is_none());
}

#[test]
fn ctrl_backlog_counts_only_control_frames() {
  let mut out = Out::new();
  out.push_frame(FRAME_PING, 0, 0, &[0u8; 8]);
  out.push(LocalBuf::new());
  assert_eq!(out.ctrl_pending(), 1);
  out.pop();
  assert_eq!(out.ctrl_pending(), 0);
  assert!(out.pop().is_some());
  assert!(out.pop().is_none());
}
