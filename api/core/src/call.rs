//! Batched request body and its limits.

use crate::state::State;

/// Per-call allowance of the encoded batch metadata.
const RAW_CALL_META_LEN: usize = 16;
/// Fixed allowance of the encoded batch metadata.
const RAW_BATCH_META_LEN: usize = 64;

/// Default maximum number of calls in one batch.
pub const DEFAULT_BATCH_LIMIT: usize = 64;
/// Default maximum byte length of one encoded argument.
pub const DEFAULT_MAX_ARG_LEN: usize = 1024 * 1024;
/// Default maximum byte length of every argument of one batch.
pub const DEFAULT_MAX_BODY_LEN: usize = 16 * 1024 * 1024;

/// One batched `PUT` request body.
///
/// The three lists are parallel: index `i` pairs `id_li[i]`, `func_li[i]` and
/// `arg_li[i]`.
#[derive(Debug, Clone, PartialEq, Eq, icode::Encode, icode::Decode)]
pub struct CallLi {
  /// Non-zero call ids of the batch, in request order.
  pub id_li: Vec<u32>,
  /// Function id of each call.
  pub func_li: Vec<u32>,
  /// Encoded argument of each call.
  pub arg_li: Vec<Vec<u8>>,
}

/// Limits applied to one decoded batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpcCfg {
  /// Maximum number of calls in one batch.
  pub batch_limit: usize,
  /// Maximum byte length of one encoded argument.
  pub max_arg_len: usize,
  /// Maximum total byte length of the encoded arguments.
  pub max_body_len: usize,
}

impl Default for RpcCfg {
  #[inline]
  fn default() -> Self {
    Self {
      batch_limit: DEFAULT_BATCH_LIMIT,
      max_arg_len: DEFAULT_MAX_ARG_LEN,
      max_body_len: DEFAULT_MAX_BODY_LEN,
    }
  }
}

impl RpcCfg {
  /// Upper bound of one encoded batch body, metadata included.
  ///
  /// A dispatcher rejects a larger body before decoding it, so a hostile
  /// payload cannot force the columnar decoder to allocate first. The margin
  /// covers the parallel list metadata the encoder adds to the argument bytes.
  #[inline]
  pub const fn max_raw_len(&self) -> usize {
    self
      .max_body_len
      .saturating_add(self.batch_limit.saturating_mul(RAW_CALL_META_LEN))
      .saturating_add(RAW_BATCH_META_LEN)
  }
}

impl CallLi {
  /// Validates the batch against `cfg`.
  ///
  /// # Errors
  ///
  /// Returns [`State::ArgsInvalid`] when the parallel lists disagree in length,
  /// the batch is empty, a `call_id` is zero, or two calls share one, and
  /// [`State::BatchLimit`] when a count or byte limit is exceeded.
  ///
  /// Call id zero is reserved for a batch-level protocol error frame, so a
  /// request may not use it for a call.
  pub fn check(&self, cfg: &RpcCfg) -> Result<(), State> {
    let cnt = self.id_li.len();
    if cnt == 0 || self.func_li.len() != cnt || self.arg_li.len() != cnt {
      return Err(State::ArgsInvalid);
    }
    if cnt > cfg.batch_limit {
      return Err(State::BatchLimit);
    }
    if !id_li_ok(&self.id_li) {
      return Err(State::ArgsInvalid);
    }
    let mut total = 0usize;
    for arg in &self.arg_li {
      if arg.len() > cfg.max_arg_len {
        return Err(State::BatchLimit);
      }
      total = total.saturating_add(arg.len());
      if total > cfg.max_body_len {
        return Err(State::BatchLimit);
      }
    }
    Ok(())
  }
}

/// Whether every call id is distinct and non-zero.
///
/// The default batch fits in one stack array, so checking does not touch the
/// heap. Sorting costs O(n log n) and replaces a hash set of the same size;
/// zero sorts first, so its absence is one comparison on the head.
fn id_li_ok(id_li: &[u32]) -> bool {
  let mut buf = [0u32; DEFAULT_BATCH_LIMIT];
  let mut heap;
  let id_li: &mut [u32] = if id_li.len() <= DEFAULT_BATCH_LIMIT {
    let buf = &mut buf[..id_li.len()];
    buf.copy_from_slice(id_li);
    buf
  } else {
    heap = id_li.to_vec();
    &mut heap[..]
  };
  id_li.sort_unstable();
  id_li.first().is_some_and(|&id| id != 0) && id_li.windows(2).all(|pair| pair[0] != pair[1])
}
