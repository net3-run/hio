//! Shared stream-identifier space and flow-control accounting.

use core::{
  cell::{Cell, RefCell},
  ops::Range,
};
use std::rc::Rc;

use hio_buf::LocalBuf;
use hio_h2::{
  frame::{CODE_CALM, FRAME_GOAWAY, FRAME_PING, Frame, read_u32},
  gate::Gate,
  mux::{
    conn::{Conn, Fail, Role, Slot},
    flow::{ConnFlow, StreamFlow},
    id::StreamId,
    out::{MAX_PENDING_CTRL, Out},
    pump::{Writer, write_pump},
    send::Env,
  },
};
use hio_http_base::field::{FieldErr, scan_pseudo};
use hio_test_support::block_on;
use hio_trait::{
  AsyncWriteRent, AsyncWriteRentVec, BufResult, ErrorKind, IoBuf, IoError, IoResult, IoVecBuf,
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

#[test]
fn custom_recv_windows_scale_half_window_thresholds() {
  let mut flow = ConnFlow::with_recv_win(16 * 1024 * 1024);
  assert!(flow.spend(8 * 1024 * 1024 - 1));
  assert!(!flow.due());
  assert!(flow.spend(1));
  assert!(flow.due());
  assert_eq!(flow.take(), Some(8 * 1024 * 1024));
  assert_eq!(flow.recv, 16 * 1024 * 1024);

  let sflow = StreamFlow::with_recv_win(65_535, 4 * 1024 * 1024);
  assert_eq!(sflow.consume(2 * 1024 * 1024 - 1), None);
  assert_eq!(sflow.consume(1), Some(2 * 1024 * 1024));
  assert_eq!(sflow.recv.get(), 6 * 1024 * 1024);
}

#[test]
fn goaway_forwards_last_stream_and_error_code() {
  struct GoawayRole(Option<(u32, u32)>);
  impl Role<(), ()> for GoawayRole {
    const HEAD_OPENS_STREAM: bool = false;
    fn on_data(&mut self, _: &mut Conn<(), ()>, _: Frame, _: i64, _: Range<usize>) -> bool {
      true
    }
    fn on_head(&mut self, _: &mut Conn<(), ()>, _: u32, _: LocalBuf, _: bool) -> bool {
      true
    }
    fn reset(&mut self, _: &mut Conn<(), ()>, _: &Rc<Slot<()>>, _: u32, _: &'static str) {}
    fn abort(&mut self, _: &mut Conn<(), ()>, _: &Rc<Slot<()>>, _: u32) {}
    fn fail_all(&mut self, _: &mut Conn<(), ()>, _: Fail) {}
    fn peer_goaway(&mut self, _: &mut Conn<(), ()>, last: u32, code: u32) -> bool {
      self.0 = Some((last, code));
      code == 0
    }
    fn wake_send(&self) {}
    fn wake_write(&self) {}
  }

  let mut conn = Conn::<(), ()>::with_cfg((), 1024 * 1024, 32 * 1024);
  let mut role = GoawayRole(None);
  let goaway = Frame {
    kind: FRAME_GOAWAY,
    flag: 0,
    id: 0,
    payload: LocalBuf::copy_from_slice(&[0, 0, 0, 5, 0, 0, 0, 11]),
  };
  assert!(!conn.handle_frame(goaway, &mut role));
  assert_eq!(role.0, Some((5, 11)));
}

#[test]
fn write_pump_falls_back_on_unsupported_vectored_write() {
  struct EnvState {
    st: RefCell<Conn<(), ()>>,
    send_gate: Gate,
    write_gate: Gate,
    closed: Cell<bool>,
  }
  impl Env<()> for EnvState {
    type X = ();
    fn state(&self) -> &RefCell<Conn<(), ()>> {
      &self.st
    }
    fn send_gate(&self) -> &Gate {
      &self.send_gate
    }
    fn write_gate(&self) -> &Gate {
      &self.write_gate
    }
  }
  impl Writer<()> for EnvState {
    fn stop(&self) -> bool {
      self.closed.get()
    }
    fn fail_write(&self) {
      self.closed.set(true);
    }
  }

  struct NoVecSink(Rc<RefCell<Vec<u8>>>, Rc<Cell<usize>>);
  impl AsyncWriteRent for NoVecSink {
    async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      self.0.borrow_mut().extend_from_slice(buf.as_init());
      let len = buf.buf_len();
      (Ok(len), buf)
    }
    async fn flush(&mut self) -> IoResult<()> {
      Ok(())
    }
    async fn shutdown(&mut self) -> IoResult<()> {
      Ok(())
    }
  }
  impl AsyncWriteRentVec for NoVecSink {
    async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      self.1.set(self.1.get() + 1);
      (Err(IoError::new(ErrorKind::Unsupported)), buf)
    }
  }

  let env = Rc::new(EnvState {
    st: RefCell::new(Conn::new(())),
    send_gate: Gate::new(),
    write_gate: Gate::new(),
    closed: Cell::new(true),
  });
  {
    let mut st = env.st.borrow_mut();
    for _ in 0..70 {
      st.out.push(LocalBuf::from_static(b"a"));
    }
  }
  let out = Rc::new(RefCell::new(Vec::new()));
  let vec_calls = Rc::new(Cell::new(0));
  block_on(write_pump(
    NoVecSink(Rc::clone(&out), Rc::clone(&vec_calls)),
    env,
  ));
  assert_eq!(out.borrow().len(), 70);
  assert_eq!(vec_calls.get(), 1);
}
