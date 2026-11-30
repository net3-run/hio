//! Directory and path operations.

use std::{future::Future, io};

use hio_posix::{
  err::retry_eintr,
  fs::{
    MODE_DIR, hard_link_path, path_to_cstring, read_dir_entry_li, read_link, set_time, stat_retry,
    stat_to_file_stat, symlink_path, sync_dir,
  },
};
use hio_trait::{DirEntry, FileStat, IoResult, PathOwned, PathView};
use libc::{mkdir, rename, rmdir, stat, unlink};

use super::host::FsBlockHost;

/// Reads metadata of `path` without opening it as a file.
pub fn fs_stat<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        let st = stat_retry(|slot| {
          // SAFETY: `slot` is the writable `stat` slot of `stat_retry` and
          // `path` owns a NUL-terminated buffer alive for the call.
          unsafe { stat(path.as_ptr(), slot) }
        })?;
        Ok(stat_to_file_stat(&st))
      })
      .await
  }
}

/// Creates one directory.
pub fn fs_mkdir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // the permission bits are the only argument `mkdir` reads.
          unsafe { mkdir(path.as_ptr(), MODE_DIR) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Creates a directory together with any missing parent.
pub async fn fs_mkdir_all<H: FsBlockHost>(host: &H, path: PathView<'_>) -> IoResult<()> {
  if path.is_empty() {
    return Ok(());
  }
  match fs_mkdir(host, path).await {
    Ok(()) => Ok(()),
    // An existing entry is fine only when it is the directory the caller asked
    // for; a file in its place is the original error.
    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
      if fs_stat(host, path).await?.is_dir {
        Ok(())
      } else {
        Err(err)
      }
    }
    // A missing parent is the only other recoverable outcome. Walking upwards
    // collects the missing entries until an existing ancestor is reached, and
    // only the collected entries are created, so nothing above the requested
    // tree, such as `/` or a read-only mount, is touched.
    Err(err) if err.kind() == io::ErrorKind::NotFound => {
      let mut missing_li = vec![path.to_owned_path()];
      let mut cur = path.to_owned_path();
      loop {
        let Some(parent) = cur.parent().map(PathOwned::from) else {
          return Err(err);
        };
        // An empty parent means a lone relative component with nothing above
        // it, so the original miss stands.
        if parent.is_empty() {
          return Err(err);
        }
        cur = parent;
        match fs_mkdir(host, cur.as_view()).await {
          Ok(()) => break,
          Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if fs_stat(host, cur.as_view()).await?.is_dir {
              break;
            }
            return Err(e);
          }
          Err(e) if e.kind() == io::ErrorKind::NotFound => missing_li.push(cur.clone()),
          Err(e) => return Err(e),
        }
      }
      // The probe collected the missing entries deepest first; creating them in
      // reverse order restores the parent-before-child sequence.
      for dir in missing_li.into_iter().rev() {
        match fs_mkdir(host, dir.as_view()).await {
          Ok(()) => {}
          Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if !fs_stat(host, dir.as_view()).await?.is_dir {
              return Err(e);
            }
          }
          Err(e) => return Err(e),
        }
      }
      Ok(())
    }
    Err(err) => Err(err),
  }
}

/// Removes one file.
pub fn fs_unlink<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // `unlink` takes no other argument.
          unsafe { unlink(path.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Removes one empty directory.
pub fn fs_rmdir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // `rmdir` takes no other argument.
          unsafe { rmdir(path.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Renames `src` to `dst`, replacing an existing target.
pub fn fs_rename<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let src = csrc?;
    let dst = cdst?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: both paths own NUL-terminated buffers alive for the call,
          // and `rename` reads nothing else.
          unsafe { rename(src.as_ptr(), dst.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Flushes a directory entry so a creation or rename survives a crash.
pub fn fs_sync_dir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || sync_dir(&path)).await
  }
}

/// Lists `path` in the order the backend returns entries.
pub fn fs_read_dir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let path = path.to_path_buf();
  async move {
    let pool = host.fs_pool()?;
    pool.run_blocking(move || read_dir_entry_li(&path)).await
  }
}

/// Reads the target of symbolic link `path`.
pub fn fs_read_link<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<PathOwned>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let cpath = cpath?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || read_link(&cpath)).await
  }
}

/// Creates a symbolic link at `dst` pointing to `src`.
pub fn fs_symlink<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let csrc = csrc?;
    let cdst = cdst?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || symlink_path(&csrc, &cdst)).await
  }
}

/// Creates a hard link at `dst` referring to existing `src`.
pub fn fs_hard_link<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let csrc = csrc?;
    let cdst = cdst?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || hard_link_path(&csrc, &cdst))
      .await
  }
}

/// Sets access and modification timestamps without following a trailing link.
pub fn fs_set_time<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
  atime_ns: Option<i64>,
  mtime_ns: Option<i64>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let cpath = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || set_time(&cpath, atime_ns, mtime_ns))
      .await
  }
}
