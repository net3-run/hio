//! `WatchDriver` implementation over the completion loop.

use super::{dir::*, packet::await_wait_packet, *};
use crate::path::path_view_to_wide;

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
    let wide = path_view_to_wide(path)?;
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
