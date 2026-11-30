//! Plaintext into sealed records, packed into pooled blocks.

use core::{mem::MaybeUninit, result::Result as CoreResult, slice::from_raw_parts};
use std::ptr::copy_nonoverlapping;

use hio_buf::{BufPool, PooledBuf, SizeClass};
use hio_trait::{IoBufMut, IoSliceRaw};
use rustls::unbuffered::{EncodeError, EncodeTlsData, EncryptError, WriteTraffic};

use crate::{
  error::{Result, TlsError},
  stream::{
    HANDSHAKE_BLOCK, RECORD_OVERHEAD_MAX, RECORD_PLAIN_MAX, SINGLE_BLOCK_PLAIN_MAX,
    WRITE_BATCH_MAX, state::Step,
  },
};

/// Encrypts up to [`WRITE_BATCH_MAX`] bytes of `src` into one or two blocks.
///
/// The record count follows the source length: one record up to
/// [`RECORD_PLAIN_MAX`], three packed into one block up to
/// [`SINGLE_BLOCK_PLAIN_MAX`], and a fourth record in a second block beyond
/// that.
pub(super) fn encrypt<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
  poison: &mut bool,
) -> Result<Step> {
  if src.len() <= RECORD_PLAIN_MAX {
    return encrypt_single(traffic, src, pool);
  }
  if src.len() <= SINGLE_BLOCK_PLAIN_MAX {
    return encrypt_block(traffic, src, pool);
  }
  encrypt_pair(traffic, src, pool, poison)
}

/// Outcome of sealing one plaintext chunk into a pooled block.
enum Seal {
  /// The chunk was sealed and the block now ends at this offset.
  Done(usize),
  /// The block has no room left; the chunk was not sealed.
  Full,
  /// rustls needs a block of this size; the chunk was not sealed.
  Need(usize),
}

/// Outcome of sealing one chunk of a multi-record batch.
enum BatchSeal {
  /// The chunk was sealed; the batch block now ends at this offset.
  Sealed(usize),
  /// The chunk was not sealed, so the batch ends at its sealed prefix.
  Stop,
  /// Nothing was sealed in this batch yet, so the batch block was released and
  /// the chunk resealed alone into a block of the requested size.
  Done(Step),
}

/// Seals one record of at most [`RECORD_PLAIN_MAX`] bytes into `buf`.
///
/// `sealed` counts the plaintext already sealed into the block: a hard failure
/// past that point drops ciphertext whose send sequence already advanced, so
/// it poisons the stream through `poison` before propagating.
fn seal_into<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  buf: &mut PooledBuf,
  offset: usize,
  src: &[u8],
  sealed: usize,
  poison: &mut bool,
) -> Result<Seal> {
  let need = src.len() + RECORD_OVERHEAD_MAX;
  if offset.saturating_add(need) > buf.cap() {
    return Ok(Seal::Full);
  }
  match traffic.encrypt(src, open_out_at(buf, offset, need)) {
    Ok(cnt) => Ok(Seal::Done(offset + cnt)),
    Err(EncryptError::InsufficientSize(missing)) => Ok(Seal::Need(missing.required_size)),
    Err(err) => {
      if sealed > 0 {
        *poison = true;
      }
      Err(encrypt_err(err))
    }
  }
}

/// Sealed offsets of one batch block.
struct BatchPos {
  /// End of the sealed ciphertext.
  cipher: usize,
  /// Plaintext sealed into the batch so far.
  plain: usize,
}

/// Seals one chunk at `pos.cipher` of the batch block.
///
/// A full block ends the batch. A size request is only retried while nothing of
/// the batch was sealed, because the fresh block restarts at offset zero: the
/// batch block is released first, so the pool may hand its room to the retry.
fn seal_batch<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  buf: &mut Option<PooledBuf>,
  pos: BatchPos,
  src: &[u8],
  pool: &BufPool,
  poison: &mut bool,
) -> Result<BatchSeal> {
  let block = buf
    .as_mut()
    .expect("the batch block stays leased in a batch");
  Ok(
    match seal_into(traffic, block, pos.cipher, src, pos.plain, poison)? {
      Seal::Done(next) => BatchSeal::Sealed(next),
      Seal::Full => BatchSeal::Stop,
      Seal::Need(required) if pos.plain == 0 => {
        buf.take();
        BatchSeal::Done(Step::Record(
          reseal(traffic, src, pool, required)?,
          src.len(),
        ))
      }
      // Earlier records already advanced the send sequence, so they must be
      // transmitted instead of being resealed from the start.
      Seal::Need(_) => BatchSeal::Stop,
    },
  )
}

