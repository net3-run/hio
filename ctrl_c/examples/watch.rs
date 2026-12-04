//! Wait for Ctrl+C and report it.
//!
//! cargo run -p hio_ctrl_c --example watch

#![expect(
  clippy::disallowed_macros,
  reason = "the example is the program entry point and prints to stdout"
)]

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
