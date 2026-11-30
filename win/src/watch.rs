#![cfg(all(target_os = "windows", feature = "watch"))]

//! Windows directory, child-process and raw-descriptor watches ([`WatchDriver`]).
//!
//! Every watch routes its kernel notification through a wait completion packet
//! bound to the completion port of [`WinDriver`], so no background thread ever
//! polls a handle. A directory watch issues overlapping
//! `ReadDirectoryChangesW` requests on the loop's port; a process or descriptor
//! watch associates a packet with the waitable object. Cancelling a future
//! removes the association first, so the kernel never writes through storage
//! that is already gone.

use core::ffi::c_void;
use std::{
  any::Any,
  cell::{Cell, RefCell},
  ffi::OsString,
  future::{Future, poll_fn},
  io,
  mem::{forget, offset_of, take},
  os::windows::{
    ffi::{OsStrExt, OsStringExt},
    io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
  },
  pin::Pin,
  ptr::{self, without_provenance_mut},
  rc::{Rc, Weak},
  task::{Context, Poll, Waker},
};

use hio_slab::GenSlab;
use hio_trait::{
  DirEvent, DirEventKind, IoError, IoResult, PathOwned, PathView, ProcExitStatus, RawPollKind,
  RawPollReady, WatchDriver, WatchFilter,
};
use windows_sys::Win32::{
  Foundation::{
    ERROR_BROKEN_PIPE, ERROR_GEN_FAILURE, ERROR_IO_PENDING, ERROR_NOTIFY_ENUM_DIR,
    ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE, GetHandleInformation, HANDLE,
    INVALID_HANDLE_VALUE, STATUS_SUCCESS,
  },
  Storage::FileSystem::{
    CreateFileW, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED,
    FILE_ACTION_RENAMED_NEW_NAME, FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES,
    FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_PIPE, GetFileType,
    OPEN_EXISTING, ReadDirectoryChangesW, ReadFile, SYNCHRONIZE,
  },
  System::{
    IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
    Pipes::PeekNamedPipe,
    Threading::{CreateEventW, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
  },
};

use crate::{
  error::{input_error, invalid_handle, ntstatus_error},
  iocp::{CancelTarget, DriverInner, OverlappedFuture, WinDriver, submit_ov_state},
  key::{SLOT_COMPLETION_KEY, WAIT_PACKET_KEY},
  wait_packet::{NtWaitApi, nt_wait_api},
};

/// Message returned when a path or filter cannot be used.
const TXT_INVALID_WATCH: &str = "invalid Windows directory watch";
/// Message returned when a watch belongs to another driver.
const TXT_FOREIGN_WATCH: &str = "dir watch belongs to a different WinDriver";
/// Message returned when a watch was opened with an empty filter.
const TXT_EMPTY_FILTER: &str = "dir watch filter selects no event class";
/// Message returned when `ntdll` exposes no wait completion packet call.
const TXT_NO_NT_WAIT: &str = "ntdll.dll exposes no wait completion packet call";
/// Message returned when a pipe handle cannot arm an overlapped wait.
const TXT_SYNC_PIPE: &str =
  "a synchronous pipe handle cannot be watched; open it with FILE_FLAG_OVERLAPPED";

/// Bytes one directory read buffer holds.
const DIR_BUF_SIZE: usize = 4096;

/// Read buffers a watch rotates between.
const DIR_BUF_CNT: usize = 2;

/// Byte offset of the file name inside [`FILE_NOTIFY_INFORMATION`].
///
/// The trailing `FileName` field already declares one code unit, so this is the
/// header width a record needs before its name starts.
const NOTIFY_NAME_OFF: usize = offset_of!(FILE_NOTIFY_INFORMATION, FileName);

/// Slot kind of one directory read request.
const KIND_WATCH_DIR: u8 = 0x50;

/// Builds the error reported when a kernel call yields a null handle.
#[inline]
fn gen_failure() -> IoError {
  IoError::from(io::Error::from_raw_os_error(ERROR_GEN_FAILURE as i32))
}

/// Whether `err` reports a pipe whose peer closed.
#[inline]
fn is_pipe_gone(err: &io::Error) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code) if code == ERROR_BROKEN_PIPE as i32 || code == ERROR_PIPE_NOT_CONNECTED as i32
  )
}

/// Encodes `path` into NUL-terminated UTF-16 code units.
fn path_wide_nul(path: PathView<'_>) -> IoResult<Vec<u16>> {
  let os = path.to_path_buf().into_os_string();
  let mut wide: Vec<u16> = os.encode_wide().collect();
  if wide.contains(&0) {
    return Err(input_error(TXT_INVALID_WATCH));
  }
  wide.push(0);
  Ok(wide)
}

