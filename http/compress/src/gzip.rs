//! gzip codecs backed by `flate2` with its pure-Rust `zlib-rs` engine.
//!
//! The gzip wrapper (header, CRC-32 and ISIZE) is handled by the backend, so
//! this module owns only incremental driving and the output budget. Concatenated
//! members are accepted and share one cumulative output limit.

use alloc::{vec, vec::Vec};

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

use crate::{
  codec::{Codec, DecodeLimit, DecodeStep, OneShotEncoder, StreamDecoder, StreamEncoder},
  error::CompressError,
};

/// Default gzip compression level.
pub const HTTP_GZIP_DEFAULT_LEVEL: u32 = 4;
/// Largest gzip compression level.
pub const HTTP_GZIP_MAX_LEVEL: u32 = 9;
/// deflate's maximum window: 32 KiB.
const GZIP_WINDOW_BITS: u8 = 15;
/// Scratch buffer used to drive the backend's slice API.
const BUF_BYTE: usize = 16 * 1024;

/// gzip encoder configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GzipCfg {
  level: u32,
}

impl GzipCfg {
  /// The default level.
  #[must_use]
  pub const fn new() -> Self {
    Self {
      level: HTTP_GZIP_DEFAULT_LEVEL,
    }
  }

  /// Sets the deflate level.
  ///
  /// # Errors
  ///
  /// [`CompressError::InvalidCfg`] above [`HTTP_GZIP_MAX_LEVEL`].
  pub const fn with_level(self, level: u32) -> Result<Self, CompressError> {
    if level > HTTP_GZIP_MAX_LEVEL {
      return Err(CompressError::InvalidCfg);
    }
    Ok(Self { level })
  }

  /// The deflate level.
  #[must_use]
  pub const fn level(self) -> u32 {
    self.level
  }

  /// Builds a gzip compressor.
  fn compressor(self) -> Compress {
    Compress::new_gzip(Compression::new(self.level), GZIP_WINDOW_BITS)
  }
}

impl Default for GzipCfg {
  fn default() -> Self {
    Self::new()
  }
}

/// gzip codec family.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GzipCodec {
  /// Encoder settings.
  pub cfg: GzipCfg,
}

impl GzipCodec {
  /// Builds a codec with `cfg`.
  #[must_use]
  pub const fn new(cfg: GzipCfg) -> Self {
    Self { cfg }
  }
}

impl Codec for GzipCodec {
  type OneShot = GzipOneShot;
  type Stream = GzipStream;
  type Decoder = GzipDecoder;

  fn one_shot(&self) -> Result<Self::OneShot, CompressError> {
    Ok(GzipOneShot { cfg: self.cfg })
  }

  fn stream(&self) -> Result<Self::Stream, CompressError> {
    Ok(GzipStream {
      enc: self.cfg.compressor(),
      buf: vec![0; BUF_BYTE],
    })
  }

  fn decoder(&self, limit: DecodeLimit) -> Result<Self::Decoder, CompressError> {
    Ok(GzipDecoder::new(limit))
  }
}

/// One-shot gzip encoder.
#[derive(Clone, Copy, Debug)]
pub struct GzipOneShot {
  cfg: GzipCfg,
}

impl OneShotEncoder for GzipOneShot {
  fn compress_into(&mut self, src: &[u8], dst: &mut Vec<u8>) -> Result<(), CompressError> {
    let mut enc = self.cfg.compressor();
    let mut buf = vec![0; BUF_BYTE];
    let mut rest = src;
    loop {
      let before_in = enc.total_in();
      let before_out = enc.total_out();
      let status = enc
        .compress(rest, &mut buf, FlushCompress::Finish)
        .map_err(|_| CompressError::Backend)?;
      let consumed = (enc.total_in() - before_in) as usize;
      let produced = (enc.total_out() - before_out) as usize;
      rest = &rest[consumed..];
      dst.extend_from_slice(&buf[..produced]);
      if status == Status::StreamEnd {
        return Ok(());
      }
      if consumed == 0 && produced == 0 {
        return Err(CompressError::Backend);
      }
    }
  }
}

/// Streaming gzip encoder.
#[derive(Debug)]
pub struct GzipStream {
  enc: Compress,
  buf: Vec<u8>,
}

impl StreamEncoder for GzipStream {
  fn push(&mut self, src: &[u8], dst: &mut Vec<u8>) -> Result<(), CompressError> {
    let mut rest = src;
    while !rest.is_empty() {
      let before_in = self.enc.total_in();
      let before_out = self.enc.total_out();
      self
        .enc
        .compress(rest, &mut self.buf, FlushCompress::None)
        .map_err(|_| CompressError::Backend)?;
      let consumed = (self.enc.total_in() - before_in) as usize;
      let produced = (self.enc.total_out() - before_out) as usize;
      rest = &rest[consumed..];
      dst.extend_from_slice(&self.buf[..produced]);
      if consumed == 0 && produced == 0 {
        return Err(CompressError::Backend);
      }
    }
    Ok(())
  }