/// Encrypts the entries of a vector straight into one pooled block.
///
/// Entries too small for a record are coalesced in a rented stage block up to
/// [`RECORD_PLAIN_MAX`], so a batch of small buffers becomes one record and
/// still needs neither a plaintext block nor a second ciphertext block. An
/// entry of at least one record is sealed directly from its owner, with no
/// copy at all. A full block ends the batch with a short plaintext count,
/// which the caller simply retries.
pub(super) fn encrypt_vec<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src_li: &[IoSliceRaw],
  pool: &BufPool,
  poison: &mut bool,
) -> Result<Step> {
  // Size the single ciphertext block to the plaintext it must seal, so a small
  // vector does not rent a 64 KB class. Four capped records plus their
  // wrappers fill the largest class exactly, so even a full batch seals whole.
  let total = src_li
    .iter()
    .fold(0usize, |acc, entry| acc.saturating_add(entry.len))
    .min(WRITE_BATCH_MAX);
  if total == 0 {
    return Ok(Step::Open);
  }
  let record_cnt = total.div_ceil(RECORD_PLAIN_MAX);
  let need = total.saturating_add(record_cnt.saturating_mul(RECORD_OVERHEAD_MAX));
  let mut buf = Some(match pool.alloc_for(need) {
    Some(buf) => buf,
    None => pool.alloc(SizeClass::K64),
  });
  let mut cipher_pos = 0usize;
  let mut plain_done = 0usize;
  // Stage block for small entries, rented on first use so a batch of
  // record-sized entries never pays for one.
  let mut stage: Option<PooledBuf> = None;
  let mut stage_len = 0usize;
  'entry: for entry in src_li {
    if entry.len == 0 {
      continue;
    }
    // SAFETY: the vector token keeps every entry readable for `entry.len` bytes
    // while `src_li` is borrowed, which outlives this call.
    let src = unsafe { from_raw_parts(entry.ptr, entry.len) };
    let mut off = 0usize;
    while off < src.len() {
      let budget = WRITE_BATCH_MAX - (plain_done + stage_len);
      if budget == 0 {
        break 'entry;
      }
      let rest = &src[off..];
      if stage_len == 0 && rest.len() >= RECORD_PLAIN_MAX {
        // A full record reads straight from the caller's buffer.
        let take = RECORD_PLAIN_MAX.min(budget);
        match seal_batch(
          traffic,
          &mut buf,
          BatchPos {
            cipher: cipher_pos,
            plain: plain_done,
          },
          &rest[..take],
          pool,
          poison,
        )? {
          BatchSeal::Sealed(next) => {
            cipher_pos = next;
            plain_done += take;
            off += take;
          }
          BatchSeal::Stop => break 'entry,
          BatchSeal::Done(step) => return Ok(step),
        }
        continue;
      }
      // Small entries accumulate until one whole record is ready.
      if stage.is_none() {
        stage = Some(
          pool
            .alloc_for(RECORD_PLAIN_MAX)
            .ok_or(TlsError::RecordOverflow)?,
        );
      }
      let rent = stage.as_mut().expect("the stage block was just rented");
      let take = (RECORD_PLAIN_MAX - stage_len).min(rest.len()).min(budget);
      let head = rent.as_uninit().as_mut_ptr().cast::<u8>();
      // SAFETY: the stage block has `stage_len + take <= RECORD_PLAIN_MAX`
      // writable bytes and `rest` does not overlap it.
      unsafe { copy_nonoverlapping(rest.as_ptr(), head.add(stage_len), take) };
      stage_len += take;
      off += take;
      if stage_len < RECORD_PLAIN_MAX && plain_done + stage_len < WRITE_BATCH_MAX {
        continue;
      }
      // SAFETY: exactly the first `stage_len` bytes were initialized above.
      let pending = unsafe { from_raw_parts(rent.as_uninit().as_ptr().cast::<u8>(), stage_len) };
      match seal_batch(
        traffic,
        &mut buf,
        BatchPos {
          cipher: cipher_pos,
          plain: plain_done,
        },
        pending,
        pool,
        poison,
      )? {
        BatchSeal::Sealed(next) => {
          cipher_pos = next;
          plain_done += stage_len;
          stage_len = 0;
        }
        BatchSeal::Stop => break 'entry,
        BatchSeal::Done(step) => return Ok(step),
      }
    }
  }
  if stage_len > 0 {
    let rent = stage.as_mut().expect("a filled stage keeps its block");
    // SAFETY: exactly the first `stage_len` bytes were initialized.
    let pending = unsafe { from_raw_parts(rent.as_uninit().as_ptr().cast::<u8>(), stage_len) };
    match seal_batch(
      traffic,
      &mut buf,
      BatchPos {
        cipher: cipher_pos,
        plain: plain_done,
      },
      pending,
      pool,
      poison,
    )? {
      BatchSeal::Sealed(next) => {
        cipher_pos = next;
        plain_done += stage_len;
      }
      BatchSeal::Stop => {}
      BatchSeal::Done(step) => return Ok(step),
    }
  }
  if plain_done == 0 {
    return Ok(Step::Open);
  }
  let mut buf = buf.expect("the batch block outlives a sealed prefix");
  buf.truncate(cipher_pos);
  Ok(Step::Record(buf, plain_done))
}

