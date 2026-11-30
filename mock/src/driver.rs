//! Completion-based event loop driver of the chaos backend.

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::Future,
  io,
  net::{SocketAddr, TcpStream, UdpSocket},
  path::PathBuf,
  pin::Pin,
  ptr,
  rc::Rc,
  slice,
  task::{Context, Poll, Waker},
  thread::{self, Thread},
  time::Duration,
};

use hio_slab::{CompleteAction, PagedSlab, RawGuard, SlotKey, SlotState};
use hio_trait::{
  Advise, BufResult, Cap, Clock, CoreId, DirEntry, Domain, DriverCfg, DriverPair, FileStat,
  FsDriver, IoBuf, IoBufMut, IoDriver, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, IoVecBuf,
  IoVecBufMut, NetDriver, NetStdDriver, OpenOpt, PathOwned, PathView, Platform, ReactorKind,
  SendFileDriver, SetLen, Shutdown, SignalDriver, SignalKind, SignalSet, SockCfg, SockType,
  SyncMode, TcpDriver, Topology, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta, UdsDriver,
};
use ihash::{HashMap, HashMapExt};

use crate::{
  chaos::{ChaosCfg, ChaosEngine, ChaosStat, enobufs},
  clock::{MockClock, NS_PER_MS},
  error::err,
  ext::{ExtChaosCfg, ExtChaosStat},
  fs::{MockFile, MockFs},
  mount::MountState,
  net::{self, MockBufPool, MockManagedBuf, MockNet, MockSock, MockUnboundSock},
  proc::ProcState,
  shm::ShmState,
  signal::{MockSignal, SignalState, closed_err, foreign_err},
  topo::MockTopo,
  tty::TtyState,
  wake::{MockWake, next_driver_id, register, take_wake_record, unregister},
  watch::WatchState,
};

/// An operation was abandoned before it completed.
const TXT_CANCELED: &str = "operation abandoned";
/// A buffered future was polled after it had already completed.
const TXT_POLLED_TWICE: &str = "buffered future polled after completion";
/// A completion carried a payload of the wrong shape.
const TXT_INVALID_DATA: &str = "completion payload does not match the operation";

/// Capabilities of the default mock backend.
///
/// The mock mirrors every feature so tests can exercise a capability without a
/// host kernel that implements it.
const MOCK_CAP: Cap = Cap::new(ReactorKind::Mock)
  .with_direct_io(true)
  .with_fixed_fd(true)
  .with_fixed_buf(true)
  .with_zc_send(true)
  .with_udp_gso(true)
  .with_udp_gro(true)
  .with_send_file(true)
  .with_uds_pass(true)
  .with_shm(true)
  .with_watch(true)
  .with_mount_watch(true)
  .with_proc_spawn(true)
  .with_tty(true)
  .with_signal(SignalSet::ALL);

/// Builds the payload-mismatch error.
#[inline]
fn invalid_data() -> IoError {
  err(io::ErrorKind::InvalidData, TXT_INVALID_DATA)
}

/// Builds the abandoned-operation error.
#[inline]
fn interrupted() -> IoError {
  err(io::ErrorKind::Interrupted, TXT_CANCELED)
}

/// Operation requested from the mock backend.
pub(crate) enum OpData {
  Open {
    path: PathBuf,
    opt: OpenOpt,
  },
  Read {
    file_id: u64,
    off: u64,
  },
  Write {
    file_id: u64,
    off: u64,
  },
  Sync {
    file_id: u64,
  },
  SetLen {
    file_id: u64,
    len: u64,
  },
  Alloc {
    file_id: u64,
    off: u64,
    len: u64,
  },
  Advise {
    file_id: u64,
    off: u64,
    len: u64,
    mode: Advise,
  },
  StatFile {
    file_id: u64,
  },
  Close {
    file_id: u64,
  },
  StatPath {
    path: PathBuf,
  },
  Mkdir {
    path: PathBuf,
  },
  MkdirAll {
    path: PathBuf,
  },
  Unlink {
    path: PathBuf,
  },
  Rmdir {
    path: PathBuf,
  },
  Rename {
    src: PathBuf,
    dst: PathBuf,
  },
  SyncDir {
    path: PathBuf,
  },
  ReadDir {
    path: PathBuf,
  },
  Accept {
    ep_id: u64,
  },
  ConnectTcp {
    ep_id: u64,
    addr: SocketAddr,
  },
  ConnectUds {
    ep_id: u64,
    path: PathBuf,
  },
  Recv {
    ep_id: u64,
  },
  RecvVec {
    ep_id: u64,
    slice_li: Vec<IoSliceMutRaw>,
  },
  Send {
    ep_id: u64,
  },
  SendVec {
    ep_id: u64,
    slice_li: Vec<IoSliceRaw>,
  },
  SendZc {
    ep_id: u64,
  },
  Shutdown {
    ep_id: u64,
    how: Shutdown,
  },
  UdpRecv {
    ep_id: u64,
  },
  UdpRecvBatch {
    ep_id: u64,
    slice_li: Vec<IoSliceMutRaw>,
  },
  UdpSend {
    ep_id: u64,
    addr: SocketAddr,
  },
  UdpSendBatch {
    ep_id: u64,
    slice_li: Vec<IoSliceRaw>,
    addr_li: Vec<SocketAddr>,
  },
  UdpSendGso {
    ep_id: u64,
    addr: SocketAddr,
    seg_size: u16,
  },
  SendFile {
    file_id: u64,
    ep_id: u64,
    off: u64,
  },
  FileReadVec {
    file_id: u64,
    off: u64,
    slice_li: Vec<IoSliceMutRaw>,
  },
  FileWriteVec {
    file_id: u64,
    off: u64,
    slice_li: Vec<IoSliceRaw>,
  },
  FileTryLock {
    file_id: u64,
    off: u64,
    len: u64,
    exclusive: bool,
  },
  FileUnlock {
    file_id: u64,
    off: u64,
    len: u64,
  },
  ReadLink {
    path: PathBuf,
  },
  Symlink {
    src: PathBuf,
    dst: PathBuf,
  },
  HardLink {
    src: PathBuf,
    dst: PathBuf,
  },
  SetTime {
    path: PathBuf,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  },
  ReadDirBulk {
    path: PathBuf,
  },
  VolumeInfo {
    path: PathBuf,
  },
  RecvPeek {
    ep_id: u64,
  },
  UdpRecvVec {
    ep_id: u64,
    slice_li: Vec<IoSliceMutRaw>,
  },
  UdpSendVec {
    ep_id: u64,
    addr: SocketAddr,
    slice_li: Vec<IoSliceRaw>,
  },
  UdsSendHandle {
    ep_id: u64,
    handle_li: Vec<u64>,
  },
  UdsRecvHandle {
    ep_id: u64,
  },
}

impl OpData {
  /// Stable operation tag stored in the slot.
  fn kind(&self) -> u8 {
    match self {
      Self::Open { .. } => 1,
      Self::Read { .. } => 2,
      Self::Write { .. } => 3,
      Self::Sync { .. } => 4,
      Self::SetLen { .. } => 5,
      Self::Alloc { .. } => 6,
      Self::Advise { .. } => 7,
      Self::StatFile { .. } => 8,
      Self::Close { .. } => 9,
      Self::StatPath { .. } => 10,
      Self::Mkdir { .. } => 11,
      Self::MkdirAll { .. } => 12,
      Self::Unlink { .. } => 13,
      Self::Rmdir { .. } => 14,
      Self::Rename { .. } => 15,
      Self::SyncDir { .. } => 16,
      Self::ReadDir { .. } => 17,
      Self::Accept { .. } => 18,
      Self::ConnectTcp { .. } => 19,
      Self::ConnectUds { .. } => 20,
      Self::Recv { .. } => 21,
      Self::RecvVec { .. } => 22,
      Self::Send { .. } => 23,
      Self::SendVec { .. } => 24,
      Self::SendZc { .. } => 25,
      Self::Shutdown { .. } => 26,
      Self::UdpRecv { .. } => 27,
      Self::UdpRecvBatch { .. } => 28,
      Self::UdpSend { .. } => 29,
      Self::UdpSendBatch { .. } => 30,
      Self::UdpSendGso { .. } => 31,
      Self::SendFile { .. } => 32,
      Self::FileReadVec { .. } => 33,
      Self::FileWriteVec { .. } => 34,
      Self::FileTryLock { .. } => 35,
      Self::FileUnlock { .. } => 36,
      Self::ReadLink { .. } => 37,
      Self::Symlink { .. } => 38,
      Self::HardLink { .. } => 39,
      Self::SetTime { .. } => 40,
      Self::ReadDirBulk { .. } => 41,
      Self::VolumeInfo { .. } => 42,
      Self::RecvPeek { .. } => 43,
      Self::UdpRecvVec { .. } => 44,
      Self::UdpSendVec { .. } => 45,
      Self::UdsSendHandle { .. } => 46,
      Self::UdsRecvHandle { .. } => 47,
    }
  }

  /// Whether a short-transfer fault may truncate this operation.
  fn is_transfer(&self) -> bool {
    matches!(
      self,
      Self::Read { .. }
        | Self::Write { .. }
        | Self::FileReadVec { .. }
        | Self::FileWriteVec { .. }
        | Self::Recv { .. }
        | Self::RecvVec { .. }
        | Self::Send { .. }
        | Self::SendVec { .. }
        | Self::SendZc { .. }
        | Self::SendFile { .. }
    )
  }

  /// Whether the op writes stream bytes and can hit the pipe high-water mark.
  fn is_stream_write(&self) -> bool {
    matches!(
      self,
      Self::Send { .. } | Self::SendZc { .. } | Self::SendVec { .. }
    )
  }
}

/// Payload produced by a completed operation.
pub(crate) enum OpDone {
  Unit,
  Bool(bool),
  Len(usize),
  File(u64),
  Stat(FileStat),
  Entry(Vec<DirEntry>),
  BulkEntry(Vec<hio_trait::BulkDirEntry>),
  VolInfo(hio_trait::VolumeInfo),
  Link(PathOwned),
  Accept(u64, SocketAddr),
  RecvFrom(UdpPktMeta),
  Batch(Vec<UdpPktMeta>),
  Pass(usize, Vec<u64>),
}

