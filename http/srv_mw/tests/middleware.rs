//! End-to-end behaviour of the generic middleware.

use core::{
  cell::{Cell, RefCell},
  net::IpAddr,
};
use std::rc::Rc;

use hio_exec::Executor;
use hio_http_base::vocab::Method;
use hio_mock::MockDriver;
use hio_srv::{Ctx, Layer, Response, Router, Service};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog, real_ip_of};
use hio_test_http::{request, request_once, run_once};
use hio_trait::DriverCfg;
use log::{LevelFilter, Log, Metadata, Record};

thread_local! {
  /// Records written through the test logger on this core.
  static LOG_CNT: Cell<usize> = const { Cell::new(0) };
  /// Body of the last record written on this core.
  static LOG_MSG: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Routes every `log` record into the thread-local counters.
struct TestLogger;

impl Log for TestLogger {
  fn enabled(&self, _meta: &Metadata<'_>) -> bool {
    true
  }

  fn log(&self, record: &Record<'_>) {
    LOG_CNT.with(|cnt| cnt.set(cnt.get() + 1));
    LOG_MSG.with(|msg| *msg.borrow_mut() = record.args().to_string());
  }

  fn flush(&self) {}
}

/// Handler echoing the resolved client IP.
async fn echo_ip(ctx: Ctx<()>) -> String {
  real_ip_of(&ctx).to_string()
}

#[test]
fn real_ip_trusted_headers() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let app = || {
      Router::new()
        .get("/hi", echo_ip)
        .layer(RealIp::new().trusted())
    };

    // `CF-Connecting-IP` outranks the other headers.
    let resp = request_once(
      &driver,
      app(),
      &request(
        "GET",
        "/hi",
        "x",
        &[
          ("CF-Connecting-IP", "9.9.9.9"),
          ("X-Real-IP", "8.8.8.8"),
          ("X-Forwarded-For", "7.7.7.7, 6.6.6.6"),
        ],
        &[],
      ),
    )
    .await;
    assert_eq!(resp.text(), "9.9.9.9");

    // `X-Real-IP` wins when the CDN header is absent.
    let resp = request_once(
      &driver,
      app(),
      &request(
        "GET",
        "/hi",
        "x",
        &[("X-Real-IP", "8.8.8.8"), ("X-Forwarded-For", "7.7.7.7")],
        &[],
      ),
    )
    .await;
    assert_eq!(resp.text(), "8.8.8.8");

    // `X-Forwarded-For` keeps the last entry, the address the proxy appended.
    let resp = request_once(
      &driver,
      app(),
      &request(
        "GET",
        "/hi",
        "x",
        &[("X-Forwarded-For", "7.7.7.7, 10.0.0.1:443")],
        &[],
      ),
    )
    .await;
    assert_eq!(resp.text(), "10.0.0.1");

    // A proxy that appends a second field line wins over the client's line.
    let resp = request_once(
      &driver,
      app(),
      &request(
        "GET",
        "/hi",
        "x",
        &[
          ("X-Forwarded-For", "6.6.6.6"),
          ("X-Forwarded-For", "10.0.0.2"),
        ],
        &[],
      ),
    )
    .await;
    assert_eq!(resp.text(), "10.0.0.2");

    // A bracketed IPv6 entry with a port.
    let resp = request_once(
      &driver,
      app(),
      &request(
        "GET",
        "/hi",
        "x",
        &[("X-Forwarded-For", "[2001:db8::1]:8443")],
        &[],
      ),
    )
    .await;
    assert_eq!(resp.text(), "2001:db8::1");

    // Malformed entries are rejected instead of half-parsed.
    for bad in [
      "[127.0.0.1]:8080",
      "[1.2.3.4]:8080",
      "9.9.9.9:+80",
      "9.9.9.9:",
      "1:2:3:4:5:6:7:8:9",
      "[::1]:",
    ] {
      let resp = request_once(
        &driver,
        app(),
        &request("GET", "/hi", "x", &[("X-Forwarded-For", bad)], &[]),
      )
      .await;
      assert_eq!(resp.text(), "127.0.0.1", "value {bad}");
    }

    // A single-value header must appear exactly once: a client-forged first
    // line plus a proxy-appended second line is ambiguous, and no lower-priority
    // header is consulted.
    for (high, low) in [
      ("CF-Connecting-IP", "X-Real-IP"),
      ("X-Real-IP", "X-Forwarded-For"),
    ] {
      let resp = request_once(
        &driver,
        app(),
        &request(
          "GET",
          "/hi",
          "x",
          &[(high, "1.1.1.1"), (high, "9.9.9.9"), (low, "8.8.8.8")],
          &[],
        ),
      )
      .await;
      assert_eq!(resp.text(), "127.0.0.1", "duplicate {high}");
    }

    // A single-value header is a bare address: a comma list is malformed, not
    // a value whose tail is trusted.
    for name in ["CF-Connecting-IP", "X-Real-IP"] {
      let resp = request_once(
        &driver,
        app(),
        &request("GET", "/hi", "x", &[(name, "garbage, 1.2.3.4")], &[]),
      )
      .await;
      assert_eq!(resp.text(), "127.0.0.1", "comma in {name}");
    }

    // A header that is present but malformed wins outright: no lower-priority
    // header is consulted, so the request falls back to the peer.
    for (high, low) in [
      ("CF-Connecting-IP", "X-Real-IP"),
      ("CF-Connecting-IP", "X-Forwarded-For"),
      ("X-Real-IP", "X-Forwarded-For"),
    ] {
      let resp = request_once(
        &driver,
        app(),
        &request(
          "GET",
          "/hi",
          "x",
          &[(high, "not-an-ip"), (low, "8.8.8.8")],
          &[],
        ),
      )
      .await;
      assert_eq!(resp.text(), "127.0.0.1", "{high} outranks {low}");
    }

    // No proxy header at all falls back to the connected peer.
    let resp = request_once(&driver, app(), &request("GET", "/hi", "x", &[], &[])).await;
    assert_eq!(resp.text(), "127.0.0.1");

    // No usable header falls back to the connected peer.
    let resp = request_once(
      &driver,
      app(),
      &request("GET", "/hi", "x", &[("X-Forwarded-For", "not-an-ip")], &[]),
    )
    .await;
    assert_eq!(resp.text(), "127.0.0.1");
  });
}

