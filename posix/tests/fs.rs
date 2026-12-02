#![cfg(all(unix, feature = "fs"))]

//! Flag synthesis for opens.

use std::io::ErrorKind;

use hio_posix::fs::open_flag;
use hio_trait::OpenOpt;

#[test]
fn rejects_a_read_only_truncate_open() {
  let opt = OpenOpt {
    read: true,
    truncate: true,
    ..OpenOpt::default()
  };
  let err = open_flag(&opt).expect_err("a read-only truncate open is rejected");
  assert_eq!(
    err.kind(),
    ErrorKind::InvalidInput,
    "the rejection is an invalid-input error"
  );
}
