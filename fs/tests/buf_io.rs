//! Contract coverage of the sector-aligned direct writer, the pooled buffered
//! streams and the zero-copy file transfer.
//!
//! The mock half runs under Miri: every future is driven by a small single-core
//! loop over the simulated clock, so no descriptor and no socket is real. The
//! operating-system half runs the same scenarios against a real volume and a
//! loopback stream, and is skipped when Miri is the runner.

use std::{
  cell::Cell,
  future::Future,
  io::{self, ErrorKind},
  mem::MaybeUninit,
  path::Path,
  pin::{Pin, pin},
  rc::Rc,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_buf::{BufPool, SizeClass, Slice};
use hio_fs::{
  DirectBufWriter, File, FileBufReader, FileBufWriter, FlushMode, OpenOpt, send_file,
  send_file_fallback, write as write_file,
};
use hio_mock::{ChaosCfg, MockDriver, MockFile, MockSock, MockWake};
use hio_trait::{
  Advise, AsDriverSock, AsyncWriteRent, BufResult, DirEntry, DriverCfg, FileStat, FsDriver, IoBuf,
  IoBufMut, IoDriver, IoError, IoResult, IoVecBuf, NetDriver, OpenOpt as DriverOpenOpt, PathView,
  SetLen, Shutdown, SyncMode, TcpDriver,
};

/// Directory the mock tests hang their trees under.
const MOCK_ROOT: &str = "/w";

/// Length of the first odd chunk.
const CHUNK_A: usize = 13;

/// Length of the second odd chunk.
const CHUNK_B: usize = 317;

/// Length of the third odd chunk, which crosses one sector boundary.
const CHUNK_C: usize = 5000;

/// Byte the first odd chunk is filled with.
const FILL_A: u8 = 0x11;

/// Byte the second odd chunk is filled with.
const FILL_B: u8 = 0x22;

/// Byte the third odd chunk is filled with.
const FILL_C: u8 = 0x33;

/// Byte the pre-existing sector is filled with.
const FILL_STORED: u8 = 0xaa;

/// Bytes staged or transferred by the pooled stream tests.
const STREAM_LEN: usize = 100 * 1024;

/// Creates one calm mock driver with its wake handle and its root directory.
fn new_driver() -> (Rc<MockDriver>, MockWake) {
  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("create the mock driver");
  block_on(&driver, hio_fs::create_dir_all(&*driver, MOCK_ROOT)).expect("create the mock root");
  (driver, wake)
}

/// Creates one calm mock driver whose stream pipe holds the whole test payload.
///
/// The copy tests fill the socket before the peer is drained, which a default
/// 64 KiB high-water mark rejects as a full window.
fn new_wide_pipe_driver() -> (Rc<MockDriver>, MockWake) {
  let (driver, wake) = MockDriver::with_chaos(
    &DriverCfg::new(),
    ChaosCfg::default().with_pipe_cap(STREAM_LEN * 2),
  )
  .expect("create the mock driver");
  block_on(&driver, hio_fs::create_dir_all(&*driver, MOCK_ROOT)).expect("create the mock root");
  (driver, wake)
}

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

/// Polls `fut` once and reports whether it completed.
fn poll_once<F: Future>(fut: Pin<&mut F>) -> Poll<F::Output> {
  let mut cx = Context::from_waker(Waker::noop());
  fut.poll(&mut cx)
}

/// Opens `path` for reading and writing, creating and truncating it.
fn open_rw(driver: &Rc<MockDriver>, path: &Path, direct: bool) -> File<MockDriver> {
  block_on(
    driver,
    OpenOpt::new(Rc::clone(driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(direct)
      .open(path),
  )
  .expect("open the file")
}

/// Message carried by every injected transfer fault.
const TXT_INJECTED: &str = "injected transfer fault";

/// Mock driver wrapper that injects one deterministic transfer fault.
struct FaultDriver {
  /// Wrapped mock driver.
  inner: Rc<MockDriver>,
  /// Upcoming reads that fail with a plain error.
  read_fault: Cell<usize>,
  /// Upcoming reads that fail with [`ErrorKind::Interrupted`].
  read_interrupt: Cell<usize>,
  /// Bytes one read may deliver; zero keeps the full span.
  read_short: Cell<usize>,
  /// Extra bytes one read claims without delivering them.
  read_over: Cell<usize>,
  /// Whether a read leaves the whole block visible after a short completion.
  read_padded: Cell<usize>,
  /// Upcoming writes that fail with a plain error.
  write_fault: Cell<usize>,
  /// Upcoming writes that fail with [`ErrorKind::Interrupted`].
  write_interrupt: Cell<usize>,
  /// Bytes one write may accept; zero keeps the full span.
  write_short: Cell<usize>,
  /// Upcoming truncations that fail with a plain error.
  set_len_fault: Cell<usize>,
  /// Upcoming syncs that fail with a plain error.
  sync_fault: Cell<usize>,
  /// Reads issued so far.
  read_cnt: Cell<usize>,
  /// Writes issued so far.
  write_cnt: Cell<usize>,
  /// Syncs issued so far.
  sync_cnt: Cell<usize>,
}

impl FaultDriver {
  /// Creates one calm wrapper around a fresh mock driver.
  fn new() -> Rc<Self> {
    let (inner, _wake) = MockDriver::new(&DriverCfg::new()).expect("create the mock driver");
    Rc::new(Self {
      inner,
      read_fault: Cell::new(0),
      read_interrupt: Cell::new(0),
      read_short: Cell::new(0),
      read_over: Cell::new(0),
      read_padded: Cell::new(0),
      write_fault: Cell::new(0),
      write_interrupt: Cell::new(0),
      write_short: Cell::new(0),
      set_len_fault: Cell::new(0),
      sync_fault: Cell::new(0),
      read_cnt: Cell::new(0),
      write_cnt: Cell::new(0),
      sync_cnt: Cell::new(0),
    })
  }

  /// Consumes one pending fault from `cell`.
  fn take_one(&self, cell: &Cell<usize>) -> bool {
    let cnt = cell.get();
    if cnt == 0 {
      return false;
    }
    cell.set(cnt - 1);
    true
  }
}

impl IoDriver for FaultDriver {
  type Wake = MockWake;

  fn flush_submit(&self) -> IoResult<usize> {
    self.inner.flush_submit()
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    self.inner.submit_wait(timeout)
  }

  fn local_wake(&self) -> MockWake {
    self.inner.local_wake()
  }
}

impl FsDriver for FaultDriver {
  type File = MockFile;

  async fn file_open(&self, path: PathView<'_>, opt: DriverOpenOpt) -> IoResult<MockFile> {
    self.inner.file_open(path, opt).await
  }

  async fn file_read_at<B: IoBufMut>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self.read_cnt.set(self.read_cnt.get() + 1);
    if self.take_one(&self.read_fault) {
      return (Err(IoError::from(io::Error::other(TXT_INJECTED))), buf);
    }
    if self.take_one(&self.read_interrupt) {
      return (
        Err(IoError::from(io::Error::new(
          ErrorKind::Interrupted,
          TXT_INJECTED,
        ))),
        buf,
      );
    }
    let short = self.read_short.get();
    let over = self.read_over.replace(0);
    let padded = self.read_padded.get();
    let (res, mut back) = if short > 0 && short < buf.buf_cap() {
      let view =
        Slice::new_mut(buf, 0, short).expect("an injected short read stays inside the buffer");
      let (res, back) = self.inner.file_read_at(file, view, off).await;
      (res, back.into_inner())
    } else {
      self.inner.file_read_at(file, buf, off).await
    };
    if padded > 0
      && let Ok(cnt) = &res
    {
      // A buffer type that cannot express a shorter prefix, such as a boxed
      // array, leaves the whole capacity visible after a short completion. The
      // unused tail is zeroed first, so this driver publishes no uninitialized
      // byte either.
      let cap = back.buf_cap();
      back.as_uninit()[*cnt..].fill(MaybeUninit::new(0));
      // SAFETY: every byte of the block is initialized after the fill above.
      unsafe { SetLen::set_len(&mut back, cap) };
    }
    match res {
      Ok(cnt) if over > 0 => (Ok(cnt + over), back),
      res => (res, back),
    }
  }

  async fn file_write_at<B: IoBuf>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self.write_cnt.set(self.write_cnt.get() + 1);
    if self.take_one(&self.write_fault) {
      return (Err(IoError::from(io::Error::other(TXT_INJECTED))), buf);
    }
    if self.take_one(&self.write_interrupt) {
      return (
        Err(IoError::from(io::Error::new(
          ErrorKind::Interrupted,
          TXT_INJECTED,
        ))),
        buf,
      );
    }
    let short = self.write_short.replace(0);
    if short > 0 && short < buf.buf_len() {
      let view =
        Slice::new(buf, 0, short).expect("an injected short write stays inside the buffer");
      let (res, back) = self.inner.file_write_at(file, view, off).await;
      return (res, back.into_inner());
    }
    self.inner.file_write_at(file, buf, off).await
  }

  async fn file_sync(&self, file: &MockFile, mode: SyncMode) -> IoResult<()> {
    self.sync_cnt.set(self.sync_cnt.get() + 1);
    if self.take_one(&self.sync_fault) {
      return Err(IoError::from(io::Error::other(TXT_INJECTED)));
    }
    self.inner.file_sync(file, mode).await
  }

  async fn file_set_len(&self, file: &MockFile, len: u64) -> IoResult<()> {
    if self.take_one(&self.set_len_fault) {
      return Err(IoError::from(io::Error::other(TXT_INJECTED)));
    }
    self.inner.file_set_len(file, len).await
  }

  async fn file_alloc(&self, file: &MockFile, off: u64, len: u64) -> IoResult<()> {
    self.inner.file_alloc(file, off, len).await
  }

  async fn file_advise(&self, file: &MockFile, off: u64, len: u64, mode: Advise) -> IoResult<()> {
    self.inner.file_advise(file, off, len, mode).await
  }

  async fn file_stat(&self, file: &MockFile) -> IoResult<FileStat> {
    self.inner.file_stat(file).await
  }

  async fn file_close(&self, file: MockFile) -> IoResult<()> {
    self.inner.file_close(file).await
  }

  fn file_drop(&self, file: MockFile) {
    // Forward the synchronous release so a dropped wrapper does not leak the
    // mock handle owned by the wrapped driver.
    self.inner.file_drop(file);
  }

  async fn fs_stat(&self, path: PathView<'_>) -> IoResult<FileStat> {
    self.inner.fs_stat(path).await
  }

  async fn fs_mkdir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_mkdir(path).await
  }

  async fn fs_mkdir_all(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_mkdir_all(path).await
  }

  async fn fs_unlink(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_unlink(path).await
  }

  async fn fs_rmdir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_rmdir(path).await
  }

  async fn fs_rename(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    self.inner.fs_rename(src, dst).await
  }

  async fn fs_sync_dir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_sync_dir(path).await
  }

  async fn fs_read_dir(&self, path: PathView<'_>) -> IoResult<Vec<DirEntry>> {
    self.inner.fs_read_dir(path).await
  }
}