#[test]
fn real_ip_untrusted_ignores_headers() {
  let resp = run_once(
    Router::new().get("/hi", echo_ip).layer(RealIp::new()),
    &request("GET", "/hi", "x", &[("CF-Connecting-IP", "9.9.9.9")], &[]),
  );
  assert_eq!(resp.text(), "127.0.0.1");

  // Without the layer the context uses the peer, never a forgeable header.
  let resp = run_once(
    Router::new().get("/hi", echo_ip),
    &request("GET", "/hi", "x", &[("X-Real-IP", "8.8.8.8")], &[]),
  );
  assert_eq!(resp.text(), "127.0.0.1");
}

/// Layer that injects a fixed client IP through the typed entry point.
struct FixedIp(IpAddr);

/// Service produced by [`FixedIp`].
struct FixedIpSvc<C>(C, IpAddr);

impl<C> Layer<C> for FixedIp {
  type Service = FixedIpSvc<C>;

  fn wrap(&self, inner: C) -> Self::Service {
    FixedIpSvc(inner, self.0)
  }
}

impl<S, C: Service<S>> Service<S> for FixedIpSvc<C> {
  async fn call(&self, mut ctx: Ctx<S>) -> Response {
    hio_srv_mw::set_real_ip(&mut ctx, self.1);
    self.0.call(ctx).await
  }
}

#[test]
fn real_ip_typed_entry_injects_address() {
  let ip: IpAddr = "203.0.113.9".parse().expect("ip");
  let resp = run_once(
    Router::new().get("/hi", echo_ip).layer(FixedIp(ip)),
    &request("GET", "/hi", "x", &[("X-Real-IP", "8.8.8.8")], &[]),
  );
  assert_eq!(resp.text(), "203.0.113.9");
}