/// Encrypts one record into a block sized for it.
fn encrypt_single<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
) -> Result<Step> {
  let need = src.len() + RECORD_OVERHEAD_MAX;
  let buf = pool.alloc_for(need).ok_or(TlsError::RecordOverflow)?;
  let buf = fill_grow(pool, buf, need, |out| {
    traffic.encrypt(src, out).map_err(grow_encrypt)
  })?;
  Ok(Step::Record(buf, src.len()))
}

/// Packs up to three records from `src` into one pooled block.
///
/// Returns the block, its sealed length and the plaintext bytes sealed into it.
/// Once a record is encrypted rustls has advanced its send sequence number, so
/// the sealed prefix must always be transmitted: a later failure keeps the
/// records already written instead of dropping them.
fn pack_k64_record_li<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
) -> Result<(PooledBuf, usize, usize)> {
  // Size the block to the records it must hold, like `encrypt_vec` does, so a
  // two-record pack does not rent the whole largest class for less.
  let record_cnt = src.len().div_ceil(RECORD_PLAIN_MAX);
  let need = src
    .len()
    .saturating_add(record_cnt.saturating_mul(RECORD_OVERHEAD_MAX));
  let mut buf = match pool.alloc_for(need) {
    Some(buf) => buf,
    None => pool.alloc(SizeClass::K64),
  };
  let mut cipher_pos = 0usize;
  let mut plain_done = 0usize;
  let mut pos = 0usize;
  while pos < src.len() {
    let end = (pos + RECORD_PLAIN_MAX).min(src.len());
    let chunk = &src[pos..end];
    let need = chunk.len() + RECORD_OVERHEAD_MAX;
    match traffic.encrypt(chunk, open_out_at(&mut buf, cipher_pos, need)) {
      Ok(cnt) => {
        cipher_pos += cnt;
        plain_done += chunk.len();
        pos = end;
        buf.truncate(cipher_pos);
      }
      Err(EncryptError::InsufficientSize(missing)) if plain_done == 0 => {
        // Nothing reached the wire yet, so the first record may be retried in
        // a block of exactly the size rustls asked for.
        drop(buf);
        let next = reseal(traffic, chunk, pool, missing.required_size)?;
        cipher_pos = next.len();
        plain_done = chunk.len();
        pos = end;
        buf = next;
      }
      Err(_) if plain_done > 0 => return Ok((buf, cipher_pos, plain_done)),
      // Nothing was sealed, so the send sequence never advanced and the
      // stream stays reusable; no poison is needed.
      Err(err) => return Err(encrypt_err(err)),
    }
  }
  Ok((buf, cipher_pos, plain_done))
}

/// Packs two or three records into one pooled block.
fn encrypt_block<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
) -> Result<Step> {
  let (buf, cipher_pos, plain_done) = pack_k64_record_li(traffic, src, pool)?;
  Ok(record(buf, cipher_pos, plain_done))
}

/// Packs the first three records into one block and the fourth into a compact
/// one.
fn encrypt_pair<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
  poison: &mut bool,
) -> Result<Step> {
  let (head, tail) = src.split_at(SINGLE_BLOCK_PLAIN_MAX);
  let (first, cipher_pos, mut plain_done) = pack_k64_record_li(traffic, head, pool)?;
  if plain_done < head.len() {
    return Ok(record(first, cipher_pos, plain_done));
  }
  let need = tail.len() + RECORD_OVERHEAD_MAX;
  let Some(mut second) = pool.alloc_for(need) else {
    return Ok(record(first, cipher_pos, plain_done));
  };
  match traffic.encrypt(tail, open_out_at(&mut second, 0, need)) {
    Ok(cnt) => {
      plain_done += tail.len();
      Ok(Step::RecordPair(
        finish(first, cipher_pos),
        finish(second, cnt),
        plain_done,
      ))
    }
    Err(EncryptError::InsufficientSize(_)) => {
      // The fourth record never entered the wire; only the sealed prefix is
      // reported, so the caller retries the tail on its next write.
      drop(second);
      Ok(record(first, cipher_pos, plain_done))
    }
    Err(EncryptError::EncryptExhausted) => {
      // The tail is refused for a reason a retry cannot fix, so the sealed
      // prefix is the last consistent output this stream produces.
      *poison = true;
      drop(second);
      Ok(record(first, cipher_pos, plain_done))
    }
  }
}

