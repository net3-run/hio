#![cfg(all(target_os = "macos", feature = "net", feature = "uds"))]
#![expect(
  clippy::disallowed_types,
  reason = "integration tests share process-wide fixtures across threads with a lock and counters"
)]

//! Integration tests for [`NetExtDriver`] options/peek/vec and [`UdsHandlePassDriver`] `SCM_RIGHTS`.

use std::{
  env, fs,
  io::{ErrorKind, Read, Write},
  mem::{size_of_val, zeroed},
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::net::UnixListener as StdUnixListener,
  },
  path::PathBuf,
  process, ptr,
  sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
  },
  time::Duration,
};

use fs::File;
use hio_exec::Executor;
use hio_mac::MacDriver;
#[cfg(feature = "udp")]
use hio_trait::UdpDriver;
use hio_trait::{
  Domain, DriverCfg, NetDriver, NetExtDriver, SockCfg, SockKeepAlive, SockType, UdsDriver,
  UdsHandlePassDriver,
};
use libc::{
  CMSG_DATA, CMSG_FIRSTHDR, CMSG_LEN, CMSG_SPACE, F_GETFD, FD_CLOEXEC, SCM_RIGHTS, SOL_SOCKET,
  c_uint, c_void, fcntl, iovec, msghdr, pipe, sendmsg, socklen_t,
};

static PROCESS_LOCK: Mutex<()> = Mutex::new(());
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn process_guard() -> MutexGuard<'static, ()> {
  PROCESS_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn open_fd_cnt() -> usize {
  fs::read_dir("/dev/fd").expect("/dev/fd").flatten().count()
}

struct TempDir {
  dir: PathBuf,
}

impl TempDir {
  fn new(tag: &str) -> Self {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("hio_mac_net_ext_{}_{tag}_{seq}", process::id()));
    fs::create_dir_all(&dir).expect("create temp dir");
    Self { dir }
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

#[test]
fn sock_options_keepalive_linger_broadcast_ttl_fionread_and_peek() {
  let _guard = process_guard();
  let tmp = TempDir::new("opts");
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    // Verify stream options on TCP socket.
    let unbound_tcp = exec
      .driver()
      .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
      .expect("open tcp");
    let tcp_sock = exec.driver().sock_adopt(unbound_tcp).expect("adopt tcp");
    exec
      .driver()
      .set_keepalive(
        &tcp_sock,
        SockKeepAlive {
          enabled: true,
          idle_sec: 15,
          interval_sec: 3,
          probe_cnt: None,
        },
      )
      .expect("set keepalive");
    let ka = exec
      .driver()
      .sock_keepalive(&tcp_sock)
      .expect("get keepalive");
    assert!(ka.enabled);
    assert_eq!(ka.idle_sec, 15);
    assert_eq!(ka.interval_sec, 3);

    exec
      .driver()
      .set_linger(&tcp_sock, Some(Duration::from_secs(2)))
      .expect("set linger");
    assert_eq!(
      exec.driver().sock_linger(&tcp_sock).expect("get linger"),
      Some(Duration::from_secs(2))
    );
    exec
      .driver()
      .set_linger(&tcp_sock, None)
      .expect("disable linger");
    assert_eq!(
      exec.driver().sock_linger(&tcp_sock).expect("get disabled"),
      None
    );

    exec.driver().set_ip_ttl(&tcp_sock, 42).expect("set ip ttl");
    assert_eq!(exec.driver().sock_ip_ttl(&tcp_sock).expect("get ttl"), 42);
    exec.driver().sock_close(tcp_sock).await.expect("close tcp");

    // Verify UDP broadcast opt.
    let unbound_udp = exec
      .driver()
      .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
      .expect("open udp");
    let udp_sock = exec.driver().sock_adopt(unbound_udp).expect("adopt udp");
    exec
      .driver()
      .set_broadcast(&udp_sock, true)
      .expect("set broadcast");
    assert!(
      exec
        .driver()
        .sock_broadcast(&udp_sock)
        .expect("get broadcast")
    );
    exec.driver().sock_close(udp_sock).await.expect("close udp");

    // Verify FIONREAD + MSG_PEEK preserves receive cursor over UDS pair.
    let sock_path = tmp.dir.join("peek.sock");
    let listener = exec.driver().uds_bind(vp(&sock_path)).expect("bind");
    exec.driver().uds_listen(&listener, 8).expect("listen");
    let client = exec
      .driver()
      .uds_connect(vp(&sock_path))
      .await
      .expect("connect");
    let server_u = exec
      .driver()
      .uds_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = exec.driver().sock_adopt(server_u).expect("adopt");

    let (w_res, _) = exec
      .driver()
      .uds_send(&client, b"hello_peek".to_vec())
      .await;
    assert_eq!(w_res.expect("send"), 10);

    let (p_res, p_buf) = exec.driver().sock_recv_peek(&server, vec![0u8; 5]).await;
    assert_eq!(p_res.expect("peek"), 5);
    assert_eq!(&p_buf, b"hello");

    let avail = exec.driver().sock_fionread(&server).expect("fionread");
    assert_eq!(avail, 10);

    let (r_res, r_buf) = exec.driver().uds_recv(&server, vec![0u8; 16]).await;
    assert_eq!(r_res.expect("recv"), 10);
    assert_eq!(&r_buf, b"hello_peek");

    exec
      .driver()
      .sock_close(client)
      .await
      .expect("close client");
    exec
      .driver()
      .sock_close(server)
      .await
      .expect("close server");
    exec
      .driver()
      .sock_close(listener)
      .await
      .expect("close listener");
  });
}