#[test]
fn cors_preflight_and_actual_request() {
  let resp = run_once(
    Router::new().get("/hi", || async { "ok" }).layer(
      Cors::new()
        .with_origin(CorsOrigin::Echo)
        .with_credential(true),
    ),
    &request(
      "OPTIONS",
      "/hi",
      "x",
      &[
        ("Origin", "https://a.example"),
        ("Access-Control-Request-Method", "PUT"),
      ],
      &[],
    ),
  );
  assert_eq!(resp.status, 204);
  assert_eq!(
    resp.header("access-control-allow-origin"),
    Some("https://a.example")
  );
  assert_eq!(resp.header("vary"), Some("Origin"));
  assert_eq!(
    resp.header("access-control-allow-credentials"),
    Some("true")
  );
  assert_eq!(resp.header("access-control-max-age"), Some("86400"));
  let method = resp
    .header("access-control-allow-methods")
    .expect("allowed methods");
  assert!(method.contains("PUT"), "methods: {method}");
  let header_li = resp
    .header("access-control-allow-headers")
    .expect("allowed headers")
    .split(',')
    .map(str::trim)
    .collect::<Vec<_>>();
  // The default policy allows no application-specific header.
  assert_eq!(header_li, ["content-type"]);

  // An actual request echoes the origin and keeps the body.
  let resp = run_once(
    Router::new().get("/hi", || async { "ok" }).layer(
      Cors::new()
        .with_origin(CorsOrigin::Echo)
        .with_credential(true),
    ),
    &request("GET", "/hi", "x", &[("Origin", "https://a.example")], &[]),
  );
  assert_eq!(resp.status, 200);
  assert_eq!(resp.body, b"ok");
  assert_eq!(
    resp.header("access-control-allow-origin"),
    Some("https://a.example")
  );
  assert_eq!(resp.header("vary"), Some("Origin"));
}

#[test]
fn cors_plain_options_reaches_the_router() {
  // A cross-origin `OPTIONS` without `Access-Control-Request-Method` is an
  // ordinary request, not a preflight, and must not be answered by the layer.
  let resp = run_once(
    Router::new()
      .route("/hi", Method::Options, || async { "options" })
      .layer(Cors::new().with_origin(CorsOrigin::Echo)),
    &request(
      "OPTIONS",
      "/hi",
      "x",
      &[("Origin", "https://a.example")],
      &[],
    ),
  );
  assert_eq!(resp.status, 200);
  assert_eq!(resp.body, b"options");
  assert_eq!(resp.header("access-control-allow-methods"), None);
}

#[test]
fn cors_duplicate_origin_is_rejected() {
  // Two `Origin` lines are ambiguous: nothing is reflected, and a preflight is
  // not answered by the layer, so the request reaches the router.
  let resp = run_once(
    Router::new().get("/hi", || async { "ok" }).layer(
      Cors::new()
        .with_origin(CorsOrigin::Echo)
        .with_credential(true),
    ),
    &request(
      "GET",
      "/hi",
      "x",
      &[
        ("Origin", "https://a.example"),
        ("Origin", "https://b.example"),
      ],
      &[],
    ),
  );
  assert_eq!(resp.status, 200);
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("vary"), Some("Origin"));

  let resp = run_once(
    Router::new()
      .route("/hi", Method::Options, || async { "options" })
      .layer(Cors::new().with_origin(CorsOrigin::Echo)),
    &request(
      "OPTIONS",
      "/hi",
      "x",
      &[
        ("Origin", "https://a.example"),
        ("Origin", "https://b.example"),
        ("Access-Control-Request-Method", "PUT"),
      ],
      &[],
    ),
  );
  assert_eq!(resp.status, 200);
  assert_eq!(resp.body, b"options");
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("access-control-allow-methods"), None);
}

#[test]
fn cors_extra_header_is_explicit() {
  // A caller that needs another header appends it.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new().allow_header("c")),
    &request(
      "OPTIONS",
      "/hi",
      "x",
      &[
        ("Origin", "https://a.example"),
        ("Access-Control-Request-Method", "PUT"),
      ],
      &[],
    ),
  );
  let header_li = resp
    .header("access-control-allow-headers")
    .expect("allowed headers")
    .split(',')
    .map(str::trim)
    .collect::<Vec<_>>();
  assert_eq!(header_li, ["content-type", "c"]);
}

