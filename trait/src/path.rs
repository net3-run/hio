//! Allocation-free path views and owned byte paths.
//!
//! A `no_std` backend has no `Path` and no `OsStr`, but a file or
//! local-socket path is still an opaque byte string on every system that has
//! one. [`PathView`] borrows those bytes and [`PathOwned`] owns them, so a
//! contract can name a path without losing a single non-UTF-8 byte. Under the
//! `std` feature the standard types convert in both directions, with the Unix
//! representation moving as a borrow instead of a copy.

use alloc::vec::Vec;
#[cfg(all(feature = "std", unix))]
use core::ops::Deref;
use core::str;
#[cfg(all(feature = "std", not(unix)))]
use core::{
  error::Error,
  fmt::{Display, Formatter, Result as FmtResult},
};
#[cfg(feature = "std")]
use std::{
  ffi::{OsStr, OsString},
  path::{Path, PathBuf},
};

/// Decodes WTF-8 bytes into UTF-16 code units, keeping lone surrogates.
///
/// Windows stores an `OsStr` as WTF-8, so a path that came from a standard
/// path decodes without loss. A malformed sequence becomes U+FFFD instead of
/// aborting, which keeps the conversion safe for arbitrary caller bytes.
///
/// The `test` cfg keeps this private helper reachable for the unit tests on
/// every host; production builds compile it only on Windows.
#[cfg(any(all(feature = "std", windows), test))]
fn wtf8_to_wide(byte_li: &[u8], out: &mut Vec<u16>) {
  // Six payload bits of one continuation byte; a byte without the `0b10xxxxxx`
  // prefix is not one, so the caller falls into the U+FFFD branch instead of
  // misdecoding stray ASCII.
  let continuation = |i: usize| {
    byte_li
      .get(i)
      .filter(|&&b| b & 0xC0 == 0x80)
      .map(|b| u32::from(b & 0x3F))
  };
  let mut i = 0;
  while i < byte_li.len() {
    let b0 = byte_li[i];
    let (code, step) = if b0 < 0x80 {
      (u32::from(b0), 1)
    } else if b0 & 0xE0 == 0xC0 {
      match continuation(i + 1) {
        Some(b1) if b0 & 0x1E != 0 => ((u32::from(b0 & 0x1F) << 6) | b1, 2),
        _ => (0xFFFD, 1),
      }
    } else if b0 & 0xF0 == 0xE0 {
      match (continuation(i + 1), continuation(i + 2)) {
        // `b0 & 0x0E != 0` rules out `0xE0`, whose overlong forms need the
        // masked `b1` to carry bit `0x20`; any lower `b1` decodes below U+0800.
        (Some(b1), Some(b2)) if b0 & 0x0E != 0 || b1 & 0x20 != 0 => {
          ((u32::from(b0 & 0x0F) << 12) | (b1 << 6) | b2, 3)
        }
        _ => (0xFFFD, 1),
      }
    } else if b0 & 0xF8 == 0xF0 {
      match (
        continuation(i + 1),
        continuation(i + 2),
        continuation(i + 3),
      ) {
        (Some(b1), Some(b2), Some(b3)) => {
          let code = (u32::from(b0 & 0x07) << 18) | (b1 << 12) | (b2 << 6) | b3;
          // Rejects overlong `0xF0 0x80 ..` below U+10000 and every value past
          // U+10FFFF, including the `0xF5..0xF7` prefixes.
          if (0x1_0000..=0x10_FFFF).contains(&code) {
            (code, 4)
          } else {
            (0xFFFD, 1)
          }
        }
        _ => (0xFFFD, 1),
      }
    } else {
      (0xFFFD, 1)
    };
    i += step;
    if code <= 0xFFFF {
      out.push(code as u16);
    } else {
      let v = code - 0x1_0000;
      out.push(0xD800 | (v >> 10) as u16);
      out.push(0xDC00 | (v & 0x3FF) as u16);
    }
  }
}

/// Borrowed byte path.
///
/// The bytes are the exact representation the operating system expects; they
/// are never validated or normalized, so a non-UTF-8 name survives a round trip.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PathView<'a>(&'a [u8]);

impl<'a> PathView<'a> {
  /// Wraps raw path bytes.
  #[inline]
  pub const fn new(byte_li: &'a [u8]) -> Self {
    Self(byte_li)
  }

