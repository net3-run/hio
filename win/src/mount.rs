#![cfg(all(target_os = "windows", feature = "watch"))]

//! Windows drive-volume mount table watch ([`MountWatchDriver`]).
//!
//! Windows exposes no mount table file to poll. The configuration manager owns
//! the authoritative volume-interface stream, so one `CM_Register_Notification`
//! registration on `GUID_DEVINTERFACE_VOLUME` feeds this loop instead of a
//! background thread. Its callback runs on a system thread and only posts a
//! [`MOUNT_NOTIFY_KEY`] record into the loop's completion port; the loop then
//! diffs a fresh `GetLogicalDriveStringsW` snapshot against the one the watch
//! observed last.
//!
//! # Stall bound of the snapshot
//!
//! [`snapshot_mount_li`] queries every volume synchronously on the event-loop
//! thread, both for the initial snapshot of [`MountWatchDriver::mount_watch_open`]
//! and for every notification of [`MountWatchDriver::mount_watch_next`]. On
//! local media each `GetVolumeInformationW` / `GetDiskFreeSpaceExW` /
//! `GetDiskFreeSpaceW` call answers in microseconds to low milliseconds, so a
//! whole snapshot stays well under one turn. On a stale or unreachable network
//! volume (SMB, WebDAV), however, the redirector blocks each query until its
//! own timeout expires, which costs seconds per dead volume, and while one
//! query runs the loop harvests no completion at all: every I/O completion,
//! wake and timer on this core stalls for that span. Deployments that can mount
//! network volumes must either tolerate those multi-second stalls or keep the
//! watch pointed at local media; removing the bound means moving the snapshot
//! through the file offload worker, which in turn needs an async
//! `mount_watch_open` in the `MountWatchDriver` trait.
//!
//! [`MountState`] reference-counts the open [`WinMountWatch`] handles: the
//! first handle registers the notification and the last one unregisters it, so
//! a driver that never watches the mount table also never loads `cfgmgr32.dll`.

use core::{ffi::c_void, mem::size_of};
use std::{
  cell::{Cell, RefCell},
  ffi::OsString,
  future::poll_fn,
  io,
  os::windows::ffi::OsStringExt,
  ptr::{self, null_mut, without_provenance_mut},
  rc::{Rc, Weak},
  sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering},
  },
  task::{Context, Poll, Waker},
};

use hio_slab::GenSlab;
use hio_trait::{
  IoError, IoResult, MountEvent, MountEventKind, MountWatchDriver, PathOwned, VolumeInfo,
  diff_mount_li, overflow_event,
};
use windows_sys::{
  Win32::{
    Foundation::{HANDLE, HMODULE},
    Storage::FileSystem::{
      GetDiskFreeSpaceExW, GetDiskFreeSpaceW, GetDriveTypeW, GetLogicalDriveStringsW,
      GetVolumeInformationW,
    },
    System::{
      IO::PostQueuedCompletionStatus,
      LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
      SystemServices::FILE_CASE_SENSITIVE_SEARCH,
      WindowsProgramming::{DRIVE_NO_ROOT_DIR, DRIVE_UNKNOWN},
    },
  },
  core::GUID,
  s, w,
};

use crate::{
  error::{input_error, invalid_handle, sym},
  iocp::{DriverInner, WinDriver},
  key::MOUNT_NOTIFY_KEY,
};

/// Message returned when a watch belongs to another driver.
const TXT_FOREIGN_WATCH: &str = "mount watch belongs to a different WinDriver";
/// Message returned when `cfgmgr32.dll` exposes no notification entry point.
const TXT_NO_CM: &str = "cfgmgr32.dll exposes no configuration manager notification call";

/// `CONFIGRET` value reporting success.
const CR_SUCCESS: u32 = 0;
/// `CM_NOTIFY_FILTER_TYPE` selecting a device-interface class filter.
const CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE: i32 = 0;
/// Wide units of the device-instance arm of the filter union.
const CM_INSTANCE_ID_WIDE_LEN: usize = 200;
/// Bytes of the Windows SDK `CM_NOTIFY_FILTER` record.
const CM_NOTIFY_FILTER_BYTE: usize = 16 + CM_INSTANCE_ID_WIDE_LEN * 2;

