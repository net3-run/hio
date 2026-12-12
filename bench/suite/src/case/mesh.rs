//! Cross-core mesh scene: one empty call dispatched to another shard.
//!
//! The scene builds one [`hio::Sharded`] cluster at registration time and then
//! measures the round trip that queues a job on another core, claims its wake
//! edge and delivers the result back to the caller. It is the only row that
//! exercises the mesh inbox and wake matrix rather than a single-core runtime.

use core::convert::Infallible;

use hio::mesh::Sharded;
use hio_trait::Placement;

use crate::{
  ProfileMeta, Registry,
  base::{SyncCase, Work},
  rt::hio_rt::HioRt,
};

/// Shards the comparison cluster starts.
const CORE_CNT: usize = 4;
/// Scene id of the remote wake row.
const SCENE: &str = "spawn/remote_wake";

/// One `Sharded<()>` cluster and the client runtime that awaits its replies.
struct RemoteWake {
  /// Mesh cluster whose shards run on their own pinned threads.
  sharded: Sharded<()>,
  /// Runtime the caller future runs on.
  rt: HioRt,
}

impl RemoteWake {
  /// Starts the mesh cluster, or reports why this host cannot.
  fn new() -> Result<Self, &'static str> {
    let sharded = Sharded::start(CORE_CNT, Placement::PerfCoreFirst, |_| {
      Ok::<(), Infallible>(())
    })
    .map_err(|_| "mesh shards could not start")?;
    Ok(Self {
      sharded,
      rt: HioRt::new(),
    })
  }

  /// Number of shards this cluster actually started.
  fn core_cnt(&self) -> usize {
    self.sharded.core_cnt()
  }
}

impl SyncCase for RemoteWake {
  const NAME: &'static str = "hio-mesh";
  fn run(&mut self, iter: u64) -> u64 {
    let sharded = &self.sharded;
    let core_cnt = sharded.core_cnt();
    self.rt.drive(async move {
      for i in 0..iter {
        // The target rotates, so every shard inbox and wake gate takes part.
        sharded
          .invoke_on((i % core_cnt as u64) as usize, async |_| ())
          .await
          .expect("mesh remote wake");
      }
      iter
    })
  }

  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
}

/// Registers the mesh scene, or records why this host skipped it.
pub fn reg(reg: &mut Registry) {
  match RemoteWake::new() {
    Ok(case) => {
      let core_cnt = case.core_cnt() as u64;
      reg.sync(SCENE, Work::Op, vec![("core", core_cnt)], move || case);
    }
    Err(reason) => reg.skip(
      SCENE,
      "hio-mesh",
      Work::Op,
      vec![("core", CORE_CNT as u64)],
      reason,
    ),
  }
}
