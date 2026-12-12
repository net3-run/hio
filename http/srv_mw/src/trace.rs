//! Request timing log middleware.

use std::{borrow::Cow, time::Instant};

use hio_http_base::vocab::Method;
use hio_srv::{Ctx as SrvCtx, Layer, Response, Service};
use log::{Level, info, log_enabled};

/// Log target of the middleware.
const TARGET: &str = "hio_srv_mw::trace";

/// Logs method, path, status, peer and elapsed time of every request.
///
/// Elapsed time covers dispatch through the inner service. For a deferred RPC
/// head the status is the one the service returned; a call task may still
/// override it while the head waits. No time is measured and nothing is
/// allocated when the target does not emit `Info`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TraceLog;

impl TraceLog {
  /// Builds the middleware.
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Service produced by [`TraceLog`].
pub struct TraceLogSvc<Inner> {
  /// Wrapped service.
  inner: Inner,
}

impl<Inner> Layer<Inner> for TraceLog {
  type Service = TraceLogSvc<Inner>;

  #[inline]
  fn wrap(&self, inner: Inner) -> Self::Service {
    TraceLogSvc { inner }
  }
}

impl<S, Inner: Service<S>> Service<S> for TraceLogSvc<Inner> {
  async fn call(&self, ctx: SrvCtx<S>) -> Response {
    if !log_enabled!(target: TARGET, Level::Info) {
      return self.inner.call(ctx).await;
    }
    let method = match ctx.method() {
      Method::Other => Cow::Owned(ctx.method_str().to_owned()),
      method => Cow::Borrowed(method.as_str()),
    };
    let path = ctx.path().to_owned();
    let peer = ctx.peer().ip();
    let start = Instant::now();
    let resp = self.inner.call(ctx).await;
    info!(
      target: TARGET,
      "{method} {path} {} {peer} {}us",
      resp.status().as_u16(),
      start.elapsed().as_micros()
    );
    resp
  }
}
