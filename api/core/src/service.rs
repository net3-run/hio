//! Batched RPC service for the `hio_srv` router.

use core::future::{Future, Ready, ready};
use std::rc::Rc;

use hio_exec::spawn_local;
use hio_http_base::vocab::StatusCode;
use hio_srv::{Ctx as SrvCtx, Handler, Response, StreamBody};

use crate::{
  call::{CallLi, RpcCfg},
  ctx::Ctx,
  frame::Frame,
  state::State,
  tx::{BatchShared, FrameTx},
};

/// Chunks buffered between the call tasks and the connection writer.
const FRAME_CHAN_CAP: usize = 32;

/// Calls whose write-head flags fit one stack bitmask.
const HEAD_MASK_CAP: usize = u64::BITS as usize;

/// One grouped RPC handler.
///
/// A generated dispatcher implements it: `writes_head` answers from the
/// compile-time signature table, and `call` decodes the argument, runs the
/// business function and writes the terminal frames.
pub trait RpcHandler {
  /// Whether a call to `func_id` may append response headers.
  ///
  /// Such a call must set every response field before writing its first frame:
  /// under channel backpressure the head may be released as soon as a frame
  /// cannot be queued, and a field added afterwards misses the wire.
  fn writes_head(&self, func_id: u32) -> bool;

  /// Runs one call and writes its frames through `tx`.
  fn call(
    &self,
    ctx: Rc<Ctx>,
    func_id: u32,
    call_id: u32,
    arg: Vec<u8>,
    tx: FrameTx,
  ) -> impl Future<Output = ()>;
}

/// Router endpoint of one grouped RPC service.
///
/// Mount it with [`hio_srv::Router::put`]. Every call of the decoded batch
/// starts through `hio_exec::spawn_local` on the current core; frames are
/// written in completion order.
pub struct RpcService<H> {
  /// Grouped dispatcher.
  handler: Rc<H>,
  /// Batch limits.
  cfg: RpcCfg,
}

impl<H> RpcService<H> {
  /// Wraps one handler.
  #[inline]
  pub fn new(handler: H) -> Self {
    Self {
      handler: Rc::new(handler),
      cfg: RpcCfg::default(),
    }
  }

  /// Replaces the batch limits.
  #[inline]
  pub fn with_cfg(mut self, cfg: RpcCfg) -> Self {
    self.cfg = cfg;
    self
  }

  /// Replaces the maximum call count of one batch.
  #[inline]
  pub fn with_batch_limit(mut self, limit: usize) -> Self {
    self.cfg.batch_limit = limit;
    self
  }
}

impl<H: RpcHandler + 'static> RpcService<H> {
  /// Decodes one batch and starts every call of it.
  fn dispatch<S>(&self, srv: SrvCtx<S>) -> Response {
    let body = srv.body();
    if body.is_empty() {
      return frame_response(State::ArgsInvalid);
    }
    // Reject an oversized body before the columnar decoder allocates.
    if body.len() > self.cfg.max_raw_len() {
      return frame_response(State::BatchLimit);
    }
    let call_li = match icode::decode::<CallLi>(body) {
      Ok(call_li) => call_li,
      Err(_) => return frame_response(State::ArgsInvalid),
    };
    if let Err(state) = call_li.check(&self.cfg) {
      return frame_response(state);
    }
    let ctx = Rc::new(Ctx::from_srv(&srv));
    // Resolve every write-head flag once, so the count and the spawned tasks
    // cannot disagree about a handler that is not a pure function. A small
    // batch keeps the flags in one stack word instead of a heap vector.
    let call_cnt = call_li.func_li.len();
    let mut head_mask = 0u64;
    let mut head_li = Vec::new();
    let mut pending_head_cnt = 0usize;
    if call_cnt <= HEAD_MASK_CAP {
      for (idx, &func_id) in call_li.func_li.iter().enumerate() {
        if self.handler.writes_head(func_id) {
          head_mask |= 1u64 << idx;
          pending_head_cnt += 1;
        }
      }
    } else {
      head_li.reserve(call_cnt);
      for &func_id in &call_li.func_li {
        let head = self.handler.writes_head(func_id);
        head_li.push(head);
        pending_head_cnt += usize::from(head);
      }
    }
    let deferred = pending_head_cnt > 0;
    let (tx, body) = StreamBody::channel(FRAME_CHAN_CAP);
    let shared = Rc::new(BatchShared::new(tx, Rc::clone(&ctx), pending_head_cnt));
    let CallLi {
      id_li,
      func_li,
      arg_li,
    } = call_li;
    for (idx, ((call_id, func_id), arg)) in id_li.into_iter().zip(func_li).zip(arg_li).enumerate() {
      let head = if call_cnt <= HEAD_MASK_CAP {
        head_mask & (1u64 << idx) != 0
      } else {
        head_li[idx]
      };
      let handler = Rc::clone(&self.handler);
      let call_ctx = Rc::clone(&ctx);
      let frame_tx = FrameTx::new(call_id, Rc::clone(&shared), head);
      // The call owns its sender: when the future returns, panics or is
      // cancelled, dropping the last clone accounts the head barrier.
      spawn_local(async move {
        handler
          .call(call_ctx, func_id, call_id, arg, frame_tx)
          .await;
      })
      .detach();
    }
    let mut resp = if deferred {
      Response::stream_deferred(body)
    } else {
      Response::stream(body)
    };
    if !deferred {
      // A deferred batch applies these fields when the barrier releases.
      if let Some(status) = ctx.status_override() {
        resp = resp.with_status(status);
      }
      for (name, val) in ctx.take_header_li() {
        resp = resp.header(name, val);
      }
    }
    resp
  }
}

impl<S, H: RpcHandler + 'static> Handler<S, ()> for RpcService<H> {
  type Fut = Ready<Response>;
  type Res = Response;

  #[inline]
  fn call(&self, ctx: SrvCtx<S>) -> Self::Fut {
    ready(self.dispatch(ctx))
  }
}

/// Builds a buffered response carrying one protocol-error frame.
fn frame_response(state: State) -> Response {
  Response::from_vec(StatusCode::OK, Frame::new(0, state, Vec::new()).into_vec())
}
