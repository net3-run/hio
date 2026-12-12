//! End-to-end behaviour of the captcha token extractor.

use std::rc::Rc;

use hio_api_captcha::CaptchaToken;
use hio_api_core::{Ctx, FrameTx, Result, RpcHandler, RpcService, State};
use hio_srv::Router;
use hio_test_http::{
  rpc::{rpc_req, sole_frame},
  run_once,
};

/// Business error of the captcha-required call.
#[derive(Debug, icode::Encode)]
enum BizErr {
  /// The captcha was rejected.
  Locked,
}

/// Business function forwarding both extractor and token failures with `?`.
async fn need_captcha(ctx: &Ctx) -> Result<(), BizErr> {
  let token = ctx.extract::<CaptchaToken>().await?;
  if token.require()?.is_empty() {
    return Err(BizErr::Locked.into());
  }
  Ok(())
}

/// Test dispatcher: one function id per value under test.
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match func_id {
      3 => match ctx.extract::<CaptchaToken>().await {
        Ok(token) => {
          let _ = tx
            .ok(&token.0.as_deref().unwrap_or_default().to_vec())
            .await;
        }
        Err(err) => {
          let _ = tx.send_state(err.0, err.1).await;
        }
      },
      5 => match need_captcha(&ctx).await {
        Ok(()) => {
          let _ = tx.ok(&"captcha ok").await;
        }
        Err(err) => {
          let _ = tx.reply::<(), BizErr>(Err(err)).await;
        }
      },
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

#[test]
fn captcha_token_parsing() {
  // Canonical unpadded base64url of `hello`.
  let resp = run_once(
    Router::new().put("/rpc", RpcService::new(Api)),
    &rpc_req("x", &[("c", "aGVsbG8")], &[3]),
  );
  assert_eq!(resp.status, 200);
  let frame = sole_frame(&resp);
  assert_eq!(frame.state, State::Ok);
  assert_eq!(
    icode::decode::<Vec<u8>>(frame.payload).expect("bytes"),
    b"hello"
  );

  // Padding, foreign characters and an empty value are rejected.
  for bad in ["aGVsbG8=", "!!!!", "a", ""] {
    let resp = run_once(
      Router::new().put("/rpc", RpcService::new(Api)),
      &rpc_req("x", &[("c", bad)], &[3]),
    );
    assert_eq!(sole_frame(&resp).state, State::ArgsInvalid, "value {bad}");
  }

  // The absent case still extracts, as an empty token.
  let resp = run_once(
    Router::new().put("/rpc", RpcService::new(Api)),
    &rpc_req("x", &[], &[3]),
  );
  let frame = sole_frame(&resp);
  assert_eq!(frame.state, State::Ok);
  assert!(
    icode::decode::<Vec<u8>>(frame.payload)
      .expect("bytes")
      .is_empty()
  );
}

#[test]
fn captcha_require_forwards_status() {
  // `require()?` compiles and runs inside a `Result<_, BizErr>` function.
  let resp = run_once(
    Router::new().put("/rpc", RpcService::new(Api)),
    &rpc_req("x", &[("c", "aGVsbG8")], &[5]),
  );
  assert_eq!(sole_frame(&resp).state, State::Ok);

  let resp = run_once(
    Router::new().put("/rpc", RpcService::new(Api)),
    &rpc_req("x", &[], &[5]),
  );
  assert_eq!(sole_frame(&resp).state, State::Captcha);
}