/// Attempts allowed while the logical drive list keeps growing under the scan.
const DRIVE_ENUM_TRY_CNT: usize = 4;
/// Wide units reserved for a filesystem type name.
///
/// The longest name the volume manager reports stays far below this bound, so a
/// long IFS name still leaves room for its terminating NUL and the diff never
/// compares a name the kernel truncated.
const FS_NAME_WIDE_LEN: usize = 64;
/// Preferred transfer block size reported when the cluster geometry is unknown.
const DEFAULT_BLOCK_BYTE: u64 = 4096;

/// `GUID_DEVINTERFACE_VOLUME` (`53F5630D-B6BF-11D0-94F2-00A0C91EFB8B`).
const GUID_DEVINTERFACE_VOLUME: GUID = GUID::from_u128(0x53F5_630D_B6BF_11D0_94F2_00A0_C91E_FB8B);

/// Configuration-manager notification handle.
type HcmNotification = *mut c_void;

/// Callback the configuration manager runs for every matching interface change.
type CmNotifyCallback =
  unsafe extern "system" fn(HcmNotification, *const c_void, i32, *const c_void, u32) -> u32;

/// Registers one notification filter and returns its handle.
type CmRegisterFn = unsafe extern "system" fn(
  *const CmNotifyFilter,
  *const c_void,
  CmNotifyCallback,
  *mut HcmNotification,
) -> u32;

/// Removes one notification registration.
type CmUnregisterFn = unsafe extern "system" fn(HcmNotification) -> u32;

/// Device-interface arm of the configuration-manager filter union.
#[repr(C)]
#[derive(Clone, Copy)]
struct CmDeviceInterfaceFilter {
  /// Interface class the registration follows.
  class_guid: GUID,
}

/// Payload of [`CmNotifyFilter`], sized like the Windows SDK union.
#[repr(C)]
#[derive(Clone, Copy)]
union CmFilterTarget {
  /// Device-interface class filter.
  device_interface: CmDeviceInterfaceFilter,
  /// Device-handle filter, unused by the volume watch.
  device_handle: HANDLE,
  /// Device-instance filter, unused by the volume watch.
  instance_id: [u16; CM_INSTANCE_ID_WIDE_LEN],
}

/// Device-interface registration filter (`CM_NOTIFY_FILTER`).
///
/// The SDK declares this record for every filter kind at once, so the union
/// keeps the device-instance arm's extent even though only the device-interface
/// arm is filled here. The configuration manager validates `cb_size`, so the
/// whole record has to be passed unchanged.
#[repr(C)]
#[derive(Clone, Copy)]
struct CmNotifyFilter {
  /// Size of this record, as the configuration manager validates it.
  cb_size: u32,
  /// Reserved filter flags.
  flag: u32,
  /// Kind of filter selected by [`Self::target`].
  filter_type: i32,
  /// Reserved field.
  reserved: u32,
  /// Filter payload selected by [`Self::filter_type`].
  target: CmFilterTarget,
}

// The filter is handed to the configuration manager by pointer, so its byte
// count must stay the one the Windows SDK validates.
const _: () = assert!(size_of::<CmNotifyFilter>() == CM_NOTIFY_FILTER_BYTE);

impl CmNotifyFilter {
  /// Builds a filter that follows volume device interfaces.
  fn volume_interface() -> Self {
    Self {
      cb_size: size_of::<Self>() as u32,
      flag: 0,
      filter_type: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
      reserved: 0,
      target: CmFilterTarget {
        device_interface: CmDeviceInterfaceFilter {
          class_guid: GUID_DEVINTERFACE_VOLUME,
        },
      },
    }
  }
}

/// `cfgmgr32.dll` entry points used by the mount watch.
struct CmApi {
  /// Registers one notification filter.
  register: CmRegisterFn,
  /// Removes one notification registration.
  unregister: CmUnregisterFn,
}

