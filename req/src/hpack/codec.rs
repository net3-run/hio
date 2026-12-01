//! HPACK field codec: integers, strings, decoder and encoder.

use hio_buf::{LocalBuf, LocalBufMut};

use super::{
  MAX_DYNAMIC_TABLE_SIZE,
  huffman::{TXT_HUFF_CAP, huffman_decode, huffman_encode_into, huffman_len},
  table::{DynTable, STATIC_TABLE, static_entry, static_index, static_match},
};
use crate::{
  INLINE_BUF_CAP,
  error::{ReqError, Result},
};

/// Truncated integer or string.
const TXT_TRUNC: &str = "truncated HPACK input";
/// Integer whose value no longer fits the address space.
const TXT_INT_OVERFLOW: &str = "HPACK integer overflows";
/// Indexed field naming a slot that does not exist.
const TXT_INDEX_RANGE: &str = "HPACK index out of range";
/// Indexed field naming slot zero, which is reserved.
const TXT_INDEX_ZERO: &str = "HPACK index zero is reserved";
/// Size update instruction that is not at the start of a header block.
const TXT_UPDATE_POS: &str = "HPACK size update outside the block start";
/// Field carrying a NUL, CR or LF byte.
const TXT_FIELD_CTL: &str = "HPACK field carries a control byte";
/// Total decoded field size above the caller supplied ceiling.
const TXT_TOTAL_CAP: &str = "HPACK decoded block exceeds the limit";

/// One decoded header field owned by its own buffers.
#[derive(Debug)]
pub struct HpackField {
  /// Field name.
  pub name: LocalBuf,
  /// Field value.
  pub val: LocalBuf,
}

/// One indexed field resolved from the static or dynamic table.
enum Indexed<'a> {
  /// Compile-time entry of [`STATIC_TABLE`].
  Static(&'static str, &'static str),
  /// Bytes borrowed from the dynamic table buffer.
  Dyn(&'a [u8], &'a [u8]),
}

/// HPACK decoder with one connection-scoped dynamic table.
pub struct HpackDecoder {
  /// Dynamic table, newest entry first on lookup.
  table: DynTable,
}

impl HpackDecoder {
  /// Creates a decoder with a fresh 4 KB table.
  pub fn new() -> Self {
    Self {
      table: DynTable::new(),
    }
  }

  /// Replaces the dynamic table ceiling.
  ///
  /// # Errors
  ///
  /// Rejects a ceiling above [`MAX_DYNAMIC_TABLE_SIZE`].
  pub fn set_max_size(&mut self, max: usize) -> Result<()> {
    self.table.set_max_size(max)
  }

  /// Current dynamic table size.
  pub fn dynamic_size(&self) -> usize {
    self.table.size()
  }

  /// Number of live dynamic entries.
  pub fn dynamic_entry_cnt(&self) -> usize {
    self.table.entry_cnt()
  }

  /// Decodes one complete header block.
  ///
  /// `max_decoded` bounds the sum of every decoded name and value, so a tiny
  /// compressed block cannot expand into an unbounded field list.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::Hpack`] for a malformed integer, string, Huffman code,
  /// index, size update or control byte, and for a decoded block above the cap.
  pub fn decode(&mut self, raw: &[u8], max_decoded: usize) -> Result<Vec<HpackField>> {
    self.decode_inner(raw, None, max_decoded)
  }

  /// Decodes a block that `block` backs, slicing literal strings without a copy.
  ///
  /// Every non-Huffman field longer than an inline payload becomes a zero-copy
  /// view of `block`, so a large response head costs no per-field allocation.
  ///
  /// # Errors
  ///
  /// Inherits the errors of [`HpackDecoder::decode`].
  pub fn decode_buf(&mut self, block: &LocalBuf, max_decoded: usize) -> Result<Vec<HpackField>> {
    self.decode_inner(block.as_slice(), Some(block), max_decoded)
  }

