//! Reader, writer and drain tasks of one HTTP/2 connection.

use core::cell::RefCell;
use std::{net::SocketAddr, rc::Rc, time::Duration};

use hio_exec::timeout;
use hio_h2::{
  frame::{
    CODE_FRAME_SIZE, CODE_NO_ERROR, FRAME_GOAWAY, FrameReader, frame_buf, goaway_payload,
    read_frame_bounded,
  },
  gate::Gate,
  mux::{pump::Writer, send::Env},
};
use hio_signal::ShutdownFlag;
use hio_sync::Notify;
use hio_trait::{AsyncReadRent, ErrorKind};

use super::{
  dispatch::{RequestEnv, Shared},
  state::{ServerExtra, ServerSide, State, read_watchdog},
};
use crate::{h2::H2Cfg, layer::Service, router::Router, server::wait_shutdown};

/// Reader task that turns frames into per-stream work.
pub(crate) async fn read_pump<R, S, C>(
  mut rx: R,
  shared: Rc<Shared>,
  router: Rc<Router<S, C>>,
  cfg: H2Cfg,
  peer: SocketAddr,
  alt_svc: Option<&'static str>,
) where
  R: AsyncReadRent + 'static,
  S: 'static,
  C: Service<S> + 'static,
{
  let env = RequestEnv {
    router,
    cfg,
    peer,
    alt_svc,
  };
  let mut fr = FrameReader::new();
  loop {
    let watchdog = {
      let st = shared.state.borrow();
      if st.closed {
        return;
      }
      read_watchdog(&st)
    };
    let frame_res = match env.cfg.read_timeout {
      Some(dur) if watchdog => {
        match timeout(
          dur,
          read_frame_bounded(&mut rx, &mut fr, Some(env.cfg.head_timeout)),
        )
        .await
        {
          Ok(res) => res,
          // A timed-out read may have left a completion in flight, so the
          // connection is closed instead of resuming on a desynchronised window.
          Err(_) => {
            shared.fail_link();
            return;
          }
        }
      }
      _ => read_frame_bounded(&mut rx, &mut fr, Some(env.cfg.head_timeout)).await,
    };
    match frame_res {
      Ok(Some(frame)) => {
        if !shared.handle_frame(frame, &env) {
          return;
        }
      }
      Ok(None) => {
        shared.fail_link();
        return;
      }
      Err(err) => {
        // A frame above the advertised size still leaves a readable transport,
        // so the peer gets a `GOAWAY`; every other failure means the link is
        // gone and no frame can reach the peer anymore.
        if err.kind() == ErrorKind::InvalidData {
          shared.fail_conn(&env, CODE_FRAME_SIZE);
        } else {
          shared.fail_link();
        }
        return;
      }
    }
  }
}

impl Env<ServerSide> for Shared {
  type X = ServerExtra;

  fn state(&self) -> &RefCell<State> {
    &self.state
  }

  fn send_gate(&self) -> &Gate {
    &self.send_gate
  }

  fn write_gate(&self) -> &Gate {
    &self.write_gate
  }

  fn aborted(&self, extra: &ServerSide) -> bool {
    extra.aborted.get()
  }
}

impl Writer<ServerSide> for Shared {
  fn stop(&self) -> bool {
    // A drained `GOAWAY` lets the writer flush and leave; a closed connection
    // also leaves at once, so the queued `GOAWAY` of a failed connection still
    // reaches the peer before the transport shuts down.
    let st = self.state.borrow();
    st.closed || (st.goaway && st.stream_map.is_empty())
  }

  fn fail_write(&self) {
    let mut st = self.state.borrow_mut();
    if st.closed {
      return;
    }
    st.closed = true;
    self.abort_all(&mut st);
    drop(st);
    self.write_gate.bump();
  }
}

/// Watches the shutdown latch and drains the connection with `GOAWAY`.
pub(crate) async fn control(
  shared: Rc<Shared>,
  flag: Option<ShutdownFlag>,
  notify: Rc<Notify>,
  drain: Duration,
) {
  wait_shutdown(flag, notify).await;
  {
    let mut st = shared.state.borrow_mut();
    if st.closed {
      return;
    }
    st.goaway = true;
    // Latch the first reported id: a later connection error must not raise it.
    let last = match st.extra.goaway_last {
      Some(last) => last,
      None => {
        let last = st.ids.last();
        st.extra.goaway_last = Some(last);
        last
      }
    };
    let payload = goaway_payload(last, CODE_NO_ERROR);
    st.out.push(frame_buf(FRAME_GOAWAY, 0, 0, &payload));
  }
  shared.write_gate.bump();
  shared.send_gate.bump();
  if timeout(drain, wait_drain(Rc::clone(&shared)))
    .await
    .is_err()
  {
    // The drain window expired: abort whatever is left and let the connection
    // task stop the writer even if its transport write is stuck.
    let mut st = shared.state.borrow_mut();
    if !st.closed {
      st.closed = true;
      shared.abort_all(&mut st);
    }
  }
  // On a natural drain the writer sees `goaway` with an empty stream table and
  // flushes the queued `GOAWAY` itself; the bump wakes it for both paths.
  shared.write_gate.bump();
  shared.send_gate.bump();
}

/// Resolves once the connection state is closed.
pub(crate) async fn wait_closed(shared: Rc<Shared>) {
  shared
    .write_gate
    .wait_for(|| shared.state.borrow().closed.then_some(()))
    .await
}

/// Resolves once every accepted stream finished.
async fn wait_drain(shared: Rc<Shared>) {
  shared
    .drain_gate
    .wait_for(|| shared.state.borrow().stream_map.is_empty().then_some(()))
    .await
}