impl CmApi {
  /// Loads `cfgmgr32.dll` from the system directory and resolves both calls.
  fn load() -> Option<Self> {
    let name = w!("cfgmgr32.dll");
    // SAFETY: `name` is a NUL-terminated wide literal naming a system DLL, no
    // file is supplied, and the search is restricted to the system directory.
    let module: HMODULE = unsafe { LoadLibraryExW(name, null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
      return None;
    }
    // SAFETY: `cfgmgr32.dll` exports both calls with exactly the signatures
    // above, and the module stays loaded for the whole process.
    unsafe {
      Some(Self {
        register: sym(module, s!("CM_Register_Notification"))?,
        unregister: sym(module, s!("CM_Unregister_Notification"))?,
      })
    }
  }
}

/// Process-wide configuration-manager entry points.
static CM_API: OnceLock<Option<CmApi>> = OnceLock::new();

/// Process-wide configuration-manager entry points.
#[inline]
fn cm_api() -> Option<&'static CmApi> {
  CM_API.get_or_init(CmApi::load).as_ref()
}

/// State the system-thread callback may touch.
///
/// It carries no loop state: the callback only counts and posts, so the loop
/// stays the sole owner of every watch handle and snapshot.
struct MountNotifyCtx {
  /// Raw completion port the callback posts into.
  iocp: usize,
  /// Set once the registration is being removed, so late callbacks stop posting.
  closed: AtomicBool,
  /// Records the completion port accepted.
  post_cnt: AtomicU64,
  /// Records the completion port refused, which the loop reports as overflow.
  lost_cnt: AtomicU64,
}

/// One live volume-interface registration.
struct MountNotify {
  /// Handle returned by `CM_Register_Notification`.
  handle: HcmNotification,
  /// State shared with the callback.
  ctx: Arc<MountNotifyCtx>,
}

impl MountNotify {
  /// Registers the volume-interface notification of one loop.
  fn open(iocp: HANDLE) -> IoResult<Self> {
    let Some(api) = cm_api() else {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_NO_CM,
      )));
    };
    let ctx = Arc::new(MountNotifyCtx {
      iocp: iocp.addr(),
      closed: AtomicBool::new(false),
      post_cnt: AtomicU64::new(0),
      lost_cnt: AtomicU64::new(0),
    });
    let filter = CmNotifyFilter::volume_interface();
    let mut handle: HcmNotification = ptr::null_mut();
    let ctx_ptr = Arc::as_ptr(&ctx).cast::<c_void>();
    // SAFETY: `filter` is a fully initialized `CM_NOTIFY_FILTER` for the volume
    // interface class and outlives the call; `ctx_ptr` addresses a strong count
    // this struct keeps alive until unregistration; `handle` is a writable
    // out-parameter; and the callback has the documented signature.
    let code = unsafe {
      (api.register)(
        &raw const filter,
        ctx_ptr,
        mount_notify_callback,
        &raw mut handle,
      )
    };
    if code != CR_SUCCESS || handle.is_null() {
      return Err(IoError::from(io::Error::other(format!(
        "CM_Register_Notification failed with CONFIGRET {code}"
      ))));
    }
    Ok(Self { handle, ctx })
  }
}

impl Drop for MountNotify {
  fn drop(&mut self) {
    // The flag keeps a callback that is about to run from posting into a port
    // whose loop is already gone. `CM_Unregister_Notification` then waits for
    // every callback already running, so the context cannot outlive them.
    self.ctx.closed.store(true, AtomicOrdering::Release);
    if let Some(api) = cm_api() {
      // SAFETY: `handle` is the registration this struct owns, it is dropped
      // exactly once, and the call only removes that registration.
      unsafe { (api.unregister)(self.handle) };
    }
  }
}