// ---------------------------------------------------------------------------
// Wait completion packet bookkeeping
// ---------------------------------------------------------------------------

/// State of one wait-completion-packet association.
enum WaitSlot {
  /// A future is waiting for the packet.
  Pending {
    /// Waker to raise once the packet arrives.
    waker: Option<Waker>,
    /// The packet was already harvested.
    done: bool,
  },
  /// The future was dropped before its packet arrived, so the kernel objects
  /// stay here until the queued completion is harvested.
  Orphan {
    /// Wait completion packet owning the association.
    packet: OwnedHandle,
    /// Waitable object whose signal the packet watches.
    target: Option<OwnedHandle>,
    /// Pending overlapped pipe read and its descriptor, when the wait armed one.
    ///
    /// The kernel may still write the record until its cancellation reports
    /// through the associated event, so the record outlives the future.
    pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  },
}

/// One wait future dropped while the loop cell was borrowed.
///
/// The cell is only busy for the duration of a harvest or a future poll, so the
/// entry is applied on the next turn instead of blocking or leaking its kernel
/// handles.
struct DeferWait {
  /// Loop that owns the token.
  owner: Weak<RefCell<DriverInner>>,
  /// Token the dropped future reserved.
  token: usize,
  /// Packet whose association may still be queued.
  packet: OwnedHandle,
  /// Waitable object kept alive across the wait.
  target: Option<OwnedHandle>,
  /// Pending overlapped pipe read, cancelled when the future dropped.
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  /// `ntdll` entry points the settlement needs.
  nt: &'static NtWaitApi,
}

/// Wait futures dropped while their loop was borrowed, per owning loop.
///
/// A record still holding a pipe read at thread exit keeps its `OVERLAPPED`
/// alive: the kernel may write the cancellation status after the loop that
/// would have harvested it is gone.
struct DeferQueue(RefCell<Vec<DeferWait>>);

impl Drop for DeferQueue {
  fn drop(&mut self) {
    for entry in self.0.get_mut().drain(..) {
      if entry.pipe.is_some() {
        forget(entry);
      }
    }
  }
}

thread_local! {
  /// Wait futures dropped while their loop was borrowed, per owning loop.
  static DEFER_WAIT_LI: DeferQueue = const { DeferQueue(RefCell::new(Vec::new())) };
}

/// Wait-completion-packet tokens owned by one loop.
pub(crate) struct WaitPacketTable {
  /// Dense generation-tagged slot of every live token.
  slab: GenSlab<WaitSlot>,
}

impl WaitPacketTable {
  /// Creates an empty table.
  #[inline]
  pub(crate) fn new() -> Self {
    Self {
      slab: GenSlab::new(),
    }
  }

  /// Reserves one non-zero token in [`WaitSlot::Pending`] state.
  fn reserve(&mut self) -> usize {
    let key = self.slab.insert(WaitSlot::Pending {
      waker: None,
      done: false,
    });
    GenSlab::<WaitSlot>::to_usize(key).expect("a 64-bit token holds the whole slot key")
  }

