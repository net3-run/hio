//! Client IP extraction through the generic request attributes.

use std::rc::Rc;

use hio_api_core::{Ctx, FrameTx, RpcHandler, RpcService};
use hio_srv::Router;
use hio_srv_mw::{Ip, RealIp};
use hio_test_http::{
  rpc::{rpc_req, sole_frame},
  run_once,
};

/// Test dispatcher: reports the extracted client IP.
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, _func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match ctx.extract::<Ip>().await {
      Ok(ip) => {
        let _ = tx.ok(&ip.0.to_string()).await;
      }
      Err(err) => {
        let _ = tx.send_state(err.0, err.1).await;
      }
    }
  }
}

#[test]
fn ip_extractor_reads_the_real_ip_attribute() {
  let app = || {
    Router::new()
      .put("/rpc", RpcService::new(Api))
      .layer(RealIp::new().trusted())
  };

  let resp = run_once(
    app(),
    &rpc_req("example.com", &[("X-Real-IP", "203.0.113.7")], &[1]),
  );
  assert_eq!(resp.status, 200);
  let frame = sole_frame(&resp);
  assert_eq!(
    icode::decode::<String>(frame.payload).expect("text"),
    "203.0.113.7"
  );

  // Without a trusted header the connected peer wins.
  let resp = run_once(app(), &rpc_req("example.com", &[], &[1]));
  let frame = sole_frame(&resp);
  assert_eq!(
    icode::decode::<String>(frame.payload).expect("text"),
    "127.0.0.1"
  );
}