#[cfg(feature = "udp")]
#[test]
fn udp_scatter_gather_vec_roundtrip() {
  let _guard = process_guard();
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let srv_u = exec
      .driver()
      .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
      .expect("open");
    let cli_u = exec
      .driver()
      .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
      .expect("open");
    let srv = exec.driver().sock_adopt(srv_u).expect("adopt srv");
    let cli = exec.driver().sock_adopt(cli_u).expect("adopt cli");

    exec
      .driver()
      .udp_bind(&srv, "127.0.0.1:0".parse().expect("addr"))
      .expect("bind");
    let dst = exec.driver().udp_local_addr(&srv).expect("local addr");

    let chunk_li = vec![b"PART1-".to_vec(), b"PART2".to_vec()];
    let (s_res, _) = exec.driver().udp_send_vec_to(&cli, chunk_li, dst).await;
    assert_eq!(s_res.expect("send vec"), 11);

    let r_buf_li = vec![vec![0u8; 6], vec![0u8; 8]];
    let (r_res, r_buf_li) = exec.driver().udp_recv_vec_from(&srv, r_buf_li).await;
    let (n, _peer) = r_res.expect("recv vec");
    assert_eq!(n, 11);
    assert_eq!(&r_buf_li[0], b"PART1-");
    assert_eq!(&r_buf_li[1], b"PART2");

    exec.driver().sock_close(cli).await.expect("close cli");
    exec.driver().sock_close(srv).await.expect("close srv");
  });
}

