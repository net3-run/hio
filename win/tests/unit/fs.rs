use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Path};

use hio_trait::OpenOpt;

use super::*;

/// A tick count is converted by offsetting the epoch first and scaling after,
/// so an off-by-one-unit offset would move the result by a whole second.
#[test]
fn tick_conversion_offsets_the_unix_epoch() {
  assert_eq!(tick_to_ns(UNIX_EPOCH_TICK), 0);
  assert_eq!(tick_to_ns(UNIX_EPOCH_TICK + 10_000_000), 1_000_000_000);
  // 1601 lies below the signed 64-bit nanosecond range, so a tick count that
  // far back saturates instead of wrapping into a positive timestamp.
  let before_epoch = -i128::from(UNIX_EPOCH_TICK) * NS_PER_TICK;
  assert_eq!(before_epoch, -11_644_473_600_000_000_000);
  assert_eq!(tick_to_ns(0), i64::MIN);
}

/// Access, creation disposition and flags must match the documented mapping.
#[test]
fn open_opt_maps_to_create_param() {
  let overlapped = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED;

  let read = open_param(OpenOpt::new().with_read(true)).expect("a read open is valid");
  assert_eq!(read.access, GENERIC_READ);
  assert_eq!(read.disposition, OPEN_EXISTING);
  assert_eq!(read.file_attr, overlapped);

  let create = open_param(OpenOpt::new().with_write(true).with_create(true))
    .expect("a creating write open is valid");
  assert_eq!(create.access, GENERIC_WRITE);
  assert_eq!(create.disposition, OPEN_ALWAYS);

  let fresh = open_param(OpenOpt::new().with_write(true).with_create_new(true))
    .expect("an exclusive create is valid");
  assert_eq!(fresh.disposition, CREATE_NEW);

  let direct = open_param(OpenOpt::new().with_read(true).with_direct(true))
    .expect("a direct read open is valid");
  assert_eq!(direct.file_attr, overlapped | FILE_FLAG_NO_BUFFERING);

  assert!(
    open_param(OpenOpt::new()).is_err(),
    "an open without access must fail"
  );
  assert!(
    open_param(OpenOpt::new().with_create(true)).is_err(),
    "a create without write access must fail"
  );
  assert!(
    open_param(OpenOpt::new().with_append(true).with_truncate(true)).is_err(),
    "an append handle must not truncate an existing file"
  );
}

/// The encoding appends one terminator and refuses an interior NUL unit.
#[test]
fn path_encoding_terminates_and_rejects_interior_nul() {
  let wide = path_to_wide(Path::new("dir\\file.txt")).expect("a plain path encodes");
  let expected: Vec<u16> = "dir\\file.txt".encode_utf16().chain([0]).collect();
  assert_eq!(&wide[..], expected.as_slice());

  let raw = [u16::from(b'a'), 0, u16::from(b'b')];
  let path = OsString::from_wide(&raw);
  assert!(
    path_to_wide(Path::new(&path)).is_err(),
    "an interior NUL unit must be rejected"
  );
}
