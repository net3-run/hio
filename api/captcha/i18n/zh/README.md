[![crates.io](https://img.shields.io/crates/v/hio_api_captcha.svg)](https://crates.io/crates/hio_api_captcha) [![docs.rs](https://img.shields.io/docsrs/hio_api_captcha)](https://docs.rs/crate/hio_api_captcha) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/captcha/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/captcha/i18n/zh/README.md)

# hio_api_captcha

[hio_api_core](https://atomgit.com/net3/hio/tree/main/api/core) 的验证码重试凭证提取器。

调用返回验证码状态后，浏览器把验证凭证放进 `c` 头重试。提取器把该头解码为 `CaptchaToken`，RPC 内核无需认识这个业务字段。

## 核心特点

- 把 `c` 头按无填充 base64url 解码，拒绝填充、异字符与非零尾位。
- 缺少该头时提取为空标记；头存在但为空或非法时返回 `State::ArgsInvalid`，两种情况可区分。
- `require` 在没有凭证时返回 `State::Captcha`，该状态错误可用 `?` 转换进任意业务结果。
- `CAPTCHA_HEADER` 给出头名，便于 CORS 的 `allow_header` 与测试使用。

## 使用

以下示例对应 `examples/captcha.rs`。

```rust
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_captcha::CaptchaToken;
use hio_api_core::{Ctx, FrameTx, Result, RpcHandler, RpcService};
use hio_srv::{Router, Server};

// 演示分发器
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, _func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    let _ = tx.reply(verify(&ctx).await).await;
  }
}

// 业务函数：用 `?` 透传凭证
async fn verify(ctx: &Ctx) -> Result<Vec<u8>> {
  let token = ctx.extract::<CaptchaToken>().await?;
  Ok(token.require()?.to_vec())
}

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new().put("/rpc", RpcService::new(Api));
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

生成的分发器以 `Ext<CaptchaToken>` 把凭证交给业务函数：

```rust
use hio_api_core::{Ext, Result};

pub async fn verify(token: Ext<hio_api_captcha::CaptchaToken>) -> Result<Vec<u8>> {
  Ok(token.require()?.to_vec())
}
```

挂载 `hio_srv_mw::Cors` 时用 `.allow_header(hio_api_captcha::CAPTCHA_HEADER)` 放行重试请求头。

## 接口

- `CaptchaToken`：`from_head`、`none`、`as_ref`、`is_some` 与 `require`；实现 `Extract`。
- `CAPTCHA_HEADER`：请求头名。