  /// Borrows the slot named by `token`.
  #[inline]
  fn get(&self, token: usize) -> Option<&WaitSlot> {
    self.slab.get(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Borrows the slot named by `token` mutably.
  #[inline]
  fn get_mut(&mut self, token: usize) -> Option<&mut WaitSlot> {
    self.slab.get_mut(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Removes the slot of `token` and returns it.
  #[inline]
  fn remove(&mut self, token: usize) -> Option<WaitSlot> {
    self.slab.remove(GenSlab::<WaitSlot>::from_usize(token))
  }

  /// Applies one harvested packet to its slot.
  ///
  /// An orphaned packet hands its handles to `dropped_li` so they close after
  /// the driver borrow ends, while a live future only records the outcome and
  /// hands its waker to `waker_li`. A record whose slot is already gone belongs
  /// to nobody: it reports `None` so the harvest does not count a wake-up that
  /// never happened.
  pub(crate) fn on_completion(
    &mut self,
    token: usize,
    waker_li: &mut Vec<Waker>,
    dropped_li: &mut Vec<Box<dyn Any>>,
  ) -> Option<()> {
    match self.get_mut(token) {
      Some(WaitSlot::Pending { waker, done }) => {
        *done = true;
        if let Some(waker) = waker.take() {
          waker_li.push(waker);
        }
        Some(())
      }
      Some(WaitSlot::Orphan { .. }) => {
        let Some(WaitSlot::Orphan {
          packet,
          target,
          pipe,
        }) = self.remove(token)
        else {
          return None;
        };
        dropped_li.push(Box::new((packet, target, pipe)));
        Some(())
      }
      None => None,
    }
  }

  /// Number of associations still owned by this loop.
  #[inline]
  pub(crate) fn len(&self) -> usize {
    self.slab.len()
  }

  /// Moves every parked waiter into `out`.
  ///
  /// The packet and target handles of a leaked table stay valid for the kernel,
  /// but a stored waker is owner-side state. A loop that abandons the table at
  /// teardown releases the tasks they name while the handles survive.
  pub(crate) fn take_waker_li(&mut self, out: &mut Vec<Waker>) {
    for (_, slot) in self.slab.iter_mut() {
      if let WaitSlot::Pending { waker, .. } = slot {
        out.extend(waker.take());
      }
    }
  }
}

/// Future of one wait-completion-packet association.
struct WaitPacketFuture<'a> {
  /// Loop that owns the token.
  driver: &'a WinDriver,
  /// `ntdll` entry points used by a cancellation.
  nt: &'static NtWaitApi,
  /// Token this future reserved.
  token: usize,
  /// Packet handle, released once the association delivered.
  packet: Option<OwnedHandle>,
  /// Waitable object kept open across the wait.
  target: Option<OwnedHandle>,
  /// Boxed overlapped read and its pipe, when a descriptor probe issued one.
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  /// The completion was already observed.
  completed: bool,
}

impl Future for WaitPacketFuture<'_> {
  type Output = IoResult<()>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let outcome = {
      let mut inner = this.driver.inner().borrow_mut();
      let done = match inner.wait_table.get(this.token) {
        Some(WaitSlot::Pending { done, .. }) => *done,
        // A missing slot means the watch was torn down under this future.
        None | Some(WaitSlot::Orphan { .. }) => return Poll::Ready(Err(invalid_handle())),
      };
      if done {
        let _ = inner.wait_table.remove(this.token);
      } else if let Some(WaitSlot::Pending { waker, .. }) = inner.wait_table.get_mut(this.token) {
        *waker = Some(cx.waker().clone());
      }
      done
    };
    if !outcome {
      return Poll::Pending;
    }
    this.completed = true;
    // The association fired, so the packet may close; the target and the
    // overlapped request stay with the caller.
    this.packet = None;
    Poll::Ready(Ok(()))
  }
}

impl Drop for WaitPacketFuture<'_> {
  fn drop(&mut self) {
    if self.completed {
      return;
    }
    let Some(packet) = self.packet.take() else {
      return;
    };
    let target = self.target.take();
    let pipe = self.pipe.take();
    // Stop a pending pipe read without waiting for it: the event associated
    // with the packet reports the cancellation, so the record stays alive in
    // the slot until the loop harvests that completion.
    if let Some((pipe_handle, ov)) = &pipe {
      // SAFETY: `pipe_handle` is the live handle `ov` was submitted to, and
      // cancelling one overlapped request never closes the handle.
      unsafe { CancelIoEx(*pipe_handle, &raw const **ov) };
    }
    // The loop cell is only borrowed for a harvest or a poll, never across an
    // await, so a busy cell defers the settlement to the next turn instead of
    // blocking the loop thread or leaking the kernel handles.
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        settle_dropped_wait(&mut inner, self.token, packet, target, pipe, self.nt);
      }
      Err(_) => {
        let owner = Rc::downgrade(self.driver.inner());
        DEFER_WAIT_LI.with(|li| {
          li.0.borrow_mut().push(DeferWait {
            owner,
            token: self.token,
            packet,
            target,
            pipe,
            nt: self.nt,
          });
        });
      }
    }
  }
}

/// Applies one dropped wait future to its slot.
///
/// An already harvested or vanished slot owns no kernel record, so its handles
/// close here. A live slot keeps them: a queued completion releases them, and a
/// non-pipe association is cancelled so it can never queue one. The pipe case
/// skips the cancellation because the event of its cancelled read is what
/// reports the completion that frees the record.
fn settle_dropped_wait(
  inner: &mut DriverInner,
  token: usize,
  packet: OwnedHandle,
  target: Option<OwnedHandle>,
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
  nt: &'static NtWaitApi,
) {
  let live = match inner.wait_table.get(token) {
    Some(WaitSlot::Pending { done: false, .. }) => true,
    // A harvested or vanished slot owns no queued record.
    Some(WaitSlot::Pending { done: true, .. }) | None => {
      let _ = inner.wait_table.remove(token);
      false
    }
    // Another owner already orphaned this token; its queued completion
    // releases those handles, and only the local ones close here.
    Some(WaitSlot::Orphan { .. }) => false,
  };
  if !live {
    return;
  }
  if pipe.is_none() {
    // SAFETY: `packet` is a live wait completion packet owned by this future.
    // A success means the association was removed before it could queue a
    // record, so nothing is left to harvest.
    if unsafe { (nt.cancel)(packet.as_raw_handle(), 0) } == STATUS_SUCCESS {
      let _ = inner.wait_table.remove(token);
      return;
    }
  }
  // A completion record is already queued, or the cancelled pipe read will
  // queue one, so the objects travel to the harvest that releases them.
  let Some(slot) = inner.wait_table.get_mut(token) else {
    return;
  };
  *slot = WaitSlot::Orphan {
    packet,
    target,
    pipe,
  };
}