#[test]
fn uds_pass_multiple_fds_cloexec_and_ctrunc_leak_free() {
  let _guard = process_guard();
  let tmp = TempDir::new("pass");
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let sock_path = tmp.dir.join("pass.sock");
    let listener = exec.driver().uds_bind(vp(&sock_path)).expect("bind");
    exec.driver().uds_listen(&listener, 8).expect("listen");

    let client = exec
      .driver()
      .uds_connect(vp(&sock_path))
      .await
      .expect("connect");
    let server_u = exec
      .driver()
      .uds_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = exec.driver().sock_adopt(server_u).expect("adopt");

    // Prepare 2 pipes and pass read ends to server cleanly.
    let mut pipe_a = [0; 2];
    let mut pipe_b = [0; 2];
    // SAFETY: valid 2-element arrays.
    unsafe {
      assert_eq!(pipe(pipe_a.as_mut_ptr()), 0);
      assert_eq!(pipe(pipe_b.as_mut_ptr()), 0);
    }
    // SAFETY: fresh fds from pipe.
    let (rd_a, mut wr_a) = unsafe {
      (
        OwnedFd::from_raw_fd(pipe_a[0]),
        File::from_raw_fd(pipe_a[1]),
      )
    };
    // SAFETY: fresh fds from pipe.
    let (rd_b, mut wr_b) = unsafe {
      (
        OwnedFd::from_raw_fd(pipe_b[0]),
        File::from_raw_fd(pipe_b[1]),
      )
    };
    let send_handle_li = [rd_a.as_raw_fd(), rd_b.as_raw_fd()];

    let (s_res, _) = exec
      .driver()
      .uds_send_with_handle(&client, b"fds!".to_vec(), &send_handle_li)
      .await;
    assert_eq!(s_res.expect("send handles"), 4);

    let mut recv_handle_li = Vec::new();
    let (r_res, r_buf) = exec
      .driver()
      .uds_recv_with_handle(&server, vec![0u8; 16], &mut recv_handle_li)
      .await;
    assert_eq!(r_res.expect("recv handles"), 4);
    assert_eq!(&r_buf, b"fds!");
    assert_eq!(recv_handle_li.len(), 2);

    // Verify FD_CLOEXEC set on received descriptors and data transfers across them cleanly.
    wr_a.write_all(b"A").expect("write a");
    wr_b.write_all(b"B").expect("write b");
    for (idx, expected) in [(recv_handle_li[0], b"A"), (recv_handle_li[1], b"B")] {
      // SAFETY: `idx` is an open received fd owned here.
      let flags = unsafe { fcntl(idx, F_GETFD) };
      assert_ne!(flags & FD_CLOEXEC, 0, "received fd missing FD_CLOEXEC");
      // SAFETY: transferring ownership of `idx` to `fs::File` for read + drop.
      let mut rx_file = unsafe { File::from_raw_fd(idx) };
      let mut one = [0u8; 1];
      rx_file.read_exact(&mut one).expect("read passed pipe");
      assert_eq!(&one, expected);
    }

    drop((rd_a, wr_a, rd_b, wr_b));
    exec
      .driver()
      .sock_close(client)
      .await
      .expect("close client");
    exec
      .driver()
      .sock_close(server)
      .await
      .expect("close server");
    exec
      .driver()
      .sock_close(listener)
      .await
      .expect("close listener");
  });

  // Verify normal MAX_PASS_FD (64) batch transfer has zero descriptor leak.
  let max_base_cnt = open_fd_cnt();
  {
    let batch_sock = tmp.dir.join("batch64.sock");
    let listener = exec
      .driver()
      .uds_bind(vp(&batch_sock))
      .expect("bind batch64");
    exec
      .driver()
      .uds_listen(&listener, 8)
      .expect("listen batch64");
    let mut batch_pipe = [0; 2];
    // SAFETY: valid 2-element array.
    assert_eq!(unsafe { pipe(batch_pipe.as_mut_ptr()) }, 0);
    // SAFETY: fresh pipe descriptors.
    let (b_rd, _b_wr) = unsafe {
      (
        OwnedFd::from_raw_fd(batch_pipe[0]),
        OwnedFd::from_raw_fd(batch_pipe[1]),
      )
    };
    let batch_handle_li = [b_rd.as_raw_fd(); 64];
    exec.block_on(async {
      let cli = exec
        .driver()
        .uds_connect(vp(&batch_sock))
        .await
        .expect("connect batch64");
      let srv_u = exec
        .driver()
        .uds_accept_unbound(&listener)
        .await
        .expect("accept batch64");
      let srv = exec.driver().sock_adopt(srv_u).expect("adopt batch64");
      let (s_res, _) = exec
        .driver()
        .uds_send_with_handle(&cli, b"64".to_vec(), &batch_handle_li)
        .await;
      assert_eq!(s_res.expect("send 64"), 2);
      let mut got_li = Vec::new();
      let (r_res, r_buf) = exec
        .driver()
        .uds_recv_with_handle(&srv, vec![0u8; 8], &mut got_li)
        .await;
      assert_eq!(r_res.expect("recv 64"), 2);
      assert_eq!(&r_buf, b"64");
      assert_eq!(got_li.len(), 64);
      for fd in got_li {
        // SAFETY: `fd` is a newly received open descriptor transferred cleanly.
        let _owned = unsafe { OwnedFd::from_raw_fd(fd) };
      }
      exec.driver().sock_close(cli).await.expect("close cli");
      exec.driver().sock_close(srv).await.expect("close srv");
      exec
        .driver()
        .sock_close(listener)
        .await
        .expect("close listener");
    });
  }
  assert_eq!(open_fd_cnt(), max_base_cnt, "64-fd pass leaked descriptors");

  // Verify MSG_CTRUNC cleanup: send 126 fds (1 past 512B CmsgPassBuf capacity of 125 fds).
  // XNU `unp_externalize` allocates all 126 fds in the receiver before truncating the user
  // cmsg buffer to 125 visible slots, so `RecvFdGuard` closes all 125 visible descriptors
  // without stack OOB or double-close, leaving at most 1 truncated kernel fd unreachable.
  let trunc_base_cnt = open_fd_cnt();
  {
    let trunc_sock = tmp.dir.join("trunc.sock");
    let std_listener = StdUnixListener::bind(&trunc_sock).expect("bind std");
    let mut src_pipe = [0; 2];
    // SAFETY: valid 2-element array.
    assert_eq!(unsafe { pipe(src_pipe.as_mut_ptr()) }, 0);
    // SAFETY: fresh pipe.
    let p_rd = unsafe { OwnedFd::from_raw_fd(src_pipe[0]) };
    // SAFETY: fresh pipe.
    let p_wr = unsafe { OwnedFd::from_raw_fd(src_pipe[1]) };
    let pass_li: Vec<RawFd> = vec![p_rd.as_raw_fd(); 126];
    let cmsg_data_len = size_of_val(pass_li.as_slice());
    // SAFETY: CMSG_SPACE computes control size.
    let space = unsafe { CMSG_SPACE(cmsg_data_len as c_uint) } as usize;
    let mut cbuf = vec![0u64; space.div_ceil(8)];

    exec.block_on(async {
      let cli = exec
        .driver()
        .uds_connect(vp(&trunc_sock))
        .await
        .expect("mac connect");
      let (std_srv, _) = std_listener.accept().expect("std accept");
      let mut b = [b'T'; 1];
      let mut iov = iovec {
        iov_base: b.as_mut_ptr().cast::<c_void>(),
        iov_len: 1,
      };
      // SAFETY: zeroed msghdr POD before assigning fields.
      let mut msg: msghdr = unsafe { zeroed() };
      msg.msg_iov = &raw mut iov;
      msg.msg_iovlen = 1;
      msg.msg_control = cbuf.as_mut_ptr().cast::<c_void>();
      msg.msg_controllen = space as socklen_t;
      // SAFETY: sending oversized SCM_RIGHTS from std_srv to trigger MSG_CTRUNC on MacDriver recv.
      unsafe {
        let hdr = CMSG_FIRSTHDR(&raw const msg);
        assert!(!hdr.is_null());
        (*hdr).cmsg_level = SOL_SOCKET;
        (*hdr).cmsg_type = SCM_RIGHTS;
        (*hdr).cmsg_len = CMSG_LEN(cmsg_data_len as c_uint) as socklen_t;
        ptr::copy_nonoverlapping(
          pass_li.as_ptr(),
          CMSG_DATA(hdr).cast::<RawFd>(),
          pass_li.len(),
        );
        assert_eq!(sendmsg(std_srv.as_raw_fd(), &raw const msg, 0), 1);
      }
      let mut out_li = Vec::new();
      let (res, _) = exec
        .driver()
        .uds_recv_with_handle(&cli, vec![0u8; 8], &mut out_li)
        .await;
      assert_eq!(
        res.expect_err("must fail on MSG_CTRUNC").kind(),
        ErrorKind::InvalidData
      );
      assert!(out_li.is_empty());
      exec.driver().sock_close(cli).await.expect("close cli");
    });
    drop((p_rd, p_wr, std_listener));
  }
  assert!(
    open_fd_cnt() <= trunc_base_cnt + 1,
    "MSG_CTRUNC leaked visible descriptors: after={} base={}",
    open_fd_cnt(),
    trunc_base_cnt
  );
}

use std::path::Path as StdPath;

use hio_trait::PathView;

/// Borrows `path` as the contract view.
fn vp<T: AsRef<StdPath> + ?Sized>(path: &T) -> PathView<'_> {
  PathView::from(path.as_ref())
}