/// Creates one calm fault-injecting driver with its root directory.
fn new_fault_driver() -> Rc<FaultDriver> {
  let driver = FaultDriver::new();
  block_on_fault(&driver, hio_fs::create_dir_all(&*driver, MOCK_ROOT))
    .expect("create the mock root");
  driver
}

/// Drives `fut` to completion over the wrapped mock driver.
fn block_on_fault<F: Future>(driver: &FaultDriver, fut: F) -> F::Output {
  block_on(&driver.inner, fut)
}

/// Opens `path` for reading and writing under the fault-injecting driver.
fn open_rw_fault(driver: &Rc<FaultDriver>, path: &Path, direct: bool) -> File<FaultDriver> {
  block_on_fault(
    driver,
    OpenOpt::new(Rc::clone(driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(direct)
      .open(path),
  )
  .expect("open the file")
}

/// Payload produced by the odd-chunk tests.
fn odd_payload() -> Vec<u8> {
  let mut body = vec![FILL_A; CHUNK_A];
  body.extend_from_slice(&[FILL_B; CHUNK_B]);
  body.extend_from_slice(&[FILL_C; CHUNK_C]);
  body
}

/// Stream endpoint that offers only the sequential sink half of its driver.
struct SockWrite<'a> {
  /// Driver that owns the handle.
  driver: &'a MockDriver,
  /// Connected handle.
  sock: MockSock,
}

impl AsyncWriteRent for SockWrite<'_> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.driver.tcp_send(&self.sock, buf).await
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(IoError::from(io::Error::from(ErrorKind::Unsupported))),
      buf,
    )
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    self.driver.tcp_shutdown(&self.sock, Shutdown::Write).await
  }
}

/// Socket wrapper that hands its driver and handle to [`send_file`].
struct SockBridge<D: NetDriver> {
  /// Driver that owns the handle.
  driver: Rc<D>,
  /// Connected handle.
  sock: D::Sock,
}

impl<D: NetDriver> AsDriverSock<D> for SockBridge<D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    &self.driver
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    &self.sock
  }
}

#[test]
fn direct_writer_zero_pads_a_short_tail() {
  let (driver, _wake) = new_driver();
  driver.set_direct_io(true);
  let path = Path::new("/w/zero_pad.bin");
  let file = open_rw(&driver, path, true);
  assert!(file.driver().cap().direct_io);

  let body = odd_payload();
  let mut writer = DirectBufWriter::new(file);
  assert_eq!(writer.sector(), 4096);
  writer.exact_len(true);
  block_on(&driver, writer.write(&body[..CHUNK_A])).expect("stage the first chunk");
  assert_eq!(writer.pos(), CHUNK_A as u64);
  assert_eq!(writer.buffered_len(), CHUNK_A);
  // A flush in the middle of a sector keeps the writer usable.
  block_on(&driver, writer.flush()).expect("flush the first chunk");
  block_on(&driver, writer.write(&body[CHUNK_A..CHUNK_A + CHUNK_B]))
    .expect("stage the second chunk");
  block_on(&driver, writer.write(&body[CHUNK_A + CHUNK_B..])).expect("stage the third chunk");
  assert_eq!(writer.pos(), body.len() as u64);
  block_on(&driver, writer.close()).expect("flush and close the writer");

  let stored = block_on(&driver, hio_fs::read(&driver, path)).expect("read the whole file");
  assert_eq!(stored, body, "every staged byte must reach the file");
}

#[test]
fn direct_writer_keeps_the_stored_tail_with_read_modify_write() {
  let (driver, _wake) = new_driver();
  driver.set_direct_io(true);
  let path = Path::new("/w/rmw.bin");
  block_on(&driver, write_file(&driver, path, &[FILL_STORED; 4096])).expect("seed the sector");

  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .direct(true)
      .open(path),
  )
  .expect("reopen without truncating");
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ReadModifyWrite);
  block_on(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage the patch");
  block_on(&driver, writer.close()).expect("flush and close the writer");

  let stored = block_on(&driver, hio_fs::read(&driver, path)).expect("read the whole file");
  assert_eq!(stored.len(), 4096, "the stored length must be unchanged");
  assert_eq!(&stored[..CHUNK_A], &[FILL_A; CHUNK_A]);
  assert_eq!(
    &stored[CHUNK_A..],
    &[FILL_STORED; 4096 - CHUNK_A],
    "read-modify-write must keep the bytes past the patch"
  );
}