/// Settles the wait futures dropped while `driver` was borrowed.
///
/// Only entries naming this loop are taken, so a release queued by another loop
/// of the same thread stays for its own turn. Entries of a loop that is gone
/// are released here instead of waiting for a turn that can never run.
pub(crate) fn drain_defer_wait(driver: &WinDriver) {
  let me = Rc::downgrade(driver.inner());
  let mut deferred_li = DEFER_WAIT_LI.with(|li| {
    let mut queue = li.0.borrow_mut();
    // This loop's entries are taken first, because during its own drop the
    // strong count is already zero while the port is still open.
    let (mine, rest): (Vec<DeferWait>, Vec<DeferWait>) = take(&mut *queue)
      .into_iter()
      .partition(|entry| entry.owner.ptr_eq(&me));
    let (live, dead): (Vec<DeferWait>, Vec<DeferWait>) = rest
      .into_iter()
      .partition(|entry| entry.owner.strong_count() > 0);
    *queue = live;
    // A pipe record of a loop that is gone can no longer report its
    // cancellation, so it is leaked instead of freeing an `OVERLAPPED` the
    // kernel may still write through.
    for entry in dead {
      if entry.pipe.is_some() {
        forget(entry);
      }
    }
    mine
  });
  if deferred_li.is_empty() {
    return;
  }
  let Ok(mut inner) = driver.inner().try_borrow_mut() else {
    // The cell became busy again; put the entries back for the next turn.
    DEFER_WAIT_LI.with(|li| li.0.borrow_mut().append(&mut deferred_li));
    return;
  };
  for entry in deferred_li {
    settle_dropped_wait(
      &mut inner,
      entry.token,
      entry.packet,
      entry.target,
      entry.pipe,
      entry.nt,
    );
  }
}

/// Turns `target` into one completion-port signal and awaits it.
///
/// `hold` keeps the waitable object alive across the wait, and `pipe` carries a
/// pending overlapped request whose `OVERLAPPED` must outlive the kernel
/// reference. Both are returned once the wait ends, so the caller can read the
/// final state of the object it kept.
async fn await_wait_packet(
  driver: &WinDriver,
  target: HANDLE,
  hold: Option<OwnedHandle>,
  pipe: Option<(HANDLE, Box<OVERLAPPED>)>,
) -> IoResult<(Option<OwnedHandle>, Option<Box<OVERLAPPED>>)> {
  let Some(nt) = nt_wait_api() else {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::Unsupported,
      TXT_NO_NT_WAIT,
    )));
  };
  let mut packet_raw: HANDLE = ptr::null_mut();
  // SAFETY: `packet_raw` is a writable out-parameter, the access mask matches
  // the one the ring bridge uses, and no object attributes are requested.
  let status = unsafe {
    (nt.create)(
      &raw mut packet_raw,
      GENERIC_READ | GENERIC_WRITE,
      ptr::null_mut(),
    )
  };
  if status < 0 {
    return Err(ntstatus_error(status));
  }
  if packet_raw.is_null() {
    return Err(gen_failure());
  }
  // SAFETY: the packet handle is fresh and owned by this function.
  let packet = unsafe { OwnedHandle::from_raw_handle(packet_raw) };
  let token = driver.inner().borrow_mut().wait_table.reserve();
  let mut signaled = 0u8;
  // SAFETY: every handle is live, the key context is an integer-shaped sentinel
  // and the packet context is an integer-shaped token, both without provenance;
  // `signaled` is a writable `BOOLEAN`.
  let status = unsafe {
    (nt.associate)(
      packet.as_raw_handle(),
      driver.iocp_raw(),
      target,
      without_provenance_mut(WAIT_PACKET_KEY),
      without_provenance_mut(token),
      0,
      0,
      &raw mut signaled,
    )
  };
  if status < 0 {
    let _ = driver.inner().borrow_mut().wait_table.remove(token);
    return Err(ntstatus_error(status));
  }
  if signaled != 0 {
    // The object was already signaled, so the association queues its completion
    // immediately. Remove that stale record before the packet closes, otherwise
    // the harvest would count a wake-up whose slot is already gone.
    // SAFETY: `packet` is a live wait completion packet owned by this function.
    let _ = unsafe { (nt.cancel)(packet.as_raw_handle(), 1) };
    let _ = driver.inner().borrow_mut().wait_table.remove(token);
    return Ok((hold, pipe.map(|(_, ov)| ov)));
  }
  let mut future = WaitPacketFuture {
    driver,
    nt,
    token,
    packet: Some(packet),
    target: hold,
    pipe,
    completed: false,
  };
  poll_fn(|cx| Pin::new(&mut future).poll(cx)).await?;
  Ok((future.target.take(), future.pipe.take().map(|(_, ov)| ov)))
}

