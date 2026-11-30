//! Lazily allocated directed SPSC matrix across a fixed set of cores.
//!
//! Every directed pair `(from, to)` owns one cache-padded [`LazySpscRing`], but the
//! ring only allocates its slot array on the first push. A mesh where cores talk to
//! a small subset of peers therefore pays O(active pair) instead of O(core_cnt²)
//! slot memory. Idle pairs — and the diagonal, unless a core explicitly sends to
//! itself — stay completely unallocated.
//!
//! The matrix is deliberately `!Sync`: its raw methods are safe only while one
//! thread uses the matrix. Cross-core use goes through [`MeshSpscMatrix::split`],
//! which hands out exactly one owned [`CoreEndpoint`] per core.

use core::{cell::Cell, marker::PhantomData, result::Result as CoreResult};

use hio_queue::{CachePad, LazySpscRing, RawQueue};

use crate::{
  CORE_GRID_MAX,
  error::{MeshError, Result},
};

/// Directed SPSC matrix where slot `from * core_cnt + to` carries `from` → `to`.
///
/// Every slot is written only by its sender core and read only by its receiver
/// core. That partition is enforced at the type level: the matrix is `!Sync`, so
/// it cannot be shared between threads directly; [`Self::split`] instead yields
/// one endpoint per core, and the endpoints can be moved to their cores.
pub struct MeshSpscMatrix<T> {
  core_cnt: usize,
  ring_cap: usize,
  slot_li: Box<[CachePad<LazySpscRing<T>>]>,
  /// `Cell<T>` keeps the matrix `!Sync` so one `&self` cannot drive a ring from two threads.
  single_prod: PhantomData<Cell<T>>,
}

impl<T> MeshSpscMatrix<T> {
  /// Builds an unallocated `core_cnt × core_cnt` matrix with logical capacity `ring_cap`.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::ZeroCore`] when `core_cnt` is zero,
  /// [`MeshError::ZeroRingCap`] when `ring_cap` is zero,
  /// [`MeshError::CoreLimit`] when `core_cnt` exceeds the 65536-slot grid a
  /// [`hio_trait::CoreId`] addresses, and [`MeshError::Overflow`] when
  /// `core_cnt²` overflows `usize`.
  pub fn new(core_cnt: usize, ring_cap: usize) -> Result<Self> {
    if core_cnt == 0 {
      return Err(MeshError::ZeroCore);
    }
    if ring_cap == 0 {
      return Err(MeshError::ZeroRingCap);
    }
    if core_cnt > CORE_GRID_MAX {
      return Err(MeshError::CoreLimit { core_cnt });
    }
    // The header is `core_cnt²` rings; reject a footprint that cannot be indexed
    // instead of wrapping into a too-small allocation.
    let slot_cnt = core_cnt
      .checked_mul(core_cnt)
      .ok_or(MeshError::Overflow { core_cnt })?;
    let mut slot_li = Vec::with_capacity(slot_cnt);
    slot_li.resize_with(slot_cnt, || CachePad::new(LazySpscRing::new(ring_cap)));
    Ok(Self {
      core_cnt,
      ring_cap,
      slot_li: slot_li.into_boxed_slice(),
      single_prod: PhantomData,
    })
  }

  /// Number of cores on each side of the matrix.
  #[inline]
  pub const fn core_cnt(&self) -> usize {
    self.core_cnt
  }

  /// Logical capacity of every directed ring.
  #[inline]
  pub const fn ring_cap(&self) -> usize {
    self.ring_cap
  }