#[test]
fn direct_writer_honours_a_custom_sector() {
  let (driver, _wake) = new_driver();
  driver.set_direct_io(true);
  let path = Path::new("/w/sector.bin");
  let file = open_rw(&driver, path, true);
  let mut writer = DirectBufWriter::with_sector(file, 8192).expect("an 8KB sector is accepted");
  assert_eq!(writer.sector(), 8192);
  writer.exact_len(true);
  block_on(&driver, writer.write(&[FILL_C; CHUNK_C])).expect("stage the payload");
  block_on(&driver, writer.close()).expect("flush and close the writer");
  let stored = block_on(&driver, hio_fs::read(&driver, path)).expect("read the whole file");
  assert_eq!(stored, vec![FILL_C; CHUNK_C]);
}

#[test]
fn direct_writer_rejects_a_bad_sector() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/bad_sector.bin");
  for sector in [0, 1, 2048, 4095, 6000] {
    let file = open_rw(&driver, path, false);
    let err = DirectBufWriter::with_sector(file, sector).expect_err("the sector must be rejected");
    let io_err: IoError = err.into();
    assert_eq!(io_err.kind(), ErrorKind::InvalidInput);
  }
}

#[test]
fn direct_writer_resumes_a_short_sector_write() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/sector_short.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  let body = vec![FILL_C; CHUNK_C];
  // The first sector is written as it fills; only the flushed tail is short.
  block_on_fault(&driver, writer.write(&body)).expect("stage the whole payload");
  driver.write_short.set(1000);
  block_on_fault(&driver, writer.flush()).expect("flush through the short sector write");
  assert_eq!(
    driver.write_cnt.get(),
    3,
    "the unsent rest of the sector is resubmitted"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the whole file");
  assert_eq!(
    stored.len(),
    2 * 4096,
    "the padded tail sector extends the file"
  );
  assert_eq!(&stored[..CHUNK_C], body.as_slice());
  assert_eq!(
    &stored[CHUNK_C..],
    vec![0u8; 2 * 4096 - CHUNK_C].as_slice(),
    "the padding past the payload stays zero"
  );
}

#[test]
fn pooled_reader_recycles_its_block() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/stream.bin");
  let body: Vec<u8> = (0..STREAM_LEN).map(|idx| idx as u8).collect();
  block_on(&driver, write_file(&driver, path, &body)).expect("seed the file");

  let pool = Rc::new(BufPool::new());
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");
  let mut reader = FileBufReader::new(file, Rc::clone(&pool));
  let class = SizeClass::K64;
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "no block is borrowed up front"
  );

  let mut small = [0u8; 100];
  let cnt = block_on(&driver, reader.read(&mut small)).expect("read one small chunk");
  assert_eq!(cnt, small.len());
  assert_eq!(small.as_slice(), &body[..small.len()]);
  assert_eq!(pool.live_block_cnt(class), 1, "the window holds one block");
  reader.release_idle();
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "an idle window returns its block"
  );
  assert_eq!(reader.pos(), small.len() as u64, "the offset is rewound");

  let mut got = Vec::with_capacity(STREAM_LEN);
  got.extend_from_slice(&small);
  let mut chunk = vec![0u8; 5000];
  loop {
    let cnt = block_on(&driver, reader.read(&mut chunk)).expect("read the next chunk");
    if cnt == 0 {
      break;
    }
    got.extend_from_slice(&chunk[..cnt]);
  }
  assert_eq!(got, body, "the reader must reproduce the stored bytes");
  assert!(reader.is_eof());
  assert_eq!(reader.pos(), STREAM_LEN as u64);
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "a drained window releases its block at once"
  );
  reader.release_idle();
  block_on(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_reader_reports_a_short_file() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/short.bin");
  block_on(&driver, write_file(&driver, path, b"short")).expect("seed the file");
  let pool = Rc::new(BufPool::new());
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");
  let mut reader = FileBufReader::new(file, pool);
  let mut dst = [0u8; 32];
  let err = block_on(&driver, reader.read_exact(&mut dst)).expect_err("the file ends early");
  assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
  assert_eq!(&dst[..5], b"short");
}

#[test]
fn pooled_writer_releases_an_empty_block() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/staged.bin");
  let body: Vec<u8> = (0..STREAM_LEN)
    .map(|idx| (idx as u8).wrapping_mul(3))
    .collect();
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K16;
  let file = open_rw(&driver, path, false);
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "no block is borrowed up front"
  );

  block_on(&driver, writer.write_all(&body[..10])).expect("stage a small chunk");
  assert_eq!(
    pool.live_block_cnt(class),
    1,
    "the staged bytes hold one block"
  );
  assert_eq!(writer.buffered_len(), 10);
  for piece in body[10..].chunks(7000) {
    block_on(&driver, writer.write_all(piece)).expect("stage the next piece");
  }
  block_on(&driver, writer.flush()).expect("flush the staged bytes");
  assert_eq!(writer.buffered_len(), 0);
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "an empty block returns to its pool"
  );
  assert_eq!(writer.pos(), body.len() as u64);
  block_on(&driver, writer.close()).expect("close the writer");

  let stored = block_on(&driver, hio_fs::read(&driver, path)).expect("read the whole file");
  assert_eq!(
    stored, body,
    "the staged bytes must reach the file in order"
  );
}

