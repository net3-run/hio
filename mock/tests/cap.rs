//! Capability layer coverage: const construction, the [`IoDriver::CAP`]
//! promise and the live value a [`MockDriver`] reads after injection.

use hio_mock::MockDriver;
use hio_trait::{Cap, DriverCfg, IoDriver, ReactorKind, SignalKind, SignalSet};

/// Every optional capability enabled, the value the default mock advertises.
const FULL_CAP: Cap = Cap::new(ReactorKind::Mock)
  .with_direct_io(true)
  .with_fixed_fd(true)
  .with_fixed_buf(true)
  .with_zc_send(true)
  .with_udp_gso(true)
  .with_udp_gro(true)
  .with_send_file(true)
  .with_uds_pass(true)
  .with_shm(true)
  .with_watch(true)
  .with_mount_watch(true)
  .with_proc_spawn(true)
  .with_tty(true)
  .with_signal(SignalSet::ALL);

#[test]
fn new_disables_every_optional_capability() {
  const CAP: Cap = Cap::new(ReactorKind::Epoll);
  const _: () = {
    assert!(matches!(CAP.reactor, ReactorKind::Epoll));
    assert!(!CAP.direct_io);
    assert!(!CAP.fixed_fd);
    assert!(!CAP.fixed_buf);
    assert!(!CAP.zc_send);
    assert!(!CAP.udp_gso);
    assert!(!CAP.udp_gro);
    assert!(!CAP.ktls);
    assert!(!CAP.send_file);
    assert!(!CAP.uds_pass);
    assert!(!CAP.shm);
    assert!(!CAP.watch);
    assert!(!CAP.mount_watch);
    assert!(!CAP.proc_spawn);
    assert!(!CAP.tty);
    assert!(CAP.signal.is_empty());
  };
}

#[test]
fn builder_sets_every_field() {
  const _: () = {
    assert!(matches!(FULL_CAP.reactor, ReactorKind::Mock));
    assert!(FULL_CAP.direct_io);
    assert!(FULL_CAP.fixed_fd);
    assert!(FULL_CAP.fixed_buf);
    assert!(FULL_CAP.zc_send);
    assert!(FULL_CAP.udp_gso);
    assert!(FULL_CAP.udp_gro);
    assert!(FULL_CAP.send_file);
    assert!(FULL_CAP.uds_pass);
    assert!(FULL_CAP.shm);
    assert!(FULL_CAP.watch);
    assert!(FULL_CAP.mount_watch);
    assert!(FULL_CAP.proc_spawn);
    assert!(FULL_CAP.tty);
    assert!(FULL_CAP.signal.raw() == SignalSet::ALL.raw());
    assert!(FULL_CAP.signal.len() == SignalKind::COUNT);
  };
}

#[test]
fn builder_sets_ktls() {
  let cap = Cap::new(ReactorKind::Mock).with_ktls(true);
  assert!(cap.ktls, "the builder sets the kernel TLS bit");
}

#[test]
fn builder_overrides_earlier_value() {
  const CAP: Cap = Cap::new(ReactorKind::IoUring)
    .with_direct_io(true)
    .with_fixed_fd(true)
    .with_direct_io(false)
    .with_signal(SignalSet::INTERRUPT);
  const _: () = {
    assert!(matches!(CAP.reactor, ReactorKind::IoUring));
    assert!(!CAP.direct_io);
    assert!(CAP.fixed_fd);
    assert!(CAP.signal.raw() == SignalSet::INTERRUPT.raw());
  };
}

#[test]
fn driver_constant_promises_full_mock() {
  let promised = <MockDriver as IoDriver>::CAP;
  assert_eq!(promised, FULL_CAP);
}

#[test]
fn default_driver_reports_full_cap() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  assert_eq!(driver.cap(), FULL_CAP);
}

#[test]
fn with_cap_injects_initial_cap() {
  let injected = Cap::new(ReactorKind::Bare)
    .with_watch(true)
    .with_signal(SignalSet::INTERRUPT);
  let (driver, _wake) =
    MockDriver::with_cap(&DriverCfg::new(), injected).expect("mock driver with cap");
  assert_eq!(driver.cap(), injected);
}

#[test]
fn set_cap_replaces_effective_cap() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let reduced = Cap::new(ReactorKind::Mock).with_direct_io(true);
  driver.set_cap(reduced);
  assert_eq!(driver.cap(), reduced);
}
