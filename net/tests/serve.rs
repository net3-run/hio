//! Behaviour of the shared accept loops: a handler failure closes only its own
//! connection and never ends the accept loop.

use std::{
  cell::{Cell, RefCell},
  future::{Future, poll_fn},
  pin::pin,
  task::{Context, Poll, Waker},
};

use hio_net::{Acceptor, serve, serve_with};
use hio_trait::{ErrorKind, IoError, IoResult};

/// Acceptor that yields `total` connections and then fails forever.
struct TestAcceptor {
  /// Connections handed out before the accept failure.
  total: usize,
  /// Index of the next connection.
  next: Cell<usize>,
}

impl TestAcceptor {
  /// Builds an acceptor of `total` connections.
  fn new(total: usize) -> Self {
    Self {
      total,
      next: Cell::new(0),
    }
  }
}

impl Acceptor for TestAcceptor {
  type Conn = usize;

  fn accept_next(&self) -> impl Future<Output = IoResult<usize>> {
    let idx = self.next.get();
    self.next.set(idx + 1);
    poll_fn(move |_| {
      Poll::Ready(if idx < self.total {
        Ok(idx)
      } else {
        Err(IoError::new(ErrorKind::Other))
      })
    })
  }
}

/// Runs `fut` to completion on this thread.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

#[test]
fn serve_keeps_accepting_after_a_handler_error() {
  let listener = TestAcceptor::new(4);
  let seen = RefCell::new(Vec::new());
  let out = block_on(serve(&listener, async |conn: usize| {
    seen.borrow_mut().push(conn);
    Err::<(), IoError>(IoError::new(ErrorKind::BrokenPipe))
  }));
  // Every connection reached the handler, and only the accept failure ended
  // the loop.
  assert_eq!(*seen.borrow(), [0, 1, 2, 3]);
  assert_eq!(
    out.expect_err("accept failure ends the loop").kind(),
    ErrorKind::Other
  );
}

#[test]
fn serve_with_reports_every_handler_error() {
  let listener = TestAcceptor::new(3);
  let err_cnt = Cell::new(0usize);
  let out = block_on(serve_with(
    &listener,
    async |_conn: usize| Err::<(), IoError>(IoError::new(ErrorKind::UnexpectedEof)),
    |_err| err_cnt.set(err_cnt.get() + 1),
  ));
  assert_eq!(err_cnt.get(), 3);
  assert_eq!(
    out.expect_err("accept failure ends the loop").kind(),
    ErrorKind::Other
  );
}
