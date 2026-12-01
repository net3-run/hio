#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Capability promise and probe of the `epoll` backend.
//!
//! The readiness loop has no runtime capability that can disagree with the
//! build, so its effective value must equal the compile-time constant, and the
//! constant must follow the cargo feature that enables each layer.

use std::rc::Rc;

use hio_epoll::{EpollDriver, EpollPlatform};
use hio_trait::{DriverCfg, IoDriver, Platform, ReactorKind, SignalKind, SignalSet};

/// Creates one driver with the default geometry.
fn new_driver() -> Rc<EpollDriver> {
  EpollPlatform::new_driver(&DriverCfg::new())
    .expect("create the epoll driver")
    .0
}

/// Signals a POSIX host can deliver, as advertised by every signal engine.
fn posix_signal() -> SignalSet {
  SignalSet::ALL
    .without(SignalKind::Close)
    .without(SignalKind::Logoff)
}

#[test]
fn cap_names_the_readiness_backend() {
  assert_eq!(EpollDriver::CAP.reactor, ReactorKind::Epoll);
  let driver = new_driver();
  assert_eq!(driver.cap().reactor, ReactorKind::Epoll);
}

#[test]
fn cap_matches_the_compiled_feature_set() {
  let driver = new_driver();
  let cap = driver.cap();
  assert_eq!(
    cap,
    EpollDriver::CAP,
    "the readiness loop has no probe that could degrade its promise"
  );

  assert_eq!(cap.direct_io, cfg!(feature = "fs"));
  assert_eq!(cap.udp_gso, cfg!(feature = "udp"));
  assert_eq!(cap.udp_gro, cfg!(feature = "udp"));
  assert_eq!(cap.send_file, cfg!(all(feature = "fs", feature = "tcp")));
  assert_eq!(cap.uds_pass, cfg!(feature = "uds"));
  assert_eq!(cap.shm, cfg!(feature = "shm"));
  assert_eq!(cap.watch, cfg!(feature = "watch"));
  assert_eq!(cap.mount_watch, cfg!(feature = "watch"));
  assert_eq!(cap.proc_spawn, cfg!(feature = "proc"));
  assert_eq!(cap.tty, cfg!(feature = "tty"));

  assert!(
    !cap.fixed_fd,
    "a readiness loop registers no descriptor slot"
  );
  assert!(!cap.fixed_buf, "a readiness loop registers no fixed buffer");
  assert!(!cap.zc_send, "a readiness loop has no zero-copy send");
  assert!(!cap.ktls, "the epoll crate carries no kernel TLS layer");

  let signal = if cfg!(feature = "signal") {
    posix_signal()
  } else {
    SignalSet::EMPTY
  };
  assert_eq!(cap.signal, signal);
}

#[test]
fn cap_is_copy_and_comparable() {
  let cap = new_driver().cap();
  let copy = cap;
  assert_eq!(cap, copy);
}