impl OpDone {
  /// Narrows the payload to a unit result.
  pub(crate) fn into_unit(self) -> IoResult<()> {
    match self {
      Self::Unit => Ok(()),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a boolean result.
  pub(crate) fn into_bool(self) -> IoResult<bool> {
    match self {
      Self::Bool(v) => Ok(v),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a file handle.
  fn into_file(self) -> IoResult<u64> {
    match self {
      Self::File(id) => Ok(id),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to file metadata.
  fn into_stat(self) -> IoResult<FileStat> {
    match self {
      Self::Stat(stat) => Ok(stat),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a directory listing.
  fn into_entry(self) -> IoResult<Vec<DirEntry>> {
    match self {
      Self::Entry(entry_li) => Ok(entry_li),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a bulk directory listing.
  pub(crate) fn into_bulk_entry(self) -> IoResult<Vec<hio_trait::BulkDirEntry>> {
    match self {
      Self::BulkEntry(entry_li) => Ok(entry_li),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to volume capability info.
  pub(crate) fn into_vol_info(self) -> IoResult<hio_trait::VolumeInfo> {
    match self {
      Self::VolInfo(info) => Ok(info),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a symbolic link target.
  pub(crate) fn into_link(self) -> IoResult<PathOwned> {
    match self {
      Self::Link(target) => Ok(target),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to an accepted endpoint and its peer address.
  fn into_accept(self) -> IoResult<(u64, SocketAddr)> {
    match self {
      Self::Accept(ep_id, addr) => Ok((ep_id, addr)),
      _ => Err(invalid_data()),
    }
  }

  /// Narrows the payload to a byte count.
  fn into_len(self) -> IoResult<u64> {
    match self {
      Self::Len(len) => Ok(u64::try_from(len).unwrap_or(u64::MAX)),
      _ => Err(invalid_data()),
    }
  }
}

/// One submitted operation waiting for its completion.
struct PendingOp {
  key: SlotKey,
  data: OpData,
  ptr: *mut u8,
  len: usize,
  due_ns: u64,
  canceled: bool,
}

/// Zero-copy notification waiting for its second completion.
struct PendingNotif {
  key: SlotKey,
  ptr: *const u8,
  len: usize,
  due_ns: u64,
}

/// Late completion injected for a generation that may have been recycled.
struct PendingStale {
  key: SlotKey,
  due_ns: u64,
}

/// Payload stored beside a slot until its future harvests it.
type SideResult = IoResult<OpDone>;

/// State shared by the driver and every future it created.
pub(crate) struct MockInner {
  driver_id: u64,
  owner_thread: Thread,
  cfg: DriverCfg,
  slab: PagedSlab,
  pub(crate) chaos: ChaosEngine,
  pub(crate) ext_cfg: ExtChaosCfg,
  pub(crate) ext_stat: ExtChaosStat,
  clock: MockClock,
  pub(crate) fs: MockFs,
  pub(crate) net: MockNet,
  /// Endpoints released by unbound handles dropped on any thread.
  unadopted: net::ReleaseQueue,
  staged_sq: VecDeque<PendingOp>,
  in_flight_li: Vec<PendingOp>,
  /// Maps the key of every entry of `in_flight_li` to its list index, so the
  /// completion loop resolves a candidate without a linear scan.
  op_pos_map: HashMap<SlotKey, usize>,
  notif_li: Vec<PendingNotif>,
  stale_li: Vec<PendingStale>,
  side_res_map: HashMap<SlotKey, SideResult>,
  pub(crate) signal: SignalState,
  pub(crate) watch: WatchState,
  pub(crate) mount: MountState,
  pub(crate) shm: ShmState,
  pub(crate) proc: ProcState,
  pub(crate) tty: TtyState,
}

impl MockInner {
  /// Releases one endpoint and keeps the extended telemetry exact.
  pub(crate) fn close_ep(&mut self, ep_id: u64) {
    let (_, reclaimed) = self.net.close_ep_reclaim(ep_id);
    if reclaimed > 0 {
      self.ext_stat.active_pass_handle_cnt = self
        .ext_stat
        .active_pass_handle_cnt
        .saturating_sub(reclaimed);
    }
  }

  /// Queues one operation, either directly in flight or in the staged queue.
  pub(crate) fn submit(&mut self, data: OpData, ptr: *mut u8, len: usize) -> SlotKey {
    let kind = data.kind();
    let key = self.slab.alloc(kind, 0);
    let due_ns = self.clock.now_ns();
    self.chaos.stat.submit_cnt += 1;
    let op = PendingOp {
      key,
      data,
      ptr,
      len,
      due_ns,
      canceled: false,
    };
    if self.cfg.submit_all {
      self.stage_in_flight(op);
    } else {
      self.staged_sq.push_back(op);
    }
    key
  }

  /// Appends one operation to the in-flight list and its position index.
  fn stage_in_flight(&mut self, op: PendingOp) {
    self.op_pos_map.insert(op.key, self.in_flight_li.len());
    self.in_flight_li.push(op);
  }

  /// Moves queued operations into the in-flight list.
  fn flush(&mut self) -> usize {
    let cap = if self.cfg.submit_all {
      self.staged_sq.len()
    } else {
      self.cfg.sq_cap as usize
    };
    let n = cap.min(self.staged_sq.len());
    for _ in 0..n {
      if let Some(op) = self.staged_sq.pop_front() {
        self.stage_in_flight(op);
      }
    }
    n
  }

  /// Flushes and runs one loop step.
  fn tick(&mut self) -> (usize, Vec<Waker>) {
    self.flush();
    self.step()
  }

  /// Delivers every completion that is due now.
  fn step(&mut self) -> (usize, Vec<Waker>) {
    let mut waker_li = Vec::new();
    self.clock.step_tick(NS_PER_MS);
    let now = self.clock.now_ns();
    self.fs.set_now_ns(now);
    self.drain_unadopted();
    self.deliver_stale(now);
    let notif_cnt = self.deliver_notif(now, &mut waker_li);
    let done_cnt = self.run_in_flight(now, &mut waker_li) + notif_cnt;
    let every = self.chaos.cfg.reclaim_every_tick;
    if every != 0 && self.clock.tick_cnt().is_multiple_of(u64::from(every)) {
      self.reclaim_now();
    }
    (done_cnt, waker_li)
  }

  /// Releases endpoints whose accepted handle was dropped before adoption.
  fn drain_unadopted(&mut self) {
    let ep_li = net::drain_released(&self.unadopted);
    for ep_id in ep_li {
      let (closed, reclaimed) = self.net.close_ep_reclaim(ep_id);
      if reclaimed > 0 {
        self.ext_stat.active_pass_handle_cnt = self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_sub(reclaimed);
      }
      if closed {
        self.chaos.stat.orphan_drop_cnt += 1;
      }
    }
  }

  /// Runs the idle reclamation once.
  fn reclaim_now(&mut self) -> usize {
    let now = self.clock.now_ns();
    let n = self.slab.reclaim_idle(now);
    self.chaos.stat.reclaim_page_cnt += n as u64;
    n
  }

  /// Delivers late completions and discards those whose slot was recycled.
  fn deliver_stale(&mut self, now: u64) {
    let mut idx = 0;
    while idx < self.stale_li.len() {
      if self.stale_li[idx].due_ns > now {
        idx += 1;
        continue;
      }
      let stale = self.stale_li.swap_remove(idx);
      let matched = self.slab.get_checked_mut(stale.key).is_some();
      // Generation guards make a stale key hitting a live slot unreachable,
      // so the release path only keeps counting instead of panicking on it.
      debug_assert!(!matched, "stale CQE matched live slot");
      self.chaos.stat.stale_cqe_ignored_cnt += 1;
    }
  }

  /// Delivers zero-copy notification completions that are due now.
  fn deliver_notif(&mut self, now: u64, waker_li: &mut Vec<Waker>) -> usize {
    let mut done_cnt = 0;
    let mut idx = 0;
    while idx < self.notif_li.len() {
      if self.notif_li[idx].due_ns > now {
        idx += 1;
        continue;
      }
      let notif = self.notif_li.swap_remove(idx);
      if notif.len > 0 && self.slab.get_checked(notif.key).is_some() {
        // SAFETY: the notification is delivered while the owner token of the
        // sent buffer is still alive, either in the polling future or in the
        // orphan context released by `complete_notif` below, so the byte is
        // readable and the address keeps its provenance.
        let _ = unsafe { notif.ptr.read() };
      }
      let action = self
        .slab
        .get_checked_mut(notif.key)
        .map(|slot| slot.complete_notif());
      self.chaos.stat.zc_notif_cnt += 1;
      done_cnt += 1;
      match action {
        Some(CompleteAction::Wake(waker)) => waker_li.push(waker),
        Some(CompleteAction::ReleaseSlot) => {
          self.side_res_map.remove(&notif.key);
          if self.slab.free(notif.key) {
            self.maybe_stale(notif.key);
          }
          self.chaos.stat.orphan_drop_cnt += 1;
        }
        _ => {}
      }
    }
    done_cnt
  }

  /// Completes every in-flight operation that is due and ready now.
  ///
  /// Every due operation is collected once per step as a candidate, and
  /// `op_pos_map` resolves each candidate back to its index without the linear
  /// position scan the previous per-completion search cost. A completion can
  /// consume another candidate's readiness or unblock a waiting one, so an
  /// unready candidate rotates to the back for a re-check and the re-check
  /// budget refreshes after every completion; the drain ends when a full pass
  /// completes nothing, exactly when the previous full scan would have.
  fn run_in_flight(&mut self, now: u64, waker_li: &mut Vec<Waker>) -> usize {
    let mut done_cnt = 0;
    let mut ready: VecDeque<SlotKey> = self
      .in_flight_li
      .iter()
      .filter(|op| op.due_ns <= now)
      .map(|op| op.key)
      .collect();
    // Candidates the pass may still re-check before it proves nothing is due.
    let mut budget = ready.len();
    while budget > 0 {
      let Some(key) = ready.pop_front() else {
        break;
      };
      budget -= 1;
      let Some(idx) = self.op_pos_map.get(&key).copied() else {
        // The operation completed earlier in this step; drop the stale entry.
        continue;
      };
      let op = &self.in_flight_li[idx];
      if !self.is_op_ready(op) {
        // Readiness may return after a later completion, so rotate the
        // candidate back for a re-check.
        ready.push_back(key);
        continue;
      }
      let mut pick = idx;
      let reorder_pct = self.chaos.cfg.reorder_pct;
      if self.chaos.roll_pct(reorder_pct) {
        let cand = self.chaos.pick_idx(self.in_flight_li.len());
        let op = &self.in_flight_li[cand];
        if op.due_ns <= now && self.is_op_ready(op) {
          pick = cand;
          self.chaos.stat.reorder_cnt += 1;
        }
      }
      let op = self.in_flight_li.swap_remove(pick);
      self.op_pos_map.remove(&op.key);
      if let Some(moved) = self.in_flight_li.get(pick) {
        self.op_pos_map.insert(moved.key, pick);
      }
      self.complete_op(op, waker_li);
      done_cnt += 1;
      // A completion can unblock any candidate, so the re-check budget resets.
      budget = ready.len();
    }
    done_cnt
  }

  /// Whether an operation can make progress, or must keep waiting.
  fn is_op_ready(&self, op: &PendingOp) -> bool {
    if op.canceled {
      return true;
    }
    match &op.data {
      OpData::Accept { ep_id } => self.net.accept_ready(*ep_id),
      OpData::Recv { ep_id } | OpData::RecvVec { ep_id, .. } | OpData::RecvPeek { ep_id } => {
        self.net.read_ready(*ep_id)
      }
      OpData::UdsRecvHandle { ep_id } => self.net.pass_ready(*ep_id),
      OpData::UdpRecv { ep_id }
      | OpData::UdpRecvBatch { ep_id, .. }
      | OpData::UdpRecvVec { ep_id, .. } => self.net.udp_recv_ready(*ep_id),
      _ => true,
    }
  }

  /// Executes one operation and applies its completion to the slot.
  fn complete_op(&mut self, op: PendingOp, waker_li: &mut Vec<Waker>) {
    // A zero-copy send holds its buffer until the kernel posts `NOTIF`, whether
    // or not the userspace future was dropped in the meantime.
    let zero_copy = matches!(op.data, OpData::SendZc { .. });
    let delay = if zero_copy {
      self.chaos.notif_delay()
    } else {
      0
    };
    let now = self.clock.now_ns();
    let want = if op.canceled || !op.data.is_transfer() {
      op.len
    } else {
      self.transfer_len(&op)
    };
    let outcome = if op.canceled {
      Err(interrupted())
    } else {
      self.exec_op(&op, want)
    };
    // A full stream pipe parks the write the way a real backend parks on
    // socket buffer pressure: the op is retried one virtual tick later and the
    // `WouldBlock` never reaches the caller.
    if !op.canceled
      && op.data.is_stream_write()
      && matches!(&outcome, Err(e) if e.kind() == io::ErrorKind::WouldBlock)
    {
      let mut retry = op;
      retry.due_ns = now.saturating_add(NS_PER_MS);
      let idx = self.in_flight_li.len();
      self.op_pos_map.insert(retry.key, idx);
      self.in_flight_li.push(retry);
      return;
    }
    self.chaos.stat.complete_cnt += 1;
    let res = match &outcome {
      // The descriptor result field is 32 bit, so a transfer longer than
      // `i32::MAX` saturates instead of silently wrapping to a negative count.
      Ok(OpDone::Len(len)) => i32::try_from(*len).unwrap_or(i32::MAX),
      Ok(_) => 0,
      Err(_) => -1,
    };
    // One lookup decides everything: the completion and the side result only
    // land while the slot is still live.
    let Some(slot) = self.slab.get_checked_mut(op.key) else {
      return;
    };
    self.side_res_map.insert(op.key, outcome);
    let armed = zero_copy
      && matches!(
        slot.state(),
        SlotState::Submitted | SlotState::Waiting | SlotState::Orphan
      );
    let action = slot.complete(res, 0, zero_copy);
    if armed {
      // The first completion of a zero-copy send never wakes the future; the
      // notification is delivered at least one tick later so the buffer stays
      // borrowed across a loop turn.
      self.chaos.stat.zc_more_cnt += 1;
      let notif_delay = delay.max(1);
      let due_ns = now.saturating_add(u64::from(notif_delay).saturating_mul(NS_PER_MS));
      self.notif_li.push(PendingNotif {
        key: op.key,
        ptr: op.ptr.cast_const(),
        len: want,
        due_ns,
      });
    }
    match action {
      CompleteAction::Wake(waker) => waker_li.push(waker),
      CompleteAction::ReleaseSlot => {
        self.side_res_map.remove(&op.key);
        if self.slab.free(op.key) {
          self.maybe_stale(op.key);
        }
        self.chaos.stat.orphan_drop_cnt += 1;
      }
      CompleteAction::None => {}
    }
  }

  /// Applies the short-transfer fault to a read or write request.
  fn transfer_len(&mut self, op: &PendingOp) -> usize {
    if op.len == 0 {
      return op.len;
    }
    let pct = self.chaos.cfg.short_io_pct;
    if !self.chaos.roll_pct(pct) {
      return op.len;
    }
    let max_len = self.chaos.cfg.short_max_len.max(1);
    let short = self.chaos.short_len(max_len).min(op.len);
    if short < op.len {
      self.chaos.stat.short_io_cnt += 1;
    }
    short
  }

  /// Runs the requested file-system or network operation.
  fn exec_op(&mut self, op: &PendingOp, want: usize) -> IoResult<OpDone> {
    match &op.data {
      OpData::Open { path, opt } => self.fs.file_open(path, *opt).map(OpDone::File),
      OpData::Read { file_id, off } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        if !data.is_empty() {
          // SAFETY: `op.ptr` came from `IoBufMut::into_raw_mut` on a buffer whose
          // owner is alive in the future or in the slot context until this
          // completion, and `data.len() <= want <= capacity`.
          unsafe { op.ptr.copy_from_nonoverlapping(data.as_ptr(), data.len()) };
        }
        Ok(OpDone::Len(data.len()))
      }
      OpData::Write { file_id, off } => {
        // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer whose owner
        // stays alive until this completion, and `want <= len`.
        let data = unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) };
        self.fs.file_write_at(*file_id, *off, data).map(OpDone::Len)
      }
      OpData::Sync { file_id } => self.fs.file_sync(*file_id).map(|()| OpDone::Unit),
      OpData::SetLen { file_id, len } => {
        self.fs.file_set_len(*file_id, *len).map(|()| OpDone::Unit)
      }
      OpData::Alloc { file_id, off, len } => self
        .fs
        .file_alloc(*file_id, *off, *len)
        .map(|()| OpDone::Unit),
      OpData::Advise {
        file_id,
        off,
        len,
        mode,
      } => self
        .fs
        .file_advise(*file_id, *off, *len, *mode)
        .map(|()| OpDone::Unit),
      OpData::StatFile { file_id } => self.fs.file_stat(*file_id).map(OpDone::Stat),
      OpData::Close { file_id } => self.fs.file_close(*file_id).map(|()| OpDone::Unit),
      OpData::StatPath { path } => self.fs.fs_stat(path).map(OpDone::Stat),
      OpData::Mkdir { path } => self.fs.fs_mkdir(path).map(|()| OpDone::Unit),
      OpData::MkdirAll { path } => self.fs.fs_mkdir_all(path).map(|()| OpDone::Unit),
      OpData::Unlink { path } => self.fs.fs_unlink(path).map(|()| OpDone::Unit),
      OpData::Rmdir { path } => self.fs.fs_rmdir(path).map(|()| OpDone::Unit),
      OpData::Rename { src, dst } => self.fs.fs_rename(src, dst).map(|()| OpDone::Unit),
      OpData::SyncDir { path } => self.fs.fs_sync_dir(path).map(|()| OpDone::Unit),
      OpData::ReadDir { path } => self.fs.fs_read_dir(path).map(OpDone::Entry),
      OpData::Accept { ep_id } => {
        let (ep_id, addr) = self.net.accept(*ep_id)?;
        Ok(OpDone::Accept(ep_id, addr))
      }
      OpData::ConnectTcp { ep_id, addr } => {
        self.net.connect_tcp(*ep_id, *addr).map(|()| OpDone::Unit)
      }
      OpData::ConnectUds { ep_id, path } => {
        self.net.connect_uds(*ep_id, path).map(|()| OpDone::Unit)
      }
      OpData::Recv { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          // A zero-length receive never dereferences the raw pointer.
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses the whole capacity of a writable buffer
          // kept alive until this completion, and `want` never exceeds it.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        self.net.read_stream(*ep_id, dst).map(OpDone::Len)
      }
      OpData::RecvVec { ep_id, slice_li } => {
        let mut view_li: Vec<&mut [u8]> = slice_li
          .iter()
          .map(|entry| {
            if entry.len == 0 {
              return &mut [] as &mut [u8];
            }
            // SAFETY: every entry addresses one writable vector element that
            // stays alive until this completion, and the entries never overlap.
            unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) }
          })
          .collect();
        self
          .net
          .read_stream_vec(*ep_id, &mut view_li, want)
          .map(OpDone::Len)
      }
      OpData::Send { ep_id } | OpData::SendZc { ep_id } => {
        let data: &[u8] = if want == 0 {
          // A zero-length send never dereferences the raw pointer.
          &[]
        } else {
          // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
          // until this completion, and `want` never exceeds its length.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        self.net.write_stream(*ep_id, data).map(OpDone::Len)
      }
      OpData::SendVec { ep_id, slice_li } => {
        let src_li: Vec<&[u8]> = slice_li
          .iter()
          .map(|entry| {
            if entry.len == 0 {
              return &[] as &[u8];
            }
            // SAFETY: every entry addresses one readable vector element that
            // stays alive until this completion, and the entries never overlap.
            unsafe { slice::from_raw_parts(entry.ptr, entry.len) }
          })
          .collect();
        self
          .net
          .write_stream_vec(*ep_id, &src_li, want)
          .map(OpDone::Len)
      }
      OpData::Shutdown { ep_id, how } => {
        let reclaimed = self.net.shutdown(*ep_id, *how)?;
        if reclaimed > 0 {
          self.ext_stat.active_pass_handle_cnt = self
            .ext_stat
            .active_pass_handle_cnt
            .saturating_sub(reclaimed);
        }
        Ok(OpDone::Unit)
      }
      OpData::UdpRecv { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          // A zero-length receive never dereferences the raw pointer.
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses the whole capacity of a writable buffer
          // kept alive until this completion, and `want` never exceeds it.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        let meta = self.net.udp_recv(*ep_id, dst)?;
        Ok(OpDone::RecvFrom(meta))
      }
      OpData::UdpRecvBatch { ep_id, slice_li } => {
        let mut view_li: Vec<&mut [u8]> = slice_li
          .iter()
          .map(|entry| {
            if entry.len == 0 {
              return &mut [] as &mut [u8];
            }
            // SAFETY: every entry addresses one writable datagram slot that
            // stays alive until this completion, and the slots never overlap.
            unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) }
          })
          .collect();
        let meta_li = self.net.udp_recv_batch(*ep_id, &mut view_li)?;
        Ok(OpDone::Batch(meta_li))
      }
      OpData::UdpSend { ep_id, addr } => {
        let data: &[u8] = if want == 0 {
          // A zero-length send never dereferences the raw pointer.
          &[]
        } else {
          // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
          // until this completion, and `want` never exceeds its length.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        self.net.udp_send(*ep_id, data, *addr, 0).map(OpDone::Len)
      }
      OpData::UdpSendBatch {
        ep_id,
        slice_li,
        addr_li,
      } => {
        let src_li: Vec<&[u8]> = slice_li
          .iter()
          .map(|entry| {
            if entry.len == 0 {
              return &[] as &[u8];
            }
            // SAFETY: every entry addresses one readable datagram payload that
            // stays alive until this completion, and the payloads never overlap.
            unsafe { slice::from_raw_parts(entry.ptr, entry.len) }
          })
          .collect();
        self
          .net
          .udp_send_batch(*ep_id, &src_li, addr_li)
          .map(OpDone::Len)
      }
      OpData::UdpSendGso {
        ep_id,
        addr,
        seg_size,
      } => {
        // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
        // until this completion, and `want` never exceeds its length.
        let data = unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) };
        self
          .net
          .udp_send_gso(*ep_id, data, *addr, *seg_size)
          .map(OpDone::Len)
      }
      OpData::SendFile {
        file_id,
        ep_id,
        off,
      } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        if !data.is_empty() {
          self.net.write_stream(*ep_id, &data)?;
        }
        Ok(OpDone::Len(data.len()))
      }
      OpData::FileReadVec {
        file_id,
        off,
        slice_li,
      } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        let mut copied = 0usize;
        for entry in slice_li {
          if copied >= data.len() {
            break;
          }
          if entry.len == 0 {
            continue;
          }
          let take = entry.len.min(data.len() - copied);
          // SAFETY: `entry` owns a writable scatter slice kept alive until completion,
          // slices do not overlap, and `take <= entry.len`.
          let dst = unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) };
          dst[..take].copy_from_slice(&data[copied..copied + take]);
          copied += take;
        }
        Ok(OpDone::Len(copied))
      }
      OpData::FileWriteVec {
        file_id,
        off,
        slice_li,
      } => {
        let mut merged = Vec::with_capacity(want);
        for entry in slice_li {
          if merged.len() >= want {
            break;
          }
          if entry.len == 0 {
            continue;
          }
          let take = entry.len.min(want - merged.len());
          // SAFETY: `entry` owns a readable gather slice kept alive until completion.
          let src = unsafe { slice::from_raw_parts(entry.ptr, entry.len) };
          merged.extend_from_slice(&src[..take]);
        }
        self
          .fs
          .file_write_at(*file_id, *off, &merged)
          .map(OpDone::Len)
      }
      OpData::FileTryLock {
        file_id,
        off,
        len,
        exclusive,
      } => {
        let lock_pct = self.ext_cfg.lock_conflict_pct;
        let force_conflict = self.chaos.roll_pct(lock_pct);
        let locked =
          self
            .fs
            .file_try_lock_range(*file_id, *off, *len, *exclusive, force_conflict)?;
        if !locked {
          self.ext_stat.lock_conflict_cnt += 1;
        }
        Ok(OpDone::Bool(locked))
      }
      OpData::FileUnlock { file_id, off, len } => self
        .fs
        .file_unlock_range(*file_id, *off, *len)
        .map(|()| OpDone::Unit),
      OpData::ReadLink { path } => self.fs.fs_read_link(path).map(OpDone::Link),
      OpData::Symlink { src, dst } => self.fs.fs_symlink(src, dst).map(|()| OpDone::Unit),
      OpData::HardLink { src, dst } => self.fs.fs_hard_link(src, dst).map(|()| OpDone::Unit),
      OpData::SetTime {
        path,
        atime_ns,
        mtime_ns,
      } => self
        .fs
        .fs_set_time(path, *atime_ns, *mtime_ns)
        .map(|()| OpDone::Unit),
      OpData::ReadDirBulk { path } => self.fs.fs_read_dir_bulk(path).map(OpDone::BulkEntry),
      OpData::VolumeInfo { path } => {
        let _ = self.fs.fs_stat(path)?;
        Ok(OpDone::VolInfo(self.fs.volume_info()))
      }
      OpData::RecvPeek { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses writable buffer capacity kept alive until completion.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        self.net.peek_stream(*ep_id, dst).map(OpDone::Len)
      }
      OpData::UdpRecvVec { ep_id, slice_li } => {
        let mut view_li: Vec<&mut [u8]> = slice_li
          .iter()
          .map(|entry| {
            if entry.len == 0 {
              return &mut [] as &mut [u8];
            }
            // SAFETY: every scatter slice stays alive and non-overlapping until completion.
            unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) }
          })
          .collect();
        let meta = self.net.udp_recv_vec(*ep_id, &mut view_li)?;
        Ok(OpDone::RecvFrom(meta))
      }
      OpData::UdpSendVec {
        ep_id,
        addr,
        slice_li,
      } => {
        let mut merged = Vec::new();
        for entry in slice_li {
          if entry.len == 0 {
            continue;
          }
          // SAFETY: every gather slice stays alive until completion.
          let src = unsafe { slice::from_raw_parts(entry.ptr, entry.len) };
          merged.extend_from_slice(src);
        }
        self
          .net
          .udp_send(*ep_id, &merged, *addr, 0)
          .map(OpDone::Len)
      }
      OpData::UdsSendHandle { ep_id, handle_li } => {
        if self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_add(handle_li.len())
          > self.ext_cfg.handle_quota_cap
        {
          return Err(err(
            io::ErrorKind::OutOfMemory,
            "mock pass handle quota exhausted",
          ));
        }
        let data: &[u8] = if want == 0 {
          &[]
        } else {
          // SAFETY: `op.ptr` addresses `want` readable bytes kept alive until completion.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        let n = self.net.pass_send(*ep_id, data, handle_li)?;
        self.ext_stat.active_pass_handle_cnt += handle_li.len();
        Ok(OpDone::Len(n))
      }
      OpData::UdsRecvHandle { ep_id } => {
        let Some(pkt) = self.net.pass_pop(*ep_id)? else {
          return Ok(OpDone::Pass(0, Vec::new()));
        };
        self.ext_stat.active_pass_handle_cnt = self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_sub(pkt.handle_li.len());
        let trunc_pct = self.ext_cfg.cmsg_trunc_pct;
        if !pkt.handle_li.is_empty() && self.chaos.roll_pct(trunc_pct) {
          self.ext_stat.cmsg_trunc_cnt += 1;
          return Err(err(
            io::ErrorKind::InvalidData,
            "simulated MSG_CTRUNC control message truncation",
          ));
        }
        let n = want.min(pkt.payload.len());
        if n > 0 {
          // SAFETY: `op.ptr` addresses writable capacity `>= n`.
          unsafe { op.ptr.copy_from_nonoverlapping(pkt.payload.as_ptr(), n) };
        }
        Ok(OpDone::Pass(n, pkt.handle_li))
      }
    }
  }

  /// Polls one slot, registering `waker` while the operation is in flight.
  fn poll_out(&mut self, key: SlotKey, waker: &Waker) -> Poll<SideResult> {
    let mut complete = false;
    let mut missing = false;
    match self.slab.get_checked_mut(key) {
      Some(slot) => match slot.state() {
        SlotState::Submitted | SlotState::Waiting | SlotState::PendingNotif => {
          slot.register_waker(waker);
        }
        SlotState::Completed => {
          let _ = slot.take_result();
          complete = true;
        }
        SlotState::Orphan | SlotState::OrphanNotif => {}
        SlotState::Free => missing = true,
      },
      None => missing = true,
    }
    if complete {
      if self.slab.free(key) {
        self.maybe_stale(key);
      }
      return Poll::Ready(self.take_side(key));
    }
    if missing {
      return Poll::Ready(self.take_side(key));
    }
    Poll::Pending
  }

  /// Removes the payload stored for `key`.
  fn take_side(&mut self, key: SlotKey) -> SideResult {
    self
      .side_res_map
      .remove(&key)
      .unwrap_or_else(|| Err(interrupted()))
  }

  /// Abandons the future of `key`, handing `buf` to the slot when still live.
  ///
  /// A payload the slot cannot take is handed back so its destructor runs after
  /// the driver borrow ends, because dropping a buffer may release arbitrary
  /// user state.
  fn abandon<B: 'static>(&mut self, key: SlotKey, buf: B) -> Option<B> {
    self.chaos.stat.cancel_cnt += 1;
    if let Some(pos) = self.staged_sq.iter().position(|op| op.key == key) {
      self.staged_sq.remove(pos);
      if self.slab.free(key) {
        self.maybe_stale(key);
      }
      return Some(buf);
    }

    // A blocked operation must not sit in flight forever once its future is
    // gone; the next step completes it with `Interrupted` and releases the slot.
    for op in &mut self.in_flight_li {
      if op.key == key {
        op.canceled = true;
      }
    }
    let state = self.slab.get_checked_mut(key).map(|slot| slot.state());
    match state {
      // These states store the payload for the completion to release.
      Some(SlotState::Submitted | SlotState::Waiting | SlotState::PendingNotif) => {
        if let Some(slot) = self.slab.get_checked_mut(key) {
          slot.abandon(buf);
        }
        None
      }
      // The operation already finished, so its slot and side result can return
      // to the free list while the payload is handed back to drop outside the
      // borrow.
      Some(SlotState::Completed | SlotState::Free) => {
        self.side_res_map.remove(&key);
        if self.slab.free(key) {
          self.maybe_stale(key);
        }
        Some(buf)
      }
      // A slot owned by another orphan keeps its own payload; the local token
      // is handed back and the slot is left untouched.
      Some(SlotState::Orphan | SlotState::OrphanNotif) => Some(buf),
      // A vanished slot owns no completion, so any side result it left is
      // released here.
      None => {
        self.side_res_map.remove(&key);
        Some(buf)
      }
    }
  }

  /// Schedules a late completion for a recycled generation.
  fn maybe_stale(&mut self, key: SlotKey) {
    let pct = self.chaos.cfg.stale_cqe_pct;
    if !self.chaos.roll_pct(pct) {
      return;
    }
    let due_ns = self.clock.now_ns().saturating_add(self.chaos.stale_delay());
    self.stale_li.push(PendingStale { key, due_ns });
    self.chaos.stat.stale_cqe_injected_cnt += 1;
  }
}

/// Shared polling and drop state of one operation future.
struct FutCore<'a> {
  driver: &'a MockDriver,
  key: SlotKey,
  done: bool,
}

impl<'a> FutCore<'a> {
  fn new(driver: &'a MockDriver, key: SlotKey) -> Self {
    Self {
      driver,
      key,
      done: false,
    }
  }

  fn poll_done(&mut self, cx: &mut Context<'_>) -> Poll<SideResult> {
    let poll = self
      .driver
      .inner
      .borrow_mut()
      .poll_out(self.key, cx.waker());
    if poll.is_ready() {
      self.done = true;
    }
    poll
  }
}

/// Owner token of a read buffer the device may still touch.
///
/// The shared guard restores the buffer and releases it exactly once when the
/// orphan entry is dropped after the completion.
type BufOrphan<B> = RawGuard<<B as IoBuf>::Raw, fn(<B as IoBuf>::Raw)>;

/// Arms the shared guard around one un-restored read token.
#[inline]
fn buf_orphan<B: IoBuf>(raw: B::Raw) -> BufOrphan<B> {
  /// Rebuilds and releases the buffer from its token.
  fn restore<B: IoBuf>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a writable buffer the device may still touch.
type BufMutOrphan<B> = RawGuard<<B as IoBuf>::Raw, fn(<B as IoBuf>::Raw)>;

/// Arms the shared guard around one un-restored writable token.
#[inline]
fn buf_mut_orphan<B: IoBufMut>(raw: B::Raw) -> BufMutOrphan<B> {
  /// Rebuilds and releases the buffer from its token.
  fn restore<B: IoBufMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a scatter/gather read the device may still touch.
type VecOrphan<B> = RawGuard<<B as IoVecBuf>::Raw, fn(<B as IoVecBuf>::Raw)>;

/// Arms the shared guard around one un-restored scatter/gather read token.
#[inline]
fn vec_orphan<B: IoVecBuf>(raw: B::Raw) -> VecOrphan<B> {
  /// Rebuilds and releases the container from its token.
  fn restore<B: IoVecBuf>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_vec` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a scatter/gather write the device may still touch.
type VecMutOrphan<B> = RawGuard<<B as IoVecBufMut>::Raw, fn(<B as IoVecBufMut>::Raw)>;

/// Arms the shared guard around one un-restored scatter/gather write token.
#[inline]
fn vec_mut_orphan<B: IoVecBufMut>(raw: B::Raw) -> VecMutOrphan<B> {
  /// Rebuilds and releases the container from its token.
  fn restore<B: IoVecBufMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut_vec` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a datagram batch the device may still touch.
type BatchOrphan<B> = RawGuard<<B as UdpBatch>::Raw, fn(<B as UdpBatch>::Raw)>;

/// Arms the shared guard around one un-restored datagram batch token.
#[inline]
fn batch_orphan<B: UdpBatch>(raw: B::Raw) -> BatchOrphan<B> {
  /// Rebuilds and releases the batch from its token.
  fn restore<B: UdpBatch>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_batch` call.
    drop(unsafe { B::from_raw_batch(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a writable datagram batch the device may still touch.
type BatchMutOrphan<B> = RawGuard<<B as UdpBatchMut>::Raw, fn(<B as UdpBatchMut>::Raw)>;

/// Arms the shared guard around one un-restored writable batch token.
#[inline]
fn batch_mut_orphan<B: UdpBatchMut>(raw: B::Raw) -> BatchMutOrphan<B> {
  /// Rebuilds and releases the batch from its token.
  fn restore<B: UdpBatchMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut_batch` call.
    drop(unsafe { B::from_raw_mut_batch(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Future of an operation that owns no split buffer.
pub(crate) struct OpFuture<'a, B: 'static> {
  core: FutCore<'a>,
  buf: Option<B>,
}

impl<'a, B: 'static> OpFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, buf: B) -> Self {
    Self {
      core: FutCore::new(driver, key),
      buf: Some(buf),
    }
  }
}

impl<B: 'static> Unpin for OpFuture<'_, B> {}

impl<B: 'static> Future for OpFuture<'_, B> {
  type Output = SideResult;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    self.get_mut().core.poll_done(cx)
  }
}

impl<B: 'static> Drop for OpFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(buf) = self.buf.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf);
      drop(stale);
    }
  }
}

/// Future of a read that hands its buffer back when the transfer ends.
pub(crate) struct ReadFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> ReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for ReadFuture<'_, B> {}

impl<B: IoBufMut> Future for ReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion initialized `len` bytes inside the capacity and
        // `len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, len) };
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for ReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a write that hands its buffer back when the transfer ends.
pub(crate) struct WriteFuture<'a, B: IoBuf> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBuf> WriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBuf> Unpin for WriteFuture<'_, B> {}

impl<B: IoBuf> Future for WriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBuf::into_raw` call and is restored exactly
    // once here.
    let buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => Poll::Ready((Ok(len), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBuf> Drop for WriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a datagram receive that also reports the packet metadata.
struct RecvFromFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> RecvFromFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for RecvFromFuture<'_, B> {}

impl<B: IoBufMut> Future for RecvFromFuture<'_, B> {
  type Output = BufResult<UdpPktMeta, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::RecvFrom(meta)) => {
        // SAFETY: the completion initialized `meta.len` bytes inside the capacity
        // and `meta.len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, meta.len) };
        Poll::Ready((Ok(meta), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for RecvFromFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather read.
pub(crate) struct VecReadFuture<'a, B: IoVecBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBufMut> VecReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBufMut> Unpin for VecReadFuture<'_, B> {}

impl<B: IoVecBufMut> Future for VecReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBufMut::into_raw_mut_vec` call and is
    // restored exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion filled `len` bytes across the elements and
        // `len` never exceeds their summed capacity.
        unsafe { buf.set_vec_len(len) };
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBufMut> Drop for VecReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather write.
pub(crate) struct VecWriteFuture<'a, B: IoVecBuf> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBuf> VecWriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBuf> Unpin for VecWriteFuture<'_, B> {}

impl<B: IoVecBuf> Future for VecWriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBuf::into_raw_vec` call and is restored
    // exactly once here.
    let buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => Poll::Ready((Ok(len), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBuf> Drop for VecWriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a batched datagram receive.
struct BatchReadFuture<'a, B: UdpBatchMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: UdpBatchMut> BatchReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: UdpBatchMut> Unpin for BatchReadFuture<'_, B> {}

impl<B: UdpBatchMut> Future for BatchReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `UdpBatchMut::into_raw_mut_batch` call and is
    // restored exactly once here.
    let mut buf = unsafe { B::from_raw_mut_batch(raw) };
    match res {
      Ok(OpDone::Batch(meta_li)) => {
        let cnt = meta_li.len();
        // SAFETY: `meta_li` holds one entry per datagram actually written, each
        // reported length fits its slot and the bytes below it are initialized.
        unsafe { buf.set_batch_len(&meta_li) };
        Poll::Ready((Ok(cnt), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: UdpBatchMut> Drop for BatchReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, batch_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a batched datagram send.
struct BatchWriteFuture<'a, B: UdpBatch> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: UdpBatch> BatchWriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: UdpBatch> Unpin for BatchWriteFuture<'_, B> {}

impl<B: UdpBatch> Future for BatchWriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `UdpBatch::into_raw_batch` call and is restored
    // exactly once here.
    let buf = unsafe { B::from_raw_batch(raw) };
    match res {
      Ok(OpDone::Len(cnt)) => Poll::Ready((Ok(cnt), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: UdpBatch> Drop for BatchWriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, batch_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather datagram receive returning the packet metadata.
pub(crate) struct VecRecvFromFuture<'a, B: IoVecBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBufMut> VecRecvFromFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBufMut> Unpin for VecRecvFromFuture<'_, B> {}

impl<B: IoVecBufMut> Future for VecRecvFromFuture<'_, B> {
  type Output = BufResult<(usize, SocketAddr), B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBufMut::into_raw_mut_vec` call and is restored once.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::RecvFrom(meta)) => {
        // SAFETY: the completion filled `meta.len` bytes within summed capacity.
        unsafe { buf.set_vec_len(meta.len) };
        Poll::Ready((Ok((meta.len, meta.addr)), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBufMut> Drop for VecRecvFromFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a handle-passing UDS receive appending received handles into `out_handle_li`.
pub(crate) struct PassRecvFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
  out_handle_li: &'a mut Vec<u64>,
}

impl<'a, B: IoBufMut> PassRecvFuture<'a, B> {
  pub(crate) fn new(
    driver: &'a MockDriver,
    key: SlotKey,
    raw: B::Raw,
    out_handle_li: &'a mut Vec<u64>,
  ) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
      out_handle_li,
    }
  }
}

impl<B: IoBufMut> Unpin for PassRecvFuture<'_, B> {}

impl<B: IoBufMut> Future for PassRecvFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored once.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Pass(len, handle_li)) => {
        // SAFETY: `len` payload bytes were copied within buffer capacity.
        unsafe { SetLen::set_len(&mut buf, len) };
        this.out_handle_li.extend(handle_li);
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for PassRecvFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a receive into a pooled buffer.
struct ManagedFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> ManagedFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for ManagedFuture<'_, B> {}

impl<B: IoBufMut> Future for ManagedFuture<'_, B> {
  type Output = IoResult<B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion initialized `len` bytes inside the capacity and
        // `len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, len) };
        Poll::Ready(Ok(buf))
      }
      Ok(_) => Poll::Ready(Err(invalid_data())),
      Err(err) => Poll::Ready(Err(err)),
    }
  }
}

impl<B: IoBufMut> Drop for ManagedFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Wake every future that the completed step left ready.
pub(crate) fn wake_all(waker_li: Vec<Waker>) {
  for waker in waker_li {
    waker.wake();
  }
}

/// One signal await that drops the waker it registered when it is cancelled.
struct SignalWait<'a> {
  driver: &'a MockDriver,
  sig: &'a MockSignal,
  /// Waker registered by the last poll, compared again on drop.
  waker: Option<Waker>,
}

impl<'a> SignalWait<'a> {
  fn new(driver: &'a MockDriver, sig: &'a MockSignal) -> Self {
    Self {
      driver,
      sig,
      waker: None,
    }
  }
}

impl Future for SignalWait<'_> {
  type Output = IoResult<SignalKind>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let (poll, stale) = this.driver.poll_signal_next(this.sig, cx.waker());
    if poll.is_ready() {
      // A finished await leaves nothing for `drop` to clear.
      this.waker = None;
    } else if !this
      .waker
      .as_ref()
      .is_some_and(|own| own.will_wake(cx.waker()))
    {
      this.waker = Some(cx.waker().clone());
    }
    // Dropped outside the shared state borrow, like every other waker here.
    drop(stale);
    poll
  }
}

impl Drop for SignalWait<'_> {
  fn drop(&mut self) {
    let Some(own) = self.waker.take() else {
      return;
    };
    self.driver.clear_signal_waker(self.sig, &own);
  }
}

/// Completion-based event loop of the chaos backend.
pub struct MockDriver {
  inner: Rc<RefCell<MockInner>>,
  cap: Cell<Cap>,
}

impl MockDriver {
  /// Creates a calm driver together with its wake handle.
  pub fn new(cfg: &DriverCfg) -> IoResult<(Rc<Self>, MockWake)> {
    Self::with_cap(cfg, MOCK_CAP)
  }

  /// Creates a driver with an explicit chaos configuration.
  pub fn with_chaos(cfg: &DriverCfg, chaos: ChaosCfg) -> IoResult<(Rc<Self>, MockWake)> {
    Self::build(cfg, chaos, MOCK_CAP)
  }

  /// Creates a calm driver reporting `cap` as its effective capabilities.
  ///
  /// A test injects any capability combination here, including one no host
  /// backend provides, and the layers above then take the matching path.
  pub fn with_cap(cfg: &DriverCfg, cap: Cap) -> IoResult<(Rc<Self>, MockWake)> {
    Self::build(cfg, ChaosCfg::default(), cap)
  }

  /// Creates a driver from one chaos configuration and capability value.
  fn build(cfg: &DriverCfg, chaos: ChaosCfg, cap: Cap) -> IoResult<(Rc<Self>, MockWake)> {
    let driver_id = next_driver_id();
    let owner_thread = thread::current();
    register(driver_id);
    let pipe_cap = chaos.pipe_cap;
    let mut inner = MockInner {
      driver_id,
      owner_thread: owner_thread.clone(),
      cfg: *cfg,
      slab: PagedSlab::new(),
      chaos: ChaosEngine::new(chaos),
      ext_cfg: ExtChaosCfg::default(),
      ext_stat: ExtChaosStat::default(),
      clock: MockClock::new(),
      fs: MockFs::new(),
      net: MockNet::new(pipe_cap),
      unadopted: net::new_release_queue(),
      staged_sq: VecDeque::new(),
      in_flight_li: Vec::new(),
      op_pos_map: HashMap::new(),
      notif_li: Vec::new(),
      stale_li: Vec::new(),
      side_res_map: HashMap::new(),
      signal: SignalState::default(),
      watch: WatchState::new(),
      mount: MountState::new(),
      shm: ShmState::new(),
      proc: ProcState::new(),
      tty: TtyState::default(),
    };
    // The internal gates mirror the reported capability, so a caller that reads
    // `cap()` never sees a promise the file or signal layer does not honour.
    inner.fs.set_direct_io(cap.direct_io);
    inner.signal.set_supported(cap.signal);
    let driver = Rc::new(Self {
      inner: Rc::new(RefCell::new(inner)),
      cap: Cell::new(cap),
    });
    let wake = MockWake::new(driver_id, owner_thread);
    Ok((driver, wake))
  }

  /// Replaces the effective capabilities reported by this driver.
  ///
  /// The file and signal gates follow the replacement, so the promises read
  /// through [`IoDriver::cap`] and the behaviour of the layers agree.
  pub fn set_cap(&self, cap: Cap) {
    self.cap.set(cap);
    let mut inner = self.inner.borrow_mut();
    inner.fs.set_direct_io(cap.direct_io);
    inner.signal.set_supported(cap.signal);
  }

  /// Identifier of this driver inside its owning thread.
  #[inline]
  fn driver_id(&self) -> u64 {
    self.inner.borrow().driver_id
  }

  /// Snapshot of the chaos counters.
  pub fn chaos_stat(&self) -> ChaosStat {
    self.inner.borrow().chaos.stat
  }

  /// Current simulated time.
  pub fn now_ns(&self) -> u64 {
    self.inner.borrow().clock.now_ns()
  }

  /// Advances the simulated clock by `dur`.
  pub fn advance_clock(&self, dur: Duration) {
    self.inner.borrow_mut().clock.advance(dur);
  }

  /// Flushes the staged queue and runs one loop step.
  pub fn tick(&self) -> usize {
    let (done_cnt, waker_li) = self.inner.borrow_mut().tick();
    wake_all(waker_li);
    done_cnt
  }

  /// Number of slots currently owned by an operation.
  pub fn live_slot_cnt(&self) -> usize {
    self.inner.borrow().slab.live_slot_cnt()
  }

  /// Number of endpoints currently registered in the network fabric.
  pub fn live_ep_cnt(&self) -> usize {
    self.inner.borrow().net.live_ep_cnt()
  }

  /// Number of 4KB pages currently allocated.
  pub fn live_page_cnt(&self) -> usize {
    self.inner.borrow().slab.live_page_cnt()
  }

  /// Generation floor of the slot table.
  pub fn slab_gen_floor(&self) -> u32 {
    self.inner.borrow().slab.gen_floor()
  }

  /// Pages returned to the allocator so far.
  pub fn reclaim_idle_cnt(&self) -> usize {
    self.inner.borrow().chaos.stat.reclaim_page_cnt as usize
  }

  /// Selects whether unbuffered opens are accepted.
  ///
  /// The reported [`Cap::direct_io`] follows the selection, so the two views of
  /// the capability cannot drift apart.
  pub fn set_direct_io(&self, enabled: bool) {
    self.inner.borrow_mut().fs.set_direct_io(enabled);
    let mut cap = self.cap.get();
    cap.direct_io = enabled;
    self.cap.set(cap);
  }

  /// Replaces the signal kinds the backend reports as supported.
  ///
  /// The reported [`Cap::signal`] follows the replacement, so the two views of
  /// the capability cannot drift apart.
  pub fn set_signal_cap(&self, set: SignalSet) {
    self.inner.borrow_mut().signal.set_supported(set);
    let mut cap = self.cap.get();
    cap.signal = set;
    self.cap.set(cap);
  }

  /// Delivers `kind` to every watch covering it and wakes their tasks.
  pub fn inject_signal(&self, kind: SignalKind) {
    let waker_li = self.inner.borrow_mut().signal.inject(kind);
    wake_all(waker_li);
  }

  /// Delivers an error to every watch covering `kind` and wakes their tasks.
  pub fn inject_signal_err(&self, kind: SignalKind, err_kind: io::ErrorKind) {
    let waker_li = self.inner.borrow_mut().signal.inject_err(kind, err_kind);
    wake_all(waker_li);
  }

  /// Union of the kinds covered by every live watch handle.
  pub fn signal_armed_set(&self) -> SignalSet {
    self.inner.borrow().signal.armed_set()
  }

  /// Whether `sig` was opened by this driver.
  fn owns(&self, sig: &MockSignal) -> bool {
    sig
      .upgrade()
      .is_some_and(|inner| Rc::ptr_eq(&inner, &self.inner))
  }

  /// Polls one watch handle, borrowing the shared state for the poll only.
  ///
  /// The returned waker is the one the slot retired and must be dropped by the
  /// caller once this borrow ends.
  fn poll_signal_next(
    &self,
    sig: &MockSignal,
    waker: &Waker,
  ) -> (Poll<IoResult<SignalKind>>, Option<Waker>) {
    if sig.closed.get() {
      return (Poll::Ready(Err(closed_err())), None);
    }
    if !self.owns(sig) {
      return (Poll::Ready(Err(foreign_err())), None);
    }
    self
      .inner
      .borrow_mut()
      .signal
      .poll_next(sig.slot_idx, sig.gen_id, waker)
  }

  /// Drops the waker of a cancelled await when the slot still holds it.
  fn clear_signal_waker(&self, sig: &MockSignal, own: &Waker) {
    if !self.owns(sig) {
      return;
    }
    let Ok(mut inner) = self.inner.try_borrow_mut() else {
      return;
    };
    let stale = inner.signal.clear_waker(sig.slot_idx, sig.gen_id, own);
    drop(inner);
    drop(stale);
  }

  /// Reads and resets the local wake counter.
  pub fn take_wake_cnt(&self) -> usize {
    take_wake_record(self.driver_id()).0
  }

  /// Reads and resets the wake counter together with the last source core.
  pub fn take_wake_record(&self) -> (usize, Option<CoreId>) {
    take_wake_record(self.driver_id())
  }

  /// Creates two connected loopback stream endpoints.
  pub fn tcp_pair(&self) -> IoResult<(MockSock, MockSock)> {
    let (first, second) = self.inner.borrow_mut().net.tcp_pair();
    Ok((
      MockSock::new(first, Rc::clone(&self.inner)),
      MockSock::new(second, Rc::clone(&self.inner)),
    ))
  }

  /// Creates two connected UDS stream endpoints.
  pub fn uds_pair(&self) -> IoResult<(MockSock, MockSock)> {
    let (first, second) = self.inner.borrow_mut().net.uds_pair();
    Ok((
      MockSock::new(first, Rc::clone(&self.inner)),
      MockSock::new(second, Rc::clone(&self.inner)),
    ))
  }

  /// Shared interior cell accessor for extended mock driver modules.
  #[inline]
  pub(crate) fn inner(&self) -> &Rc<RefCell<MockInner>> {
    &self.inner
  }

  /// Configures extended fault-injection rates (`WatchDriver`, `FsExtDriver`, `UdsHandlePassDriver`).
  pub fn set_ext_chaos(&self, cfg: ExtChaosCfg) {
    self.inner.borrow_mut().ext_cfg = cfg;
  }

  /// Returns extended chaos telemetry counters.
  pub fn ext_stat(&self) -> ExtChaosStat {
    self.inner.borrow().ext_stat
  }

  /// Runs `f` with exclusive access to the inner state.
  #[inline]
  pub(crate) fn with_inner_mut<R>(&self, f: impl FnOnce(&mut MockInner) -> R) -> R {
    f(&mut self.inner.borrow_mut())
  }

  /// Submits one operation and returns its slot key.
  #[inline]
  pub(crate) fn submit_op(&self, data: OpData, ptr: *mut u8, len: usize) -> SlotKey {
    self.inner.borrow_mut().submit(data, ptr, len)
  }

  /// Creates a bufferless operation future carrying a transfer length.
  fn future_bare(&self, data: OpData, len: usize) -> OpFuture<'_, ()> {
    let key = self.submit_op(data, ptr::null_mut(), len);
    OpFuture::new(self, key, ())
  }

  /// Creates a bufferless operation future.
  pub(crate) fn future_plain(&self, data: OpData) -> OpFuture<'_, ()> {
    self.future_bare(data, 0)
  }

