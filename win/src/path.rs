//! UTF-16 encoding of a Windows path.
//!
//! The file layer, the child-process spawner and the directory watches all hand
//! paths to the kernel as UTF-16, so the encoder lives here instead of in one of
//! them. `lib.rs` enables this module when any of those layers is selected.

use core::ops::Deref;

use hio_trait::{IoError, IoResult, PathView};

/// Message returned for a path carrying an interior NUL unit.
const TXT_PATH_NUL: &str = "path contains an interior NUL unit";

/// UTF-16 units a path keeps on the stack before it moves to the heap.
///
/// `MAX_PATH` is 260 units including the terminator, so every ordinary file
/// name of at most 259 units stays inline and a kernel call of it allocates
/// nothing for the encoded name.
const WIDE_INLINE_LEN: usize = 260;

/// NUL-terminated UTF-16 form of one path.
///
/// The conversion runs before any future is built, so the path lifetime never
/// reaches the returned value. A name that fits [`WIDE_INLINE_LEN`] units stays
/// inline, because the value travels into an offload job or a kernel call as one
/// argument and a heap buffer would cost an allocation per call for no benefit.
pub(crate) struct WidePath {
  /// Inline storage of a name that fits, terminated by one NUL unit.
  inline: [u16; WIDE_INLINE_LEN],
  /// Length of the path in units, terminator included.
  len: usize,
  /// Heap storage of a name too long for `inline`.
  owned: Option<Box<[u16]>>,
}

impl WidePath {
  /// Encodes platform path bytes with their terminating NUL unit.
  ///
  /// Windows stores an `OsStr` as WTF-8, the exact form a [`PathView`] borrows,
  /// so the bytes decode in place and no owned standard path is built.
  pub(crate) fn from_encoded(src: &[u8]) -> IoResult<Self> {
    let mut this = Self {
      inline: [0; WIDE_INLINE_LEN],
      len: 0,
      owned: None,
    };
    let mut i = 0;
    while i < src.len() {
      let (head, tail) = wtf8_pair(src, &mut i)?;
      // The last slot is reserved for the terminator, so a name that fills the
      // whole buffer takes the owned form as well.
      let need = 1 + usize::from(tail.is_some());
      if this.len + need + 1 > WIDE_INLINE_LEN {
        return Self::from_encoded_long(src);
      }
      this.inline[this.len] = head;
      this.len += 1;
      if let Some(unit) = tail {
        this.inline[this.len] = unit;
        this.len += 1;
      }
    }
    this.inline[this.len] = 0;
    this.len += 1;
    Ok(this)
  }

  /// Encodes a byte name that does not fit the inline buffer.
  fn from_encoded_long(src: &[u8]) -> IoResult<Self> {
    let mut wide = Vec::new();
    let mut i = 0;
    while i < src.len() {
      let (head, tail) = wtf8_pair(src, &mut i)?;
      wide.push(head);
      if let Some(unit) = tail {
        wide.push(unit);
      }
    }
    wide.push(0);
    let len = wide.len();
    Ok(Self {
      inline: [0; WIDE_INLINE_LEN],
      len,
      owned: Some(wide.into_boxed_slice()),
    })
  }

  /// Units of the path without the terminating NUL.
  ///
  /// A caller that builds its own NUL-separated block appends the terminator
  /// itself instead of copying the encoded name into a second vector.
  #[cfg(feature = "proc")]
  #[inline]
  pub(crate) fn body(&self) -> &[u16] {
    let end = self.len - 1;
    match &self.owned {
      Some(wide) => &wide[..end],
      None => &self.inline[..end],
    }
  }
}

/// Decodes one WTF-8 code point into its UTF-16 unit pair.
///
/// A malformed or truncated sequence becomes U+FFFD, matching the decoding a
/// byte path performs before it is turned into a standard path, and an interior
/// NUL is rejected because a Windows path ends at its first NUL.
///
/// The branches mirror the private decoder of `hio_trait`'s path module one for
/// one. It is reimplemented instead of shared because that helper allocates
/// into a `Vec<u16>`, accepts interior NULs and stays private to the contract
/// crate; a change to the validation here must make the same change there.
#[inline]
fn wtf8_pair(src: &[u8], i: &mut usize) -> IoResult<(u16, Option<u16>)> {
  let b0 = src[*i];
  // Six payload bits of one continuation byte; a byte without the `0b10xxxxxx`
  // prefix is not one, so the caller falls into the U+FFFD branch instead of
  // misdecoding stray ASCII.
  let continuation = |j: usize| {
    src
      .get(j)
      .filter(|&&b| b & 0xC0 == 0x80)
      .map(|b| u32::from(b & 0x3F))
  };
  let (code, step) = if b0 < 0x80 {
    (u32::from(b0), 1)
  } else if b0 & 0xE0 == 0xC0 {
    match continuation(*i + 1) {
      Some(b1) if b0 & 0x1E != 0 => ((u32::from(b0 & 0x1F) << 6) | b1, 2),
      _ => (0xFFFD, 1),
    }
  } else if b0 & 0xF0 == 0xE0 {
    match (continuation(*i + 1), continuation(*i + 2)) {
      // `b0 & 0x0E != 0` rules out `0xE0`, whose overlong forms need the
      // masked `b1` to carry bit `0x20`; any lower `b1` decodes below U+0800.
      (Some(b1), Some(b2)) if b0 & 0x0E != 0 || b1 & 0x20 != 0 => {
        ((u32::from(b0 & 0x0F) << 12) | (b1 << 6) | b2, 3)
      }
      _ => (0xFFFD, 1),
    }
  } else if b0 & 0xF8 == 0xF0 {
    match (
      continuation(*i + 1),
      continuation(*i + 2),
      continuation(*i + 3),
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
  *i += step;
  if code == 0 {
    return Err(IoError::invalid_input(TXT_PATH_NUL));
  }
  if code <= 0xFFFF {
    Ok((code as u16, None))
  } else {
    let value = code - 0x1_0000;
    Ok((
      0xD800 | (value >> 10) as u16,
      Some(0xDC00 | (value & 0x3FF) as u16),
    ))
  }
}

impl Deref for WidePath {
  type Target = [u16];

  #[inline]
  fn deref(&self) -> &[u16] {
    match &self.owned {
      Some(wide) => &wide[..self.len],
      None => &self.inline[..self.len],
    }
  }
}

/// Encodes a borrowed byte path without copying it into a `PathBuf`.
///
/// A [`PathView`] already holds the WTF-8 bytes Windows uses, so the encoding
/// stays on the stack for every name that fits [`WIDE_INLINE_LEN`].
pub(crate) fn path_view_to_wide(path: PathView<'_>) -> IoResult<WidePath> {
  WidePath::from_encoded(path.as_bytes())
}
