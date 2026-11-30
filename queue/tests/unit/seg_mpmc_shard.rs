//! Lane-table tests for [`MpmcShardSeg`](crate::MpmcShardSeg).
//!
//! The shared bodies live in the `shard_lane_tests` macro; MPMC resets its
//! thread-local hot-lane hint so the probe count is deterministic.

use crate::seg_shard::shard_lane_tests;

shard_lane_tests!(crate::MpmcShardSeg<u64>, {
  HOT.set(0);
  SKEW.set(0);
});
