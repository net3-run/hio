//! End-to-end behaviour of the device cookie middleware and extractor.

use std::rc::Rc;

use hio_api_cookie::{CookieDomain, CookieErr, CookieI, DeviceId};
use hio_api_core::{Ctx, FrameTx, RpcHandler, RpcService};
use hio_srv::{Router, Service};
use hio_test_http::{
  Resp,
  rpc::{rpc_req, sole_frame},
  run_once,
};

/// Test dispatcher: reports the resolved device id and its flags.
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, _func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match ctx.extract::<DeviceId>().await {
      Ok(dev) => {
        let text = format!(
          "{}:{}:{}",
          dev.as_b64(),
          u8::from(dev.is_new()),
          u8::from(dev.is_renew())
        );
        let _ = tx.ok(&text).await;
      }
      Err(err) => {
        let _ = tx.send_state(err.0, err.1).await;
      }
    }
  }
}

/// Cookie views over a parsed response.
trait CookieResp {
  /// Every `Set-Cookie` value.
  fn cookie_li(&self) -> Vec<&str>;

  /// One cookie value by name.
  fn cookie(&self, name: &str) -> Option<&str>;
}

impl CookieResp for Resp {
  fn cookie_li(&self) -> Vec<&str> {
    self
      .field_li
      .iter()
      .filter(|(key, _)| key.eq_ignore_ascii_case("set-cookie"))
      .map(|(_, val)| val.as_str())
      .collect()
  }

  fn cookie(&self, name: &str) -> Option<&str> {
    self.cookie_li().into_iter().find_map(|line| {
      let (pair, _) = line.split_once(';').unwrap_or((line, ""));
      let (key, val) = pair.split_once('=')?;
      (key == name).then_some(val)
    })
  }
}

/// Builds the device app with one cookie policy.
fn device_app(cfg: CookieI) -> Router<(), impl Service<()>> {
  Router::new().put("/rpc", RpcService::new(Api)).layer(cfg)
}

/// Device cookie value, `<id><day>`.
fn device_value(resp: &Resp) -> String {
  resp.cookie("i").expect("device cookie").to_owned()
}

/// Id part of a device cookie value.
fn device_id(value: &str) -> &str {
  value.get(..22).expect("id prefix")
}

/// Day part of a device cookie value.
fn device_day(value: &str) -> &str {
  value.get(22..).expect("day suffix")
}

#[test]
fn cookie_issues_once_and_reuses() {
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[], &[1]),
  );
  assert_eq!(resp.status, 200);
  let cookie_li = resp.cookie_li();
  assert_eq!(cookie_li.len(), 1, "one device cookie");
  let value = device_value(&resp);
  let id = device_id(&value);
  assert_eq!(value.len(), 26, "22 id and 4 day characters");
  assert_eq!(id.len(), 22, "16 bytes in unpadded base64url");
  assert_eq!(device_day(&value).len(), 4, "three bytes in base64url");
  let id_cookie = cookie_li
    .iter()
    .find(|line| line.starts_with("i="))
    .expect("device cookie");
  assert!(id_cookie.starts_with(&format!("i={value};")));
  for attr in [
    "Max-Age=34560000",
    "Secure",
    "Path=/",
    "Partitioned",
    "HttpOnly",
  ] {
    assert!(id_cookie.contains(attr), "missing {attr}: {id_cookie}");
  }
  assert!(!id_cookie.contains("Domain="), "host-only cookie");

  let frame = sole_frame(&resp);
  let val = icode::decode::<String>(frame.payload).expect("text");
  assert_eq!(val, format!("{id}:1:0"));

  // A live value writes nothing.
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[("Cookie", &format!("i={value}"))], &[1]),
  );
  assert!(resp.cookie_li().is_empty(), "no cookie is reissued");
  let frame = sole_frame(&resp);
  let val = icode::decode::<String>(frame.payload).expect("text");
  assert_eq!(val, format!("{id}:0:0"));
}

#[test]
fn cookie_renews_stale_day() {
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[], &[1]),
  );
  let value = device_value(&resp);
  let id = device_id(&value);

  // Day zero is always older than the renewal interval.
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[("Cookie", &format!("i={id}AAAA"))], &[1]),
  );
  let renewed = device_value(&resp);
  assert_eq!(device_id(&renewed), id, "the id survives renewal");
  assert_ne!(renewed, format!("{id}AAAA"), "the day is rewritten");
  let frame = sole_frame(&resp);
  let val = icode::decode::<String>(frame.payload).expect("text");
  assert_eq!(val, format!("{id}:0:1"));

  // The largest day value is in the future and is not trusted.
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[("Cookie", &format!("i={id}____"))], &[1]),
  );
  assert_eq!(device_id(&device_value(&resp)), id);
  let val = icode::decode::<String>(sole_frame(&resp).payload).expect("text");
  assert_eq!(val, format!("{id}:0:1"));
}

#[test]
fn cookie_accepts_id_without_day() {
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[], &[1]),
  );
  let value = device_value(&resp);
  let id = device_id(&value);

  // A bare id keeps the identity but always carries a fresh day.
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[("Cookie", &format!("i={id}"))], &[1]),
  );
  let renewed = device_value(&resp);
  assert_eq!(device_id(&renewed), id);
  assert_ne!(renewed, id, "day is written");
  let val = icode::decode::<String>(sole_frame(&resp).payload).expect("text");
  assert_eq!(val, format!("{id}:0:1"));
}