#[test]
fn pooled_reader_cancels_a_fill_without_a_block() {
  let driver = new_fault_driver();
  let path = Path::new("/w/cancel_fill.bin");
  let body: Vec<u8> = (0..256).map(|idx| idx as u8).collect();
  block_on_fault(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K1;
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);
  let off = reader.pos();

  // The first poll submits the read; dropping the future returns its block.
  {
    let mut fut = pin!(reader.fill_buf());
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the read is in flight"
    );
  }
  // The cancelled operation finishes on the next loop step and releases the
  // block nobody reads from any more.
  driver.inner.tick();
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "a cancelled fill returns its block"
  );
  assert_eq!(reader.pos(), off, "a cancelled fill keeps the offset");

  let mut dst = [0u8; 32];
  let cnt = block_on_fault(&driver, reader.read(&mut dst)).expect("read after the cancellation");
  assert_eq!(cnt, dst.len());
  assert_eq!(dst.as_slice(), &body[..dst.len()]);
  block_on_fault(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_reader_reports_an_empty_file() {
  let driver = new_fault_driver();
  let path = Path::new("/w/empty.bin");
  block_on_fault(&driver, write_file(&driver, path, b"")).expect("create the empty file");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K1;
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);

  let window = block_on_fault(&driver, reader.fill_buf()).expect("fill from the empty file");
  assert!(window.is_empty(), "an empty file reports no byte");
  assert!(reader.is_eof());
  assert_eq!(reader.pos(), 0);
  assert_eq!(pool.live_block_cnt(class), 0, "no block is left behind");

  let mut dst = [0u8; 8];
  assert_eq!(
    block_on_fault(&driver, reader.read(&mut dst)).expect("read the empty file"),
    0
  );
  block_on_fault(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_reader_hands_out_and_consumes_a_window() {
  let driver = new_fault_driver();
  let path = Path::new("/w/window.bin");
  let body: Vec<u8> = (0..100).map(|idx| idx as u8).collect();
  block_on_fault(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K1;
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);

  let window = block_on_fault(&driver, reader.fill_buf()).expect("fill the window");
  assert_eq!(window, body.as_slice());
  reader.consume(10);
  let window = block_on_fault(&driver, reader.fill_buf()).expect("refill the same window");
  assert_eq!(window, &body[10..], "an unconsumed window is kept");
  assert_eq!(pool.live_block_cnt(class), 1);
  reader.consume(body.len());
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "a drained window releases its block"
  );
  let window = block_on_fault(&driver, reader.fill_buf()).expect("fill past the end");
  assert!(window.is_empty());
  assert!(reader.is_eof());
  block_on_fault(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_reader_retries_an_interrupted_read() {
  let driver = new_fault_driver();
  let path = Path::new("/w/interrupted.bin");
  let body: Vec<u8> = (0..100).map(|idx| idx as u8).collect();
  block_on_fault(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K1;
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);
  driver.read_interrupt.set(1);

  let mut dst = [0u8; 32];
  let cnt = block_on_fault(&driver, reader.read(&mut dst)).expect("read through the interruption");
  assert_eq!(cnt, dst.len());
  assert_eq!(driver.read_cnt.get(), 2, "the interrupted read is retried");
  assert_eq!(
    pool.live_block_cnt(class),
    1,
    "the retried read keeps one pooled block"
  );
  reader.release_idle();
  assert_eq!(pool.live_block_cnt(class), 0);
  block_on_fault(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_reader_trims_a_window_the_driver_left_whole() {
  let driver = new_fault_driver();
  let path = Path::new("/w/padded_len.bin");
  let body: Vec<u8> = (0..100).map(|idx| idx as u8).collect();
  block_on_fault(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K1;
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);
  // The completion reports 100 bytes while the whole 1KB block stays visible, so
  // the reader must hand out the reported prefix instead of the block.
  driver.read_padded.set(1);

  let window = block_on_fault(&driver, reader.fill_buf()).expect("fill the short window");
  assert_eq!(window, body.as_slice(), "the window is the reported prefix");
  assert!(!reader.is_eof());
  reader.consume(body.len());
  let window = block_on_fault(&driver, reader.fill_buf()).expect("fill past the end");
  assert!(window.is_empty());
  assert!(reader.is_eof());
  assert_eq!(reader.pos(), body.len() as u64);
  block_on_fault(&driver, reader.close()).expect("close the reader");
}

#[test]
fn pooled_writer_releases_only_an_empty_block() {
  let driver = new_fault_driver();
  let path = Path::new("/w/writer_idle.bin");
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K16;
  let file = open_rw_fault(&driver, path, false);
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);

  writer.release_idle();
  assert_eq!(
    pool.live_block_cnt(class),
    0,
    "an idle writer holds no block"
  );
  block_on_fault(&driver, writer.write_all(b"staged")).expect("stage a small chunk");
  assert_eq!(pool.live_block_cnt(class), 1);
  writer.release_idle();
  assert_eq!(
    pool.live_block_cnt(class),
    1,
    "a block with staged bytes must stay"
  );
  assert_eq!(writer.buffered_len(), 6);
  block_on_fault(&driver, writer.flush()).expect("flush the staged bytes");
  assert_eq!(pool.live_block_cnt(class), 0, "an empty block is released");
  writer.release_idle();
  assert_eq!(pool.live_block_cnt(class), 0);
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, b"staged");
}

#[test]
fn pooled_writer_compacts_a_short_write() {
  let driver = new_fault_driver();
  let path = Path::new("/w/short_write.bin");
  let body: Vec<u8> = (0..5000).map(|idx| (idx as u8).wrapping_mul(3)).collect();
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K16;
  let file = open_rw_fault(&driver, path, false);
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);
  block_on_fault(&driver, writer.write_all(&body)).expect("stage the whole payload");

  driver.write_short.set(1000);
  block_on_fault(&driver, writer.flush()).expect("flush through the short write");
  assert_eq!(
    driver.write_cnt.get(),
    2,
    "the untouched tail is compacted and resubmitted once"
  );
  assert_eq!(writer.buffered_len(), 0);
  assert_eq!(pool.live_block_cnt(class), 0);
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, body, "the compacted tail must stay in order");
}

#[test]
fn pooled_writer_retries_an_interrupted_write() {
  let driver = new_fault_driver();
  let path = Path::new("/w/writer_interrupt.bin");
  let body: Vec<u8> = (0..5000).map(|idx| (idx as u8).wrapping_mul(5)).collect();
  let pool = Rc::new(BufPool::new());
  let class = SizeClass::K16;
  let file = open_rw_fault(&driver, path, false);
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);
  block_on_fault(&driver, writer.write_all(&body)).expect("stage the whole payload");

  driver.write_interrupt.set(1);
  block_on_fault(&driver, writer.flush()).expect("retry the interrupted block");
  assert_eq!(
    driver.write_cnt.get(),
    2,
    "the interrupted write is retried"
  );
  assert_eq!(writer.buffered_len(), 0);
  assert_eq!(pool.live_block_cnt(class), 0);
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, body);
}

