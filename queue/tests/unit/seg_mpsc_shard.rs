//! Lane-table tests for [`MpscShardSeg`](crate::MpscShardSeg).
//!
//! The shared bodies live in the `shard_lane_tests` macro; the MPSC scan needs
//! no hot-lane reset because its cursor starts at lane zero.

use crate::seg_shard::shard_lane_tests;

shard_lane_tests!(crate::MpscShardSeg<u64>, {});
