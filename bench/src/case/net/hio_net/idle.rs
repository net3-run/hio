//! 64-connection idle batch-watch wake scene using `IdleTcpSet`.

use hio_tcp::{IdleTcp, IdleTcpSet, idle_set};
use hio_trait::IdleEvent;

use super::*;

/// Fill byte written into the client echo buffer.
const PAYLOAD_BYTE: u8 = 0x42;

/// Number of readiness events harvested per `wait_ready` call.
const WAIT_BATCH_LEN: usize = 8;

/// Sixty-four mostly idle connections watched by one `IdleTcpSet`.
///
/// Each iteration wakes one parked socket, unparks it to echo `MSG` bytes, and
/// returns it to the idle set while the remaining 63 connections stay parked.
pub(super) struct IdleWake64 {
  /// Runtime driving both ends on one core.
  rt: HioRt,
  /// Connected client streams.
  client_li: Vec<TcpStream<PlatDriver>>,
  /// Batch watch holding the parked server streams.
  set: Option<IdleTcpSet<PlatDriver>>,
  /// Parked server handles indexed by their caller token.
  idle_li: Vec<Option<IdleTcp<PlatDriver>>>,
}

impl IdleWake64 {
  /// Builds an empty case; connections are established once in `prep`.
  pub(super) fn new() -> Self {
    Self {
      rt: HioRt::new(),
      client_li: Vec::new(),
      set: None,
      idle_li: Vec::new(),
    }
  }
}

impl SyncCase for IdleWake64 {
  const NAME: &'static str = "hio";

  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }

  fn prep(&mut self) {
    if !self.client_li.is_empty() {
      return;
    }
    let driver = Rc::clone(self.rt.driver());
    let (client_li, set, idle_li) = self.rt.drive(async move {
      let core = NetCore::new(driver);
      let listener = TcpListener::bind(core.clone(), LOOPBACK).expect("bind idle wake");
      let addr = listener.local_addr().expect("idle wake addr");
      let mut set = idle_set(core.clone()).expect("idle set");
      let mut client_li = Vec::with_capacity(MULTI_CONN);
      let mut idle_li = Vec::with_capacity(MULTI_CONN);
      for idx in 0..MULTI_CONN {
        let client = TcpStream::connect(core.clone(), addr)
          .await
          .expect("connect idle client");
        client.set_nodelay(true).expect("client nodelay");
        let (srv, _) = listener.accept().await.expect("accept idle srv");
        srv.set_nodelay(true).expect("srv nodelay");
        let idle = set
          .park(srv, idx as u64)
          .map_err(|(_, err)| err)
          .expect("park idle srv");
        client_li.push(client);
        idle_li.push(Some(idle));
      }
      (client_li, set, idle_li)
    });
    self.client_li = client_li;
    self.set = Some(set);
    self.idle_li = idle_li;
  }

  fn run(&mut self, iter: u64) -> u64 {
    let mut client_li = take(&mut self.client_li);
    let mut set = self.set.take().expect("idle set");
    let mut idle_li = take(&mut self.idle_li);
    let (client_li, set, idle_li, cbuf, sbuf) = self.rt.drive(async move {
      let mut cbuf = vec![PAYLOAD_BYTE; MSG];
      let mut sbuf = vec![0_u8; MSG];
      let cli = async move {
        for step in 0..iter {
          let sock = &mut client_li[(step as usize) % MULTI_CONN];
          let (res, back) = sock.write_all(cbuf).await;
          res.expect("idle client write");
          let (res, back) = sock.read_exact(back).await;
          res.expect("idle client read");
          cbuf = back;
        }
        (client_li, cbuf)
      };
      let srv = async move {
        let mut out = [IdleEvent {
          token: 0,
          hup: false,
        }; WAIT_BATCH_LEN];
        let mut done = 0u64;
        while done < iter {
          let cnt = set.wait_ready(&mut out).await.expect("wait ready");
          for ev in &out[..cnt] {
            let idx = ev.token as usize;
            let idle = idle_li[idx].take().expect("parked handle");
            let mut sock = set.unpark(idle).expect("unpark handle");
            let (res, back) = sock.read_exact(sbuf).await;
            res.expect("idle srv read");
            let (res, back) = sock.write_all(back).await;
            res.expect("idle srv write");
            sbuf = back;
            idle_li[idx] = Some(
              set
                .park(sock, idx as u64)
                .map_err(|(_, err)| err)
                .expect("repark handle"),
            );
            done += 1;
          }
        }
        (set, idle_li, sbuf)
      };
      let ((client_li, cbuf), (set, idle_li, sbuf)) = hio::join(cli, srv).await;
      (client_li, set, idle_li, cbuf, sbuf)
    });
    black_box(cbuf.as_init());
    black_box(sbuf.as_init());
    self.client_li = client_li;
    self.set = Some(set);
    self.idle_li = idle_li;
    iter
  }
}