/// Posts one completion record for every volume interface change.
///
/// The configuration manager runs this on a system thread. It only touches the
/// shared atomics and the completion port, so the loop thread remains the sole
/// owner of the watch table.
///
/// # Safety
///
/// The configuration manager calls this from its own notification thread, which
/// is the only caller. `context` must be the `Arc::as_ptr` handed to
/// `CM_Register_Notification`, and that registration must keep one strong count
/// alive until `CM_Unregister_Notification` returns. The temporary increment
/// below additionally keeps the context alive for a callback that races with
/// the removal, and unregistration waits for every callback already running
/// before it returns, so the `Arc::from_raw` below never outlives the
/// allocation. The body only touches the shared atomics and the completion
/// port, so it re-enters no loop and never unwinds across the FFI boundary.
unsafe extern "system" fn mount_notify_callback(
  _notify: HcmNotification,
  context: *const c_void,
  _action: i32,
  _event: *const c_void,
  _event_byte: u32,
) -> u32 {
  if context.is_null() {
    return 0;
  }
  // SAFETY: `context` is the `Arc::as_ptr` handed to `CM_Register_Notification`
  // and the registration keeps one strong count until it is unregistered. The
  // temporary increment also keeps the context alive for this callback if the
  // removal races with it.
  unsafe { Arc::increment_strong_count(context.cast::<MountNotifyCtx>()) };
  // SAFETY: the strong count was just incremented for this callback.
  let ctx = unsafe { Arc::from_raw(context.cast::<MountNotifyCtx>()) };
  if !ctx.closed.load(AtomicOrdering::Acquire) {
    // The reservation is published before the record can be harvested, so the
    // loop always observes its own post counted in `post_cnt`.
    ctx.post_cnt.fetch_add(1, AtomicOrdering::Release);
    // SAFETY: the port stays open while the registration is live, and the
    // record carries neither an overlapped pointer nor a payload the kernel
    // could retain.
    let ok = unsafe {
      PostQueuedCompletionStatus(
        without_provenance_mut(ctx.iocp),
        0,
        MOUNT_NOTIFY_KEY,
        ptr::null(),
      )
    };
    if ok == 0 {
      // The record never reached the port. Take the reservation back so the
      // next accepted post is not mistaken for a backlog, and report the drop
      // as a lost notification instead.
      ctx.post_cnt.fetch_sub(1, AtomicOrdering::Release);
      ctx.lost_cnt.fetch_add(1, AtomicOrdering::Release);
    }
  }
  0
}

// ---------------------------------------------------------------------------
// Drive snapshot
// ---------------------------------------------------------------------------

/// Enumerates the NUL-terminated root path of every logical drive.
fn logical_drive_root_li() -> IoResult<Vec<Vec<u16>>> {
  // SAFETY: a null buffer with a zero length only asks for the required size.
  let mut size = unsafe { GetLogicalDriveStringsW(0, ptr::null_mut()) };
  if size == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // A drive can appear between the sizing call and the fill call, in which case
  // the fill reports the larger size it now needs instead of writing. Retry a
  // bounded number of times so a churning device list cannot spin here.
  let mut try_cnt = 0usize;
  let buf = loop {
    let mut buf = vec![0u16; size as usize];
    // SAFETY: `buf` holds exactly the unit count the previous call asked for,
    // so the kernel writes at most that many units.
    let got = unsafe { GetLogicalDriveStringsW(size, buf.as_mut_ptr()) };
    if got == 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    if got < size {
      // A successful call reports the copied length without the final
      // terminator.
      buf.truncate(got as usize);
      break buf;
    }
    try_cnt += 1;
    if try_cnt >= DRIVE_ENUM_TRY_CNT {
      return Err(IoError::from(io::Error::other(
        "the logical drive list kept growing during enumeration",
      )));
    }
    size = got;
  };
  let mut root_li = Vec::new();
  let mut start = 0usize;
  for end in 0..=buf.len() {
    if end < buf.len() && buf[end] != 0 {
      continue;
    }
    if end > start {
      let mut root = buf[start..end].to_vec();
      root.push(0);
      root_li.push(root);
    }
    start = end + 1;
  }
  Ok(root_li)
}

