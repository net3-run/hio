//! Pure in-memory hierarchical file system with inodes, links and range locks.

use std::{
  io,
  path::{Path, PathBuf},
};

use hio_trait::{
  Advise, BulkDirEntry, DirEntry, FileStat, IoError, IoResult, OpenOpt, PathOwned, VolumeInfo,
};
use ihash::{HashMap, HashMapExt};

use crate::error::err;

/// Normalized path of the file-system root.
const ROOT: &[u8] = b"/";
/// File mode mask for simulated regular files.
const MODE_FILE: u32 = 0o100_644;
/// File mode mask for simulated directories.
const MODE_DIR: u32 = 0o040_755;
/// File mode mask for simulated symbolic links.
const MODE_SYMLINK: u32 = 0o120_777;

/// A missing entry.
const TXT_NOT_FOUND: &str = "entry not found";
/// A path component that should be a directory is a file.
const TXT_NOT_DIR: &str = "path component is not a directory";
/// A directory was used where a file was expected.
const TXT_IS_DIR: &str = "path is a directory";
/// A directory operation found a non-empty directory.
const TXT_NOT_EMPTY: &str = "directory is not empty";
/// Unbuffered access was requested but the backend refuses it.
const TXT_NO_DIRECT: &str = "unbuffered access unsupported";
/// Offset or length does not fit the address space.
const TXT_TOO_LARGE: &str = "file range does not fit the address space";
/// Access mode was not granted at open time.
const TXT_NO_ACCESS: &str = "access mode not granted at open time";
/// A rename would move a directory below itself.
const TXT_BAD_RENAME: &str = "cannot move a directory below itself";
/// Target path is not a symbolic link.
const TXT_NOT_SYMLINK: &str = "entry is not a symbolic link";
/// A symbolic link chain ran past the single resolved level.
const TXT_LINK_CHAIN: &str = "symbolic link chain is deeper than one level";

/// Normalizes a path to an absolute slash-separated form.
///
/// The bytes are processed raw: a real backend accepts any `OsStr`, so the
/// mock neither requires UTF-8 nor rewrites a file name. On Windows both
/// slashes are separators, exactly as the real backend treats them, because
/// `Path::join` emits `\` there.
pub(crate) fn normalize(path: &Path) -> IoResult<Vec<u8>> {
  normalize_raw(path.as_os_str().as_encoded_bytes())
}

/// Whether `byte` separates path components on this host.
#[inline]
const fn is_sep(byte: u8) -> bool {
  byte == b'/' || (cfg!(windows) && byte == b'\\')
}

/// Normalizes raw path bytes to an absolute slash-separated form.
fn normalize_raw(raw: &[u8]) -> IoResult<Vec<u8>> {
  let mut seg_li: Vec<&[u8]> = Vec::new();
  for seg in raw.split(|&byte| is_sep(byte)) {
    match seg {
      b"" | b"." => {}
      b".." => {
        seg_li.pop();
      }
      other => seg_li.push(other),
    }
  }
  if seg_li.is_empty() {
    return Ok(ROOT.to_vec());
  }
  let mut out = Vec::with_capacity(raw.len() + 1);
  for seg in seg_li {
    out.push(b'/');
    out.extend_from_slice(seg);
  }
  Ok(out)
}

/// Parent directory of a normalized path.
fn parent_of(path: &[u8]) -> &[u8] {
  match path.iter().rposition(|&byte| byte == b'/') {
    None | Some(0) => ROOT,
    Some(idx) => &path[..idx],
  }
}

/// Content and POSIX metadata of one simulated regular file inode.
#[derive(Default)]
struct MockInode {
  data: Vec<u8>,
  birthtime_ns: i64,
  mtime_ns: i64,
  atime_ns: i64,
  ctime_ns: i64,
  mode: u32,
  nlink: u64,
}

