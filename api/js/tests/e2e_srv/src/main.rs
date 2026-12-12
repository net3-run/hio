//! End-to-end server of the browser runtime test.
//!
//! It listens on an ephemeral loopback port and writes the port to the file
//! named by the first argument once the listener is ready.

use std::{env, fs};

use hio::rt::{Runtime, current_net_core};
use hio_api_cookie::CookieI;
use hio_srv::{Router, Server};
use hio_srv_mw::RealIp;

pub mod api;

#[path = "gen/mod.rs"]
pub mod r#gen;

fn main() -> hio::IoResult<()> {
  let ready = env::args().nth(1);
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .put("/demo", r#gen::demo::service())
      .layer(CookieI::new())
      .layer(RealIp::new().trusted());
    let srv = Server::on(current_net_core(), "127.0.0.1:0")?;
    let addr = srv.local_addr()?;
    if let Some(path) = ready {
      fs::write(path, addr.port().to_string())?;
    }
    srv.serve(app).await
  })
}