  /// Splits the matrix into exactly one owned endpoint per core.
  ///
  /// The mutable borrow keeps the matrix itself unusable until every endpoint is
  /// dropped, so no second producer can be created for an existing pair.
  pub fn split(&mut self) -> Vec<CoreEndpoint<'_, T>> {
    let matrix: &MeshSpscMatrix<T> = self;
    (0..matrix.core_cnt)
      .map(|core| CoreEndpoint { matrix, core })
      .collect()
  }

  /// Rejects one core index outside `0..core_cnt`.
  #[inline]
  fn check_core(&self, core: usize) -> Result<()> {
    if core >= self.core_cnt {
      return Err(MeshError::InvalidCore {
        core,
        core_cnt: self.core_cnt,
      });
    }
    Ok(())
  }

  /// Resolves one directed slot, rejecting either index outside `0..core_cnt`.
  #[inline]
  fn slot(&self, from: usize, to: usize) -> Result<&LazySpscRing<T>> {
    self.check_core(from)?;
    self.check_core(to)?;
    // SAFETY: both indices passed the range check above.
    unsafe { Ok(self.slot_unchecked(from, to)) }
  }

  /// Resolves one directed slot without any range check.
  ///
  /// # SAFETY
  ///
  /// Both `from` and `to` must be below `core_cnt`; the product then stays
  /// below the construction-checked `core_cnt²` slot count.
  #[inline]
  unsafe fn slot_unchecked(&self, from: usize, to: usize) -> &LazySpscRing<T> {
    debug_assert!(from < self.core_cnt && to < self.core_cnt);
    // SAFETY: the caller guarantees both indices are below `core_cnt`, so the
    // linear address stays inside the slot array and cannot overflow.
    unsafe { self.slot_li.get_unchecked(from * self.core_cnt + to) }
  }

  /// Reports whether the `from` → `to` ring has allocated its slot array.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn is_allocated(&self, from: usize, to: usize) -> Result<bool> {
    Ok(self.slot(from, to)?.is_allocated())
  }

  /// Counts the directed rings that have allocated a slot array.
  ///
  /// A pair is counted exactly once it has been pushed to; idle pairs and the
  /// untouched diagonal stay at zero.
  #[inline]
  pub fn allocated_cnt(&self) -> usize {
    self
      .slot_li
      .iter()
      .filter(|slot| slot.is_allocated())
      .count()
  }

  /// Reports whether any sender has a queued element for `to`.
  ///
  /// This is the cheap non-destructive recheck used on the sleep edge; it does
  /// not move or allocate anything.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when `to` is outside the matrix.
  pub fn has_pending(&self, to: usize) -> Result<bool> {
    self.check_core(to)?;
    Ok((0..self.core_cnt).any(|from| self.slot_li[from * self.core_cnt + to].len() > 0))
  }

  /// Pushes one element from `from` to `to`.
  ///
  /// # Errors
  ///
  /// Returns the element together with [`MeshError::QueueFull`] when the
  /// destination ring is full, or [`MeshError::InvalidCore`] for a bad index.
  #[inline]
  pub fn try_push(&self, from: usize, to: usize, val: T) -> CoreResult<(), (T, MeshError)> {
    let ring = match self.slot(from, to) {
      Ok(ring) => ring,
      Err(err) => return Err((val, err)),
    };
    ring
      .try_push(val)
      .map_err(|val| (val, MeshError::QueueFull { core: to }))
  }

  /// Pushes as many elements of `src_li` as free capacity allows, draining the consumed prefix.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn push_batch(&self, from: usize, to: usize, src_li: &mut Vec<T>) -> Result<usize> {
    Ok(self.slot(from, to)?.push_batch(src_li))
  }

  /// Pops one element from `from` to `to`.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn try_pop(&self, from: usize, to: usize) -> Result<Option<T>> {
    Ok(self.slot(from, to)?.try_pop())
  }

  /// Pops up to `max_cnt` elements from `from` to `to` into `out_li`.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn pop_batch(
    &self,
    from: usize,
    to: usize,
    out_li: &mut Vec<T>,
    max_cnt: usize,
  ) -> Result<usize> {
    Ok(self.slot(from, to)?.pop_batch(out_li, max_cnt))
  }

  /// Drains up to `max_cnt` elements sent to `to` by every core in ascending sender order.
  ///
  /// The self slot `(to, to)` is included: a core that never sends to itself keeps
  /// it unallocated and the probe costs nothing.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when `to` is outside the matrix.
  pub fn drain_to(&self, to: usize, out_li: &mut Vec<T>, max_cnt: usize) -> Result<usize> {
    self.check_core(to)?;
    let mut got = 0;
    let mut left = max_cnt;
    for from in 0..self.core_cnt {
      if left == 0 {
        break;
      }
      let took = self.slot_li[from * self.core_cnt + to].pop_batch(out_li, left);
      got += took;
      left -= took;
    }
    Ok(got)
  }

  /// Drains up to `max_cnt` elements sent to `to`, mapping each element inline
  /// into `out_li`, in ascending sender order.
  ///
  /// The mapper runs while items leave the rings, so callers need no scratch
  /// buffer and no second pass over the drained batch.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when `to` is outside the matrix.
  pub fn drain_to_mapped<U>(
    &self,
    to: usize,
    out_li: &mut Vec<U>,
    max_cnt: usize,
    mut map: impl FnMut(T) -> U,
  ) -> Result<usize> {
    self.check_core(to)?;
    let mut got = 0;
    let mut left = max_cnt;
    for from in 0..self.core_cnt {
      if left == 0 {
        break;
      }
      let took = self.slot_li[from * self.core_cnt + to].pop_batch_mapped(out_li, left, &mut map);
      got += took;
      left -= took;
    }
    Ok(got)
  }
}

