//! Functions of the end-to-end demo route.

use core::{cell::Cell, time::Duration};

use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use hio_exec::sleep;

thread_local! {
  /// Number of items the last streaming call already wrote.
  static SENT: Cell<u32> = const { Cell::new(0) };
}

/// Business error of the demo route.
#[derive(Debug, Clone, Copy, icode::Encode, icode::Decode)]
pub enum BizErr {
  /// The submitted password is wrong.
  BadPassword,
  /// The account is locked.
  Locked,
}

/// Waits before returning the tag, so a faster sibling can overtake it.
pub async fn slow(tag: String, ms: u32) -> Result<String> {
  sleep(Duration::from_millis(u64::from(ms))).await;
  Ok(format!("slow:{tag}"))
}

/// Returns the tag at once.
pub async fn fast(tag: String) -> Result<String> {
  Ok(format!("fast:{tag}"))
}

/// Writes the session cookie of the response head after a short delay.
///
/// The delay lets a faster sibling finish first, so the write-head barrier is
/// already waiting when this call appends its cookie.
pub async fn login(cookie: SetCookie, name: String) -> Result<String> {
  sleep(Duration::from_millis(25)).await;
  cookie.set_max("sid", &name);
  Ok(name)
}

/// Reports the device id and the resolved client address.
pub async fn who(
  device: Ext<hio_api_cookie::DeviceId>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<String> {
  Ok(format!("{}|{}", device.as_b64(), ip.get()))
}

/// Succeeds only when the retry carries a captcha token and echoes its bytes.
pub async fn captcha(
  token: Ext<hio_api_captcha::CaptchaToken>,
  tag: String,
) -> Result<String, BizErr> {
  let Some(raw) = token.as_ref() else {
    return Err(State::Captcha.with(&"challenge"));
  };
  let hex = raw
    .iter()
    .map(|byte| format!("{byte:02x}"))
    .collect::<String>();
  Ok(format!("ok:{tag}:{hex}"))
}

/// Pushes `cnt` items and sleeps between them.
pub async fn stream_num(tx: StreamTx<u32>, cnt: u32, ms: u32) -> Result<()> {
  SENT.with(|sent| sent.set(0));
  for idx in 0..cnt {
    if tx.send(&idx).await.is_err() {
      break;
    }
    SENT.with(|sent| sent.set(idx + 1));
    sleep(Duration::from_millis(u64::from(ms))).await;
  }
  Ok(())
}

/// Items the last streaming call already wrote.
pub async fn stream_sent() -> Result<u32> {
  Ok(SENT.with(Cell::get))
}

/// Returns one strongly typed business error.
pub async fn biz(kind: u32) -> Result<String, BizErr> {
  if kind == 0 {
    Err(BizErr::BadPassword.into())
  } else {
    Err(BizErr::Locked.into())
  }
}

/// Rejects with the sign-in status.
pub async fn signin() -> Result<String> {
  Err(State::NeedSignin.into())
}

/// Rejects with the rate-limit status.
pub async fn limit() -> Result<String> {
  Err(State::RateLimit.into())
}