  /// Raw path bytes.
  #[inline]
  pub const fn as_bytes(&self) -> &'a [u8] {
    self.0
  }

  /// Length in bytes.
  #[inline]
  pub const fn len(&self) -> usize {
    self.0.len()
  }

  /// Whether the path is empty.
  #[inline]
  pub const fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  /// Path as text when every byte is valid UTF-8.
  #[inline]
  pub fn to_str(&self) -> Option<&'a str> {
    str::from_utf8(self.0).ok()
  }

  /// Borrows the path as a standard path on Unix without copying.
  #[cfg(all(feature = "std", unix))]
  #[inline]
  pub fn as_path(&self) -> &'a Path {
    use std::os::unix::ffi::OsStrExt;
    Path::new(OsStr::from_bytes(self.0))
  }

  /// Copies the path bytes into an owned path.
  #[inline]
  pub fn to_owned_path(&self) -> PathOwned {
    PathOwned(self.0.to_vec())
  }

  /// Copies the path into a standard path.
  #[cfg(feature = "std")]
  #[inline]
  pub fn to_path_buf(&self) -> PathBuf {
    self.to_owned_path().to_path_buf()
  }
}

impl AsRef<[u8]> for PathView<'_> {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.0
  }
}

/// Borrows the view as a standard path without copying on Unix.
///
/// Deref keeps a backend written against `Path` methods, such as
/// `as_os_str()`, `to_path_buf()` or `to_string_lossy()`, unchanged after its
/// contract parameter moved to [`PathView`].
#[cfg(all(feature = "std", unix))]
impl Deref for PathView<'_> {
  type Target = Path;

  #[inline]
  fn deref(&self) -> &Path {
    self.as_path()
  }
}

/// Borrows the owned path as a standard path without copying on Unix.
#[cfg(all(feature = "std", unix))]
impl Deref for PathOwned {
  type Target = Path;

  #[inline]
  fn deref(&self) -> &Path {
    use std::os::unix::ffi::OsStrExt;
    Path::new(OsStr::from_bytes(&self.0))
  }
}

/// Owned byte path, stored in one allocation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PathOwned(Vec<u8>);

impl PathOwned {
  /// Wraps an owned byte vector.
  #[inline]
  pub const fn new(byte_li: Vec<u8>) -> Self {
    Self(byte_li)
  }

  /// Raw path bytes.
  #[inline]
  pub fn as_bytes(&self) -> &[u8] {
    &self.0
  }

  /// Borrowed view of the path.
  #[inline]
  pub fn as_view(&self) -> PathView<'_> {
    PathView(&self.0)
  }

  /// Length in bytes.
  #[inline]
  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// Whether the path is empty.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  /// Path as text when every byte is valid UTF-8.
  #[inline]
  pub fn to_str(&self) -> Option<&str> {
    str::from_utf8(&self.0).ok()
  }

  /// Consumes the path and returns its bytes.
  #[inline]
  pub fn into_vec(self) -> Vec<u8> {
    self.0
  }

  /// Copies the path into a standard path.
  #[cfg(all(feature = "std", unix))]
  #[inline]
  pub fn to_path_buf(&self) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(self.0.clone()))
  }

  /// Copies the path into a standard path on Windows.
  #[cfg(all(feature = "std", windows))]
  #[inline]
  pub fn to_path_buf(&self) -> PathBuf {
    let mut wide = Vec::with_capacity(self.0.len());
    wtf8_to_wide(&self.0, &mut wide);
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(OsString::from_wide(&wide))
  }

  /// Copies the path into a standard path on a hosted target without a path
  /// encoding of its own.
  #[cfg(all(feature = "std", not(any(unix, windows))))]
  #[inline]
  pub fn to_path_buf(&self) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(&self.0).into_owned())
  }
}

impl From<Vec<u8>> for PathOwned {
  #[inline]
  fn from(byte_li: Vec<u8>) -> Self {
    Self(byte_li)
  }
}

impl From<&[u8]> for PathOwned {
  #[inline]
  fn from(byte_li: &[u8]) -> Self {
    Self(byte_li.to_vec())
  }
}

impl From<&str> for PathOwned {
  #[inline]
  fn from(path: &str) -> Self {
    Self(path.as_bytes().to_vec())
  }
}

impl From<&PathView<'_>> for PathOwned {
  #[inline]
  fn from(path: &PathView<'_>) -> Self {
    path.to_owned_path()
  }
}

impl From<PathOwned> for Vec<u8> {
  #[inline]
  fn from(path: PathOwned) -> Self {
    path.0
  }
}

impl AsRef<[u8]> for PathOwned {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    &self.0
  }
}

/// Conversion into a borrowed [`PathView`].
///
/// A caller passes any accepted representation to a contract method that takes
/// `impl IntoPathView<'a>`; the Unix standard types convert without copying.
pub trait IntoPathView<'a> {
  /// Borrows the value as a byte path.
  fn into_path_view(self) -> PathView<'a>;
}

impl<'a> IntoPathView<'a> for PathView<'a> {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    self
  }
}