impl MockInode {
  fn new(now_ns: i64) -> Self {
    Self {
      data: Vec::new(),
      birthtime_ns: now_ns,
      mtime_ns: now_ns,
      atime_ns: now_ns,
      ctime_ns: now_ns,
      mode: MODE_FILE,
      nlink: 1,
    }
  }
}

/// Directory or symbolic-link node metadata.
#[derive(Clone)]
struct MetaStamp {
  ino: u64,
  birthtime_ns: i64,
  mtime_ns: i64,
  atime_ns: i64,
  ctime_ns: i64,
}

impl MetaStamp {
  fn new(ino: u64, now_ns: i64) -> Self {
    Self {
      ino,
      birthtime_ns: now_ns,
      mtime_ns: now_ns,
      atime_ns: now_ns,
      ctime_ns: now_ns,
    }
  }
}

/// One node of the in-memory tree.
enum MockNode {
  File(u64),
  Dir(MetaStamp),
  Symlink { meta: MetaStamp, target: PathBuf },
}

impl MockNode {
  #[inline]
  fn is_dir(&self) -> bool {
    matches!(self, Self::Dir(_))
  }
}

/// Active byte-range advisory lock held by an open handle.
#[derive(Clone, Copy)]
struct ByteLock {
  file_id: u64,
  start: u64,
  end: u64,
  exclusive: bool,
}

/// One open file handle.
struct MockHandle {
  ino: u64,
  opt: OpenOpt,
  sync_cnt: u64,
  advise_li: Vec<(u64, u64, Advise)>,
}

/// File handle returned by [`hio_trait::FsDriver::file_open`].
#[derive(Debug)]
pub struct MockFile {
  pub(crate) id: u64,
}

/// In-memory file system with deterministic directory ordering, links and locks.
pub(crate) struct MockFs {
  next_ino: u64,
  next_raw: u64,
  node_map: HashMap<Vec<u8>, MockNode>,
  inode_map: HashMap<u64, MockInode>,
  handle_li: Vec<Option<MockHandle>>,
  raw_map: HashMap<u64, u64>,
  lock_map: HashMap<u64, Vec<ByteLock>>,
  now_ns: i64,
  direct_io: bool,
  birth_time_supported: bool,
  vol_info: VolumeInfo,
}

impl MockFs {
  /// Creates a file system holding only the root directory.
  pub(crate) fn new() -> Self {
    let mut node_map = HashMap::new();
    node_map.insert(ROOT.to_vec(), MockNode::Dir(MetaStamp::new(2, 0)));
    Self {
      next_ino: 3,
      next_raw: 100,
      node_map,
      inode_map: HashMap::new(),
      handle_li: Vec::new(),
      raw_map: HashMap::new(),
      lock_map: HashMap::new(),
      now_ns: 0,
      direct_io: false,
      birth_time_supported: true,
      vol_info: VolumeInfo {
        case_insensitive: false,
        block_size: 4096,
        total_byte: 1024 * 1024 * 1024,
        avail_byte: 512 * 1024 * 1024,
      },
    }
  }

  fn alloc_ino(&mut self) -> u64 {
    let ino = self.next_ino;
    self.next_ino = self.next_ino.wrapping_add(1).max(3);
    ino
  }

  /// Updates the time stamped on files written after this call.
  #[inline]
  pub(crate) fn set_now_ns(&mut self, now_ns: u64) {
    self.now_ns = i64::try_from(now_ns).unwrap_or(i64::MAX);
  }

  /// Selects whether [`OpenOpt::direct`] is honoured.
  #[inline]
  pub(crate) fn set_direct_io(&mut self, enabled: bool) {
    self.direct_io = enabled;
  }

  /// Whether [`OpenOpt::direct`] is honoured.
  #[inline]
  pub(crate) fn direct_io_enabled(&self) -> bool {
    self.direct_io
  }

  /// Controls whether simulated stats expose `birthtime_ns`.
  #[inline]
  pub(crate) fn set_birth_time_supported(&mut self, supported: bool) {
    self.birth_time_supported = supported;
  }

