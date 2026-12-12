//! UDP ping-pong, managed receive and batch scenes.

use core::num::NonZeroUsize;

use super::*;

/// Fixed non-zero capacity the batch send tables allocate once.
const BATCH_CAP_NZ: NonZeroUsize = match NonZeroUsize::new(BATCH_PKT) {
  Some(cap) => cap,
  None => panic!("BATCH_PKT must be non-zero"),
};

/// Starts the datagram echo server thread.
fn start_udp() -> Srv {
  start_srv(
    "hio udp server",
    |rt| {
      rt.block_on(async {
        let echo =
          UdpSock::bind(NetCore::new(Rc::clone(rt.driver())), LOOPBACK).expect("bind udp server");
        let addr = echo.local_addr().expect("udp server addr");
        (addr, echo)
      })
    },
    |rt, echo, iter| {
      rt.block_on(async {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, mut back) = echo.recv_from(buf).await;
          let (got, from) = res.expect("udp server recv_from");
          back.truncate(got);
          let (res, mut back) = echo.send_to(back, from).await;
          res.expect("udp server send_to");
          back.resize(MSG, 0);
          buf = back;
        }
      });
    },
    |rt, echo| {
      rt.block_on(async move {
        let _ = echo.close().await;
      });
    },
  )
}

/// UDP request round trip between two bound sockets.
pub(super) struct UdpPing {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Client socket reused across batches.
  probe: Option<UdpSock<PlatDriver>>,
  /// Echo socket reused across batches.
  echo: Option<UdpSock<PlatDriver>>,
  /// Address the probe sends to.
  addr: SocketAddr,
}

impl UdpPing {
  /// Binds both sockets on the case runtime.
  pub(super) fn new() -> Self {
    let rt = HioRt::new();
    let driver = Rc::clone(rt.driver());
    let (echo, probe, addr) = rt.drive(async move {
      let core = NetCore::new(driver);
      let echo = UdpSock::bind(core.clone(), LOOPBACK).expect("bind udp server");
      let addr = echo.local_addr().expect("udp server addr");
      let probe = UdpSock::bind(core, LOOPBACK).expect("bind probe");
      (echo, probe, addr)
    });
    Self {
      rt,
      probe: Some(probe),
      echo: Some(echo),
      addr,
    }
  }
}

impl SyncCase for UdpPing {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let echo = self.echo.take().expect("udp echo");
    let probe = self.probe.take().expect("udp probe");
    let addr = self.addr;
    let (echo, probe) = self.rt.drive(async move {
      let server = hio::spawn_local(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, mut back) = echo.recv_from(buf).await;
          let (got, from) = res.expect("udp server recv_from");
          back.truncate(got);
          let (res, mut back) = echo.send_to(back, from).await;
          res.expect("udp server send_to");
          back.resize(MSG, 0);
          buf = back;
        }
        echo
      });
      let mut buf = vec![0x33_u8; MSG];
      for _ in 0..iter {
        let (res, back) = probe.send_to(buf, addr).await;
        res.expect("probe send_to");
        let (res, back) = probe.recv_from(back).await;
        let (got, _) = res.expect("probe recv_from");
        assert_eq!(got, MSG, "udp ping length");
        buf = back;
      }
      let echo = server.await.expect("udp server task");
      (echo, probe)
    });
    self.echo = Some(echo);
    self.probe = Some(probe);
    iter
  }
}

/// Scene of the managed receive comparison: pooled blocks against a caller buffer.
pub(super) const SCENE_UDP_MANAGED: &str = "net/udp_managed_64";

/// Datagrams of one managed-receive round.
///
/// The value stays below the driver pool depth: at the depth the kernel ends
/// its multishot request with `-ENOBUFS` and drops the datagram that found no
/// block, so a comparison at that size would measure a loss path instead of the
/// steady receive path (issue 198).
pub(super) const MANAGED_BATCH: usize = 32;

/// Reuses the client probe of the previous batch, binding it on first use.
fn udp_probe(
  sock: Option<UdpSock<PlatDriver>>,
  core: NetCore<PlatDriver>,
  tag: &'static str,
) -> UdpSock<PlatDriver> {
  sock.unwrap_or_else(|| UdpSock::bind(core, LOOPBACK).expect(tag))
}

