#![cfg(target_os = "macos")]

//! Capability coverage of the macOS backend.
//!
//! [`IoDriver::CAP`] is the compile-time promise of one build, so it has to
//! follow exactly the Cargo features that compiled the backend in, and a live
//! [`MacDriver`] must report that same value through [`IoDriver::cap`].

use std::rc::Rc;

use hio_mac::MacDriver;
#[cfg(feature = "signal")]
use hio_trait::SignalKind;
use hio_trait::{Cap, DriverCfg, IoDriver, ReactorKind, SignalSet};

/// Signals the active build promises to deliver.
///
/// macOS reports every POSIX kind through `EVFILT_SIGNAL`, while `Close` and
/// `Logoff` are Windows-only; a build without the `signal` feature promises
/// nothing at all.
#[cfg(feature = "signal")]
const EXPECTED_SIGNAL: SignalSet = SignalSet::ALL
  .without(SignalKind::Close)
  .without(SignalKind::Logoff);
#[cfg(not(feature = "signal"))]
const EXPECTED_SIGNAL: SignalSet = SignalSet::EMPTY;

/// Capabilities the enabled Cargo feature promises for this build.
///
/// Rebuilt from the feature switches instead of read from the driver, so a
/// constant that drifted from its own trait implementation fails the test.
const EXPECTED_CAP: Cap = Cap::new(ReactorKind::Kqueue)
  .with_direct_io(cfg!(feature = "fs"))
  .with_send_file(cfg!(all(feature = "tcp", feature = "fs")))
  .with_uds_pass(cfg!(feature = "uds"))
  .with_shm(cfg!(feature = "shm"))
  .with_watch(cfg!(feature = "watch"))
  .with_mount_watch(cfg!(feature = "watch"))
  .with_proc_spawn(cfg!(feature = "proc"))
  .with_tty(cfg!(feature = "tty"))
  .with_signal(EXPECTED_SIGNAL);

/// Builds a driver with the default ring geometry.
fn new_driver() -> Rc<MacDriver> {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver
}

#[test]
fn const_cap_matches_build_feature() {
  let cap = <MacDriver as IoDriver>::CAP;
  assert_eq!(
    cap, EXPECTED_CAP,
    "the constant must name exactly the compiled-in trait implementations"
  );
  assert!(
    matches!(cap.reactor, ReactorKind::Kqueue),
    "macOS drives its loop through kqueue"
  );
}

#[test]
fn live_driver_reports_promised_cap() {
  let driver = new_driver();
  assert_eq!(
    driver.cap(),
    EXPECTED_CAP,
    "a live driver must report the capability its build promised"
  );
  assert_eq!(
    driver.cap(),
    <MacDriver as IoDriver>::CAP,
    "no runtime probe may narrow the promise of this backend"
  );
}

#[test]
fn ring_geometry_does_not_change_cap() {
  // A caller may request fixed descriptor slots the backend cannot register;
  // the promise must not follow the request.
  let cfg = DriverCfg::new()
    .with_fixed_fd_cap(64)
    .with_submit_all(false);
  let (driver, _wake) = MacDriver::new(&cfg).expect("create the macOS driver");
  assert_eq!(
    driver.cap(),
    EXPECTED_CAP,
    "ring geometry is not a capability of this backend"
  );
}

#[test]
fn unsupported_offload_stays_disabled() {
  let cap = <MacDriver as IoDriver>::CAP;
  assert!(!cap.fixed_fd, "kqueue has no registered descriptor slot");
  assert!(!cap.fixed_buf, "kqueue has no registered transfer buffer");
  assert!(!cap.zc_send, "kqueue has no zero-copy stream send");
  assert!(!cap.udp_gso, "macOS has no UDP segmentation offload");
  assert!(!cap.udp_gro, "macOS has no UDP receive coalescing");
  assert!(!cap.ktls, "macOS has no kernel TLS offload");
}

#[test]
fn optional_capability_tracks_cargo_feature() {
  let cap = <MacDriver as IoDriver>::CAP;
  assert_eq!(
    cap.send_file,
    cfg!(all(feature = "tcp", feature = "fs")),
    "send-file needs both the socket and the file layer"
  );
  assert_eq!(
    cap.uds_pass,
    cfg!(feature = "uds"),
    "handle passing rides the Unix domain socket layer"
  );
  assert_eq!(
    cap.shm,
    cfg!(feature = "shm"),
    "shared memory follows its own feature"
  );
  assert_eq!(
    cap.watch,
    cfg!(feature = "watch"),
    "watches follow their own feature"
  );
  assert_eq!(
    cap.mount_watch,
    cfg!(feature = "watch"),
    "the mount watch is part of the watch layer"
  );
  assert_eq!(
    cap.proc_spawn,
    cfg!(feature = "proc"),
    "spawning follows its own feature"
  );
  assert_eq!(
    cap.tty,
    cfg!(feature = "tty"),
    "terminal control follows its own feature"
  );
  assert_eq!(
    cap.signal, EXPECTED_SIGNAL,
    "the promised signal set must match the build"
  );
}

#[cfg(feature = "fs")]
#[test]
fn direct_io_matches_fs_driver() {
  let driver = new_driver();
  assert!(
    driver.cap().direct_io,
    "the macOS file layer always accepts unbuffered opens"
  );
  assert_eq!(
    <MacDriver as IoDriver>::CAP.direct_io,
    driver.cap().direct_io,
    "the flag must follow the file layer it describes"
  );
}

#[cfg(not(feature = "fs"))]
#[test]
fn direct_io_disabled_without_fs_feature() {
  const {
    assert!(
      !<MacDriver as IoDriver>::CAP.direct_io,
      "a build without the file layer opens nothing unbuffered"
    );
  }
}

#[cfg(feature = "signal")]
#[test]
fn signal_set_matches_signal_driver() {
  let driver = new_driver();
  assert_eq!(
    <MacDriver as IoDriver>::CAP.signal,
    driver.cap().signal,
    "the promised set must match what the driver can open"
  );
  assert!(
    !driver.cap().signal.is_empty(),
    "a signal-enabled build must deliver at least the shutdown pair"
  );
  assert!(
    driver.cap().signal.contains(SignalKind::Interrupt),
    "SIGINT is deliverable on every POSIX host"
  );
}

#[cfg(not(feature = "signal"))]
#[test]
fn signal_set_empty_without_signal_feature() {
  assert!(
    <MacDriver as IoDriver>::CAP.signal.is_empty(),
    "a build without the signal layer delivers no signal"
  );
}
