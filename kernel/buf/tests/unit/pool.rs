//! Dead-pool header cache behaviour.
//!
//! The test stays in-tree because it inspects the crate-private `free_hdr_li`
//! cache of `PoolInner`.

use super::*;

/// A header returning after the last handle vanished is freed, not cached.
#[test]
fn dead_pool_frees_a_returning_shared_header() {
  let pool = BufPool::new();
  let weak = Rc::downgrade(&pool.inner);
  let mut buf = pool.alloc(SizeClass::K1);
  // SAFETY: only the first byte is written and then published.
  unsafe { buf.as_uninit_mut()[0].write(1) };
  // SAFETY: the write above initialized the first byte.
  unsafe { buf.set_len(1) };
  let frozen = buf.freeze();
  drop(pool);

  // The frozen buffer still holds the pool state, so the weak handle upgrades
  // even though every user handle is gone.
  let inner = weak
    .upgrade()
    .expect("the frozen buffer keeps the pool alive");
  assert_eq!(inner.handle_cnt.get(), 0);
  // SAFETY: the pool is single-core, so this is the only access to the cache.
  let cache_len = || unsafe { (&*inner.free_hdr_li.get()).len() };
  assert_eq!(cache_len(), 0);
  drop(frozen);
  // Without the guard the returning header would re-grow the cache; the pool
  // only releases it again when its own allocation drops.
  assert_eq!(cache_len(), 0, "a dead pool must not cache the header");
}