/// Receives one managed burst into pooled blocks.
async fn recv_managed_burst(probe: &UdpSock<PlatDriver>, _buf: &mut Vec<u8>) {
  for _ in 0..MANAGED_BATCH {
    // The pooled block returns to the pool when it drops, so the burst
    // reuses one block instead of allocating per datagram.
    match probe.recv_managed().await {
      Ok((meta, block)) => {
        assert_eq!(meta.len, MSG, "managed udp length");
        drop(block);
      }
      Err(err) => panic!("managed probe recv_managed: {err:?}"),
    }
  }
}

/// Receives one classic burst into the caller buffer.
async fn recv_classic_burst(probe: &UdpSock<PlatDriver>, buf: &mut Vec<u8>) {
  for _ in 0..MANAGED_BATCH {
    let (res, back) = probe.recv_from(take(buf)).await;
    let (got, _) = res.expect("classic probe recv_from");
    assert_eq!(got, MSG, "classic udp length");
    *buf = back;
  }
}

/// Emits one UDP burst case sharing the echo server, send loop and burst size.
macro_rules! udp_burst_case {
  ($(#[$attr:meta])* $ty:ident, $name:literal, $tag:literal, $send_msg:literal, $recv:path) => {
    $(#[$attr])*
    pub(super) struct $ty {
      /// Client runtime.
      rt: HioRt,
      /// Server thread.
      srv: Srv,
      /// Client socket reused across batches.
      probe: Option<UdpSock<PlatDriver>>,
    }

    impl $ty {
      /// Builds the case and its server thread.
      pub(super) fn new() -> Self {
        Self {
          rt: HioRt::new(),
          srv: start_udp(),
          probe: None,
        }
      }
    }

    impl SyncCase for $ty {
      const NAME: &'static str = $name;
      fn profile_meta(&self) -> Option<ProfileMeta> {
        Some(self.rt.profile_meta())
      }
      fn run(&mut self, iter: u64) -> u64 {
        // The echo server replies once per datagram of every burst.
        self.srv.dispatch(iter * MANAGED_BATCH as u64);
        let probe = self.probe.take();
        let addr = self.srv.addr;
        let driver = Rc::clone(self.rt.driver());
        let probe = self.rt.drive(async move {
          let probe = udp_probe(probe, NetCore::new(driver), $tag);
          let mut buf = vec![0x44_u8; MSG];
          for _ in 0..iter {
            for _ in 0..MANAGED_BATCH {
              let (res, back) = probe.send_to(buf, addr).await;
              res.expect($send_msg);
              buf = back;
            }
            $recv(&probe, &mut buf).await;
          }
          probe
        });
        self.srv.wait();
        self.probe = Some(probe);
        // One iteration is one burst of `MANAGED_BATCH` datagrams.
        iter * MANAGED_BATCH as u64
      }
    }
  };
}

udp_burst_case!(
  /// Managed receive into pooled blocks over repeated bursts.
  ///
  /// The receive side is what the row measures: on the `io_uring` backend the
  /// managed form is served by the socket's multishot `recvmsg` entry, so one
  /// armed submission keeps delivering while the burst drains, while the
  /// classic row submits one receive per datagram. Both rows share one echo
  /// server, one datagram size and the same burst, so the difference is the
  /// receive cost.
  UdpManaged,
  "hio-managed",
  "bind managed probe",
  "managed probe send_to",
  recv_managed_burst
);

udp_burst_case!(
  /// Classic receive into a caller buffer over repeated bursts.
  UdpClassic,
  "hio-classic",
  "bind classic probe",
  "classic probe send_to",
  recv_classic_burst
);

/// Bytes one echoed batch stages before it is handed to `send_batch`.
const BATCH_BYTE: usize = BATCH_PKT * MSG;

// One batch must fit the receive and send tables the batch API exposes, and a
// receive that would publish past the last slot is a protocol violation rather
// than a truncation.
const _: () = assert!(BATCH_PKT <= BATCH_CAP);

/// Payload every client datagram carries, shared by the whole burst.
///
/// The payload is `'static`, so a round queues slices of it instead of owning
/// one heap buffer per datagram and the send batch allocates nothing.
static BATCH_PAYLOAD: [u8; MSG] = [0x55_u8; MSG];

/// Empty receive polls tolerated before a lockstep handoff declares a lost
/// datagram instead of spinning forever.
const SPIN_LIMIT: usize = 1 << 12;

/// Sixty-four-datagram batches exchanged between two bound sockets.
///
/// Both sockets live on the case runtime, so the scene measures one thread
/// against the two threads of the `std` row. One round is one `sendmmsg` plus
/// one `recvmmsg` per side; a dedicated server thread only added a cross-thread
/// handoff per round (issue 206). A side that finds nothing to receive yields to
/// the peer instead of parking on the driver, because the peer runs on this same
/// thread and the protocol is lockstep: a round therefore never enters the ring.
/// The two sockets, both receive batches, both send batches and the echo staging
/// block persist across batches, so a steady round performs no heap allocation:
/// the client queues shared static payloads and the echo copies what it received
/// into the staging block instead of allocating one `Vec` per datagram.
pub(super) struct UdpBatch64 {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Echo socket reused across batches.
  echo: Option<UdpSock<PlatDriver>>,
  /// Client socket reused across batches.
  probe: Option<UdpSock<PlatDriver>>,
  /// Address the probe sends to.
  addr: SocketAddr,
  /// Staging block the echo copies datagrams into before sending them back.
  stage: Option<&'static mut [u8]>,
  /// Receive slots of the echo side, allocated once.
  recv_echo: Option<UdpRecvBatch<Box<[u8; MSG]>>>,
  /// Receive slots of the probe side, allocated once.
  recv_probe: Option<UdpRecvBatch<Box<[u8; MSG]>>>,
  /// Send queue of the echo side, allocated once.
  send_echo: Option<UdpSendBatch<&'static [u8]>>,
  /// Send queue of the probe side, allocated once.
  send_probe: Option<UdpSendBatch<&'static [u8]>>,
}

impl UdpBatch64 {
  /// Binds both sockets on the case runtime.
  pub(super) fn new() -> Self {
    let rt = HioRt::new();
    let driver = Rc::clone(rt.driver());
    let (echo, probe, addr) = rt.drive(async move {
      let core = NetCore::new(driver);
      let echo = UdpSock::bind(core.clone(), LOOPBACK).expect("bind udp batch server");
      let addr = echo.local_addr().expect("udp batch server addr");
      let probe = UdpSock::bind(core, LOOPBACK).expect("bind udp batch probe");
      (echo, probe, addr)
    });
    Self {
      rt,
      echo: Some(echo),
      probe: Some(probe),
      addr,
      stage: Some(Box::leak(vec![0_u8; BATCH_BYTE].into_boxed_slice())),
      recv_echo: Some(UdpRecvBatch::with_buf_li(batch_slot_li())),
      recv_probe: Some(UdpRecvBatch::with_buf_li(batch_slot_li())),
      send_echo: Some(UdpSendBatch::with_capacity(BATCH_CAP_NZ)),
      send_probe: Some(UdpSendBatch::with_capacity(BATCH_CAP_NZ)),
    }
  }
}

/// Builds one receive table of fixed-size boxes.
///
/// A boxed array decomposes into a thin pointer token, so the batch rebuilds its
/// slots in place instead of moving one owner token per slot through a second
/// heap table.
#[expect(
  clippy::vec_box,
  reason = "a fixed-size boxed array is the fixed-capacity slot type, and its raw token stays a thin pointer"
)]
fn batch_slot_li() -> Vec<Box<[u8; MSG]>> {
  (0..BATCH_PKT).map(|_| Box::new([0_u8; MSG])).collect()
}