  /// Decodes one block and threads the zero-copy backing through literals.
  fn decode_inner(
    &mut self,
    raw: &[u8],
    backing: Option<&LocalBuf>,
    max_decoded: usize,
  ) -> Result<Vec<HpackField>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut decoded = 0usize;
    let mut size_update_ok = true;
    while pos < raw.len() {
      let head = raw[pos];
      if head & 0x80 != 0 {
        size_update_ok = false;
        let idx = decode_int(raw, &mut pos, 7)?;
        let field = self.lookup(idx)?;
        decoded = decoded.saturating_add(field.name.len() + field.val.len());
        if decoded > max_decoded {
          return Err(ReqError::Hpack(TXT_TOTAL_CAP));
        }
        out.push(field);
        continue;
      }
      if head & 0x40 != 0 {
        size_update_ok = false;
        let field = self.literal(raw, &mut pos, 6, max_decoded, backing)?;
        self.table.insert(&field.name, &field.val);
        decoded = decoded.saturating_add(field.name.len() + field.val.len());
        if decoded > max_decoded {
          return Err(ReqError::Hpack(TXT_TOTAL_CAP));
        }
        out.push(field);
        continue;
      }
      if head & 0x20 != 0 {
        if !size_update_ok {
          return Err(ReqError::Hpack(TXT_UPDATE_POS));
        }
        let size = decode_int(raw, &mut pos, 5)?;
        self.table.set_max_size(size)?;
        continue;
      }
      size_update_ok = false;
      let field = self.literal(raw, &mut pos, 4, max_decoded, backing)?;
      decoded = decoded.saturating_add(field.name.len() + field.val.len());
      if decoded > max_decoded {
        return Err(ReqError::Hpack(TXT_TOTAL_CAP));
      }
      out.push(field);
    }
    Ok(out)
  }

  /// Decodes a literal field whose index prefix occupies `prefix` bits.
  fn literal(
    &mut self,
    raw: &[u8],
    pos: &mut usize,
    prefix: u8,
    max_len: usize,
    backing: Option<&LocalBuf>,
  ) -> Result<HpackField> {
    let idx = decode_int(raw, pos, prefix)?;
    let name = if idx == 0 {
      decode_str(raw, pos, max_len, backing)?
    } else {
      self.lookup_name(idx)?
    };
    let val = decode_str(raw, pos, max_len, backing)?;
    Ok(HpackField { name, val })
  }

  /// Resolves the entry named by `idx`, one being the first static entry.
  fn source(&self, idx: usize) -> Result<Indexed<'_>> {
    if idx == 0 {
      return Err(ReqError::Hpack(TXT_INDEX_ZERO));
    }
    if let Some((name, val)) = static_entry(idx) {
      return Ok(Indexed::Static(name, val));
    }
    let rel = idx - STATIC_TABLE.len() - 1;
    let (name, val) = self
      .table
      .get(rel)
      .ok_or(ReqError::Hpack(TXT_INDEX_RANGE))?;
    Ok(Indexed::Dyn(name, val))
  }

  /// Resolves an indexed field, where one is the first static entry.
  fn lookup(&self, idx: usize) -> Result<HpackField> {
    Ok(match self.source(idx)? {
      Indexed::Static(name, val) => HpackField {
        name: LocalBuf::from_static(name.as_bytes()),
        val: LocalBuf::from_static(val.as_bytes()),
      },
      Indexed::Dyn(name, val) => HpackField {
        name: LocalBuf::copy_from_slice(name),
        val: LocalBuf::copy_from_slice(val),
      },
    })
  }

  /// Resolves only the name of an indexed field.
  fn lookup_name(&self, idx: usize) -> Result<LocalBuf> {
    Ok(match self.source(idx)? {
      Indexed::Static(name, _) => LocalBuf::from_static(name.as_bytes()),
      Indexed::Dyn(name, _) => LocalBuf::copy_from_slice(name),
    })
  }
}