/// One core's owned view of a split [`MeshSpscMatrix`].
///
/// An endpoint may only push on its own row and pop from its own column, so the
/// pair `(from, to)` always has one producer thread and one consumer thread. The
/// endpoint is `Send` (it moves to its core) but not `Sync`, so it stays single-threaded.
pub struct CoreEndpoint<'a, T> {
  matrix: &'a MeshSpscMatrix<T>,
  core: usize,
}

// SAFETY: `split` yields exactly one endpoint per core and the mutable borrow
// prevents a second split while any endpoint lives. An endpoint only writes its
// own row and reads its own column, so each ring keeps one producer and one
// consumer even though the endpoints run on different threads.
unsafe impl<T: Send> Send for CoreEndpoint<'_, T> {}

impl<T> CoreEndpoint<'_, T> {
  /// Dense core slot owning this endpoint.
  #[inline]
  pub const fn core(&self) -> usize {
    self.core
  }

  /// Pushes one element from this core to `to`.
  ///
  /// # Errors
  ///
  /// Returns the element together with [`MeshError::QueueFull`] when the
  /// destination ring is full, or [`MeshError::InvalidCore`] for a bad index.
  #[inline]
  pub fn try_push(&self, to: usize, val: T) -> CoreResult<(), (T, MeshError)> {
    if to >= self.matrix.core_cnt {
      return Err((
        val,
        MeshError::InvalidCore {
          core: to,
          core_cnt: self.matrix.core_cnt,
        },
      ));
    }
    // SAFETY: `self.core` was validated at `split`, `to` was checked above.
    let ring = unsafe { self.matrix.slot_unchecked(self.core, to) };
    ring
      .try_push(val)
      .map_err(|val| (val, MeshError::QueueFull { core: to }))
  }

  /// Pushes as many elements of `src_li` as free capacity allows.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn push_batch(&self, to: usize, src_li: &mut Vec<T>) -> Result<usize> {
    if to >= self.matrix.core_cnt {
      return Err(MeshError::InvalidCore {
        core: to,
        core_cnt: self.matrix.core_cnt,
      });
    }
    // SAFETY: `self.core` was validated at `split`, `to` was checked above.
    let ring = unsafe { self.matrix.slot_unchecked(self.core, to) };
    Ok(ring.push_batch(src_li))
  }

  /// Pops one element sent to this core by `from`.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn try_pop(&self, from: usize) -> Result<Option<T>> {
    if from >= self.matrix.core_cnt {
      return Err(MeshError::InvalidCore {
        core: from,
        core_cnt: self.matrix.core_cnt,
      });
    }
    // SAFETY: `self.core` was validated at `split`, `from` was checked above.
    let ring = unsafe { self.matrix.slot_unchecked(from, self.core) };
    Ok(ring.try_pop())
  }

  /// Pops up to `max_cnt` elements sent to this core by `from`.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] for an index outside the matrix.
  #[inline]
  pub fn pop_batch(&self, from: usize, out_li: &mut Vec<T>, max_cnt: usize) -> Result<usize> {
    if from >= self.matrix.core_cnt {
      return Err(MeshError::InvalidCore {
        core: from,
        core_cnt: self.matrix.core_cnt,
      });
    }
    // SAFETY: `self.core` was validated at `split`, `from` was checked above.
    let ring = unsafe { self.matrix.slot_unchecked(from, self.core) };
    Ok(ring.pop_batch(out_li, max_cnt))
  }

  /// Drains up to `max_cnt` elements sent to this core by every sender.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when the matrix layout rejects the core.
  #[inline]
  pub fn drain(&self, out_li: &mut Vec<T>, max_cnt: usize) -> Result<usize> {
    self.matrix.drain_to(self.core, out_li, max_cnt)
  }

  /// Reports whether any sender has a queued element for this core.
  ///
  /// # Errors
  ///
  /// Returns [`MeshError::InvalidCore`] when the matrix layout rejects the core.
  #[inline]
  pub fn has_pending(&self) -> Result<bool> {
    self.matrix.has_pending(self.core)
  }
}
