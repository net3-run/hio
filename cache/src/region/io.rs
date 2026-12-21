//! Region file open, recovery scan, and fixed/aligned positional I/O helpers.

use std::{
  path::{Path, PathBuf},
  ptr::{copy_nonoverlapping, write_bytes},
  rc::Rc,
};

use hio_buf::{AlignedBuf, Slice};
use hio_fs::{File, FixedBuf, FixedBufPool, OpenOpt};
use hio_trait::{ErrorKind, FsExtDriver, IoBufMut, SetLen};
use ihash::HashMap;

use super::{DiskCacheErr, DiskCacheResult, RecoverMode, Slot, decode_verified_val, map_io};
use crate::format::{
  ENTRY_HDR_LEN, REGION_HDR_LEN, crc32, decode_entry_hdr, decode_region_hdr, encode_region_hdr,
};

#[inline]
pub(super) fn region_path(root: &Path, id: usize) -> PathBuf {
  root.join(format!("region_{id:04}.acache"))
}

pub(super) async fn open_region_file<D: FsExtDriver>(
  driver: &Rc<D>,
  path: &Path,
  init_new: bool,
  direct: bool,
  direct_fallback: bool,
) -> DiskCacheResult<(File<D>, bool)> {
  let build = |use_direct: bool| {
    let mut opt = OpenOpt::new(Rc::clone(driver)).read(true).write(true);
    if init_new {
      opt = opt.create(true).truncate(true);
    }
    if use_direct {
      opt.direct(true).no_cache(true)
    } else {
      opt.no_cache(true)
    }
  };
  if direct {
    match build(true).open(path).await {
      Ok(file) => return Ok((file, true)),
      Err(err)
        if direct_fallback
          && matches!(err.kind(), ErrorKind::InvalidInput | ErrorKind::Unsupported) => {}
      Err(err) => return Err(map_io(err)),
    }
  }
  let file = build(false).open(path).await.map_err(map_io)?;
  Ok((file, false))
}

pub(super) async fn init_region<D: FsExtDriver>(
  driver: &Rc<D>,
  path: &Path,
  epoch: u64,
  direct: bool,
  direct_fallback: bool,
  align: usize,
) -> DiskCacheResult<(File<D>, bool, Vec<u8>)> {
  let (file, used_direct) = open_region_file(driver, path, true, direct, direct_fallback).await?;
  let hdr = encode_region_hdr(epoch);
  if used_direct {
    let mut aligned = AlignedBuf::with_zeroed(align);
    aligned.as_mut_slice()[..REGION_HDR_LEN].copy_from_slice(&hdr);
    let view = Slice::new(aligned, 0, align).expect("sector slice");
    let (res, _) = file.write_all_at(view, 0).await;
    res.map_err(map_io)?;
    Ok((file, true, hdr.to_vec()))
  } else {
    let (res, _) = file.write_all_at(hdr.to_vec(), 0).await;
    res.map_err(map_io)?;
    Ok((file, false, Vec::new()))
  }
}

pub(super) async fn open_and_read_epoch<D: FsExtDriver>(
  driver: &Rc<D>,
  path: &Path,
  direct: bool,
  direct_fallback: bool,
  mode: RecoverMode,
) -> DiskCacheResult<(u64, Option<Rc<File<D>>>, bool)> {
  let res = open_region_file(driver, path, false, direct, direct_fallback).await;
  let (file, used_direct) = match res {
    Ok(pair) => pair,
    Err(DiskCacheErr::Io(err)) if err.kind() == ErrorKind::NotFound => {
      return Ok((0, None, direct));
    }
    Err(err) => {
      if mode == RecoverMode::Strict {
        return Err(err);
      }
      return Ok((0, None, direct));
    }
  };
  let (read_res, buf) = if used_direct {
    let align = hio_buf::io_align().max(4096);
    let abuf = AlignedBuf::with_zeroed(align);
    let (r, back) = file.read_exact_at(abuf, 0).await;
    (
      r,
      back
        .as_slice()
        .get(..REGION_HDR_LEN)
        .unwrap_or(&[])
        .to_vec(),
    )
  } else {
    file.read_exact_at(vec![0_u8; REGION_HDR_LEN], 0).await
  };
  if read_res.is_err() {
    let _ = file.close().await;
    if mode == RecoverMode::Strict {
      return Err(DiskCacheErr::Corrupt);
    }
    return Ok((0, None, used_direct));
  }
  let Some(epoch) = decode_region_hdr(&buf) else {
    let _ = file.close().await;
    if mode == RecoverMode::Strict {
      return Err(DiskCacheErr::Corrupt);
    }
    return Ok((0, None, used_direct));
  };
  Ok((epoch, Some(Rc::new(file)), used_direct))
}