  /// Creates a read future over `buf`.
  pub(crate) fn future_read<B: IoBufMut>(&self, data: OpData, buf: B) -> ReadFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(data, ptr, len);
    ReadFuture::new(self, key, raw)
  }

  /// Creates a write future over `buf`.
  pub(crate) fn future_write<B: IoBuf>(&self, data: OpData, buf: B) -> WriteFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw();
    let key = self.submit_op(data, ptr.cast_mut(), len);
    WriteFuture::new(self, key, raw)
  }

  /// Creates a datagram receive future over `buf` reporting the packet metadata.
  fn future_recv_from<B: IoBufMut>(&self, data: OpData, buf: B) -> RecvFromFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(data, ptr, len);
    RecvFromFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather read future over `buf` with custom [`OpData`].
  pub(crate) fn future_vec_read_with<B: IoVecBufMut>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceMutRaw>) -> OpData,
  ) -> VecReadFuture<'_, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_mut_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let cap = slice_li
      .iter()
      .fold(0usize, |acc, entry| acc.saturating_add(entry.len));
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), cap);
    VecReadFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather write future over `buf` with custom [`OpData`].
  pub(crate) fn future_vec_write_with<B: IoVecBuf>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceRaw>) -> OpData,
  ) -> VecWriteFuture<'_, B> {
    let total = buf.total_len();
    let mut slice_li = vec![IoSliceRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), total);
    VecWriteFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather datagram receive future returning `(len, peer_addr)`.
  pub(crate) fn future_vec_recv_from<B: IoVecBufMut>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceMutRaw>) -> OpData,
  ) -> VecRecvFromFuture<'_, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_mut_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let cap = slice_li
      .iter()
      .fold(0usize, |acc, entry| acc.saturating_add(entry.len));
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), cap);
    VecRecvFromFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather read future over `buf`.
  fn future_vec_read<B: IoVecBufMut>(&self, ep_id: u64, buf: B) -> VecReadFuture<'_, B> {
    self.future_vec_read_with(buf, |slice_li| OpData::RecvVec { ep_id, slice_li })
  }

  /// Creates a scatter/gather write future over `buf`.
  fn future_vec_write<B: IoVecBuf>(&self, ep_id: u64, buf: B) -> VecWriteFuture<'_, B> {
    self.future_vec_write_with(buf, |slice_li| OpData::SendVec { ep_id, slice_li })
  }

  /// Creates a batched datagram receive future over `batch`.
  fn future_batch_read<B: UdpBatchMut>(&self, ep_id: u64, batch: B) -> BatchReadFuture<'_, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; batch.batch_len()];
    let (raw, wrote) = batch.into_raw_mut_batch(&mut slice_li);
    slice_li.truncate(wrote);
    let key = self.submit_op(OpData::UdpRecvBatch { ep_id, slice_li }, ptr::null_mut(), 0);
    BatchReadFuture::new(self, key, raw)
  }

  /// Creates a batched datagram send future over `batch`.
  fn future_batch_write<B: UdpBatch>(&self, ep_id: u64, batch: B) -> BatchWriteFuture<'_, B> {
    let len = batch.batch_len();
    let mut slice_li = vec![IoSliceRaw::EMPTY; len];
    let mut addr_li = vec![net::dummy_addr(); len];
    let (raw, wrote) = batch.into_raw_batch(&mut slice_li, &mut addr_li);
    slice_li.truncate(wrote);
    addr_li.truncate(wrote);
    let key = self.submit_op(
      OpData::UdpSendBatch {
        ep_id,
        slice_li,
        addr_li,
      },
      ptr::null_mut(),
      0,
    );
    BatchWriteFuture::new(self, key, raw)
  }

  /// Rents one managed buffer, applying the injected exhaustion fault.
  fn alloc_managed(&self, pool: &MockBufPool) -> IoResult<MockManagedBuf> {
    let fail = {
      let mut inner = self.inner.borrow_mut();
      let pct = inner.chaos.cfg.enobufs_pct;
      inner.chaos.roll_pct(pct)
    };
    if fail {
      self.inner.borrow_mut().chaos.stat.enobufs_cnt += 1;
      return Err(enobufs());
    }
    match pool.alloc() {
      Ok(buf) => Ok(buf),
      Err(err) => {
        self.inner.borrow_mut().chaos.stat.enobufs_cnt += 1;
        Err(err)
      }
    }
  }
}