impl Default for HpackDecoder {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Decodes one HPACK integer of `prefix` bits.
fn decode_int(raw: &[u8], pos: &mut usize, prefix: u8) -> Result<usize> {
  let first = *raw.get(*pos).ok_or(ReqError::Hpack(TXT_TRUNC))?;
  *pos += 1;
  let mask = (1u8 << prefix) - 1;
  let mut val = usize::from(first & mask);
  if val < usize::from(mask) {
    return Ok(val);
  }
  let mut shift = 0u32;
  loop {
    let byte = *raw.get(*pos).ok_or(ReqError::Hpack(TXT_TRUNC))?;
    *pos += 1;
    if shift >= usize::BITS {
      return Err(ReqError::Hpack(TXT_INT_OVERFLOW));
    }
    let part = usize::from(byte & 0x7f);
    // `checked_shl` only checks the shift amount, so the value is bounded
    // against the bits that remain above `shift` before the shift happens.
    if part > usize::MAX >> shift {
      return Err(ReqError::Hpack(TXT_INT_OVERFLOW));
    }
    val = val
      .checked_add(part << shift)
      .ok_or(ReqError::Hpack(TXT_INT_OVERFLOW))?;
    if byte & 0x80 == 0 {
      return Ok(val);
    }
    shift += 7;
  }
}

/// Decodes one HPACK string, expanding Huffman data when its flag is set.
fn decode_str(
  raw: &[u8],
  pos: &mut usize,
  max_len: usize,
  backing: Option<&LocalBuf>,
) -> Result<LocalBuf> {
  let huffman = raw.get(*pos).is_some_and(|byte| byte & 0x80 != 0);
  let len = decode_int(raw, pos, 7)?;
  let start = *pos;
  let end = pos
    .checked_add(len)
    .ok_or(ReqError::Hpack(TXT_INT_OVERFLOW))?;
  let body = raw.get(start..end).ok_or(ReqError::Hpack(TXT_TRUNC))?;
  *pos = end;
  let out = if huffman {
    huffman_decode(body, max_len)?
  } else {
    if body.len() > max_len {
      return Err(ReqError::Hpack(TXT_HUFF_CAP));
    }
    match backing {
      // A short string stays inline, while a long one views the frame directly.
      Some(block) if body.len() > INLINE_BUF_CAP => block.slice(start..end),
      _ => LocalBuf::copy_from_slice(body),
    }
  };
  if out
    .iter()
    .any(|&byte| byte == 0 || byte == b'\r' || byte == b'\n')
  {
    return Err(ReqError::Hpack(TXT_FIELD_CTL));
  }
  Ok(out)
}

/// Writes one HPACK integer with `prefix` low bits reserved for `flag`.
fn encode_int(dst: &mut LocalBufMut, val: usize, prefix: u8, flag: u8) {
  let mask = (1usize << prefix) - 1;
  if val < mask {
    dst.put_u8(flag | val as u8);
    return;
  }
  dst.put_u8(flag | mask as u8);
  let mut rem = val - mask;
  while rem >= 0x80 {
    dst.put_u8((rem as u8 & 0x7f) | 0x80);
    rem >>= 7;
  }
  dst.put_u8(rem as u8);
}

/// Appends one string, choosing Huffman coding when it is strictly shorter.
fn encode_str(dst: &mut LocalBufMut, raw: &[u8]) {
  let huff_len = huffman_len(raw);
  if huff_len < raw.len() {
    encode_int(dst, huff_len, 7, 0x80);
    huffman_encode_into(dst, raw);
  } else {
    encode_int(dst, raw.len(), 7, 0);
    dst.put_slice(raw);
  }
}

/// Whether a field must never enter the dynamic table.
fn is_sensitive(name: &str) -> bool {
  matches!(
    name,
    "authorization" | "proxy-authorization" | "cookie" | "set-cookie"
  )
}

/// Size updates owed to the peer before the next header block.
///
/// RFC 7541 section 4.2 requires the smallest ceiling signalled since the last
/// block to be announced first, then the final one, so the peer evicts at the
/// same moment this encoder did.
#[derive(Debug, Clone, Copy)]
struct SizeUpdate {
  /// Smallest ceiling signalled since the last block.
  min_pending: Option<usize>,
  /// Ceiling the table holds now.
  target: usize,
}

/// HPACK encoder with one connection-scoped dynamic table.
pub struct HpackEncoder {
  /// Dynamic table used for indexed fields.
  table: DynTable,
  /// Size updates that the next block must announce first.
  pending_update: Option<SizeUpdate>,
}

impl HpackEncoder {
  /// Creates an encoder with a fresh 4 KB table.
  pub fn new() -> Self {
    Self {
      table: DynTable::new(),
      pending_update: None,
    }
  }

