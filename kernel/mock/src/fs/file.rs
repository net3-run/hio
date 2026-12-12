//! Open handles: creation, reads, writes, stats, durability and range locks.

use std::{io, path::Path};

use hio_trait::{Advise, FileStat, IoError, IoResult, OpenOpt};

use super::{
  ByteLock, MockFs, MockInode, MockNode, TXT_ACCESS_UNGRANTED, TXT_IS_DIR, TXT_LINK_CHAIN,
  TXT_NO_DIRECT, TXT_NOT_FOUND, TXT_TOO_LARGE, normalize, normalize_raw, parent_of,
};
use crate::error::err;

impl MockFs {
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
    opt.validate()?;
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

  /// Borrows up to `len` bytes at `off` from the file behind `file_id`.
  pub(crate) fn read_range(&self, file_id: u64, off: u64, len: u64) -> IoResult<&[u8]> {
    let handle = self.handle(file_id)?;
    if !handle.opt.read {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_ACCESS_UNGRANTED));
    }
    let inode = self
      .inode_map
      .get(&handle.ino)
      .ok_or_else(|| err(io::ErrorKind::NotFound, TXT_NOT_FOUND))?;
    let start =
      usize::try_from(off).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let want = usize::try_from(len).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    if start >= inode.data.len() {
      return Ok(&[]);
    }
    let end = start.saturating_add(want).min(inode.data.len());
    Ok(&inode.data[start..end])
  }

  /// Writes `data` at `off` (or at the end for an append handle).
  pub(crate) fn file_write_at(&mut self, file_id: u64, off: u64, data: &[u8]) -> IoResult<usize> {
    let handle = self.handle(file_id)?;
    if !handle.opt.write {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_ACCESS_UNGRANTED));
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

  /// Writes a scatter list at `off` (or at the end for an append handle),
  /// copying each slice straight into the inode without a merge buffer.
  pub(crate) fn file_write_vec(
    &mut self,
    file_id: u64,
    off: u64,
    src_li: &[&[u8]],
    want: usize,
  ) -> IoResult<usize> {
    let handle = self.handle(file_id)?;
    if !handle.opt.write {
      return Err(err(io::ErrorKind::PermissionDenied, TXT_ACCESS_UNGRANTED));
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
    let total = src_li
      .iter()
      .fold(0usize, |acc, src| acc.saturating_add(src.len()))
      .min(want);
    let end = start
      .checked_add(total)
      .ok_or_else(|| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    if inode.data.len() < end {
      inode.data.resize(end, 0);
    }
    let mut pos = start;
    for src in src_li {
      let left = end - pos;
      if left == 0 {
        break;
      }
      let take = left.min(src.len());
      inode.data[pos..pos + take].copy_from_slice(&src[..take]);
      pos += take;
    }
    inode.mtime_ns = now_ns;
    inode.ctime_ns = now_ns;
    Ok(total)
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
      return Err(err(io::ErrorKind::PermissionDenied, TXT_ACCESS_UNGRANTED));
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
      return Err(err(io::ErrorKind::PermissionDenied, TXT_ACCESS_UNGRANTED));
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
    self.vacant_handle_li.push(file_id);
    if let Some(lock_li) = self.lock_map.get_mut(&handle.ino) {
      lock_li.retain(|entry| entry.file_id != file_id);
      if lock_li.is_empty() {
        self.lock_map.remove(&handle.ino);
      }
    }
    let Some(inode) = self.inode_map.get_mut(&handle.ino) else {
      return Ok(());
    };
    inode.open_cnt -= 1;
    if inode.nlink == 0 && inode.open_cnt == 0 {
      self.inode_map.remove(&handle.ino);
    }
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
}