/// Queries the preferred transfer block size of the volume at `root`.
fn block_size_byte(root: &[u16]) -> u64 {
  let mut per_cluster = 0u32;
  let mut per_sector = 0u32;
  let mut free_cnt = 0u32;
  let mut total_cnt = 0u32;
  // SAFETY: `root` is NUL-terminated, and every out-parameter is one writable
  // `u32` for the duration of the call.
  let ok = unsafe {
    GetDiskFreeSpaceW(
      root.as_ptr(),
      &raw mut per_cluster,
      &raw mut per_sector,
      &raw mut free_cnt,
      &raw mut total_cnt,
    )
  };
  if ok == 0 {
    return DEFAULT_BLOCK_BYTE;
  }
  let block_byte = u64::from(per_sector).saturating_mul(u64::from(per_cluster));
  if block_byte == 0 {
    DEFAULT_BLOCK_BYTE
  } else {
    block_byte
  }
}

/// Builds the mount event of one drive root, or skips a drive that is not ready.
///
/// A removable drive without media, an offline network share and a device that
/// disappeared mid-query all refuse the volume probe. Such a drive is simply
/// absent from the current snapshot, so the diff reports it as unmounted
/// instead of failing the whole scan.
fn mount_event_wide(root: &[u16]) -> Option<MountEvent> {
  // SAFETY: `root` is NUL-terminated and the call only inspects the path.
  let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
  if drive_type == DRIVE_UNKNOWN || drive_type == DRIVE_NO_ROOT_DIR {
    return None;
  }
  let mut fs_name = [0u16; FS_NAME_WIDE_LEN];
  let mut vol_flag = 0u32;
  // SAFETY: `root` is NUL-terminated, the volume-name, serial and component
  // outputs are optional and null, `vol_flag` is writable, and `fs_name` owns
  // the unit count passed for it.
  let info_ok = unsafe {
    GetVolumeInformationW(
      root.as_ptr(),
      ptr::null_mut(),
      0,
      ptr::null_mut(),
      ptr::null_mut(),
      &raw mut vol_flag,
      fs_name.as_mut_ptr(),
      FS_NAME_WIDE_LEN as u32,
    )
  };
  if info_ok == 0 {
    return None;
  }
  let mut avail_byte = 0u64;
  let mut total_byte = 0u64;
  let mut free_byte = 0u64;
  // SAFETY: `root` is NUL-terminated, and every out-parameter is one writable
  // `u64` for the duration of the call.
  let space_ok = unsafe {
    GetDiskFreeSpaceExW(
      root.as_ptr(),
      &raw mut avail_byte,
      &raw mut total_byte,
      &raw mut free_byte,
    )
  };
  if space_ok == 0 {
    return None;
  }
  let fs_len = fs_name
    .iter()
    .position(|&unit| unit == 0)
    .unwrap_or(FS_NAME_WIDE_LEN);
  // The enumeration stores one trailing NUL per root; the contract path drops it.
  let path_len = root.len().saturating_sub(1);
  let mount_point = PathOwned::from(OsString::from_wide(&root[..path_len]).as_os_str());
  Some(MountEvent {
    kind: MountEventKind::Mounted,
    mount_point,
    fs_type: String::from_utf16_lossy(&fs_name[..fs_len]),
    vol_info: VolumeInfo {
      case_insensitive: vol_flag & FILE_CASE_SENSITIVE_SEARCH == 0,
      block_size: block_size_byte(root),
      total_byte,
      avail_byte,
    },
  })
}

/// Sorts one snapshot by mount-point bytes and drops repeated drive strings.
///
/// The strict order lets [`diff_mount_li`] compare both snapshots in one linear
/// merge instead of indexing them through a hash table, and the dedup keeps
/// that order strict even if the volume enumeration reports one drive twice.
fn normalize_mount_li(out_li: &mut Vec<MountEvent>) {
  out_li.sort_by(|a, b| a.mount_point.as_bytes().cmp(b.mount_point.as_bytes()));
  out_li.dedup_by(|a, b| a.mount_point.as_bytes() == b.mount_point.as_bytes());
}

/// Captures the currently mounted drive volumes, sorted by mount-point bytes.
fn snapshot_mount_li() -> IoResult<Vec<MountEvent>> {
  let root_li = logical_drive_root_li()?;
  let mut out_li = Vec::with_capacity(root_li.len());
  for root in root_li {
    if let Some(event) = mount_event_wide(&root) {
      out_li.push(event);
    }
  }
  normalize_mount_li(&mut out_li);
  Ok(out_li)
}
// ---------------------------------------------------------------------------
// Loop-side watch table
// ---------------------------------------------------------------------------

