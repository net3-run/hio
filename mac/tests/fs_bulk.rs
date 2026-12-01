#![cfg(all(target_os = "macos", feature = "fs"))]
#![expect(
  clippy::disallowed_types,
  reason = "integration tests share process-wide fixtures across threads with a lock and counters"
)]

//! Integration tests for [`FsBulkDirDriver`] (`getattrlistbulk` + `statfs` + `_PC_CASE_SENSITIVE`).

use std::{
  env, fs,
  os::unix::fs::symlink,
  path::PathBuf,
  process,
  sync::atomic::{AtomicU64, Ordering},
};

use hio_exec::Executor;
use hio_mac::MacDriver;
use hio_trait::{DriverCfg, FsBulkDirDriver};
use libc::{S_IFDIR, S_IFLNK, S_IFMT, S_IFREG};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
  dir: PathBuf,
}

impl TempDir {
  fn new(tag: &str) -> Self {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("hio_mac_bulk_{}_{tag}_{seq}", process::id()));
    fs::create_dir_all(&dir).expect("create temp dir");
    Self { dir }
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

#[test]
fn read_dir_bulk_and_volume_info_on_apfs() {
  let tmp = TempDir::new("apfs");
  let reg_path = tmp.dir.join("payload.bin");
  let sub_path = tmp.dir.join("folder");
  let sym_path = tmp.dir.join("link_to_payload");

  fs::write(&reg_path, b"hello_bulk_apfs").expect("write reg");
  fs::create_dir(&sub_path).expect("mkdir sub");
  symlink("payload.bin", &sym_path).expect("symlink");

  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let entry_li = exec
      .driver()
      .fs_read_dir_bulk(vp(&tmp.dir))
      .await
      .expect("read_dir_bulk");

    let find = |name: &str| {
      entry_li
        .iter()
        .find(|e| e.name.to_str() == Some(name))
        .unwrap_or_else(|| panic!("missing bulk entry {name:?} in {entry_li:?}"))
    };

    let reg = find("payload.bin");
    assert!(reg.is_file);
    assert!(!reg.is_dir);
    assert!(!reg.is_symlink);
    assert_eq!(reg.size, 15);
    assert!(reg.ino > 0);
    assert!(reg.mtime_ns > 0);
    assert!(reg.birthtime_ns.is_some());
    assert_eq!(reg.mode & (S_IFMT as u32), S_IFREG as u32);

    let sub = find("folder");
    assert!(sub.is_dir);
    assert!(!sub.is_file);
    assert!(sub.ino > 0);
    assert_eq!(sub.mode & (S_IFMT as u32), S_IFDIR as u32);

    let sym = find("link_to_payload");
    assert!(sym.is_symlink);
    assert!(!sym.is_file);
    assert!(!sym.is_dir);
    assert_eq!(sym.mode & (S_IFMT as u32), S_IFLNK as u32);

    let vol = exec
      .driver()
      .fs_volume_info(vp(&tmp.dir))
      .await
      .expect("volume info");
    assert!(vol.block_size > 0);
    assert!(vol.total_byte >= vol.avail_byte);
    assert!(vol.total_byte > 0);
  });
}

use std::path::Path as StdPath;

use hio_trait::PathView;

/// Borrows `path` as the contract view.
fn vp<T: AsRef<StdPath> + ?Sized>(path: &T) -> PathView<'_> {
  PathView::from(path.as_ref())
}