#[test]
fn fallback_moves_only_the_requested_range() {
  let (driver, _wake) = new_wide_pipe_driver();
  let path = Path::new("/w/partial.bin");
  let body: Vec<u8> = (0..200 * 1024)
    .map(|idx| (idx as u8).wrapping_mul(3))
    .collect();
  block_on(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");
  let (sender, receiver) = driver.tcp_pair().expect("create the loopback pair");
  let mut sink = SockWrite {
    driver: &driver,
    sock: sender,
  };
  let pool = BufPool::new();

  // A length that is neither aligned to a pool class nor to a sector.
  let send_len = 100_000u64;
  let sent = block_on(
    &driver,
    send_file_fallback::<MockDriver, _, _>(&file, &mut sink, 0, send_len, &pool),
  )
  .expect("copy the requested range");
  assert_eq!(sent, send_len);

  let mut got = Vec::with_capacity(send_len as usize);
  while got.len() < send_len as usize {
    let (res, buf) = block_on(&driver, driver.tcp_recv(&receiver, vec![0u8; 32 * 1024]));
    let cnt = res.expect("receive the copied bytes");
    assert!(cnt > 0, "the copied stream ended early");
    got.extend_from_slice(&buf[..cnt]);
  }
  assert_eq!(
    got.len(),
    send_len as usize,
    "no byte past the range may arrive"
  );
  assert_eq!(got.as_slice(), &body[..send_len as usize]);
  // The socket carries nothing past the requested range: a driver fills the whole
  // block it is handed, so an untrimmed read would have queued the remainder.
  {
    let mut fut = pin!(driver.tcp_recv(&receiver, vec![0u8; 64]));
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "bytes past the requested range reached the socket"
    );
  }
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn send_file_moves_the_requested_range() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/sent.bin");
  let body: Vec<u8> = (0..4096).map(|idx| (idx as u8).wrapping_mul(5)).collect();
  block_on(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");
  let (sender, receiver) = driver.tcp_pair().expect("create the loopback pair");
  let sock = SockBridge {
    driver: Rc::clone(&driver),
    sock: sender,
  };

  let sent = block_on(
    &driver,
    send_file::<MockDriver, _, _>(&file, &sock, 100, 512),
  )
  .expect("send the requested range");
  assert_eq!(sent, 512);
  let (res, buf) = block_on(&driver, driver.tcp_recv(&receiver, vec![0u8; 512]));
  let cnt = res.expect("receive the range");
  assert_eq!(&buf[..cnt], &body[100..612]);

  // A range that starts past the end moves nothing.
  let (tail_sender, _tail_receiver) = driver.tcp_pair().expect("create a second loopback pair");
  let tail = SockBridge {
    driver: Rc::clone(&driver),
    sock: tail_sender,
  };
  let sent = block_on(
    &driver,
    send_file::<MockDriver, _, _>(&file, &tail, 8192, 16),
  )
  .expect("transfer past the end");
  assert_eq!(sent, 0, "a range past the end moves nothing");
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn send_file_handles_the_range_boundary() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/bound.bin");
  block_on(&driver, write_file(&driver, path, b"body")).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let (sender, _receiver) = driver.tcp_pair().expect("create the loopback pair");
  let sock = SockBridge {
    driver: Rc::clone(&driver),
    sock: sender,
  };

  let err = block_on(
    &driver,
    send_file::<MockDriver, _, _>(&file, &sock, u64::MAX, 2),
  )
  .expect_err("the range end overflows u64");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let sent = block_on(&driver, send_file::<MockDriver, _, _>(&file, &sock, 3, 0))
    .expect("an empty range moves nothing");
  assert_eq!(sent, 0);
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn fallback_handles_the_range_boundary() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/fallback_bound.bin");
  block_on(&driver, write_file(&driver, path, b"body")).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let (sender, _receiver) = driver.tcp_pair().expect("create the loopback pair");
  let mut sink = SockWrite {
    driver: &driver,
    sock: sender,
  };
  let pool = BufPool::new();

  let err = block_on(
    &driver,
    send_file_fallback::<MockDriver, _, _>(&file, &mut sink, u64::MAX, 2, &pool),
  )
  .expect_err("the range end overflows u64");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let sent = block_on(
    &driver,
    send_file_fallback::<MockDriver, _, _>(&file, &mut sink, 3, 0, &pool),
  )
  .expect("an empty range moves nothing");
  assert_eq!(sent, 0);
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn fallback_rejects_a_read_that_changed_the_length() {
  let driver = new_fault_driver();
  let path = Path::new("/w/overclaim.bin");
  block_on_fault(&driver, write_file(&driver, path, &[FILL_A; 100])).expect("seed the file");
  let file = block_on_fault(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let (sender, _receiver) = driver.inner.tcp_pair().expect("create the loopback pair");
  let mut sink = SockWrite {
    driver: &driver.inner,
    sock: sender,
  };
  let pool = BufPool::new();
  driver.read_over.set(1);

  let err = block_on_fault(
    &driver,
    send_file_fallback::<FaultDriver, _, _>(&file, &mut sink, 0, 1000, &pool),
  )
  .expect_err("the read claims bytes it did not deliver");
  assert_eq!(err.kind(), ErrorKind::InvalidData);
  block_on_fault(&driver, file.close()).expect("close the file");
}

#[test]
fn send_file_rejects_a_driver_mismatch() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/mismatch.bin");
  block_on(&driver, write_file(&driver, path, b"body")).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");

  let (other, _other_wake) = MockDriver::new(&DriverCfg::new()).expect("create a second driver");
  let (sender, _receiver) = other.tcp_pair().expect("create the foreign pair");
  let sock = SockBridge {
    driver: Rc::clone(&other),
    sock: sender,
  };
  let err = block_on(&driver, send_file::<MockDriver, _, _>(&file, &sock, 0, 4))
    .expect_err("the halves belong to different drivers");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn fallback_copies_through_the_pool() {
  let (driver, _wake) = new_wide_pipe_driver();
  let path = Path::new("/w/fallback.bin");
  let body: Vec<u8> = (0..STREAM_LEN)
    .map(|idx| (idx as u8).wrapping_mul(7))
    .collect();
  block_on(&driver, write_file(&driver, path, &body)).expect("seed the file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), path)).expect("open for reading");
  let (sender, receiver) = driver.tcp_pair().expect("create the loopback pair");
  let mut sink = SockWrite {
    driver: &driver,
    sock: sender,
  };
  let pool = BufPool::new();

  let sent = block_on(
    &driver,
    send_file_fallback::<MockDriver, _, _>(&file, &mut sink, 0, STREAM_LEN as u64, &pool),
  )
  .expect("copy the whole file");
  assert_eq!(sent, STREAM_LEN as u64);
  assert_eq!(
    pool.live_block_cnt(SizeClass::K64),
    0,
    "every block returned"
  );

  let mut got = Vec::with_capacity(STREAM_LEN);
  while got.len() < STREAM_LEN {
    let (res, buf) = block_on(&driver, driver.tcp_recv(&receiver, vec![0u8; 32 * 1024]));
    let cnt = res.expect("receive the copied bytes");
    assert!(cnt > 0, "the copied stream ended early");
    got.extend_from_slice(&buf[..cnt]);
  }
  assert_eq!(got, body, "the copied stream must match the file");
  block_on(&driver, file.close()).expect("close the file");
}

#[test]
fn direct_writer_reports_a_lost_stage() {
  let (driver, _wake) = new_driver();
  driver.set_direct_io(true);
  let path = Path::new("/w/lost_sector.bin");
  let file = open_rw(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);

  // One full sector is staged, so the first poll submits the sector write; the
  // block belongs to the transfer once that future is dropped.
  {
    let mut fut = pin!(writer.write(&[FILL_A; 4096]));
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the sector write is in flight"
    );
  }

  let err = block_on(&driver, writer.write(&[FILL_B; 1]))
    .expect_err("the staging sector left with the cancelled transfer");
  assert_eq!(err.kind(), ErrorKind::InvalidData);
  block_on(&driver, writer.close()).expect_err("closing cannot flush a lost sector");
}

#[test]
fn direct_writer_flush_retries_a_failed_sector_write() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/flush_retry.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.exact_len(true);

  // The sector fills and the device refuses the first write.
  driver.write_fault.set(1);
  let err = block_on_fault(&driver, writer.write(&[FILL_A; 4096]))
    .expect_err("the injected sector write fails");
  assert_eq!(err.kind(), ErrorKind::Other);
  assert_eq!(
    writer.buffered_len(),
    4096,
    "the refused sector stays staged"
  );
  assert_eq!(driver.write_cnt.get(), 1);

  // A retried flush writes that sector once and leaves nothing staged.
  block_on_fault(&driver, writer.flush()).expect("retry the refused sector");
  assert_eq!(
    writer.buffered_len(),
    0,
    "the flushed sector is no longer staged"
  );
  assert_eq!(
    driver.write_cnt.get(),
    2,
    "the sector is written exactly once"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");
  assert_eq!(
    driver.write_cnt.get(),
    2,
    "a later flush must not write again"
  );

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, vec![FILL_A; 4096]);
}

#[test]
fn direct_writer_retries_a_full_sector_without_a_read() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/rmw_retry.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ReadModifyWrite);

  driver.write_fault.set(1);
  block_on_fault(&driver, writer.write(&[FILL_A; 4096]))
    .expect_err("the injected sector write fails");
  assert_eq!(
    driver.read_cnt.get(),
    0,
    "staging a full sector reads nothing"
  );
  block_on_fault(&driver, writer.flush()).expect("retry the refused sector");
  assert_eq!(
    driver.read_cnt.get(),
    0,
    "retrying a full sector must not read the stored one"
  );
  assert_eq!(writer.buffered_len(), 0);
  block_on_fault(&driver, writer.close()).expect("close the writer");
}

#[test]
fn direct_writer_read_modify_write_reports_a_lost_stage() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/rmw_lost.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ReadModifyWrite);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage a short tail");

  // The first poll submits the stored read, the tick completes it, and the next
  // poll submits the sector write, which now owns the staging buffer.
  {
    let mut fut = pin!(writer.flush());
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the stored read is in flight"
    );
    driver.inner.tick();
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the sector write is in flight"
    );
  }
  let read_before = driver.read_cnt.get();
  assert_eq!(read_before, 1, "the stored read completed once");
  assert_eq!(writer.buffered_len(), CHUNK_A, "the tail stays staged");

  let err = block_on_fault(&driver, writer.flush())
    .expect_err("the staging sector left with the cancelled transfer");
  assert_eq!(err.kind(), ErrorKind::InvalidData);
  assert_eq!(
    driver.read_cnt.get(),
    read_before,
    "a lost stage must be reported before the stored sector is read again"
  );
  block_on_fault(&driver, writer.close()).expect_err("closing cannot flush a lost sector");
}