impl Clock for MockDriver {
  #[inline]
  fn now_ns(&self) -> u64 {
    self.now_ns()
  }
}

impl Drop for MockDriver {
  fn drop(&mut self) {
    let driver_id = self.inner.borrow().driver_id;
    unregister(driver_id);
  }
}

impl IoDriver for MockDriver {
  type Wake = MockWake;

  const CAP: Cap = MOCK_CAP;

  #[inline]
  fn cap(&self) -> Cap {
    self.cap.get()
  }

  fn flush_submit(&self) -> IoResult<usize> {
    Ok(self.with_inner_mut(MockInner::flush))
  }

  /// Submits what is queued, then runs one deterministic loop step.
  ///
  /// The mock never parks. It advances the virtual clock by one tick, delivers
  /// every completion that is due and returns the count, so `timeout` has no
  /// effect. All fabric state lives on the owning thread, so no external source
  /// can complete an operation between steps; a remote wake only unparks the
  /// owner, which would need a real park to observe. Real blocking would also
  /// make the run non-deterministic and break Miri. Callers that need a bounded
  /// wait must poll the completed future and drive another step, exactly like
  /// [`MockDriver::tick`] does; the mock therefore does not reproduce the
  /// blocking semantics of a kernel wait.
  fn submit_wait(&self, _timeout: Option<Duration>) -> IoResult<usize> {
    let (done_cnt, waker_li) = self.inner.borrow_mut().tick();
    wake_all(waker_li);
    Ok(done_cnt)
  }