  /// Replaces simulated volume capability info returned by `fs_volume_info`.
  #[inline]
  pub(crate) fn set_volume_info(&mut self, info: VolumeInfo) {
    self.vol_info = info;
  }

  /// Returns simulated volume capability info.
  #[inline]
  pub(crate) fn volume_info(&self) -> VolumeInfo {
    self.vol_info
  }

  /// Resolves an open handle.
  fn handle(&self, id: u64) -> IoResult<&MockHandle> {
    self
      .handle_li
      .get(id as usize)
      .and_then(Option::as_ref)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))
  }

  /// Resolves an open handle for mutation.
  fn handle_mut(&mut self, id: u64) -> IoResult<&mut MockHandle> {
    self
      .handle_li
      .get_mut(id as usize)
      .and_then(Option::as_mut)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))
  }

  /// Rejects a parent that is missing or not a directory.
  fn ensure_parent(&self, path: &[u8]) -> IoResult<()> {
    match self.node_map.get(parent_of(path)) {
      Some(MockNode::Dir(_)) => Ok(()),
      Some(_) => Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
      None => Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
  }

  fn push_handle(&mut self, ino: u64, opt: OpenOpt) -> u64 {
    let id = self.handle_li.len() as u64;
    self.handle_li.push(Some(MockHandle {
      ino,
      opt,
      sync_cnt: 0,
      advise_li: Vec::new(),
    }));
    id
  }

  /// Registers a raw transferable file handle for testing [`FsExtDriver::file_from_raw`].
  pub(crate) fn register_raw_file(&mut self, path: &Path, opt: OpenOpt) -> IoResult<u64> {
    let file_id = self.file_open(path, opt)?;
    let ino = self.handle(file_id)?.ino;
    let _ = self.file_close(file_id);
    let raw = self.next_raw;
    self.next_raw = self.next_raw.wrapping_add(1).max(100);
    self.raw_map.insert(raw, ino);
    Ok(raw)
  }

  /// Adopts ownership of `raw` without leaving the descriptor in the transferable map.
  pub(crate) fn file_from_raw(&mut self, raw: u64) -> IoResult<u64> {
    let Some(ino) = self.raw_map.remove(&raw) else {
      return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND));
    };
    if !self.inode_map.contains_key(&ino) {
      return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND));
    }
    let opt = OpenOpt {
      read: true,
      write: true,
      ..OpenOpt::new()
    };
    Ok(self.push_handle(ino, opt))
  }

  /// Follows one symlink level of a normalized path.
  ///
  /// A relative target resolves against the directory holding the link, like a
  /// POSIX kernel does on open. One level only keeps the traversal loop-free
  /// and matches the rest of the mock's link simulation.
  fn follow_link(&self, path: &[u8]) -> IoResult<Vec<u8>> {
    let Some(MockNode::Symlink { target, .. }) = self.node_map.get(path) else {
      return Ok(path.to_vec());
    };
    let raw = target.as_os_str().as_encoded_bytes();
    let joined = if raw.first() == Some(&b'/') {
      raw.to_vec()
    } else {
      // A relative target resolves against the parent of the link itself.
      let mut joined = parent_of(path).to_vec();
      joined.push(b'/');
      joined.extend_from_slice(raw);
      joined
    };
    normalize_raw(&joined)
  }

  /// Opens or creates `path`, resolving one symlink level on the way in.
  pub(crate) fn file_open(&mut self, path: &Path, opt: OpenOpt) -> IoResult<u64> {
    if opt.direct && !self.direct_io_enabled() {
      return Err(err(io::ErrorKind::Unsupported, TXT_NO_DIRECT));
    }
    let path = normalize(path)?;
    let path = self.follow_link(&path)?;
    if self.node_map.get(&path).is_some_and(MockNode::is_dir) {
      return Err(err(io::ErrorKind::IsADirectory, TXT_IS_DIR));
    }
    let ino = match self.node_map.get(&path) {
      Some(MockNode::File(existing_ino)) => {
        let existing_ino = *existing_ino;
        if opt.create_new {
          return Err(IoError::from(io::Error::from(io::ErrorKind::AlreadyExists)));
        }
        if opt.truncate {
          let now_ns = self.now_ns;
          if let Some(inode) = self.inode_map.get_mut(&existing_ino) {
            inode.data.clear();
            inode.mtime_ns = now_ns;
            inode.ctime_ns = now_ns;
          }
        }
        existing_ino
      }
      Some(MockNode::Dir(_)) => return Err(err(io::ErrorKind::IsADirectory, TXT_IS_DIR)),
      // Only a link chain past the single resolved level can land here.
      Some(MockNode::Symlink { .. }) => {
        return Err(err(io::ErrorKind::InvalidInput, TXT_LINK_CHAIN));
      }
      None => {
        if !opt.create && !opt.create_new {
          return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND));
        }
        self.ensure_parent(&path)?;
        let new_ino = self.alloc_ino();
        let inode = MockInode::new(self.now_ns);
        self.inode_map.insert(new_ino, inode);
        self.node_map.insert(path, MockNode::File(new_ino));
        new_ino
      }
    };
    Ok(self.push_handle(ino, opt))
  }

  /// Reads up to `len` bytes at `off` from the file behind `file_id`.
  pub(crate) fn read_range(&self, file_id: u64, off: u64, len: u64) -> IoResult<Vec<u8>> {
    let handle = self.handle(file_id)?;
    if !handle.opt.read {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_NO_ACCESS));
    }
    let inode = self
      .inode_map
      .get(&handle.ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    let start =
      usize::try_from(off).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let want = usize::try_from(len).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    if start >= inode.data.len() {
      return Ok(Vec::new());
    }
    let end = start.saturating_add(want).min(inode.data.len());
    Ok(inode.data[start..end].to_vec())
  }

  /// Writes `data` at `off` (or at the end for an append handle).
  pub(crate) fn file_write_at(&mut self, file_id: u64, off: u64, data: &[u8]) -> IoResult<usize> {
    let handle = self.handle(file_id)?;
    if !handle.opt.write {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_NO_ACCESS));
    }
    let append = handle.opt.append;
    let ino = handle.ino;
    let now_ns = self.now_ns;
    let inode = self
      .inode_map
      .get_mut(&ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    let start = if append {
      inode.data.len()
    } else {
      usize::try_from(off).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?
    };
    let end = start
      .checked_add(data.len())
      .ok_or_else(|| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    if inode.data.len() < end {
      inode.data.resize(end, 0);
    }
    inode.data[start..end].copy_from_slice(data);
    inode.mtime_ns = now_ns;
    inode.ctime_ns = now_ns;
    Ok(data.len())
  }

  /// Records one durability flush.
  pub(crate) fn file_sync(&mut self, file_id: u64) -> IoResult<()> {
    self.handle_mut(file_id)?.sync_cnt += 1;
    Ok(())
  }

  /// Truncates or zero-extends a file.
  pub(crate) fn file_set_len(&mut self, file_id: u64, len: u64) -> IoResult<()> {
    let handle = self.handle(file_id)?;
    if !handle.opt.write {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_NO_ACCESS));
    }
    let ino = handle.ino;
    let now_ns = self.now_ns;
    let len = usize::try_from(len).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let inode = self
      .inode_map
      .get_mut(&ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    inode.data.resize(len, 0);
    inode.mtime_ns = now_ns;
    inode.ctime_ns = now_ns;
    Ok(())
  }

  /// Reserves capacity for `off + len` bytes without changing the length.
  pub(crate) fn file_alloc(&mut self, file_id: u64, off: u64, len: u64) -> IoResult<()> {
    let handle = self.handle(file_id)?;
    if !handle.opt.write {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_NO_ACCESS));
    }
    let ino = handle.ino;
    let need = off
      .checked_add(len)
      .ok_or_else(|| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let need =
      usize::try_from(need).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let inode = self
      .inode_map
      .get_mut(&ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    if need > inode.data.capacity() {
      inode.data.reserve_exact(need - inode.data.len());
    }
    Ok(())
  }

  /// Records an access-pattern hint.
  pub(crate) fn file_advise(
    &mut self,
    file_id: u64,
    off: u64,
    len: u64,
    mode: Advise,
  ) -> IoResult<()> {
    self.handle_mut(file_id)?.advise_li.push((off, len, mode));
    Ok(())
  }

  /// Metadata of an open file.
  pub(crate) fn file_stat(&self, file_id: u64) -> IoResult<FileStat> {
    let handle = self.handle(file_id)?;
    let inode = self
      .inode_map
      .get(&handle.ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    Ok(FileStat {
      size: inode.data.len() as u64,
      is_file: true,
      is_dir: false,
      mtime_ns: inode.mtime_ns,
      birthtime_ns: self.birth_time_supported.then_some(inode.birthtime_ns),
      atime_ns: inode.atime_ns,
      ctime_ns: inode.ctime_ns,
      ino: handle.ino,
      mode: inode.mode,
      nlink: inode.nlink,
    })
  }

  /// Releases one handle and cleans up its held range locks.
  pub(crate) fn file_close(&mut self, file_id: u64) -> IoResult<()> {
    let slot = self
      .handle_li
      .get_mut(file_id as usize)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    let handle = slot
      .take()
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    if let Some(lock_li) = self.lock_map.get_mut(&handle.ino) {
      lock_li.retain(|entry| entry.file_id != file_id);
      if lock_li.is_empty() {
        self.lock_map.remove(&handle.ino);
      }
    }
    drop(handle);
    Ok(())
  }

  /// Validates handle/range and checks byte-range advisory lock contention.
  pub(crate) fn file_try_lock_range(
    &mut self,
    file_id: u64,
    off: u64,
    len: u64,
    exclusive: bool,
    force_conflict: bool,
  ) -> IoResult<bool> {
    let ino = self.handle(file_id)?.ino;
    let end = if len == 0 {
      u64::MAX
    } else {
      off
        .checked_add(len)
        .ok_or_else(|| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?
    };
    if force_conflict {
      return Ok(false);
    }
    let lock_li = self.lock_map.entry(ino).or_default();
    let conflict = lock_li.iter().any(|existing| {
      existing.file_id != file_id
        && existing.start < end
        && off < existing.end
        && (existing.exclusive || exclusive)
    });
    if conflict {
      return Ok(false);
    }
    lock_li.push(ByteLock {
      file_id,
      start: off,
      end,
      exclusive,
    });
    Ok(true)
  }

  /// Releases any advisory lock held by `file_id` overlapping `[off, off + len)`.
  pub(crate) fn file_unlock_range(&mut self, file_id: u64, off: u64, len: u64) -> IoResult<()> {
    let ino = self.handle(file_id)?.ino;
    let end = if len == 0 {
      u64::MAX
    } else {
      off
        .checked_add(len)
        .ok_or_else(|| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?
    };
    if let Some(lock_li) = self.lock_map.get_mut(&ino) {
      lock_li.retain(|entry| !(entry.file_id == file_id && entry.start < end && off < entry.end));
      if lock_li.is_empty() {
        self.lock_map.remove(&ino);
      }
    }
    Ok(())
  }

  fn stat_node(&self, node: &MockNode) -> FileStat {
    match node {
      MockNode::File(ino) => match self.inode_map.get(ino) {
        Some(inode) => FileStat {
          size: inode.data.len() as u64,
          is_file: true,
          is_dir: false,
          mtime_ns: inode.mtime_ns,
          birthtime_ns: self.birth_time_supported.then_some(inode.birthtime_ns),
          atime_ns: inode.atime_ns,
          ctime_ns: inode.ctime_ns,
          ino: *ino,
          mode: inode.mode,
          nlink: inode.nlink,
        },
        None => FileStat::default(),
      },
      MockNode::Dir(meta) => FileStat {
        size: 0,
        is_file: false,
        is_dir: true,
        mtime_ns: meta.mtime_ns,
        birthtime_ns: self.birth_time_supported.then_some(meta.birthtime_ns),
        atime_ns: meta.atime_ns,
        ctime_ns: meta.ctime_ns,
        ino: meta.ino,
        mode: MODE_DIR,
        nlink: 2,
      },
      MockNode::Symlink { meta, target } => FileStat {
        size: target.as_os_str().len() as u64,
        is_file: false,
        is_dir: false,
        mtime_ns: meta.mtime_ns,
        birthtime_ns: self.birth_time_supported.then_some(meta.birthtime_ns),
        atime_ns: meta.atime_ns,
        ctime_ns: meta.ctime_ns,
        ino: meta.ino,
        mode: MODE_SYMLINK,
        nlink: 1,
      },
    }
  }

  /// Metadata of a path.
  pub(crate) fn fs_stat(&self, path: &Path) -> IoResult<FileStat> {
    let path = normalize(path)?;
    let node = self
      .node_map
      .get(&path)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    Ok(self.stat_node(node))
  }

  /// Creates one directory.
  pub(crate) fn fs_mkdir(&mut self, path: &Path) -> IoResult<()> {
    let path = normalize(path)?;
    if self.node_map.contains_key(&path) {
      return Err(IoError::from(io::Error::from(io::ErrorKind::AlreadyExists)));
    }
    self.ensure_parent(&path)?;
    let ino = self.alloc_ino();
    self
      .node_map
      .insert(path, MockNode::Dir(MetaStamp::new(ino, self.now_ns)));
    Ok(())
  }

  /// Creates a directory together with every missing parent.
  pub(crate) fn fs_mkdir_all(&mut self, path: &Path) -> IoResult<()> {
    let path = normalize(path)?;
    if path.as_slice() == ROOT {
      return Ok(());
    }
    let mut cur: Vec<u8> = Vec::new();
    for seg in path
      .split(|&byte| byte == b'/')
      .filter(|seg| !seg.is_empty())
    {
      cur.push(b'/');
      cur.extend_from_slice(seg);
      match self.node_map.get(&cur) {
        Some(MockNode::Dir(_)) => {}
        Some(_) => return Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
        None => {
          let ino = self.alloc_ino();
          self
            .node_map
            .insert(cur.clone(), MockNode::Dir(MetaStamp::new(ino, self.now_ns)));
        }
      }
    }
    Ok(())
  }

  /// Removes one file or symlink.
  pub(crate) fn fs_unlink(&mut self, path: &Path) -> IoResult<()> {
    let path = normalize(path)?;
    match self.node_map.get(&path) {
      Some(MockNode::File(ino)) => {
        let ino = *ino;
        self.node_map.remove(&path);
        if let Some(inode) = self.inode_map.get_mut(&ino) {
          inode.nlink = inode.nlink.saturating_sub(1);
          if inode.nlink == 0 {
            self.inode_map.remove(&ino);
          }
        }
        Ok(())
      }
      Some(MockNode::Symlink { .. }) => {
        self.node_map.remove(&path);
        Ok(())
      }
      Some(MockNode::Dir(_)) => Err(err(io::ErrorKind::IsADirectory, TXT_IS_DIR)),
      None => Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
  }

  /// Removes one empty directory.
  pub(crate) fn fs_rmdir(&mut self, path: &Path) -> IoResult<()> {
    let path = normalize(path)?;
    if path.as_slice() == ROOT {
      return Err(IoError::from(io::Error::from(io::ErrorKind::InvalidInput)));
    }
    match self.node_map.get(&path) {
      Some(MockNode::Dir(_)) => {}
      Some(_) => return Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
      None => return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
    if !self.is_empty_dir(&path) {
      return Err(err(io::ErrorKind::DirectoryNotEmpty, TXT_NOT_EMPTY));
    }
    self.node_map.remove(&path);
    Ok(())
  }

  /// Whether a directory holds no child.
  fn is_empty_dir(&self, path: &[u8]) -> bool {
    let mut prefix = path.to_vec();
    prefix.push(b'/');
    !self.node_map.keys().any(|key| key.starts_with(&prefix))
  }

  /// Renames a file or a directory subtree.
  pub(crate) fn fs_rename(&mut self, src: &Path, dst: &Path) -> IoResult<()> {
    let src = normalize(src)?;
    let dst = normalize(dst)?;
    if src == ROOT || dst == ROOT {
      return Err(IoError::from(io::Error::from(io::ErrorKind::InvalidInput)));
    }
    if src == dst {
      return Ok(());
    }
    let mut src_prefix = src.clone();
    src_prefix.push(b'/');
    if dst.starts_with(&src_prefix) {
      return Err(err(io::ErrorKind::InvalidInput, TXT_BAD_RENAME));
    }
    let src_is_dir = match self.node_map.get(&src) {
      Some(node) => node.is_dir(),
      None => return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    };
    if let Some(target) = self.node_map.get(&dst) {
      match (src_is_dir, !target.is_dir()) {
        (false, false) => return Err(err(io::ErrorKind::IsADirectory, TXT_IS_DIR)),
        (true, true) => return Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
        (true, false) => {
          if !self.is_empty_dir(&dst) {
            return Err(err(io::ErrorKind::DirectoryNotEmpty, TXT_NOT_EMPTY));
          }
          self.node_map.remove(&dst);
        }
        (false, true) => {
          let dst_path = PathOwned::from(dst.clone()).to_path_buf();
          self.fs_unlink(&dst_path)?;
        }
      }
    }
    self.ensure_parent(&dst)?;
    let move_li: Vec<Vec<u8>> = self
      .node_map
      .keys()
      .filter(|key| key.as_slice() == src.as_slice() || key.starts_with(&src_prefix))
      .cloned()
      .collect();
    for old in move_li {
      let Some(node) = self.node_map.remove(&old) else {
        continue;
      };
      let mut new = dst.clone();
      new.extend_from_slice(&old[src.len()..]);
      self.node_map.insert(new, node);
    }
    Ok(())
  }

  /// Flushes a directory entry.
  pub(crate) fn fs_sync_dir(&self, path: &Path) -> IoResult<()> {
    let path = normalize(path)?;
    match self.node_map.get(&path) {
      Some(MockNode::Dir(_)) => Ok(()),
      Some(_) => Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
      None => Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
  }

  /// Reads target path of a symbolic link.
  pub(crate) fn fs_read_link(&self, path: &Path) -> IoResult<PathOwned> {
    let path = normalize(path)?;
    match self.node_map.get(&path) {
      Some(MockNode::Symlink { target, .. }) => Ok(PathOwned::from(target.as_os_str())),
      Some(_) => Err(err(io::ErrorKind::InvalidInput, TXT_NOT_SYMLINK)),
      None => Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
  }

  /// Creates a symbolic link at `dst` pointing to `src`.
  pub(crate) fn fs_symlink(&mut self, src: &Path, dst: &Path) -> IoResult<()> {
    let dst = normalize(dst)?;
    if self.node_map.contains_key(&dst) {
      return Err(IoError::from(io::Error::from(io::ErrorKind::AlreadyExists)));
    }
    self.ensure_parent(&dst)?;
    let ino = self.alloc_ino();
    self.node_map.insert(
      dst,
      MockNode::Symlink {
        meta: MetaStamp::new(ino, self.now_ns),
        target: src.to_path_buf(),
      },
    );
    Ok(())
  }

  /// Creates a hard link at `dst` referencing regular file `src`.
  pub(crate) fn fs_hard_link(&mut self, src: &Path, dst: &Path) -> IoResult<()> {
    let src = normalize(src)?;
    let dst = normalize(dst)?;
    if self.node_map.contains_key(&dst) {
      return Err(IoError::from(io::Error::from(io::ErrorKind::AlreadyExists)));
    }
    let Some(node) = self.node_map.get(&src) else {
      return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND));
    };
    let ino = match node {
      MockNode::File(ino) => *ino,
      MockNode::Dir(_) => return Err(err(io::ErrorKind::PermissionDenied, TXT_IS_DIR)),
      MockNode::Symlink { .. } => {
        return Err(err(io::ErrorKind::InvalidInput, TXT_NOT_SYMLINK));
      }
    };
    self.ensure_parent(&dst)?;
    if let Some(inode) = self.inode_map.get_mut(&ino) {
      inode.nlink += 1;
      inode.ctime_ns = self.now_ns;
    }
    self.node_map.insert(dst, MockNode::File(ino));
    Ok(())
  }

  /// Updates `atime_ns` and `mtime_ns` on `path` without following a symlink.
  pub(crate) fn fs_set_time(
    &mut self,
    path: &Path,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> IoResult<()> {
    let path = normalize(path)?;
    match self.node_map.get_mut(&path) {
      Some(MockNode::File(ino)) => {
        let ino = *ino;
        let inode = self
          .inode_map
          .get_mut(&ino)
          .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
        if let Some(at) = atime_ns {
          inode.atime_ns = at;
        }
        if let Some(mt) = mtime_ns {
          inode.mtime_ns = mt;
        }
        Ok(())
      }
      Some(MockNode::Dir(meta) | MockNode::Symlink { meta, .. }) => {
        if let Some(at) = atime_ns {
          meta.atime_ns = at;
        }
        if let Some(mt) = mtime_ns {
          meta.mtime_ns = mt;
        }
        Ok(())
      }
      None => Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
  }

  /// Lists the direct children of a directory in name order.
  pub(crate) fn fs_read_dir(&self, path: &Path) -> IoResult<Vec<DirEntry>> {
    let bulk_li = self.fs_read_dir_bulk(path)?;
    Ok(
      bulk_li
        .into_iter()
        .map(|entry| DirEntry {
          name: entry.name,
          is_file: entry.is_file,
          is_dir: entry.is_dir,
        })
        .collect(),
    )
  }

  /// Single-pass simulated bulk listing returning [`BulkDirEntry`] sorted by name.
  pub(crate) fn fs_read_dir_bulk(&self, path: &Path) -> IoResult<Vec<BulkDirEntry>> {
    let path = normalize(path)?;
    match self.node_map.get(&path) {
      Some(MockNode::Dir(_)) => {}
      Some(_) => return Err(err(io::ErrorKind::NotADirectory, TXT_NOT_DIR)),
      None => return Err(err(io::ErrorKind::NotFound, TXT_NOT_FOUND)),
    }
    let prefix = if path.as_slice() == ROOT {
      ROOT.to_vec()
    } else {
      let mut prefix = path.clone();
      prefix.push(b'/');
      prefix
    };
    let mut entry_li: Vec<BulkDirEntry> = Vec::new();
    for (key, node) in &self.node_map {
      if !key.starts_with(&prefix) {
        continue;
      }
      let rest = &key[prefix.len()..];
      if rest.is_empty() || rest.contains(&b'/') {
        continue;
      }
      let st = self.stat_node(node);
      entry_li.push(BulkDirEntry {
        name: PathOwned::from(rest),
        size: st.size,
        mtime_ns: st.mtime_ns,
        birthtime_ns: st.birthtime_ns,
        ino: st.ino,
        mode: st.mode,
        is_file: st.is_file,
        is_dir: st.is_dir,
        is_symlink: matches!(node, MockNode::Symlink { .. }),
      });
    }
    // Compare the encoded bytes: `PathOwned` derefs to `Path` only on Unix, so
    // the byte order keeps the sort identical on every backend.
    entry_li.sort_unstable_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    Ok(entry_li)
  }
}