  /// Replaces the table ceiling after a peer `SETTINGS_HEADER_TABLE_SIZE`.
  ///
  /// The peer's ceiling is clamped to [`MAX_DYNAMIC_TABLE_SIZE`], and the next
  /// encoded block announces the smallest ceiling signalled since the previous
  /// block before the final one.
  pub fn set_max_size(&mut self, max: usize) {
    let capped = max.min(MAX_DYNAMIC_TABLE_SIZE);
    if capped != self.table.max_size() {
      // `capped` never exceeds the hard ceiling, so the table cannot reject it;
      // the inner Result only exists for the raw public entry point.
      let res = self.table.set_max_size(capped);
      debug_assert!(res.is_ok(), "the clamped ceiling is always accepted");
      let _ = res;
      self.pending_update = Some(match self.pending_update {
        None => SizeUpdate {
          min_pending: None,
          target: capped,
        },
        Some(prev) => SizeUpdate {
          // The previous target is the smallest ceiling owed to the peer when no
          // earlier update was recorded, so a shrink followed by growth must keep
          // it as the announced minimum instead of folding in the new ceiling.
          min_pending: Some(prev.min_pending.unwrap_or(prev.target).min(capped)),
          target: capped,
        },
      });
    }
  }

  /// Current dynamic table size.
  pub fn dynamic_size(&self) -> usize {
    self.table.size()
  }

  /// Number of live dynamic entries.
  pub fn dynamic_entry_cnt(&self) -> usize {
    self.table.entry_cnt()
  }

  /// Encodes one field into a fresh frozen buffer.
  pub fn encode_header_buf(&mut self, name: &str, val: &str) -> LocalBuf {
    let mut dst = LocalBufMut::new();
    self.encode_header(&mut dst, name, val);
    dst.freeze()
  }

  /// Encodes one field into `dst`.
  ///
  /// An exact static match becomes one indexed byte, a sensitive field is sent
  /// with the never-indexed representation, and every other field is stored in
  /// the dynamic table for the next block. A pending size update was already
  /// clamped to the hard ceiling, so encoding cannot fail.
  pub fn encode_header(&mut self, dst: &mut LocalBufMut, name: &str, val: &str) {
    if let Some(update) = self.pending_update.take() {
      if let Some(min) = update.min_pending
        && min < update.target
      {
        encode_int(dst, min, 5, 0x20);
      }
      encode_int(dst, update.target, 5, 0x20);
    }
    if let Some(idx) = static_match(name, val) {
      encode_int(dst, idx, 7, 0x80);
      return;
    }
    let (exact, by_name) = self.table.find_pair(name.as_bytes(), val.as_bytes());
    if let Some(rel) = exact {
      encode_int(dst, STATIC_TABLE.len() + 1 + rel, 7, 0x80);
      return;
    }
    let name_idx = static_index(name).or_else(|| by_name.map(|rel| STATIC_TABLE.len() + 1 + rel));
    let indexing = !is_sensitive(name);
    let (prefix, flag) = if indexing { (6, 0x40) } else { (4, 0x10) };
    encode_int(dst, name_idx.unwrap_or(0), prefix, flag);
    if name_idx.is_none() {
      encode_str(dst, name.as_bytes());
    }
    encode_str(dst, val.as_bytes());
    if indexing {
      self.table.insert(name.as_bytes(), val.as_bytes());
    }
  }
}

impl Default for HpackEncoder {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