pub(super) async fn load_tail_sector<D: FsExtDriver>(
  file: &File<D>,
  base: u64,
  tail: usize,
  align: usize,
) -> DiskCacheResult<Vec<u8>> {
  let abuf = AlignedBuf::with_zeroed(align);
  let (res, back) = file.read_exact_at(abuf, base).await;
  res.map_err(map_io)?;
  Ok(back.as_slice()[..tail].to_vec())
}

pub(super) enum PreparedWrite<D: FsExtDriver> {
  Fixed(Slice<FixedBuf<D>>),
  Aligned(Slice<AlignedBuf>),
  Vec(Vec<u8>),
}

pub(super) fn prepare_write_buf<D: FsExtDriver>(
  pool: Option<&FixedBufPool<D>>,
  payload: &[u8],
  write_len: usize,
  direct: bool,
) -> PreparedWrite<D> {
  if let Some(pool) = pool
    && write_len <= pool.block_size()
    && let Some(mut fbuf) = pool.try_acquire()
  {
    fbuf.clear();
    // SAFETY: `write_len <= pool.block_size()` matches the fixed buffer capacity.
    unsafe {
      let dst = IoBufMut::as_uninit(&mut fbuf);
      copy_nonoverlapping(
        payload.as_ptr(),
        dst.as_mut_ptr().cast::<u8>(),
        payload.len(),
      );
      if write_len > payload.len() {
        write_bytes(
          dst.as_mut_ptr().cast::<u8>().add(payload.len()),
          0,
          write_len - payload.len(),
        );
      }
      SetLen::set_len(&mut fbuf, write_len);
    }
    return PreparedWrite::Fixed(Slice::new(fbuf, 0, write_len).expect("fixed write slice"));
  }
  if direct {
    let mut abuf = AlignedBuf::with_zeroed(write_len);
    abuf.as_mut_slice()[..payload.len()].copy_from_slice(payload);
    return PreparedWrite::Aligned(Slice::new(abuf, 0, write_len).expect("aligned write slice"));
  }
  PreparedWrite::Vec(payload.to_vec())
}

pub(super) async fn submit_prepared_write<D: FsExtDriver>(
  file: &File<D>,
  off: u64,
  prepared: PreparedWrite<D>,
) -> DiskCacheResult<()> {
  let res = match prepared {
    PreparedWrite::Fixed(view) => file.write_all_at(view, off).await.0,
    PreparedWrite::Aligned(view) => file.write_all_at(view, off).await.0,
    PreparedWrite::Vec(buf) => file.write_all_at(buf, off).await.0,
  };
  res.map_err(map_io)
}

#[derive(Clone, Copy)]
pub(super) struct ReadVerifyReq {
  pub(super) read_off: u64,
  pub(super) read_len: usize,
  pub(super) delta: usize,
  pub(super) frame_len: usize,
  pub(super) direct: bool,
}

pub(super) async fn read_and_verify_rc<D: FsExtDriver>(
  file: &File<D>,
  pool: Option<&FixedBufPool<D>>,
  req: ReadVerifyReq,
  expected_key: &[u8],
) -> Option<Rc<[u8]>> {
  let end = req.delta + req.frame_len;
  if let Some(pool) = pool
    && req.read_len <= pool.block_size()
    && let Some(fbuf) = pool.try_acquire()
  {
    let view = Slice::new_mut(fbuf, 0, req.read_len).ok()?;
    let (res, back) = file.read_exact_at(view, req.read_off).await;
    res.ok()?;
    let fbuf = back.into_inner();
    let frame = fbuf.as_slice().get(req.delta..end)?;
    return decode_verified_val(frame, expected_key).map(Rc::<[u8]>::from);
  }
  if req.direct {
    let abuf = AlignedBuf::with_zeroed(req.read_len);
    let (res, back) = file.read_exact_at(abuf, req.read_off).await;
    res.ok()?;
    let frame = back.as_slice().get(req.delta..end)?;
    return decode_verified_val(frame, expected_key).map(Rc::<[u8]>::from);
  }
  let (res, buf) = file
    .read_exact_at(vec![0_u8; req.read_len], req.read_off)
    .await;
  res.ok()?;
  let frame = buf.get(req.delta..end)?;
  decode_verified_val(frame, expected_key).map(Rc::<[u8]>::from)
}