/// One open mount watch waiting on the loop.
struct MountSlot {
  /// A notification arrived since the last poll.
  dirty: bool,
  /// Notification generation this watch observed last.
  seen_gen: u64,
  /// A notification was lost or several arrived behind one poll.
  missed: bool,
  /// Task waiting for the next notification.
  waker: Option<Waker>,
}

/// Mount watch handles and the shared volume notification of one loop.
pub(crate) struct MountState {
  /// Dense generation-tagged slot of every open watch.
  slab: GenSlab<MountSlot>,
  /// Live registration, present while at least one watch is open.
  notify: Option<MountNotify>,
  /// Notifications this loop harvested.
  generation: u64,
  /// Accepted posts this loop already accounted for.
  post_seen: u64,
  /// Refused posts this loop already accounted for.
  lost_seen: u64,
}

impl MountState {
  /// Creates a table without a registration.
  pub(crate) fn new() -> Self {
    Self {
      slab: GenSlab::new(),
      notify: None,
      generation: 0,
      post_seen: 0,
      lost_seen: 0,
    }
  }

  /// Opens the volume notification when this is the first watch.
  fn ensure_notify(&mut self, iocp: HANDLE) -> IoResult<()> {
    if self.notify.is_none() {
      self.notify = Some(MountNotify::open(iocp)?);
      self.post_seen = 0;
      self.lost_seen = 0;
    }
    Ok(())
  }

  /// Takes the volume notification once the last watch disappeared.
  ///
  /// The registration is handed back instead of being dropped here, so the
  /// caller can drop it after releasing `RefMut<DriverInner>` and
  /// `CM_Unregister_Notification` never runs while the loop cell is borrowed.
  fn release_if_idle(&mut self) -> Option<MountNotify> {
    if self.slab.is_empty() {
      self.notify.take()
    } else {
      None
    }
  }

  /// Reserves one identifier in [`MountSlot`] state.
  fn alloc_id(&mut self) -> usize {
    let key = self.slab.insert(MountSlot {
      dirty: false,
      seen_gen: self.generation,
      missed: false,
      waker: None,
    });
    GenSlab::<MountSlot>::to_usize(key).expect("a 64-bit handle holds the whole slot key")
  }

  /// Removes the slot of `id` and returns it.
  #[inline]
  fn remove(&mut self, id: usize) -> Option<MountSlot> {
    self.slab.remove(GenSlab::<MountSlot>::from_usize(id))
  }

  /// Detaches the slot of `id` and releases the registration when it was last.
  ///
  /// Both values are handed back instead of being dropped here: the caller
  /// drops them after releasing the loop cell, so neither the slot waker nor
  /// `CM_Unregister_Notification` runs while the driver is borrowed.
  fn close(&mut self, id: usize) -> (Option<Waker>, Option<MountNotify>) {
    let waker = self.remove(id).and_then(|mut slot| slot.waker.take());
    (waker, self.release_if_idle())
  }

  /// Open watch handles this loop owns.
  #[inline]
  fn watch_cnt(&self) -> usize {
    self.slab.len()
  }

  /// Whether this loop holds a live volume notification registration.
  #[inline]
  fn is_active(&self) -> bool {
    self.notify.is_some()
  }

  /// Marks `id` as awaiting another snapshot after a failed scan.
  fn mark_dirty(&mut self, id: usize) {
    if let Some(slot) = self.slab.get_mut(GenSlab::<MountSlot>::from_usize(id)) {
      slot.dirty = true;
    }
  }