// ---------------------------------------------------------------------------
// Directory watch
// ---------------------------------------------------------------------------

/// One in-flight directory read and the objects it references.
struct DirReadState {
  /// Buffer the kernel writes change records into.
  buf: Vec<u8>,
  /// Directory handle the read belongs to; held only to keep it open.
  _dir: Rc<OwnedHandle>,
}

/// Directory watch handle managed by one [`WinDriver`].
pub struct WinDirWatch {
  /// Open directory handle, shared with a pending read payload.
  dir: Rc<OwnedHandle>,
  /// Event classes requested by the caller.
  filter: WatchFilter,
  /// Windows notification mask derived from `filter`.
  mask: u32,
  /// Idempotent close flag.
  closed: Cell<bool>,
  /// Loop this watch belongs to.
  driver: Weak<RefCell<DriverInner>>,
  /// Two buffers rotated so a completed read is parsed while the next request
  /// can already use the other one.
  buf_pair: RefCell<[Option<Vec<u8>>; DIR_BUF_CNT]>,
  /// Index of the buffer the next read uses.
  active_idx: Cell<usize>,
}

impl WinDirWatch {
  /// Aborts any pending read and marks the watch closed exactly once.
  fn close_inner(&self) {
    if self.closed.replace(true) {
      return;
    }
    // SAFETY: the directory handle is live and a null overlapped pointer asks
    // the kernel to cancel every pending read of that handle.
    unsafe { CancelIoEx(self.dir.as_raw_handle(), ptr::null()) };
  }
}

impl Drop for WinDirWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

/// Maps a [`WatchFilter`] onto the Windows notification mask.
const fn filter_mask(filter: WatchFilter) -> u32 {
  let mut mask = 0u32;
  if filter.contains_create() || filter.contains_remove() || filter.contains_rename() {
    mask |= FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME;
  }
  if filter.contains_write() {
    mask |= FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
  }
  if filter.contains_attrib() {
    mask |= FILE_NOTIFY_CHANGE_ATTRIBUTES | FILE_NOTIFY_CHANGE_CREATION;
  }
  mask
}

/// Builds an overflow event that asks the caller to re-scan the directory.
#[inline]
fn overflow_event() -> DirEvent {
  DirEvent {
    kind: DirEventKind::Overflow,
    name: PathOwned::default(),
  }
}

/// Reads one little-endian `u32` from `byte_li` at `off`.
///
/// # Safety
///
/// The caller must prove `off + 4 <= byte_li.len()`.
#[inline]
unsafe fn read_u32(byte_li: &[u8], off: usize) -> u32 {
  // SAFETY: the proof above makes the four-byte read stay inside `byte_li`, and
  // `read_unaligned` accepts the buffer's byte alignment.
  unsafe { byte_li.as_ptr().add(off).cast::<u32>().read_unaligned() }
}

/// Decodes one UTF-16 entry name into an owned path.
fn decode_name(raw: &[u8]) -> PathOwned {
  let unit_cnt = raw.len() / 2;
  let mut unit_li = Vec::with_capacity(unit_cnt);
  for idx in 0..unit_cnt {
    // SAFETY: `raw` holds `unit_cnt` whole UTF-16 code units, so every read
    // stays inside it; `read_unaligned` accepts the byte alignment.
    unit_li.push(unsafe { raw.as_ptr().add(idx * 2).cast::<u16>().read_unaligned() });
  }
  let name = OsString::from_wide(&unit_li);
  PathOwned::from(name.as_os_str())
}