#[derive(Clone, Copy)]
pub(super) struct ScanCtx {
  pub(super) region_id: u32,
  pub(super) epoch: u64,
  pub(super) region_byte: u64,
  pub(super) mode: RecoverMode,
  pub(super) direct: bool,
  pub(super) align: usize,
}

pub(super) async fn scan_region_into_index<D: FsExtDriver>(
  file: &File<D>,
  ctx: ScanCtx,
  index: &mut HashMap<Box<[u8]>, Slot>,
) -> DiskCacheResult<u64> {
  let stat = file.stat().await.map_err(map_io)?;
  let max_off = stat.size.min(ctx.region_byte);
  let scan_len = max_off as usize;
  if scan_len < REGION_HDR_LEN {
    return Ok(REGION_HDR_LEN as u64);
  }
  let raw = if ctx.direct {
    let aligned_len = {
      let rem = scan_len & (ctx.align - 1);
      if rem == 0 {
        scan_len
      } else {
        scan_len + (ctx.align - rem)
      }
    };
    let abuf = AlignedBuf::with_zeroed(aligned_len);
    let view = Slice::new_mut(abuf, 0, scan_len).expect("scan slice");
    let (res, back) = file.read_exact_at(view, 0).await;
    if res.is_err() {
      if ctx.mode == RecoverMode::Strict {
        return Err(DiskCacheErr::Corrupt);
      }
      return Ok(REGION_HDR_LEN as u64);
    }
    back.into_inner().as_slice()[..scan_len].to_vec()
  } else {
    let (res, buf) = file.read_exact_at(vec![0_u8; scan_len], 0).await;
    if res.is_err() {
      if ctx.mode == RecoverMode::Strict {
        return Err(DiskCacheErr::Corrupt);
      }
      return Ok(REGION_HDR_LEN as u64);
    }
    buf
  };

  let mut off = REGION_HDR_LEN;
  while off + ENTRY_HDR_LEN <= scan_len {
    let hdr_slice = &raw[off..off + ENTRY_HDR_LEN];
    if hdr_slice[..4] == [0_u8; 4] && raw[off..].iter().all(|&b| b == 0) {
      break;
    }
    let Some(hdr) = decode_entry_hdr(hdr_slice) else {
      if ctx.mode == RecoverMode::Strict {
        return Err(DiskCacheErr::Corrupt);
      }
      break;
    };
    let Some(flen_u64) = hdr.frame_len() else {
      if ctx.mode == RecoverMode::Strict {
        return Err(DiskCacheErr::Corrupt);
      }
      break;
    };
    let flen = flen_u64 as usize;
    if off + flen > scan_len {
      if ctx.mode == RecoverMode::Strict {
        return Err(DiskCacheErr::Corrupt);
      }
      break;
    }
    let k_start = off + ENTRY_HDR_LEN;
    let k_end = k_start + hdr.key_len as usize;
    let key = &raw[k_start..k_end];
    if ctx.mode == RecoverMode::Strict && crc32(&raw[k_end..off + flen]) != hdr.val_crc {
      return Err(DiskCacheErr::Corrupt);
    }
    index.insert(
      key.into(),
      Slot {
        region_id: ctx.region_id,
        epoch: ctx.epoch,
        off: off as u64,
        frame_len: flen as u32,
      },
    );
    off += flen;
  }
  if ctx.mode == RecoverMode::Strict && off < scan_len && !raw[off..].iter().all(|&b| b == 0) {
    return Err(DiskCacheErr::Corrupt);
  }
  Ok(off as u64)
}