#[test]
fn cors_fixed_origin_rejects_unknown() {
  let app = || {
    Router::new().get("/hi", || async { "ok" }).layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://ok.example".to_owned()]))
        .with_credential(false),
    )
  };
  let resp = run_once(
    app(),
    &request("GET", "/hi", "x", &[("Origin", "https://ok.example")], &[]),
  );
  assert_eq!(
    resp.header("access-control-allow-origin"),
    Some("https://ok.example")
  );
  assert_eq!(resp.header("access-control-allow-credentials"), None);

  let resp = run_once(
    app(),
    &request("GET", "/hi", "x", &[("Origin", "https://bad.example")], &[]),
  );
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("vary"), Some("Origin"));
}

#[test]
fn cors_any_origin() {
  // The default policy carries no credentials, so the wildcard is emitted.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new()),
    &request("GET", "/hi", "x", &[("Origin", "https://a.example")], &[]),
  );
  assert_eq!(resp.header("access-control-allow-origin"), Some("*"));
  assert_eq!(resp.header("access-control-allow-credentials"), None);
  assert_eq!(resp.header("vary"), None);

  // Credentials cannot pair with `*`, so the request origin is reflected.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new().with_credential(true)),
    &request("GET", "/hi", "x", &[("Origin", "https://a.example")], &[]),
  );
  assert_eq!(
    resp.header("access-control-allow-origin"),
    Some("https://a.example")
  );
  assert_eq!(
    resp.header("access-control-allow-credentials"),
    Some("true")
  );
  assert_eq!(resp.header("vary"), Some("Origin"));
}

#[test]
fn cors_credential_without_origin() {
  // Credentials never pair with `*`; without an origin there is nothing to
  // reflect, and the response still varies on `Origin`.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new().with_credential(true)),
    &request("GET", "/hi", "x", &[], &[]),
  );
  assert_eq!(resp.status, 200);
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("access-control-allow-credentials"), None);
  assert_eq!(resp.header("vary"), Some("Origin"));

  // `Echo` depends on the request origin even when it is absent.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new().with_origin(CorsOrigin::Echo)),
    &request("GET", "/hi", "x", &[], &[]),
  );
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("vary"), Some("Origin"));

  // An empty origin is not reflected either.
  let resp = run_once(
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(Cors::new().with_credential(true)),
    &request("GET", "/hi", "x", &[("Origin", "")], &[]),
  );
  assert_eq!(resp.header("access-control-allow-origin"), None);
  assert_eq!(resp.header("access-control-allow-credentials"), None);
  assert_eq!(resp.header("vary"), Some("Origin"));
}

#[test]
fn body_limit_rejects_oversized_body() {
  let app = || {
    Router::new()
      .put("/hi", || async { "ok" })
      .layer(BodyLimit::new(32))
  };

  // A body above the limit is rejected before dispatch.
  let resp = run_once(app(), &request("PUT", "/hi", "x", &[], &[0u8; 64]));
  assert_eq!(resp.status, 413);

  // A body inside the limit still reaches the handler.
  let resp = run_once(app(), &request("PUT", "/hi", "x", &[], &[0u8; 16]));
  assert_eq!(resp.status, 200);
  assert_eq!(resp.body, b"ok");
}

#[test]
fn trace_log_counts_only_when_enabled() {
  let app = || {
    Router::new()
      .get("/hi", || async { "ok" })
      .layer(TraceLog::new())
  };

  // A disabled target measures nothing.
  log::set_max_level(LevelFilter::Off);
  let resp = run_once(app(), &request("GET", "/hi", "x", &[], &[]));
  assert_eq!(resp.status, 200);
  assert_eq!(LOG_CNT.with(Cell::get), 0);

  // An enabled target writes exactly one line per request.
  log::set_logger(&TestLogger).expect("test logger installs once");
  log::set_max_level(LevelFilter::Info);
  let resp = run_once(app(), &request("GET", "/hi", "x", &[], &[]));
  assert_eq!(resp.status, 200);
  assert_eq!(LOG_CNT.with(Cell::get), 1);
  let msg = LOG_MSG.with(|msg| msg.borrow().clone());
  assert!(msg.starts_with("GET /hi 200 127.0.0.1 "), "message: {msg}");
}