impl SyncCase for UdpBatch64 {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let echo = self.echo.take().expect("udp batch echo");
    let probe = self.probe.take().expect("udp batch probe");
    let stage = self.stage.take().expect("udp batch stage");
    let recv_echo = self.recv_echo.take().expect("udp batch echo slots");
    let recv_probe = self.recv_probe.take().expect("udp batch probe slots");
    let send_echo = self.send_echo.take().expect("udp batch echo queue");
    let send_probe = self.send_probe.take().expect("udp batch probe queue");
    let addr = self.addr;
    let (echo, probe, stage, recv_echo, recv_probe, send_echo, send_probe) =
      self.rt.drive(async move {
        let srv = async move {
          let mut recv = recv_echo;
          let mut send = send_echo;
          let base = stage.as_mut_ptr();
          for _ in 0..iter {
            let mut got = 0_usize;
            let mut idle = 0_usize;
            while got < BATCH_PKT {
              match echo.try_recv_batch(&mut recv) {
                Some(Ok(cnt)) => {
                  assert!(cnt > 0, "udp batch server received nothing");
                  assert!(got + cnt <= BATCH_PKT, "udp batch server overran the round");
                  idle = 0;
                  for idx in 0..cnt {
                    let (pkt, meta) = recv.pkt(idx).expect("udp batch slot");
                    let off = (got + idx) * MSG;
                    // SAFETY: `got + idx < BATCH_PKT` bounds the staging cell, and
                    // the receive batch owns a distinct allocation from the
                    // staging block, so the copy never overlaps.
                    unsafe { copy_nonoverlapping(pkt.as_ptr(), base.add(off), pkt.len()) };
                    // SAFETY: the cell is initialized by the copy above, stays in
                    // the leaked staging block for the process lifetime, and is
                    // not written again until the batch that borrows it is
                    // dropped.
                    let echoed = unsafe { from_raw_parts(base.add(off).cast_const(), pkt.len()) };
                    send.push(echoed, meta.addr).expect("udp batch push");
                  }
                  got += cnt;
                }
                Some(Err(err)) => panic!("udp batch server recv: {err:?}"),
                // The peer runs on this thread; one yield lets it queue the burst
                // instead of parking this side on the driver.
                None => {
                  idle += 1;
                  assert!(idle < SPIN_LIMIT, "udp batch server made no progress");
                  hio::yield_now().await;
                }
              }
            }
            let mut left = BATCH_PKT;
            while left > 0 {
              let (res, batch) = echo.send_batch(send).await;
              send = batch;
              let sent = res.expect("udp batch server send");
              assert!(sent > 0, "udp batch server send made no progress");
              // The kernel accepted the prefix; dropping it keeps only the tail
              // queued, so a partial send is retried instead of panicking.
              send.drain_front(sent);
              left -= sent;
            }
          }
          (echo, stage, recv, send)
        };
        let cli = async move {
          let mut recv = recv_probe;
          let mut send = send_probe;
          for _ in 0..iter {
            for _ in 0..BATCH_PKT {
              send.push(&BATCH_PAYLOAD[..], addr).expect("udp batch push");
            }
            let mut left = BATCH_PKT;
            while left > 0 {
              let (res, batch) = probe.send_batch(send).await;
              send = batch;
              let sent = res.expect("udp batch probe send");
              assert!(sent > 0, "udp batch probe send made no progress");
              send.drain_front(sent);
              left -= sent;
            }
            let mut got = 0_usize;
            let mut byte = 0_usize;
            let mut idle = 0_usize;
            while got < BATCH_PKT {
              match probe.try_recv_batch(&mut recv) {
                Some(Ok(cnt)) => {
                  assert!(cnt > 0, "udp batch probe received nothing");
                  assert!(got + cnt <= BATCH_PKT, "udp batch probe overran the round");
                  idle = 0;
                  for idx in 0..cnt {
                    let (pkt, _) = recv.pkt(idx).expect("udp batch slot");
                    byte += pkt.len();
                  }
                  got += cnt;
                }
                Some(Err(err)) => panic!("udp batch probe recv: {err:?}"),
                // Yield to the echo task instead of parking on the driver; both
                // ends share this runtime, so the reply is queued by the time the
                // task is polled again.
                None => {
                  idle += 1;
                  assert!(idle < SPIN_LIMIT, "udp batch probe made no progress");
                  hio::yield_now().await;
                }
              }
            }
            assert_eq!(byte, BATCH_PKT * MSG, "udp batch payload");
          }
          (probe, recv, send)
        };
        let ((echo, stage, recv_echo, send_echo), (probe, recv_probe, send_probe)) =
          hio::join(srv, cli).await;
        (
          echo, probe, stage, recv_echo, recv_probe, send_echo, send_probe,
        )
      });
    self.echo = Some(echo);
    self.probe = Some(probe);
    self.stage = Some(stage);
    self.recv_echo = Some(recv_echo);
    self.recv_probe = Some(recv_probe);
    self.send_echo = Some(send_echo);
    self.send_probe = Some(send_probe);
    iter * BATCH_PKT as u64
  }
}