#[test]
fn cookie_reissues_malformed_id() {
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("example.com", &[("Cookie", "i=AAAA")], &[1]),
  );
  let value = device_value(&resp);
  assert_ne!(device_id(&value), "AAAA", "a short id is replaced");
  let frame = sole_frame(&resp);
  let val = icode::decode::<String>(frame.payload).expect("text");
  assert!(val.ends_with(":1:0"), "reported as new: {val}");
}

#[test]
fn cookie_accepts_quoted_and_duplicate_values() {
  let app = || device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY));
  let resp = run_once(app(), &rpc_req("example.com", &[], &[1]));
  let value = device_value(&resp);
  let id = device_id(&value);

  // RFC 6265 allows the value inside double quotes.
  let resp = run_once(
    app(),
    &rpc_req(
      "example.com",
      &[("Cookie", &format!("i=\"{value}\""))],
      &[1],
    ),
  );
  assert!(resp.cookie_li().is_empty(), "quoted id is reused");
  let val = icode::decode::<String>(sole_frame(&resp).payload).expect("text");
  assert_eq!(val, format!("{id}:0:0"));

  // An invalid duplicate before a valid one does not hide the valid value.
  let resp = run_once(
    app(),
    &rpc_req(
      "example.com",
      &[("Cookie", "i=AAAA"), ("Cookie", &format!("i=\"{value}\""))],
      &[1],
    ),
  );
  assert!(resp.cookie_li().is_empty(), "later valid id wins");
  let val = icode::decode::<String>(sole_frame(&resp).payload).expect("text");
  assert_eq!(val, format!("{id}:0:0"));
}

#[test]
fn cookie_name_validation() {
  assert!(CookieI::new().with_name("sid").is_ok());
  assert!(CookieI::new().with_name("bad name").is_err());
  assert!(CookieI::new().with_name("").is_err());
}

#[test]
fn cookie_domain_policy() {
  // Auto: the last two labels of a multi-label host.
  let resp = run_once(
    device_app(CookieI::new()),
    &rpc_req("a.example.com", &[], &[1]),
  );
  assert!(resp.cookie("i").is_some());
  assert_eq!(
    resp
      .cookie_li()
      .iter()
      .find(|line| line.starts_with("i="))
      .map(|line| line.contains("Domain=example.com")),
    Some(true)
  );

  // Auto: a host without a registrable domain omits the attribute. A host
  // carrying attribute delimiters must not reach the `Domain` field.
  for host in [
    "localhost",
    "sub.localhost",
    "127.0.0.1:8080",
    "[::1]:8080",
    "single",
    "foo.127.0.0.1",
    "a.b; Domain=evil.com",
    "bad;evil.example.com",
  ] {
    let resp = run_once(device_app(CookieI::new()), &rpc_req(host, &[], &[1]));
    let id_cookie = resp
      .cookie_li()
      .into_iter()
      .find(|line| line.starts_with("i="))
      .expect("device cookie");
    assert!(!id_cookie.contains("Domain="), "host {host}: {id_cookie}");
  }

  // A valid host keeps its registrable domain and drops the port.
  let resp = run_once(
    device_app(CookieI::new()),
    &rpc_req("example.com:8443", &[], &[1]),
  );
  let id_cookie = resp
    .cookie_li()
    .into_iter()
    .find(|line| line.starts_with("i="))
    .expect("device cookie");
  assert!(
    id_cookie.contains("Domain=example.com;"),
    "port is stripped: {id_cookie}"
  );

  // Fixed always sends the configured domain, lower-cased.
  let resp = run_once(
    device_app(
      CookieI::new().with_domain(CookieDomain::fixed("Example.ORG").expect("valid domain")),
    ),
    &rpc_req("a.example.com", &[], &[1]),
  );
  assert!(
    resp
      .cookie_li()
      .iter()
      .any(|line| line.starts_with("i=") && line.contains("Domain=example.org"))
  );

  // Host-only never sends one.
  let resp = run_once(
    device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY)),
    &rpc_req("a.example.com", &[], &[1]),
  );
  assert!(
    !resp.cookie_li().iter().any(|line| line.contains("Domain=")),
    "host-only cookie carries no Domain"
  );
}

#[test]
fn tld_level_one_is_rejected_not_widened() {
  assert!(matches!(
    CookieI::new().with_tld_level(1),
    Err(CookieErr::BadTldLevel)
  ));
  assert!(matches!(
    CookieI::new().with_tld_level(0),
    Err(CookieErr::BadTldLevel)
  ));
  let cfg = CookieI::new().with_tld_level(2).expect("level 2 is legal");
  let resp = run_once(device_app(cfg), &rpc_req("a.example.com", &[], &[1]));
  assert!(
    resp
      .cookie_li()
      .iter()
      .any(|line| line.starts_with("i=") && line.contains("Domain=example.com")),
    "level 2 still emits the parent domain"
  );
}

#[test]
fn cookie_ignores_non_ascii_value() {
  let app = || device_app(CookieI::new().with_domain(CookieDomain::HOST_ONLY));
  // Twenty-one ASCII bytes, a two-byte character straddling the 22-byte
  // id/day split, then three ASCII bytes: 26 bytes with no char boundary at
  // the split index.
  let val = format!("{}é{}", "A".repeat(21), "AAA");
  assert_eq!(val.len(), 26);
  let resp = run_once(
    app(),
    &rpc_req("example.com", &[("Cookie", &format!("i={val}"))], &[1]),
  );
  let issued = device_value(&resp);
  let id = device_id(&issued);
  assert_eq!(id.len(), 22, "a fresh id is issued");
  let text = icode::decode::<String>(sole_frame(&resp).payload).expect("text");
  assert_eq!(text, format!("{id}:1:0"));
}