/// Re-seals `src` in a fresh block of the size rustls asked for.
///
/// Only valid when no earlier record of the current batch was sealed, because a
/// fresh block restarts at offset zero. The returned block is trimmed to the
/// sealed length.
fn reseal<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
  required: usize,
) -> Result<PooledBuf> {
  let mut buf = pool.alloc_for(required).ok_or(TlsError::RecordOverflow)?;
  let cnt = traffic
    .encrypt(src, open_out_at(&mut buf, 0, required))
    .map_err(encrypt_err)?;
  buf.truncate(cnt);
  Ok(buf)
}

/// Queues a close notification into one pool block.
pub(super) fn close<Data>(traffic: &mut WriteTraffic<'_, Data>, pool: &BufPool) -> Result<Step> {
  let buf = pool.alloc(HANDSHAKE_BLOCK);
  let cap = buf.cap();
  let buf = fill_grow(pool, buf, cap, |out| {
    traffic.queue_close_notify(out).map_err(grow_encrypt)
  })?;
  if buf.is_empty() {
    Ok(Step::Open)
  } else {
    Ok(Step::Control(buf))
  }
}

/// Encodes one pending handshake record into a pool block.
pub(super) fn encode_record<Data>(
  encode: &mut EncodeTlsData<'_, Data>,
  pool: &BufPool,
) -> Result<PooledBuf> {
  let buf = pool.alloc(HANDSHAKE_BLOCK);
  let cap = buf.cap();
  fill_grow(pool, buf, cap, |out| {
    encode.encode(out).map_err(grow_encode)
  })
}

/// Fills an output block, growing it once to the size rustls requested.
///
/// `fill` returns `Err(Some(required))` when rustls needs a larger block and
/// `Err(None)` for a failure a retry cannot fix. The returned block is trimmed
/// to the encoded length.
fn fill_grow(
  pool: &BufPool,
  mut buf: PooledBuf,
  window: usize,
  mut fill: impl FnMut(&mut [u8]) -> CoreResult<usize, Option<usize>>,
) -> Result<PooledBuf> {
  match fill(open_out_at(&mut buf, 0, window)) {
    Ok(cnt) => Ok(finish(buf, cnt)),
    Err(Some(required)) => {
      drop(buf);
      let mut next = pool.alloc_for(required).ok_or(TlsError::RecordOverflow)?;
      let cnt = fill(open_out_at(&mut next, 0, required)).map_err(|err| match err {
        Some(_) => TlsError::RecordOverflow,
        None => TlsError::UnexpectedState,
      })?;
      Ok(finish(next, cnt))
    }
    Err(None) => Err(TlsError::UnexpectedState),
  }
}

/// Required size of a growable encryption failure, or `None` when a retry
/// cannot fix it.
fn grow_encrypt(err: EncryptError) -> Option<usize> {
  match err {
    EncryptError::InsufficientSize(missing) => Some(missing.required_size),
    EncryptError::EncryptExhausted => None,
  }
}

/// Required size of a growable encoding failure, or `None` when a retry cannot
/// fix it.
fn grow_encode(err: EncodeError) -> Option<usize> {
  match err {
    EncodeError::InsufficientSize(missing) => Some(missing.required_size),
    EncodeError::AlreadyEncoded => None,
  }
}

/// Exposes `offset..offset + need` of `buf` as an output slice.
///
/// Only the window the next record needs is zeroed, so packing several records
/// into one block costs one zero-fill per record and never touches bytes past
/// that record's potential ciphertext. The visible length becomes exactly the
/// window end, so the caller truncates it back to the sealed length after the
/// record is written. A single-record caller passes offset zero.
fn open_out_at(buf: &mut PooledBuf, offset: usize, need: usize) -> &mut [u8] {
  let end = offset.saturating_add(need).min(buf.cap());
  buf.as_uninit()[offset..end].fill(MaybeUninit::new(0));
  // SAFETY: `0..offset` holds the ciphertext of earlier records and the window
  // `offset..end` was just initialized.
  unsafe { buf.set_len(end) };
  &mut buf.as_mut_slice()[offset..end]
}

/// Hides the bytes past the encoded prefix.
fn finish(mut buf: PooledBuf, cnt: usize) -> PooledBuf {
  buf.truncate(cnt);
  buf
}

/// Turns encrypted application records into their [`Step`].
fn record(buf: PooledBuf, cnt: usize, plain_done: usize) -> Step {
  Step::Record(finish(buf, cnt), plain_done)
}

/// Maps an encryption failure to the crate vocabulary.
fn encrypt_err(err: EncryptError) -> TlsError {
  match err {
    EncryptError::InsufficientSize(_) => TlsError::RecordOverflow,
    EncryptError::EncryptExhausted => TlsError::UnexpectedState,
  }
}
