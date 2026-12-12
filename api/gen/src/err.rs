//! Error type of the scanner and generator.

use std::{fmt::Display, path::Path};

use thiserror::Error;

/// One scanner or generator failure.
#[derive(Debug, Error)]
#[error("{msg}")]
pub struct GenErr {
  /// Human-readable message, already carrying the source location.
  msg: String,
  /// Whether the message already names a source location.
  located: bool,
}

/// Renders a path with `/` separators so diagnostics stay host-independent.
///
/// Windows paths reach the user through `Path::display`, which uses `\\`;
/// normalizing here keeps error text stable across hosts and matches the
/// source paths used by generated code and documentation.
pub fn path_text(path: &Path) -> String {
  let text = path.display().to_string();
  #[cfg(windows)]
  {
    text.replace('\\', "/")
  }
  #[cfg(not(windows))]
  {
    text
  }
}

impl GenErr {
  /// Builds an error without a source location.
  pub fn new(msg: impl Into<String>) -> Self {
    Self {
      msg: msg.into(),
      located: false,
    }
  }

  /// Builds an error carrying a file and line.
  pub fn at<T: Display>(msg: T, file: &Path, line: usize) -> Self {
    Self {
      msg: format!("{}:{}: {}", path_text(file), line, msg),
      located: true,
    }
  }

  /// Builds an error naming a path but no line.
  ///
  /// Use this for read, write, manifest and directory failures whose message
  /// has no source position to report.
  pub fn path(path: &Path, msg: impl Display) -> Self {
    Self {
      msg: format!("{}: {msg}", path_text(path)),
      located: false,
    }
  }

  /// Whether the message already names a source location.
  pub fn is_located(&self) -> bool {
    self.located
  }

  /// Prefixes the message with additional context.
  pub fn context(mut self, msg: impl Display) -> Self {
    self.msg = format!("{msg}: {}", self.msg);
    self
  }
}

/// Attaches a location unless the error already carries one.
pub fn locate(err: GenErr, file: &Path, line: usize) -> GenErr {
  if err.is_located() {
    err
  } else {
    GenErr::at(err, file, line)
  }
}

/// Scanner or generator result.
pub type GenResult<T> = Result<T, GenErr>;