#[test]
fn direct_writer_retries_an_interrupted_sector_write() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/write_interrupt.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  driver.write_interrupt.set(1);

  block_on_fault(&driver, writer.write(&[FILL_A; 4096])).expect("retry the interrupted sector");
  assert_eq!(
    driver.write_cnt.get(),
    2,
    "the interrupted write is retried"
  );
  assert_eq!(writer.buffered_len(), 0);
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, vec![FILL_A; 4096]);
}

#[test]
fn direct_writer_flush_retries_a_failed_partial_write() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/partial_retry.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage a short tail");

  driver.write_fault.set(1);
  block_on_fault(&driver, writer.flush()).expect_err("the injected sector write fails");
  assert_eq!(writer.buffered_len(), CHUNK_A, "the tail stays staged");
  assert_eq!(driver.write_cnt.get(), 1);

  block_on_fault(&driver, writer.flush()).expect("retry the partial sector");
  assert_eq!(driver.write_cnt.get(), 2);
  assert_eq!(
    writer.buffered_len(),
    CHUNK_A,
    "the tail remains usable for a later write"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(&stored[..CHUNK_A], &[FILL_A; CHUNK_A]);
}

#[test]
fn direct_writer_finishes_a_failed_trim_on_retry() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/trim_retry.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.exact_len(true);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage a short tail");

  driver.set_len_fault.set(1);
  let err = block_on_fault(&driver, writer.flush()).expect_err("the injected trim fails");
  assert_eq!(err.kind(), ErrorKind::Other);
  assert_eq!(driver.write_cnt.get(), 1, "the sector reached the file");
  let write_before = driver.write_cnt.get();

  block_on_fault(&driver, writer.flush()).expect("retry the trim");
  assert_eq!(
    driver.write_cnt.get(),
    write_before,
    "the retried flush must not write the sector again"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(
    stored.len(),
    CHUNK_A,
    "the retried trim must shorten the file to the logical end"
  );
}

#[test]
fn direct_writer_syncs_again_after_a_failed_sync() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/sync_retry.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.sync_on_flush(true);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage a short tail");

  driver.sync_fault.set(1);
  block_on_fault(&driver, writer.flush()).expect_err("the injected sync fails");
  assert_eq!(driver.sync_cnt.get(), 1);
  let write_before = driver.write_cnt.get();

  block_on_fault(&driver, writer.flush()).expect("retry the sync");
  assert_eq!(driver.sync_cnt.get(), 2, "the retried flush syncs again");
  assert_eq!(
    driver.write_cnt.get(),
    write_before,
    "the retried flush must not write the sector again"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");
}

#[test]
fn direct_writer_read_modify_write_retries_an_interrupted_read() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/rmw_interrupt.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ReadModifyWrite);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage a short tail");

  driver.read_interrupt.set(1);
  block_on_fault(&driver, writer.flush()).expect("retry the interrupted stored read");
  assert_eq!(
    driver.read_cnt.get(),
    2,
    "the interrupted stored read is retried"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");

  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(&stored[..CHUNK_A], &[FILL_A; CHUNK_A]);
}

#[test]
fn direct_writer_read_modify_write_resumes_a_short_read() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/rmw_short.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ReadModifyWrite);
  driver.read_short.set(1000);

  // The empty file ends the read at once, so the first tail is zero padded.
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage the head");
  block_on_fault(&driver, writer.flush()).expect("flush past the empty file");
  assert_eq!(
    driver.read_cnt.get(),
    1,
    "an empty file ends the read at once"
  );

  // Appending past the padded sector reads it back in short pieces.
  block_on_fault(&driver, writer.write(&[FILL_B; 10])).expect("stage the appended tail");
  block_on_fault(&driver, writer.flush()).expect("flush the appended tail");
  assert!(
    driver.read_cnt.get() >= 6,
    "the stored sector must be read in short pieces until it ends"
  );
  block_on_fault(&driver, writer.close()).expect("close the writer");

  driver.read_short.set(0);
  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(
    stored.len(),
    4096,
    "read-modify-write keeps the sector length"
  );
  assert_eq!(&stored[..CHUNK_A], &[FILL_A; CHUNK_A]);
  assert_eq!(&stored[CHUNK_A..CHUNK_A + 10], &[FILL_B; 10]);
  assert_eq!(
    &stored[CHUNK_A + 10..],
    vec![0u8; 4096 - CHUNK_A - 10].as_slice(),
    "the padding past the appended bytes must stay zero"
  );
}

#[test]
fn direct_writer_syncs_on_flush() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/sync_flush.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  writer.sync_on_flush(true);

  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage one chunk");
  block_on_fault(&driver, writer.flush()).expect("flush the staged chunk");
  assert_eq!(driver.sync_cnt.get(), 1, "a flush ends with one sync");

  block_on_fault(&driver, writer.write(&[FILL_B; 4096])).expect("stage a whole sector");
  block_on_fault(&driver, writer.flush()).expect("flush the sector tail");
  assert_eq!(driver.sync_cnt.get(), 2, "every flush ends with one sync");
  block_on_fault(&driver, writer.close()).expect("close the writer");
}

#[test]
fn direct_writer_into_inner_keeps_the_staged_tail() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/into_inner.bin");
  let file = open_rw_fault(&driver, path, true);
  let mut writer = DirectBufWriter::new(file);
  block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage one chunk");

  let file = writer.into_inner();
  assert_eq!(
    block_on_fault(&driver, file.stat())
      .expect("stat the file")
      .size,
    0,
    "the staged tail never reached the file"
  );
  block_on_fault(&driver, file.close()).expect("close the file");
}

#[test]
fn direct_writer_drop_discards_the_staged_tail() {
  let driver = new_fault_driver();
  driver.inner.set_direct_io(true);
  let path = Path::new("/w/dropped_tail.bin");
  {
    let file = open_rw_fault(&driver, path, true);
    let mut writer = DirectBufWriter::new(file);
    block_on_fault(&driver, writer.write(&[FILL_A; CHUNK_A])).expect("stage one chunk");
  }
  let stored = block_on_fault(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert!(
    stored.is_empty(),
    "dropping the writer must not publish the staged tail"
  );
}

#[test]
fn pooled_writer_reports_a_lost_block() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/lost_block.bin");
  let pool = Rc::new(BufPool::new());
  let file = open_rw(&driver, path, false);
  let class = SizeClass::K16;
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);

  block_on(&driver, writer.write_all(&[FILL_A; 10])).expect("stage a small chunk");
  {
    let mut fut = pin!(writer.flush());
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the flush is in flight"
    );
  }

  let err = block_on(&driver, writer.flush()).expect_err("the staged block left with the transfer");
  assert_eq!(err.kind(), ErrorKind::BrokenPipe);
  // The writer recovers with a fresh block instead of publishing lost bytes.
  block_on(&driver, writer.write_all(b"fresh")).expect("stage after the lost block");
  block_on(&driver, writer.close()).expect("flush and close the writer");
}

