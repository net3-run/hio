//! Shared helpers of the generator integration tests.

#![allow(
  dead_code,
  reason = "each test binary includes this module but uses a different subset"
)]

use std::{
  env, fs,
  path::{Path, PathBuf},
  process,
  time::{SystemTime, UNIX_EPOCH},
};

use hio_trait::ProcExitStatus;

/// `icode.js` source directory used by the interop test.
pub const ICODE_SRC: &str = "/Users/z/i18n/rs/icode.js/src";

/// Temporary directory removed when the test ends.
pub struct TempDir {
  /// Directory path.
  pub path: PathBuf,
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.path);
  }
}

/// Creates one unique temporary directory.
pub fn temp_dir(tag: &str) -> TempDir {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_nanos())
    .unwrap_or(0);
  let path = env::temp_dir().join(format!("hio_api_gen_{tag}_{}_{nanos}", process::id()));
  fs::create_dir_all(&path).expect("create temp dir");
  TempDir { path }
}

/// Writes one file, creating its parent directories.
pub fn write(root: &Path, rel: &str, text: &str) {
  let path = root.join(rel);
  if let Some(dir) = path.parent() {
    fs::create_dir_all(dir).expect("create parent");
  }
  fs::write(&path, text).expect("write file");
}

/// Writes a minimal standalone package around `src/api`.
pub fn write_pkg(root: &Path, name: &str, dep_li: &[&str]) {
  let mut manifest = format!(
    "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n"
  );
  for dep in dep_li {
    manifest.push_str(dep);
    manifest.push('\n');
  }
  write(root, "Cargo.toml", &manifest);
  write(root, "src/lib.rs", "pub mod api;\n");
}

/// Result of one child process run.
pub struct ProcOut {
  /// Captured standard output.
  pub out: String,
  /// Captured standard error.
  pub err: String,
  /// Final process status.
  pub status: hio_trait::ProcExitStatus,
}

impl ProcOut {
  /// Panics with the captured streams unless the child exited with zero.
  pub fn ok(self, what: &str) -> String {
    assert!(
      matches!(self.status, ProcExitStatus::Exited(0)),
      "{what} failed: {:?}\nstdout:\n{}\nstderr:\n{}",
      self.status,
      self.out,
      self.err
    );
    self.out
  }
}

/// Runs one program with captured streams and waits for its real exit status.
#[cfg(unix)]
pub fn run_proc(program: &Path, arg_li: &[String], cwd: Option<&Path>) -> ProcOut {
  use std::{io::Read, os::fd::FromRawFd, rc::Rc};

  use hio::proc::{ProcSpawnDriver, SpawnOpt, StdioMode};
  use hio_exec::Executor;
  use hio_trait::{DriverCfg, IntoPathView, Platform, WatchDriver};

  let (driver, _wake) = hio::PlatPlatform::new_driver(&DriverCfg::new()).expect("platform driver");
  let arg_view_li = arg_li
    .iter()
    .map(|arg| arg.as_str().into_path_view())
    .collect::<Vec<_>>();
  let opt = SpawnOpt::new()
    .with_arg_li(&arg_view_li)
    .with_cwd(cwd.map(|dir| dir.into_path_view()))
    .with_stdin(StdioMode::Null)
    .with_stdout(StdioMode::Pipe)
    .with_stderr(StdioMode::Pipe);
  let spawned = driver
    .proc_spawn(program.into_path_view(), &opt, &[])
    .unwrap_or_else(|e| panic!("spawn {}: {e:?}", program.display()));
  // SAFETY: the child owns the write ends. Each read end is owned exactly once
  // here and closed by the `File` destructor.
  let mut out = String::new();
  let mut err = String::new();
  if let Some(fd) = spawned.stdout {
    // SAFETY: the child owns the write end; this read end is owned here once.
    let mut file = unsafe { fs::File::from_raw_fd(fd) };
    file.read_to_string(&mut out).expect("read stdout");
  }
  if let Some(fd) = spawned.stderr {
    // SAFETY: the child owns the write end; this read end is owned here once.
    let mut file = unsafe { fs::File::from_raw_fd(fd) };
    file.read_to_string(&mut err).expect("read stderr");
  }
  let exec = Executor::new(Rc::clone(&driver));
  let status = exec
    .block_on(driver.proc_wait_exit(spawned.pid))
    .expect("wait child");
  ProcOut { out, err, status }
}

/// Runs one program on non-Unix hosts by reporting a skip.
#[cfg(not(unix))]
pub fn run_proc(_program: &Path, _arg_li: &[String], _cwd: Option<&Path>) -> ProcOut {
  panic!("child process tests require a Unix host");
}

/// Path of the compiled `hio-api-gen` binary.
pub fn cli_bin() -> PathBuf {
  PathBuf::from(env!("CARGO_BIN_EXE_hio-api-gen"))
}