  fn reclaim_idle(&self) {
    self.inner.borrow_mut().reclaim_now();
  }

  fn local_wake(&self) -> Self::Wake {
    let inner = self.inner.borrow();
    MockWake::new(inner.driver_id, inner.owner_thread.clone())
  }
}

impl NetDriver for MockDriver {
  type UnboundSock = MockUnboundSock;
  type Sock = MockSock;
  type BufPool = MockBufPool;
  type ManagedBuf = MockManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    let inner = self.inner.borrow();
    Ok(MockUnboundSock::local(
      inner.driver_id,
      domain,
      ty,
      *cfg,
      inner.unadopted.clone(),
    ))
  }

  fn sock_adopt(&self, mut unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    let owner_tid = self.inner.borrow().owner_thread.id();
    if unbound.driver_id != self.driver_id() || unbound.owner_tid != owner_tid {
      return Err(err(io::ErrorKind::Unsupported, net::TXT_FOREIGN_UNBOUND));
    }
    unbound.adopted = true;
    let ep_id = match unbound.ep_id {
      Some(ep_id) => ep_id,
      None => self
        .inner
        .borrow_mut()
        .net
        .open_ep(unbound.domain, unbound.ty, unbound.cfg),
    };
    Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    MockBufPool::new(buf_cap, buf_len)
  }

  #[inline]
  fn buf_acquire(&self, pool: &MockBufPool) -> IoResult<MockManagedBuf> {
    // The default `udp_recv_managed_from` reaches the pool through this method,
    // so it must share the injected exhaustion fault of the managed paths.
    self.alloc_managed(pool)
  }

  fn sock_close<'a>(&'a self, sock: Self::Sock) -> impl Future<Output = IoResult<()>> + use<'a> {
    // The handle drop that follows this call finds the endpoint already gone.
    self.inner.borrow_mut().close_ep(sock.ep_id);
    async move { Ok(()) }
  }

  fn sock_drop(&self, sock: Self::Sock) {
    // Release the endpoint table entry on the calling thread; a tight close
    // loop must not depend on a running executor to reclaim it.
    self.inner.borrow_mut().close_ep(sock.ep_id);
  }
}

