//! `Extract` glue for the client IP value owned by `hio_srv_mw`.

use crate::{
  ctx::{Ctx, Extract},
  error::Result as CoreResult,
};

impl Extract for hio_srv_mw::Ip {
  async fn from_ctx(ctx: &Ctx) -> CoreResult<Self> {
    Ok(Self(hio_srv_mw::real_ip_of_attr(
      ctx.attr_li(),
      ctx.peer().ip(),
    )))
  }
}
