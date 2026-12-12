// DON'T EDIT , GEN BY hio_api_gen

use crate::api::demo::biz;
use crate::api::demo::captcha;
use crate::api::demo::fast;
use crate::api::demo::limit;
use crate::api::demo::login;
use crate::api::demo::signin;
use crate::api::demo::slow;
use crate::api::demo::stream_num;
use crate::api::demo::stream_sent;
use crate::api::demo::who;
use hio_api_core::Ctx;
use hio_api_core::Ext;
use hio_api_core::FrameTx;
use hio_api_core::RpcHandler;
use hio_api_core::RpcService;
use hio_api_core::SetCookie;
use hio_api_core::State;
use std::rc::Rc;

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoBizArgs {
  kind: u32,
}

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoCaptchaArgs {
  tag: String,
}

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoFastArgs {
  tag: String,
}

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoLoginArgs {
  name: String,
}

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoSlowArgs {
  tag: String,
  ms: u32,
}

/// Generated argument wrapper.
#[derive(icode::Decode)]
struct __DemoStreamNumArgs {
  cnt: u32,
  ms: u32,
}

/// Route dispatcher.
pub struct Service;

impl RpcHandler for Service {
  fn writes_head(&self, func_id: u32) -> bool {
    matches!(func_id, 5)
  }

  async fn call(
    &self,
    _ctx: Rc<Ctx>,
    func_id: u32,
    _call_id: u32,
    _arg: Vec<u8>,
    tx: FrameTx,
  ) {
    match func_id {
      1 => {
        let a0 = match icode::decode::<__DemoBizArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let result = biz(a0.kind).await;
        let _ = tx.reply(result).await;
      }
      2 => {
        let a0 = match icode::decode::<__DemoCaptchaArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let v0 = match _ctx.extract::<hio_api_captcha::CaptchaToken>().await {
          Ok(v) => v,
          Err(e) => {
            let _ = tx.send_state(e.0, e.1).await;
            return;
          }
        };
        let result = captcha(Ext(v0), a0.tag).await;
        let _ = tx.reply(result).await;
      }
      3 => {
        let a0 = match icode::decode::<__DemoFastArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let result = fast(a0.tag).await;
        let _ = tx.reply(result).await;
      }
      4 => {
        let result = limit().await;
        let _ = tx.reply(result).await;
      }
      5 => {
        let a0 = match icode::decode::<__DemoLoginArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let v0 = SetCookie::new(Rc::clone(&_ctx));
        let result = login(v0, a0.name).await;
        let _ = tx.reply(result).await;
      }
      6 => {
        let result = signin().await;
        let _ = tx.reply(result).await;
      }
      7 => {
        let a0 = match icode::decode::<__DemoSlowArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let result = slow(a0.tag, a0.ms).await;
        let _ = tx.reply(result).await;
      }
      8 => {
        let a0 = match icode::decode::<__DemoStreamNumArgs>(&_arg) {
          Ok(v) => v,
          Err(_) => {
            let _ = tx.send_status(State::ArgsInvalid).await;
            return;
          }
        };
        let v0 = tx.stream_tx::<u32>();
        let result = stream_num(v0, a0.cnt, a0.ms).await;
        let _ = tx.reply_stream(result).await;
      }
      9 => {
        let result = stream_sent().await;
        let _ = tx.reply(result).await;
      }
      10 => {
        let v0 = match _ctx.extract::<hio_api_cookie::DeviceId>().await {
          Ok(v) => v,
          Err(e) => {
            let _ = tx.send_state(e.0, e.1).await;
            return;
          }
        };
        let v1 = match _ctx.extract::<hio_srv_mw::Ip>().await {
          Ok(v) => v,
          Err(e) => {
            let _ = tx.send_state(e.0, e.1).await;
            return;
          }
        };
        let result = who(Ext(v0), Ext(v1)).await;
        let _ = tx.reply(result).await;
      }
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

/// Builds the route service.
pub fn service() -> RpcService<Service> {
  RpcService::new(Service)
}