/// Maps one `FILE_ACTION` onto the contract event class.
fn action_kind(action: u32, filter: WatchFilter) -> Option<DirEventKind> {
  match action {
    FILE_ACTION_ADDED => Some(DirEventKind::Create),
    FILE_ACTION_REMOVED => Some(DirEventKind::Remove),
    FILE_ACTION_RENAMED_OLD_NAME => Some(DirEventKind::RenameFrom),
    FILE_ACTION_RENAMED_NEW_NAME => Some(DirEventKind::RenameTo),
    // `MODIFIED` covers both data and metadata, so an attribute-only filter
    // reports it as an attribute change.
    FILE_ACTION_MODIFIED if filter.contains_attrib() && !filter.contains_write() => {
      Some(DirEventKind::Attrib)
    }
    FILE_ACTION_MODIFIED => Some(DirEventKind::Write),
    _ => None,
  }
}

/// Parses the `FILE_NOTIFY_INFORMATION` chain of one completed directory read.
fn parse_notify(byte_li: &[u8], filter: WatchFilter, out_li: &mut Vec<DirEvent>) {
  let mut off = 0usize;
  while off + NOTIFY_NAME_OFF <= byte_li.len() {
    // SAFETY: the loop condition proves the 12-byte header of this record fits.
    let (next, action, name_len) = unsafe {
      (
        read_u32(byte_li, off),
        read_u32(byte_li, off + 4),
        read_u32(byte_li, off + 8) as usize,
      )
    };
    let name_off = off + NOTIFY_NAME_OFF;
    // A record whose name crosses the end of the buffer is malformed and ends
    // the chain instead of being partially decoded.
    let Some(name_end) = name_off.checked_add(name_len) else {
      break;
    };
    if name_len & 1 != 0 || name_end > byte_li.len() {
      break;
    }
    let name = decode_name(&byte_li[name_off..name_end]);
    if let Some(kind) = action_kind(action, filter) {
      out_li.push(DirEvent { kind, name });
    }
    if next == 0 {
      break;
    }
    let Some(next_off) = off.checked_add(next as usize) else {
      break;
    };
    // A forward-only chain cannot loop; a zero or backward step ends it.
    if next_off <= off {
      break;
    }
    off = next_off;
  }
}

// ---------------------------------------------------------------------------
// Raw descriptor helpers
// ---------------------------------------------------------------------------