  /// Records one harvested notification and raises every waiter.
  pub(crate) fn on_notify(&mut self, out_waker_li: &mut Vec<Waker>) {
    self.generation = self.generation.wrapping_add(1);
    let (posted, lost) = self.notify.as_ref().map_or((0, 0), |notify| {
      (
        notify.ctx.post_cnt.load(AtomicOrdering::Acquire),
        notify.ctx.lost_cnt.load(AtomicOrdering::Acquire),
      )
    });
    // Every accepted post becomes one record, so more accepted posts than the
    // one being harvested means further records are already queued behind it:
    // the watch has fallen behind this burst. A refused post is a dropped
    // record, which is an overflow by itself.
    let backlog = posted.wrapping_sub(self.post_seen);
    let missed = lost != self.lost_seen || backlog > 1;
    self.post_seen = posted;
    self.lost_seen = lost;
    for slot in self.slab.iter_mut().map(|(_, slot)| slot) {
      slot.dirty = true;
      if missed {
        slot.missed = true;
      }
      if let Some(waker) = slot.waker.take() {
        out_waker_li.push(waker);
      }
    }
  }

  /// Consumes one pending notification of `id`, reporting whether it overflowed.
  ///
  /// `None` means the watch has nothing to diff, which is also what a vanished
  /// slot reports.
  fn take_notify(&mut self, id: usize) -> Option<bool> {
    let slot = self.slab.get_mut(GenSlab::<MountSlot>::from_usize(id))?;
    if !slot.dirty {
      return None;
    }
    slot.dirty = false;
    let delta = self.generation.wrapping_sub(slot.seen_gen);
    slot.seen_gen = self.generation;
    let missed = slot.missed || delta > 1;
    slot.missed = false;
    Some(missed)
  }

  /// Installs the waker of `id`, returning the replaced one.
  ///
  /// `None` means the slot vanished before the poll, which the caller reports
  /// as a closed handle.
  fn set_waker(&mut self, id: usize, waker: Waker) -> Option<Option<Waker>> {
    let slot = self.slab.get_mut(GenSlab::<MountSlot>::from_usize(id))?;
    Some(slot.waker.replace(waker))
  }

  /// Clears the waker of `id` if it is still `mine`.
  fn clear_waker_if(&mut self, id: usize, mine: &Waker) -> Option<Waker> {
    let slot = self.slab.get_mut(GenSlab::<MountSlot>::from_usize(id))?;
    if slot.waker.as_ref().is_some_and(|cur| cur.will_wake(mine)) {
      slot.waker.take()
    } else {
      None
    }
  }
}

/// Clears the waker of a cancelled [`MountWatchDriver::mount_watch_next`].
struct MountWaitGuard<'a> {
  /// Loop that owns the slot.
  driver: &'a WinDriver,
  /// Watch identifier this future installed a waker for.
  id: usize,
  /// Waker this future installed, if the wait parked.
  waker: Option<Waker>,
}

impl Drop for MountWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(mine) = self.waker.take() else {
      return;
    };
    let stale = if let Ok(mut inner) = self.driver.inner().try_borrow_mut() {
      inner.mount.clear_waker_if(self.id, &mine)
    } else {
      None
    };
    drop(stale);
  }
}

/// Handle watching the Windows drive-volume mount table on one [`WinDriver`].
pub struct WinMountWatch {
  /// Identifier inside [`MountState`].
  id: usize,
  /// Idempotent close flag.
  closed: Cell<bool>,
  /// Loop this watch belongs to.
  driver: Weak<RefCell<DriverInner>>,
  /// Sorted snapshot the last delivered event batch was diffed against.
  prev_li: RefCell<Vec<MountEvent>>,
}

impl WinMountWatch {
  /// Detaches this watch and unregisters the notification with the last handle.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(inner_rc) = self.driver.upgrade() else {
      self.closed.set(true);
      return;
    };
    // The flag is set only once the cleanup actually ran, so a transient borrow
    // conflict leaves the watch open and its registration alive for a later
    // close or for the loop shutdown instead of silently orphaning both.
    let cleanup = match inner_rc.try_borrow_mut() {
      Ok(mut inner) => {
        self.closed.set(true);
        Some(inner.mount.close(self.id))
      }
      Err(_) => None,
    };
    drop(inner_rc);
    if let Some((stale_waker, notify)) = cleanup {
      drop(stale_waker);
      drop(notify);
    }
  }
}

impl Drop for WinMountWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

impl WinDriver {
  /// Mount watch handles this loop currently owns.
  pub fn mount_watch_cnt(&self) -> usize {
    self.inner().borrow().mount.watch_cnt()
  }