impl NetStdDriver for MockDriver {
  fn sock_from_std_tcp(&self, _sock: TcpStream) -> IoResult<Self::Sock> {
    Err(err(
      io::ErrorKind::Unsupported,
      "std TCP adoption is unsupported in the mock backend",
    ))
  }

  fn sock_from_std_udp(&self, _sock: UdpSocket) -> IoResult<Self::Sock> {
    Err(err(
      io::ErrorKind::Unsupported,
      "std UDP adoption is unsupported in the mock backend",
    ))
  }
}

impl TcpDriver for MockDriver {
  fn tcp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    self.inner.borrow_mut().net.bind_tcp(sock.ep_id, addr)
  }

  fn tcp_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    self.inner.borrow_mut().net.listen(sock.ep_id, backlog)
  }

  fn tcp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    self.inner.borrow().net.local_addr(sock.ep_id)
  }

  fn tcp_peer_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    self.inner.borrow().net.peer_addr(sock.ep_id)
  }

  fn tcp_set_nodelay(&self, sock: &Self::Sock, nodelay: bool) -> IoResult<()> {
    self.inner.borrow_mut().net.set_nodelay(sock.ep_id, nodelay)
  }

  fn tcp_accept_unbound<'a>(
    &'a self,
    listener: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<(Self::UnboundSock, SocketAddr)>> + use<'a> {
    let fut = self.future_plain(OpData::Accept {
      ep_id: listener.ep_id,
    });
    async move {
      let (ep_id, addr) = fut.await?.into_accept()?;
      let inner = self.inner.borrow();
      let (domain, ty, cfg) = inner.net.ep_spec(ep_id)?;
      let unbound = MockUnboundSock::accepted(
        inner.driver_id,
        ep_id,
        domain,
        ty,
        cfg,
        inner.unadopted.clone(),
      );
      Ok((unbound, addr))
    }
  }

  fn tcp_connect<'a>(
    &'a self,
    sock: &'a Self::Sock,
    addr: SocketAddr,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let fut = self.future_plain(OpData::ConnectTcp {
      ep_id: sock.ep_id,
      addr,
    });
    async move { fut.await?.into_unit() }
  }

  fn tcp_connect_with<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    addr: SocketAddr,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let connect = self.future_plain(OpData::ConnectTcp {
      ep_id: sock.ep_id,
      addr,
    });
    let ep_id = sock.ep_id;
    async move {
      let outcome = match connect.await {
        Ok(done) => done.into_unit(),
        Err(err) => Err(err),
      };
      if let Err(err) = outcome {
        return (Err(err), buf);
      }
      self.future_write(OpData::Send { ep_id }, buf).await
    }
  }

  fn tcp_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_read(OpData::Recv { ep_id: sock.ep_id }, buf)
  }

  async fn tcp_recv_managed(
    &self,
    sock: &Self::Sock,
    pool: &Self::BufPool,
  ) -> IoResult<Self::ManagedBuf> {
    // Roll the exhaustion fault lazily inside the async block: a future
    // dropped before its first poll must not advance the RNG or bump the
    // fault counters, matching the vector faults in `fs_ext`.
    let buf = self.alloc_managed(pool)?;
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(OpData::Recv { ep_id: sock.ep_id }, ptr, len);
    ManagedFuture::new(self, key, raw).await
  }

  fn tcp_recv_vec<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_vec_read(sock.ep_id, buf)
  }

  fn tcp_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::Send { ep_id: sock.ep_id }, buf)
  }

  fn tcp_send_zc<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::SendZc { ep_id: sock.ep_id }, buf)
  }

  fn tcp_send_vec<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_vec_write(sock.ep_id, buf)
  }

  fn tcp_shutdown<'a>(
    &'a self,
    sock: &'a Self::Sock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let fut = self.future_plain(OpData::Shutdown {
      ep_id: sock.ep_id,
      how,
    });
    async move { fut.await?.into_unit() }
  }
}

