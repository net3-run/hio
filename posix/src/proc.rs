//! Portable POSIX child-process environment and signal helpers.
//!
//! Both the Linux `fork`/`execve` spawner and the Darwin `posix_spawn` path must
//! encode the child environment before they start the child, because neither the
//! child nor the spawn attribute list may allocate. These helpers do that work
//! on the calling thread and deliver the standard termination signals.

use std::{env, ffi::CString, os::unix::ffi::OsStrExt};

use hio_trait::{IoResult, PathView, ProcSignal};
use libc::{SIGCONT, SIGINT, SIGKILL, SIGSTOP, SIGTERM, kill, pid_t};

use crate::err::{invalid_input, last_os_err};

/// Message returned for a rejected environment key.
const TXT_ENV_KEY: &str = "environment key is empty or contains '=' or an interior NUL byte";

/// Message returned for a rejected environment value.
const TXT_ENV_VAL: &str = "environment value contains an interior NUL byte";

/// Message returned for a pid outside the kernel range.
const TXT_PID_RANGE: &str = "process pid out of valid range";

/// Encodes one `KEY=VALUE` environment entry.
///
/// # Errors
/// Returns [`std::io::ErrorKind::InvalidInput`] for an empty key, a key carrying
/// `=` and either half carrying an interior NUL byte.
pub fn encode_env_pair(key: &[u8], val: &[u8]) -> IoResult<CString> {
  if key.is_empty() || key.contains(&b'=') || key.contains(&0) {
    return Err(invalid_input(TXT_ENV_KEY));
  }
  let mut pair = Vec::with_capacity(key.len() + 1 + val.len());
  pair.extend_from_slice(key);
  pair.push(b'=');
  pair.extend_from_slice(val);
  CString::new(pair).map_err(|_| invalid_input(TXT_ENV_VAL))
}

/// Merges `env_li` over the host environment into one C-string list.
///
/// A pair named by `env_li` replaces the host entry with the same key, and a key
/// that repeats inside `env_li` is applied in caller order. The result is fully
/// allocated before the caller forks or builds the spawn attributes.
///
/// # Errors
/// Returns [`std::io::ErrorKind::InvalidInput`] for an empty key, a key containing
/// `=` and any entry with an interior NUL byte.
pub fn build_envp(env_li: &[(PathView<'_>, PathView<'_>)]) -> IoResult<Vec<CString>> {
  // Reject a malformed override before walking the host environment, and let
  // `encode_env_pair` re-check it when the entry is actually encoded.
  for &(key, val) in env_li {
    let key_byte = key.as_bytes();
    if key_byte.is_empty() || key_byte.contains(&b'=') || key_byte.contains(&0) {
      return Err(invalid_input(TXT_ENV_KEY));
    }
    if val.as_bytes().contains(&0) {
      return Err(invalid_input(TXT_ENV_VAL));
    }
  }
  let mut envp_li = Vec::new();
  for (key, val) in env::vars_os() {
    let key_os = key.as_os_str();
    let overridden = env_li
      .iter()
      .any(|(override_key, _)| override_key.as_bytes() == key_os.as_bytes());
    if !overridden {
      envp_li.push(encode_env_pair(
        key_os.as_bytes(),
        val.as_os_str().as_bytes(),
      )?);
    }
  }
  for &(key, val) in env_li {
    envp_li.push(encode_env_pair(key.as_bytes(), val.as_bytes())?);
  }
  Ok(envp_li)
}

/// Delivers one standard termination signal to `pid`.
///
/// # Errors
/// Returns [`std::io::ErrorKind::InvalidInput`] for a zero or out-of-range pid, and the
/// kernel failure otherwise (`ESRCH` for a reaped child, `EPERM` for a foreign
/// process).
pub fn proc_kill(pid: u32, sig: ProcSignal) -> IoResult<()> {
  let raw_pid = pid_t::try_from(pid)
    .ok()
    .filter(|&pid| pid > 0)
    .ok_or_else(|| invalid_input(TXT_PID_RANGE))?;
  let sig_num = match sig {
    ProcSignal::Interrupt => SIGINT,
    ProcSignal::Terminate => SIGTERM,
    ProcSignal::Kill => SIGKILL,
    ProcSignal::Suspend => SIGSTOP,
    ProcSignal::Resume => SIGCONT,
  };
  // SAFETY: `raw_pid` is positive and `sig_num` is a standard signal number.
  if unsafe { kill(raw_pid, sig_num) } < 0 {
    Err(last_os_err())
  } else {
    Ok(())
  }
}