  /// Whether this loop holds a live volume-interface notification.
  pub fn mount_notify_active(&self) -> bool {
    self.inner().borrow().mount.is_active()
  }

  /// Polls the mount notification of `watch` and installs its waker when idle.
  fn poll_mount_notify(
    &self,
    watch: &WinMountWatch,
    cx: &mut Context<'_>,
    wait_guard: &mut MountWaitGuard<'_>,
  ) -> Poll<IoResult<bool>> {
    if watch.closed.get() {
      return Poll::Ready(Err(invalid_handle()));
    }
    let Some(owner) = watch.driver.upgrade() else {
      return Poll::Ready(Err(invalid_handle()));
    };
    if !Rc::ptr_eq(&owner, self.inner()) {
      return Poll::Ready(Err(input_error(TXT_FOREIGN_WATCH)));
    }
    let mut stale_waker = None;
    let mut stale_guard_waker = None;
    let outcome = {
      let mut inner = self.inner().borrow_mut();
      match inner.mount.take_notify(watch.id) {
        Some(missed) => Poll::Ready(Ok(missed)),
        None => {
          let next_waker = cx.waker().clone();
          // The guard waker replaced here leaves the borrow too: its destructor
          // may re-enter the driver.
          stale_guard_waker = wait_guard.waker.replace(next_waker.clone());
          match inner.mount.set_waker(watch.id, next_waker) {
            Some(prev_waker) => {
              stale_waker = prev_waker;
              Poll::Pending
            }
            None => Poll::Ready(Err(invalid_handle())),
          }
        }
      }
    };
    drop(stale_waker);
    drop(stale_guard_waker);
    outcome
  }
}

impl MountWatchDriver for WinDriver {
  type MountWatch = WinMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let iocp = self.iocp_raw();
    let id = {
      let mut inner = self.inner().borrow_mut();
      inner.mount.ensure_notify(iocp)?;
      inner.mount.alloc_id()
    };
    // The initial snapshot follows the registration, so a change that lands
    // while it runs marks the new slot dirty and is re-examined by the first
    // `mount_watch_next` instead of being lost between the two calls. The
    // snapshot queries run synchronously; see the module doc for the stall
    // bound on network volumes.
    let prev_li = match snapshot_mount_li() {
      Ok(event_li) => event_li,
      Err(err) => {
        // The slot was allocated but never polled, so the cleanup only has to
        // release it; any registration still leaves the loop cell before it
        // unregisters.
        let cleanup = {
          let mut inner = self.inner().borrow_mut();
          inner.mount.close(id)
        };
        drop(cleanup);
        return Err(err);
      }
    };
    Ok(WinMountWatch {
      id,
      closed: Cell::new(false),
      driver: Rc::downgrade(self.inner()),
      prev_li: RefCell::new(prev_li),
    })
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
  ) -> IoResult<usize> {
    loop {
      let mut wait_guard = MountWaitGuard {
        driver: self,
        id: watch.id,
        waker: None,
      };
      let missed = poll_fn(|cx| self.poll_mount_notify(watch, cx, &mut wait_guard)).await?;
      drop(wait_guard);
      // Synchronous kernel queries; see the module doc for the stall bound.
      let snap = match snapshot_mount_li() {
        Ok(event_li) => event_li,
        Err(err) => {
          // The notification was consumed without a snapshot, so the slot owes
          // another attempt before it parks again.
          if let Ok(mut inner) = self.inner().try_borrow_mut() {
            inner.mount.mark_dirty(watch.id);
          }
          return Err(err);
        }
      };
      let mut prev_guard = watch.prev_li.borrow_mut();
      let before = out_li.len();
      if missed {
        out_li.push(overflow_event());
      }
      diff_mount_li(prev_guard.as_slice(), &snap, out_li);
      *prev_guard = snap;
      if out_li.len() == before {
        continue;
      }
      return Ok(out_li.len() - before);
    }
  }

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    snapshot_mount_li()
  }
}

#[cfg(test)]
#[path = "../tests/unit/mount.rs"]
mod test;