impl UdpDriver for MockDriver {
  fn udp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    self.inner.borrow_mut().net.udp_bind(sock.ep_id, addr)
  }

  fn udp_connect(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    self.inner.borrow_mut().net.udp_connect(sock.ep_id, addr)
  }

  fn udp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    self.inner.borrow().net.udp_local_addr(sock.ep_id)
  }

  fn set_gro(&self, sock: &Self::Sock, enabled: bool) -> IoResult<()> {
    self.inner.borrow_mut().net.set_gro(sock.ep_id, enabled)
  }

  fn gso_max_seg(&self, sock: &Self::Sock) -> u16 {
    self.inner.borrow().net.gso_max_seg(sock.ep_id)
  }

  fn dont_frag_ok(&self, sock: &Self::Sock) -> bool {
    self.inner.borrow().net.dont_frag_ok(sock.ep_id)
  }

  fn set_tos_ecn(&self, sock: &Self::Sock, tos: u8) -> IoResult<()> {
    self.inner.borrow_mut().net.set_tos_ecn(sock.ep_id, tos)
  }

  fn set_ttl(&self, sock: &Self::Sock, ttl: u32) -> IoResult<()> {
    self.inner.borrow_mut().net.set_ttl(sock.ep_id, ttl)
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let recv = self.future_recv_from(OpData::UdpRecv { ep_id: sock.ep_id }, buf);
    async move {
      let (res, buf) = recv.await;
      (res.map(|meta| (meta.len, meta.addr)), buf)
    }
  }

  /// Receives one datagram with the same metadata the batch path reports.
  ///
  /// The full single-shot metadata is kept internally, so `truncated` reflects a
  /// datagram trimmed to the caller buffer instead of the default `false`.
  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    self.future_recv_from(OpData::UdpRecv { ep_id: sock.ep_id }, buf)
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(
      OpData::UdpSend {
        ep_id: sock.ep_id,
        addr,
      },
      buf,
    )
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let ep_id = sock.ep_id;
    let peer = self.inner.borrow().net.udp_peer(ep_id);
    async move {
      let addr = match peer {
        Ok(addr) => addr,
        Err(err) => return (Err(err), buf),
      };
      self
        .future_write(OpData::UdpSend { ep_id, addr }, buf)
        .await
    }
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a Self::Sock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_batch_read(sock.ep_id, batch)
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a Self::Sock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_batch_write(sock.ep_id, batch)
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(
      OpData::UdpSendGso {
        ep_id: sock.ep_id,
        addr,
        seg_size,
      },
      buf,
    )
  }

  fn try_recv_from(
    &self,
    sock: &Self::Sock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    if !self.inner.borrow().net.udp_recv_ready(sock.ep_id) {
      return None;
    }
    let res = self.inner.borrow_mut().net.udp_recv(sock.ep_id, buf);
    Some(res.map(|meta| (meta.len, meta.addr)))
  }

  fn try_send_to(
    &self,
    sock: &Self::Sock,
    buf: &[u8],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    let res = self
      .inner
      .borrow_mut()
      .net
      .udp_send(sock.ep_id, buf, addr, 0);
    Some(res)
  }

  fn try_send_connected(&self, sock: &Self::Sock, buf: &[u8]) -> Option<IoResult<usize>> {
    let peer = match self.inner.borrow().net.udp_peer(sock.ep_id) {
      Ok(addr) => addr,
      Err(err) => return Some(Err(err)),
    };
    let res = self
      .inner
      .borrow_mut()
      .net
      .udp_send(sock.ep_id, buf, peer, 0);
    Some(res)
  }

  fn try_recv_batch(
    &self,
    sock: &Self::Sock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    if !self.inner.borrow().net.udp_recv_ready(sock.ep_id) {
      return None;
    }
    let mut inner = self.inner.borrow_mut();
    let limit = buf_li.len().min(meta_li.len());
    let res = inner.net.udp_recv_batch(sock.ep_id, &mut buf_li[..limit]);
    Some(res.map(|read_li| {
      let cnt = read_li.len();
      meta_li[..cnt].copy_from_slice(&read_li);
      cnt
    }))
  }

  fn try_send_batch(
    &self,
    sock: &Self::Sock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    let res = self
      .inner
      .borrow_mut()
      .net
      .udp_send_batch(sock.ep_id, pkt_li, addr_li);
    Some(res)
  }

  fn try_send_gso(
    &self,
    sock: &Self::Sock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    let mut inner = self.inner.borrow_mut();
    let mut total = 0;
    for seg in seg_li {
      match inner.net.udp_send(sock.ep_id, seg, addr, seg_size) {
        Ok(len) => total += len,
        Err(err) => return Some(Err(err)),
      }
    }
    Some(Ok(total))
  }
}

