//! Minimal HTTP/1.1 server.
//!
//! Run it and request `http://127.0.0.1:8080/health` from another shell.

use hio::rt::Runtime;
use hio_api_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::bind("127.0.0.1:8080")?
      .with_ctrl_c()
      .serve(app)
      .await
  })
}