impl<'a> IntoPathView<'a> for &'a PathOwned {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    self.as_view()
  }
}

impl<'a> IntoPathView<'a> for &'a [u8] {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    PathView(self)
  }
}

impl<'a> IntoPathView<'a> for &'a str {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    PathView(self.as_bytes())
  }
}

#[cfg(all(feature = "std", unix))]
impl<'a> IntoPathView<'a> for &'a Path {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    use std::os::unix::ffi::OsStrExt;
    PathView(self.as_os_str().as_bytes())
  }
}

#[cfg(all(feature = "std", not(unix)))]
impl<'a> IntoPathView<'a> for &'a Path {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    PathView(self.as_os_str().as_encoded_bytes())
  }
}

#[cfg(feature = "std")]
impl<'a> IntoPathView<'a> for &'a PathBuf {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    self.as_path().into_path_view()
  }
}

#[cfg(all(feature = "std", unix))]
impl<'a> IntoPathView<'a> for &'a OsStr {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    use std::os::unix::ffi::OsStrExt;
    PathView(self.as_bytes())
  }
}

#[cfg(all(feature = "std", not(unix)))]
impl<'a> IntoPathView<'a> for &'a OsStr {
  #[inline]
  fn into_path_view(self) -> PathView<'a> {
    PathView(self.as_encoded_bytes())
  }
}

#[cfg(feature = "std")]
impl From<&Path> for PathOwned {
  #[inline]
  fn from(path: &Path) -> Self {
    path.into_path_view().to_owned_path()
  }
}

#[cfg(feature = "std")]
impl From<&OsStr> for PathOwned {
  #[inline]
  fn from(name: &OsStr) -> Self {
    name.into_path_view().to_owned_path()
  }
}

/// A path cannot be represented without loss in the requested form.
#[cfg(all(feature = "std", not(unix)))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PathConvError;

#[cfg(all(feature = "std", not(unix)))]
impl Display for PathConvError {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.write_str("path is not valid UTF-8")
  }
}

#[cfg(all(feature = "std", not(unix)))]
impl Error for PathConvError {}

/// Compares a standard path with a byte path by representation.
#[cfg(feature = "std")]
impl PartialEq<PathView<'_>> for Path {
  #[inline]
  fn eq(&self, other: &PathView<'_>) -> bool {
    self.as_os_str().as_encoded_bytes() == other.as_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<Path> for PathView<'_> {
  #[inline]
  fn eq(&self, other: &Path) -> bool {
    self.as_bytes() == other.as_os_str().as_encoded_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<PathOwned> for Path {
  #[inline]
  fn eq(&self, other: &PathOwned) -> bool {
    self.as_os_str().as_encoded_bytes() == other.as_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<Path> for PathOwned {
  #[inline]
  fn eq(&self, other: &Path) -> bool {
    self.as_bytes() == other.as_os_str().as_encoded_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<PathView<'_>> for PathBuf {
  #[inline]
  fn eq(&self, other: &PathView<'_>) -> bool {
    self.as_os_str().as_encoded_bytes() == other.as_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<PathBuf> for PathView<'_> {
  #[inline]
  fn eq(&self, other: &PathBuf) -> bool {
    self.as_bytes() == other.as_os_str().as_encoded_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<PathOwned> for PathBuf {
  #[inline]
  fn eq(&self, other: &PathOwned) -> bool {
    self.as_os_str().as_encoded_bytes() == other.as_bytes()
  }
}

#[cfg(feature = "std")]
impl PartialEq<PathBuf> for PathOwned {
  #[inline]
  fn eq(&self, other: &PathBuf) -> bool {
    self.as_bytes() == other.as_os_str().as_encoded_bytes()
  }
}

/// Every Unix path is a valid byte string, so the conversion cannot fail and
/// the blanket `TryFrom` built on `From` reports `Infallible`.
#[cfg(all(feature = "std", unix))]
impl<'a> From<&'a Path> for PathView<'a> {
  #[inline]
  fn from(path: &'a Path) -> Self {
    path.into_path_view()
  }
}

/// Fallible conversion that rejects a path a Unicode string cannot hold.
///
/// On Windows the path is accepted only when it is valid UTF-8; a lone
/// surrogate yields [`PathConvError`] instead of being silently replaced.
#[cfg(all(feature = "std", not(unix)))]
impl<'a> TryFrom<&'a Path> for PathView<'a> {
  type Error = PathConvError;

  #[inline]
  fn try_from(path: &'a Path) -> Result<Self, Self::Error> {
    let view = path.into_path_view();
    match view.to_str() {
      Some(_) => Ok(view),
      None => Err(PathConvError),
    }
  }
}

#[cfg(test)]
#[path = "../tests/unit/path.rs"]
mod test;