/// Rejects a null, sentinel or unprobeable handle.
fn check_handle(handle: RawHandle) -> IoResult<()> {
  if handle.is_null() || handle == INVALID_HANDLE_VALUE {
    return Err(input_error(TXT_INVALID_WATCH));
  }
  let mut flag = 0u32;
  // SAFETY: `flag` is writable storage for one flag word, and probing a handle
  // only reads its flags without taking ownership.
  if unsafe { GetHandleInformation(handle, &raw mut flag) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Queries how many bytes a pipe holds without consuming them.
fn probe_pipe(handle: HANDLE) -> io::Result<u32> {
  let mut avail = 0u32;
  // SAFETY: `handle` is a live pipe, and a null buffer with a zero size asks
  // only for the available byte count, which `avail` receives.
  let ok = unsafe {
    PeekNamedPipe(
      handle,
      ptr::null_mut(),
      0,
      ptr::null_mut(),
      &raw mut avail,
      ptr::null_mut(),
    )
  };
  if ok == 0 {
    Err(io::Error::last_os_error())
  } else {
    Ok(avail)
  }
}

/// Classifies a pipe probe, or asks the caller to wait for more data.
fn pipe_ready(
  probe: io::Result<u32>,
  want_read: bool,
  want_write: bool,
) -> io::Result<Option<RawPollReady>> {
  match probe {
    Err(err) if is_pipe_gone(&err) => Ok(Some(RawPollReady {
      readable: want_read,
      writable: false,
      hup: true,
      err: false,
    })),
    Err(err) => Err(err),
    Ok(avail) if want_read && avail > 0 => Ok(Some(RawPollReady {
      readable: true,
      writable: false,
      hup: false,
      err: false,
    })),
    // A write-only probe needs no kernel wait: a pipe always accepts writes
    // until it is full, and a full pipe reports the wait through `Write`.
    Ok(_) if !want_read && want_write => Ok(Some(RawPollReady {
      readable: false,
      writable: true,
      hup: false,
      err: false,
    })),
    Ok(_) => Ok(None),
  }
}

/// Creates a private auto-reset event used as the wait target of a pipe read.
fn create_event() -> IoResult<OwnedHandle> {
  // SAFETY: a null attribute and name request a private auto-reset event.
  let raw = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
  if raw.is_null() {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: the event handle is fresh and adopted exactly once.
  Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

impl WinDriver {
  /// Wait completion packets this loop still owns.
  ///
  /// A cancelled watch reaches zero once the loop harvested the completion of
  /// its cancellation, so tests use it to prove no association leaked.
  pub fn wait_packet_cnt(&self) -> usize {
    self.inner().borrow().wait_table.len()
  }
}

// ---------------------------------------------------------------------------
// WatchDriver
// ---------------------------------------------------------------------------

impl WatchDriver for WinDriver {
  type DirWatch = WinDirWatch;
  type WatchRawHandle = RawHandle;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    if filter.is_empty() {
      return Err(input_error(TXT_EMPTY_FILTER));
    }
    let wide = path_wide_nul(path)?;
    // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the call,
    // the security attribute is null, and a fresh handle is returned or
    // `INVALID_HANDLE_VALUE` on failure.
    let raw = unsafe {
      CreateFileW(
        wide.as_ptr(),
        FILE_LIST_DIRECTORY,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        ptr::null(),
        OPEN_EXISTING,
        FILE_FLAG_OVERLAPPED | FILE_FLAG_BACKUP_SEMANTICS,
        ptr::null_mut(),
      )
    };
    if raw == INVALID_HANDLE_VALUE {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: the directory handle is fresh and adopted exactly once.
    let dir = Rc::new(unsafe { OwnedHandle::from_raw_handle(raw) });
    self.associate_handle(dir.as_raw_handle(), SLOT_COMPLETION_KEY)?;
    Ok(WinDirWatch {
      dir,
      filter,
      mask: filter_mask(filter),
      closed: Cell::new(false),
      driver: Rc::downgrade(self.inner()),
      buf_pair: RefCell::new([Some(vec![0u8; DIR_BUF_SIZE]), Some(vec![0u8; DIR_BUF_SIZE])]),
      active_idx: Cell::new(0),
    })
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    if watch.closed.get() {
      return Err(invalid_handle());
    }
    let Some(owner) = watch.driver.upgrade() else {
      return Err(invalid_handle());
    };
    if !Rc::ptr_eq(&owner, self.inner()) {
      return Err(input_error(TXT_FOREIGN_WATCH));
    }
    // The index is flipped before the wait, so a cancelled future never leaves
    // the next read reusing a buffer the kernel may still have written into.
    let idx = watch.active_idx.get();
    watch.active_idx.set(idx ^ 1);
    let buf = watch
      .buf_pair
      .borrow_mut()
      .get_mut(idx)
      .and_then(Option::take)
      // A previous cancelled read took this buffer to its orphan payload, so a
      // fresh one replaces it instead of failing the watch.
      .unwrap_or_else(|| vec![0u8; DIR_BUF_SIZE]);
    let mut state = Box::new(DirReadState {
      buf,
      _dir: Rc::clone(&watch.dir),
    });
    let handle = watch.dir.as_raw_handle();
    let (buf_ptr, len) = {
      let state_ref: &mut DirReadState = &mut state;
      (
        state_ref.buf.as_mut_ptr().cast::<c_void>(),
        state_ref.buf.len() as u32,
      )
    };
    let (key, ov) = self.alloc_slot(KIND_WATCH_DIR, 0);
    // SAFETY: `buf_ptr` names `len` writable bytes of the boxed payload that
    // stays alive until the completion, and `ov` is the overlay of the slot just
    // allocated. A null byte-count pointer is allowed for an overlapped read;
    // the count arrives with the completion. The handle is associated with this
    // loop's port, so an inline success still posts its record.
    let ok = unsafe {
      ReadDirectoryChangesW(
        handle,
        buf_ptr,
        len,
        0,
        watch.mask,
        ptr::null_mut(),
        ov,
        None,
      )
    };
    let outcome = if ok != 0 {
      Ok(0)
    } else {
      Err(IoError::from(io::Error::last_os_error()))
    };
    let ov_state = submit_ov_state(self, key, outcome, false);
    let (res, state) =
      OverlappedFuture::new(self, CancelTarget::Overlapped(handle), ov_state, state).await;
    let DirReadState { buf, .. } = *state;
    let before = out_li.len();
    let outcome = match res {
      // A full notification buffer reports success with no byte.
      Ok(0) => {
        out_li.push(overflow_event());
        Ok(())
      }
      Ok(got) => {
        parse_notify(&buf[..got.min(buf.len())], watch.filter, out_li);
        Ok(())
      }
      Err(err) if err.raw_os_error() == Some(ERROR_NOTIFY_ENUM_DIR as i32) => {
        out_li.push(overflow_event());
        Ok(())
      }
      Err(err) => Err(err),
    };
    // The buffer returns to the rotation before any error leaves this call, so
    // a later call always finds both slots ready.
    if let Some(slot) = watch.buf_pair.borrow_mut().get_mut(idx) {
      *slot = Some(buf);
    }
    outcome?;
    Ok(out_li.len() - before)
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    if pid == 0 {
      return Err(input_error(TXT_INVALID_WATCH));
    }
    // SAFETY: opens the target process without handle inheritance; a null
    // return reports failure and leaves nothing to close.
    let raw = unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: the process handle is fresh and adopted exactly once.
    let proc = unsafe { OwnedHandle::from_raw_handle(raw) };
    let (hold, _) = await_wait_packet(self, proc.as_raw_handle(), Some(proc), None).await?;
    let proc = hold.expect("the process handle returns with its wait");
    let mut code = 0u32;
    // SAFETY: the handle is `SYNCHRONIZE`d, so the process already exited and
    // `code` is writable storage for its exit code.
    if unsafe { GetExitCodeProcess(proc.as_raw_handle(), &raw mut code) } == 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    Ok(ProcExitStatus::Exited(code as i32))
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    check_handle(handle)?;
    let want_read = matches!(kind, RawPollKind::Read | RawPollKind::ReadWrite);
    let want_write = matches!(kind, RawPollKind::Write | RawPollKind::ReadWrite);
    // SAFETY: `handle` was probed above, and `GetFileType` only inspects it.
    let file_type = unsafe { GetFileType(handle) };
    if file_type == FILE_TYPE_PIPE {
      if let Some(ready) = pipe_ready(probe_pipe(handle), want_read, want_write)? {
        return Ok(ready);
      }
      // No byte is available and a read is requested, so a zero-byte overlapped
      // read turns data arrival, or the peer closing, into an event signal.
      let event = create_event()?;
      let mut ov = Box::new(OVERLAPPED::default());
      ov.hEvent = event.as_raw_handle();
      let mut got = 0u32;
      // SAFETY: a zero-length read with a null buffer only arms the wait,
      // `ov` carries the event that reports it, and the record outlives the
      // kernel reference until the await below returns.
      let ok = unsafe { ReadFile(handle, ptr::null_mut(), 0, &raw mut got, &raw mut *ov) };
      if ok != 0 {
        // A zero-byte overlapped read of an overlapped handle parks until data
        // arrives; completing inline without arming means the handle was opened
        // synchronously. Reporting "not readable" would make the caller spin at
        // full speed, so this is a definite, honest failure instead.
        return match probe_pipe(handle) {
          Ok(avail) if avail > 0 => Ok(RawPollReady {
            readable: true,
            writable: false,
            hup: false,
            err: false,
          }),
          Err(err) if is_pipe_gone(&err) => Ok(RawPollReady {
            readable: want_read,
            writable: false,
            hup: true,
            err: false,
          }),
          Err(err) => Err(err.into()),
          Ok(_) => Err(IoError::from(io::Error::new(
            io::ErrorKind::Unsupported,
            TXT_SYNC_PIPE,
          ))),
        };
      }
      let err = io::Error::last_os_error();
      if is_pipe_gone(&err) {
        return Ok(RawPollReady {
          readable: true,
          writable: false,
          hup: true,
          err: false,
        });
      }
      if err.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
        return Err(err.into());
      }
      let (_, ov) =
        await_wait_packet(self, event.as_raw_handle(), Some(event), Some((handle, ov))).await?;
      let ov = ov.expect("the overlapped request returns with its wait");
      let mut got = 0u32;
      // SAFETY: `ov` is the record the completed read was submitted with, and
      // `got` is writable; a zero wait only reads the recorded status.
      let done = unsafe { GetOverlappedResult(handle, &raw const *ov, &raw mut got, 0) };
      let hup = done == 0 && is_pipe_gone(&io::Error::last_os_error());
      return match probe_pipe(handle) {
        Ok(avail) => Ok(RawPollReady {
          readable: avail > 0 || hup,
          writable: false,
          hup,
          err: false,
        }),
        Err(err) if is_pipe_gone(&err) => Ok(RawPollReady {
          readable: want_read,
          writable: false,
          hup: true,
          err: false,
        }),
        Err(err) => Err(err.into()),
      };
    }
    // A synchronization handle such as an event, process or timer signals its
    // packet directly, so no overlapped request is needed.
    await_wait_packet(self, handle, None, None).await?;
    Ok(RawPollReady {
      readable: want_read,
      writable: want_write,
      hup: false,
      err: false,
    })
  }
}