impl UdsDriver for MockDriver {
  fn uds_bind(&self, path: PathView<'_>) -> IoResult<Self::Sock> {
    let ep_id = self.inner.borrow_mut().net.uds_bind(path)?;
    Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
  }

  fn uds_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    self.inner.borrow_mut().net.listen(sock.ep_id, backlog)
  }

  fn uds_accept_unbound<'a>(
    &'a self,
    listener: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<Self::UnboundSock>> + use<'a> {
    let fut = self.future_plain(OpData::Accept {
      ep_id: listener.ep_id,
    });
    async move {
      let (ep_id, _) = fut.await?.into_accept()?;
      let inner = self.inner.borrow();
      let (domain, ty, cfg) = inner.net.ep_spec(ep_id)?;
      Ok(MockUnboundSock::accepted(
        inner.driver_id,
        ep_id,
        domain,
        ty,
        cfg,
        inner.unadopted.clone(),
      ))
    }
  }

  async fn uds_connect<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Self::Sock> {
    // Releases the temporary endpoint unless the connect was disarmed.
    struct EpCloseGuard<'a> {
      driver: &'a MockDriver,
      ep_id: Option<u64>,
    }

    impl Drop for EpCloseGuard<'_> {
      fn drop(&mut self) {
        if let Some(ep_id) = self.ep_id.take() {
          self.driver.inner.borrow_mut().net.close_ep(ep_id);
        }
      }
    }

    // The endpoint is opened inside the future body right before the guard
    // takes it, so a drop before the first poll cannot leak an entry in the
    // endpoint table.
    let ep_id = self
      .inner
      .borrow_mut()
      .net
      .open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    let mut guard = EpCloseGuard {
      driver: self,
      ep_id: Some(ep_id),
    };
    let fut = self.future_plain(OpData::ConnectUds {
      ep_id,
      path: path.to_path_buf(),
    });
    let outcome = match fut.await {
      Ok(done) => done.into_unit(),
      Err(err) => Err(err),
    };
    match outcome {
      Ok(()) => {
        guard.ep_id = None;
        Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
      }
      Err(err) => Err(err),
    }
  }

  fn uds_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_read(OpData::Recv { ep_id: sock.ep_id }, buf)
  }

  fn uds_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::Send { ep_id: sock.ep_id }, buf)
  }

  fn uds_shutdown<'a>(
    &'a self,
    sock: &'a Self::Sock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let fut = self.future_plain(OpData::Shutdown {
      ep_id: sock.ep_id,
      how,
    });
    async move { fut.await?.into_unit() }
  }
}

impl SendFileDriver for MockDriver {
  fn send_file_raw<'a>(
    &'a self,
    file: &'a Self::File,
    sock: &'a Self::Sock,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<u64>> + use<'a> {
    let want = usize::try_from(len).unwrap_or(usize::MAX);
    let fut = self.future_bare(
      OpData::SendFile {
        file_id: file.id,
        ep_id: sock.ep_id,
        off,
      },
      want,
    );
    async move { fut.await?.into_len() }
  }
}

impl FsDriver for MockDriver {
  type File = MockFile;

  async fn file_open(&self, path: PathView<'_>, opt: OpenOpt) -> IoResult<MockFile> {
    let done = self
      .future_plain(OpData::Open {
        path: path.to_path_buf(),
        opt,
      })
      .await?;
    Ok(MockFile {
      id: done.into_file()?,
    })
  }

  async fn file_read_at<B: IoBufMut>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self
      .future_read(
        OpData::Read {
          file_id: file.id,
          off,
        },
        buf,
      )
      .await
  }

  async fn file_write_at<B: IoBuf>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self
      .future_write(
        OpData::Write {
          file_id: file.id,
          off,
        },
        buf,
      )
      .await
  }

  async fn file_sync(&self, file: &MockFile, _mode: SyncMode) -> IoResult<()> {
    self
      .future_plain(OpData::Sync { file_id: file.id })
      .await?
      .into_unit()
  }

  async fn file_set_len(&self, file: &MockFile, len: u64) -> IoResult<()> {
    self
      .future_plain(OpData::SetLen {
        file_id: file.id,
        len,
      })
      .await?
      .into_unit()
  }

  async fn file_alloc(&self, file: &MockFile, off: u64, len: u64) -> IoResult<()> {
    self
      .future_plain(OpData::Alloc {
        file_id: file.id,
        off,
        len,
      })
      .await?
      .into_unit()
  }

  async fn file_advise(&self, file: &MockFile, off: u64, len: u64, mode: Advise) -> IoResult<()> {
    self
      .future_plain(OpData::Advise {
        file_id: file.id,
        off,
        len,
        mode,
      })
      .await?
      .into_unit()
  }

  async fn file_stat(&self, file: &MockFile) -> IoResult<FileStat> {
    self
      .future_plain(OpData::StatFile { file_id: file.id })
      .await?
      .into_stat()
  }

  async fn file_close(&self, file: MockFile) -> IoResult<()> {
    self
      .future_plain(OpData::Close { file_id: file.id })
      .await?
      .into_unit()
  }

  fn file_drop(&self, file: MockFile) {
    // Release the handle and its byte-range locks on the calling thread; a
    // tight open-and-drop loop must not depend on a running executor.
    let _ = self.inner.borrow_mut().fs.file_close(file.id);
  }

  async fn fs_stat(&self, path: PathView<'_>) -> IoResult<FileStat> {
    self
      .future_plain(OpData::StatPath {
        path: path.to_path_buf(),
      })
      .await?
      .into_stat()
  }

  async fn fs_mkdir(&self, path: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::Mkdir {
        path: path.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_mkdir_all(&self, path: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::MkdirAll {
        path: path.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_unlink(&self, path: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::Unlink {
        path: path.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_rmdir(&self, path: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::Rmdir {
        path: path.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_rename(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::Rename {
        src: src.to_path_buf(),
        dst: dst.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_sync_dir(&self, path: PathView<'_>) -> IoResult<()> {
    self
      .future_plain(OpData::SyncDir {
        path: path.to_path_buf(),
      })
      .await?
      .into_unit()
  }

  async fn fs_read_dir(&self, path: PathView<'_>) -> IoResult<Vec<DirEntry>> {
    self
      .future_plain(OpData::ReadDir {
        path: path.to_path_buf(),
      })
      .await?
      .into_entry()
  }
}

impl SignalDriver for MockDriver {
  type Signal = MockSignal;

  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    let (slot_idx, gen_id) = self.inner.borrow_mut().signal.open(set)?;
    Ok(MockSignal::new(
      Rc::downgrade(&self.inner),
      slot_idx,
      gen_id,
      set,
    ))
  }

  fn signal_next<'a>(
    &'a self,
    sig: &'a Self::Signal,
  ) -> impl Future<Output = IoResult<SignalKind>> + use<'a> {
    SignalWait::new(self, sig)
  }

  fn signal_close(&self, sig: Self::Signal) -> IoResult<()> {
    if !self.owns(&sig) {
      return Err(foreign_err());
    }
    sig.close();
    Ok(())
  }
}

/// Mock backend selected by the runtime assembly.
pub struct MockPlatform;

impl Platform for MockPlatform {
  type Topo = MockTopo;
  type Wake = MockWake;
  type Driver = MockDriver;

  fn probe_topo() -> IoResult<Self::Topo> {
    MockTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<DriverPair<Self::Driver>> {
    MockDriver::new(cfg)
  }
}