#[test]
fn pooled_writer_reports_a_lost_block_once() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/lost_block_once.bin");
  let pool = Rc::new(BufPool::new());
  let file = open_rw(&driver, path, false);
  let class = SizeClass::K16;
  let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);

  block_on(&driver, writer.write_all(&[FILL_A; 10])).expect("stage a small chunk");
  {
    let mut fut = pin!(writer.flush());
    assert!(
      poll_once(fut.as_mut()).is_pending(),
      "the flush is in flight"
    );
  }

  // The block left with the cancelled transfer, so the first write that needs a
  // block reports the loss once. The next write starts a fresh block instead of
  // reporting the same loss forever.
  let err = block_on(&driver, writer.write_all(b"lost")).expect_err("the staged block left");
  assert_eq!(err.kind(), ErrorKind::BrokenPipe);
  block_on(&driver, writer.write_all(b"fresh")).expect("stage after the loss");
  block_on(&driver, writer.close()).expect("flush and close the writer");

  let stored = block_on(&driver, hio_fs::read(&driver, path)).expect("read the stored bytes");
  assert_eq!(stored, b"fresh", "the recovered block stores the new bytes");
}

#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
mod os {
  #![expect(
    clippy::disallowed_methods,
    reason = "the operating-system half moves a transfer over a loopback helper thread"
  )]

  use std::{
    env, fs,
    io::{self, Read},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    pin::pin,
    process,
    rc::Rc,
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
  };

  use hio_buf::{AlignedBuf, BufPool, SizeClass};
  use hio_fs::{
    DirectBufWriter, File as HioFsFile, FileBufReader, FileBufWriter, FlushMode, OpenOpt,
    send_file, send_file_fallback, write as write_file,
  };
  #[cfg(target_os = "linux")]
  use hio_linux::LinuxPlatform as OsPlatform;
  #[cfg(target_os = "macos")]
  use hio_mac::MacPlatform as OsPlatform;
  use hio_trait::{
    AsDriverSock, AsyncWriteRent, BufResult, Domain, DriverCfg, ErrorKind as HioTraitErrorKind,
    IoBuf, IoDriver, IoError, IoResult, IoVecBuf, NetDriver, Platform, Shutdown, SockCfg, SockType,
    TcpDriver,
  };
  #[cfg(target_os = "windows")]
  use hio_win::WinPlatform as OsPlatform;

  /// Driver of the operating system under test.
  type OsDriver = <OsPlatform as Platform>::Driver;

  /// Socket of the operating system under test.
  type OsSock = <OsDriver as NetDriver>::Sock;

  /// Wall-clock bound of one asynchronous operation.
  const OP_TIMEOUT: Duration = Duration::from_secs(10);

  /// Wait slice between two pending polls.
  const WAIT_SLICE: Duration = Duration::from_millis(20);

  /// Bytes produced by the odd-chunk stream.
  const STREAM_LEN: usize = 8192 + 512;

  /// Bytes transferred by the loopback send-file test.
  const SEND_LEN: u64 = 4096;

  /// Sector the aligned read-back uses.
  const SECTOR: usize = 4096;

  /// Offset the loopback send-file test starts from.
  const SEND_OFF: u64 = 4096;

  /// Bound the receiver puts on its single read.
  const RECV_TIMEOUT: Duration = Duration::from_secs(10);

  /// Socket wrapper that hands its driver and handle to [`send_file`].
  struct SockBridge {
    /// Driver that owns the handle.
    driver: Rc<OsDriver>,
    /// Connected handle.
    sock: OsSock,
  }

  impl AsDriverSock<OsDriver> for SockBridge {
    #[inline]
    fn driver(&self) -> &Rc<OsDriver> {
      &self.driver
    }

    #[inline]
    fn driver_sock(&self) -> &OsSock {
      &self.sock
    }
  }

  /// Stream endpoint that offers only the sequential sink half of its driver.
  struct OsSink {
    /// Driver that owns the handle.
    driver: Rc<OsDriver>,
    /// Connected handle.
    sock: OsSock,
  }

  impl AsyncWriteRent for OsSink {
    async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      self.driver.tcp_send(&self.sock, buf).await
    }

    async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      (
        Err(IoError::from(io::Error::from(io::ErrorKind::Unsupported))),
        buf,
      )
    }

    async fn flush(&mut self) -> IoResult<()> {
      Ok(())
    }

    async fn shutdown(&mut self) -> IoResult<()> {
      self.driver.tcp_shutdown(&self.sock, Shutdown::Write).await
    }
  }

  /// Tree removed when the test that owns it ends.
  struct TempDir {
    /// Root of the tree.
    path: PathBuf,
  }

  impl TempDir {
    /// Creates one empty tree named after `tag`.
    fn new(tag: &str) -> Self {
      let path = env::temp_dir().join(format!("hio_fs_buf_{tag}_{}", process::id()));
      let _ = fs::remove_dir_all(&path);
      fs::create_dir_all(&path).expect("create the temporary directory");
      Self { path }
    }

    /// Root of the tree.
    fn path(&self) -> &Path {
      &self.path
    }
  }

  impl Drop for TempDir {
    fn drop(&mut self) {
      let _ = fs::remove_dir_all(&self.path);
    }
  }

  /// Creates one driver of the operating system under test.
  fn new_driver() -> Rc<OsDriver> {
    OsPlatform::new_driver(&DriverCfg::new())
      .expect("create the operating-system driver")
      .0
  }

  /// Drives `fut` to completion on `driver`, parking between polls.
  fn block_on<F: Future>(driver: &OsDriver, fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let deadline = Instant::now() + OP_TIMEOUT;
    loop {
      if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
        return out;
      }
      assert!(Instant::now() < deadline, "operation exceeded the deadline");
      driver
        .submit_wait(Some(WAIT_SLICE))
        .expect("drive the loop");
    }
  }

  /// Opens `path` for reading and writing, creating and truncating it.
  fn open_rw(driver: &Rc<OsDriver>, path: &Path, direct: bool) -> IoResult<hio_fs::File<OsDriver>> {
    block_on(
      driver,
      OpenOpt::new(Rc::clone(driver))
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .direct(direct)
        .open(path),
    )
  }

  /// Payload produced by the odd-chunk stream.
  fn odd_payload() -> Vec<u8> {
    let mut body = vec![0x11u8; 13];
    body.extend_from_slice(&[0x22u8; 317]);
    body.extend_from_slice(&[0x33u8; STREAM_LEN - 13 - 317]);
    body
  }

  /// Full sector used to seed the read-modify-write case.
  fn seed_sector() -> Vec<u8> {
    vec![0xaau8; 4096]
  }

  /// Reads the whole file through one aligned sector at a time.
  ///
  /// The offset advances by whole sectors so an unbuffered open stays legal, and
  /// a short sector ends the loop at the file end.
  fn read_aligned(driver: &Rc<OsDriver>, path: &Path, direct: bool) -> Vec<u8> {
    let file = block_on(
      driver,
      OpenOpt::new(Rc::clone(driver))
        .read(true)
        .direct(direct)
        .open(path),
    )
    .expect("open the file for reading");
    let mut got = Vec::new();
    let mut off = 0u64;
    loop {
      let buf = AlignedBuf::with_zeroed(SECTOR);
      let (res, buf) = block_on(driver, file.read_at(buf, off));
      let cnt = res.expect("read one sector");
      if cnt == 0 {
        break;
      }
      got.extend_from_slice(&buf.as_slice()[..cnt]);
      if cnt < SECTOR {
        break;
      }
      off += SECTOR as u64;
    }
    block_on(driver, file.close()).expect("close the reader");
    got
  }

  #[test]
  fn real_direct_writer_matches_an_aligned_read() {
    let driver = new_driver();
    let dir = TempDir::new("direct_writer");
    let path = dir.path().join("odd.bin");
    let direct = match open_rw(&driver, &path, true) {
      Ok(file) => {
        assert!(
          file.driver().cap().direct_io,
          "an unbuffered open implies support"
        );
        block_on(&driver, file.close()).expect("close the probe handle");
        true
      }
      Err(err) => {
        assert!(
          matches!(
            err.kind(),
            HioTraitErrorKind::Unsupported | HioTraitErrorKind::InvalidInput
          ),
          "an unbuffered open may only fail as unsupported or invalid input, got {err}"
        );
        false
      }
    };

    // Zero padding completes the last sector and trims it back to the logical end.
    let body = odd_payload();
    let file = open_rw(&driver, &path, direct).expect("open the file");
    let mut writer = DirectBufWriter::new(file);
    writer.exact_len(true);
    for piece in body.chunks(1000) {
      block_on(&driver, writer.write(piece)).expect("stage one piece");
    }
    block_on(&driver, writer.close()).expect("flush and close the writer");
    let stored = read_aligned(&driver, &path, direct);
    assert_eq!(stored, body, "every staged byte must reach the file");

    // Read-modify-write keeps the stored bytes of the patched sector.
    let seed = seed_sector();
    let file = open_rw(&driver, &path, direct).expect("open the seed file");
    let mut writer = DirectBufWriter::new(file);
    writer.exact_len(true);
    block_on(&driver, writer.write(&seed)).expect("store the seed sector");
    block_on(&driver, writer.close()).expect("flush the seed sector");

    let stored = read_aligned(&driver, &path, direct);
    assert_eq!(stored, seed, "the seed sector must reach the file");
    let file = block_on(
      &driver,
      OpenOpt::new(Rc::clone(&driver))
        .read(true)
        .write(true)
        .direct(direct)
        .open(&path),
    )
    .expect("reopen without truncating");
    let mut writer = DirectBufWriter::new(file);
    writer.flush_mode(FlushMode::ReadModifyWrite);
    block_on(&driver, writer.write(&[0x55u8; 13])).expect("stage the patch");
    block_on(&driver, writer.close()).expect("flush the patch");
    let stored = read_aligned(&driver, &path, direct);
    assert_eq!(&stored[..13], &[0x55u8; 13]);
    assert_eq!(
      &stored[13..4096],
      &seed[13..],
      "the bytes past the patch must be unchanged"
    );
  }

  #[test]
  fn real_send_file_moves_the_range_over_loopback() {
    let driver = new_driver();
    let dir = TempDir::new("send_file");
    let path = dir.path().join("payload.bin");
    let body: Vec<u8> = (0..SEND_OFF as usize + SEND_LEN as usize)
      .map(|idx| (idx as u8).wrapping_mul(13))
      .collect();
    block_on(&driver, write_file(&driver, &path, &body)).expect("seed the file");

    let listener =
      TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind the receiver");
    let addr = listener.local_addr().expect("read the receiver address");
    let receiver = thread::spawn(move || {
      let (mut stream, _) = listener.accept().expect("accept the sender");
      stream
        .set_read_timeout(Some(RECV_TIMEOUT))
        .expect("bound the receiver read");
      let mut got = vec![0u8; SEND_LEN as usize];
      stream
        .read_exact(&mut got)
        .expect("read the transferred range");
      got
    });

    let unbound = driver
      .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
      .expect("open the sender socket");
    let sock = driver.sock_adopt(unbound).expect("adopt the sender socket");
    block_on(&driver, driver.tcp_connect(&sock, addr)).expect("connect the receiver");
    let file =
      block_on(&driver, HioFsFile::open(Rc::clone(&driver), &path)).expect("open the payload file");
    let bridge = SockBridge {
      driver: Rc::clone(&driver),
      sock,
    };
    let sent = block_on(
      &driver,
      send_file::<OsDriver, _, _>(&file, &bridge, SEND_OFF, SEND_LEN),
    )
    .expect("send the file range");
    assert_eq!(sent, SEND_LEN, "the whole range must reach the socket");
    let got = receiver.join().expect("receiver thread panicked");
    assert_eq!(
      got.as_slice(),
      &body[SEND_OFF as usize..][..SEND_LEN as usize],
      "the received bytes must be the requested range"
    );
    block_on(&driver, file.close()).expect("close the file");
    block_on(&driver, driver.sock_close(bridge.sock)).expect("close the socket");
  }

  #[test]
  fn real_pooled_stream_moves_the_stored_payload() {
    let driver = new_driver();
    let dir = TempDir::new("pooled_stream");
    let path = dir.path().join("stream.bin");
    let body: Vec<u8> = (0..STREAM_LEN)
      .map(|idx| (idx as u8).wrapping_mul(9))
      .collect();
    block_on(&driver, write_file(&driver, &path, &body)).expect("seed the file");

    let pool = Rc::new(BufPool::new());
    let class = SizeClass::K4;
    let file =
      block_on(&driver, HioFsFile::open(Rc::clone(&driver), &path)).expect("open the file");
    let mut reader = FileBufReader::with_class(file, Rc::clone(&pool), class);
    let mut got = vec![0u8; STREAM_LEN];
    block_on(&driver, reader.read_exact(&mut got)).expect("read the whole file");
    assert_eq!(got, body, "the reader must reproduce the stored bytes");
    reader.release_idle();
    block_on(&driver, reader.close()).expect("close the reader");

    let out = dir.path().join("out.bin");
    let file = open_rw(&driver, &out, false).expect("open the output file");
    let mut writer = FileBufWriter::with_class(file, Rc::clone(&pool), class);
    block_on(&driver, writer.write_all(&body)).expect("stage the whole payload");
    block_on(&driver, writer.close()).expect("close the writer");
    let stored = block_on(&driver, hio_fs::read(&driver, &out)).expect("read the output file");
    assert_eq!(stored, body, "the writer must store every staged byte");
    assert_eq!(pool.live_block_cnt(class), 0, "every block returned");
  }

  #[test]
  fn real_fallback_moves_the_range_over_loopback() {
    let driver = new_driver();
    let dir = TempDir::new("fallback");
    let path = dir.path().join("payload.bin");
    let body: Vec<u8> = (0..SEND_LEN as usize)
      .map(|idx| (idx as u8).wrapping_mul(17))
      .collect();
    block_on(&driver, write_file(&driver, &path, &body)).expect("seed the file");

    let listener =
      TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind the receiver");
    let addr = listener.local_addr().expect("read the receiver address");
    let receiver = thread::spawn(move || {
      let (mut stream, _) = listener.accept().expect("accept the sender");
      stream
        .set_read_timeout(Some(RECV_TIMEOUT))
        .expect("bound the receiver read");
      let mut got = vec![0u8; SEND_LEN as usize];
      stream
        .read_exact(&mut got)
        .expect("read the transferred range");
      got
    });

    let unbound = driver
      .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
      .expect("open the sender socket");
    let sock = driver.sock_adopt(unbound).expect("adopt the sender socket");
    block_on(&driver, driver.tcp_connect(&sock, addr)).expect("connect the receiver");
    let file =
      block_on(&driver, HioFsFile::open(Rc::clone(&driver), &path)).expect("open the payload file");
    let mut sink = OsSink {
      driver: Rc::clone(&driver),
      sock,
    };
    let pool = BufPool::new();
    let sent = block_on(
      &driver,
      send_file_fallback::<OsDriver, _, _>(&file, &mut sink, 0, SEND_LEN, &pool),
    )
    .expect("copy the file range");
    assert_eq!(sent, SEND_LEN, "the whole range must reach the socket");
    let got = receiver.join().expect("receiver thread panicked");
    assert_eq!(
      got.as_slice(),
      body.as_slice(),
      "the received bytes must be the requested range"
    );
    block_on(&driver, file.close()).expect("close the file");
    block_on(&driver, driver.sock_close(sink.sock)).expect("close the socket");
  }
}