  fn flush(&mut self, dst: &mut Vec<u8>) -> Result<(), CompressError> {
    loop {
      let before = self.enc.total_out();
      self
        .enc
        .compress(&[], &mut self.buf, FlushCompress::Sync)
        .map_err(|_| CompressError::Backend)?;
      let produced = (self.enc.total_out() - before) as usize;
      dst.extend_from_slice(&self.buf[..produced]);
      if produced == 0 {
        return Ok(());
      }
    }
  }

  fn finish(&mut self, dst: &mut Vec<u8>) -> Result<(), CompressError> {
    loop {
      let before = self.enc.total_out();
      let status = self
        .enc
        .compress(&[], &mut self.buf, FlushCompress::Finish)
        .map_err(|_| CompressError::Backend)?;
      let produced = (self.enc.total_out() - before) as usize;
      dst.extend_from_slice(&self.buf[..produced]);
      if status == Status::StreamEnd {
        return Ok(());
      }
      if produced == 0 {
        return Err(CompressError::Backend);
      }
    }
  }

  fn reset(&mut self) {
    self.enc.reset();
    self.buf.fill(0);
  }
}

/// Streaming gzip decoder with a cumulative output budget.
#[derive(Debug)]
pub struct GzipDecoder {
  dec: Decompress,
  buf: Vec<u8>,
  out_cnt: usize,
  limit: DecodeLimit,
  done: bool,
}

impl GzipDecoder {
  /// Builds a decoder bounded by `limit`.
  #[must_use]
  pub fn new(limit: DecodeLimit) -> Self {
    Self {
      dec: Decompress::new_gzip(GZIP_WINDOW_BITS),
      buf: vec![0; BUF_BYTE],
      out_cnt: 0,
      limit,
      done: false,
    }
  }

  /// Appends one backend call's output, enforcing the cumulative budget.
  fn take(&mut self, produced: usize, dst: &mut Vec<u8>) -> Result<(), CompressError> {
    let out_cnt = self.out_cnt.saturating_add(produced);
    if out_cnt > self.limit.max_output_byte {
      return Err(CompressError::OutputLimitExceeded);
    }
    self.out_cnt = out_cnt;
    dst.extend_from_slice(&self.buf[..produced]);
    Ok(())
  }
}

impl StreamDecoder for GzipDecoder {
  fn push(&mut self, src: &[u8], dst: &mut Vec<u8>) -> Result<DecodeStep, CompressError> {
    let mut rest = src;
    loop {
      // A member boundary may be split across chunks: the backend then reports
      // `StreamEnd` with nothing consumed, and the rest starts the next member.
      let before_in = self.dec.total_in();
      let before_out = self.dec.total_out();
      let status = self
        .dec
        .decompress(rest, &mut self.buf, FlushDecompress::None)
        .map_err(|_| CompressError::CorruptData)?;
      let consumed = (self.dec.total_in() - before_in) as usize;
      let produced = (self.dec.total_out() - before_out) as usize;
      rest = &rest[consumed..];
      self.take(produced, dst)?;
      match status {
        Status::StreamEnd => {
          if rest.is_empty() {
            self.done = true;
            return Ok(DecodeStep::Done);
          }
          // Another member follows: clear the completion flag so a truncated
          // member still fails in `finish`.
          self.done = false;
          self.dec.reset(true);
        }
        Status::Ok => {
          if consumed == 0 && produced == 0 {
            return Ok(DecodeStep::NeedInput);
          }
        }
        Status::BufError => {
          if rest.is_empty() {
            return Ok(DecodeStep::NeedInput);
          }
          if consumed == 0 && produced == 0 {
            return Err(CompressError::CorruptData);
          }
        }
      }
    }
  }

  fn finish(&mut self, dst: &mut Vec<u8>) -> Result<(), CompressError> {
    if self.done {
      return Ok(());
    }
    loop {
      let before_out = self.dec.total_out();
      let status = self
        .dec
        .decompress(&[], &mut self.buf, FlushDecompress::Finish)
        .map_err(|_| CompressError::CorruptData)?;
      let produced = (self.dec.total_out() - before_out) as usize;
      self.take(produced, dst)?;
      match status {
        Status::StreamEnd => {
          self.done = true;
          return Ok(());
        }
        Status::Ok if produced != 0 => {}
        Status::Ok | Status::BufError => return Err(CompressError::CorruptData),
      }
    }
  }

  fn reset(&mut self, limit: DecodeLimit) {
    self.dec = Decompress::new_gzip(GZIP_WINDOW_BITS);
    self.buf.fill(0);
    self.out_cnt = 0;
    self.limit = limit;
    self.done = false;
  }
}
