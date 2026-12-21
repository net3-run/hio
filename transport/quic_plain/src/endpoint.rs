//! Per-core `!Send` plaintext QUIC endpoint, connection, and bidirectional streams.

use core::mem;
use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::poll_fn,
  net::SocketAddr,
  rc::Rc,
  task::{Poll, Waker},
  time::Duration,
};

use hio_exec::{JoinHandle, spawn_local};
use hio_net::NetCore;
use hio_quic_core::{
  MAX_UDP,
  dcid::{DCID_LEN, DCID_TAG, Dcid, DcidRoute, SUFFIX_LEN},
  error::{Error, Result},
  frame::{self, AckRange, Frame, FrameRef},
  packet::{
    self, EncodeCfg, KEY_PHASE_BIT, MIN_PAYLOAD, PacketKind, PacketMeta, SAMPLE_LEN, decode_pn,
    encode_with, header_len,
  },
  stream::Assembler,
  varint::Reader,
};
use hio_trait::UdpDriver;
use hio_udp::UdpSock;
use ihash::{HashMap, HashMapExt};

use crate::protect::{PlainMode, PlainProtect};

/// Default UDP payload ceiling for plaintext QUIC packets.
const DEFAULT_MAX_UDP: usize = 1400;
/// Maximum payload bytes placed into one `STREAM` frame chunk.
const MAX_STREAM_CHUNK: usize = 1200;
/// Default packet number width used in plaintext headers.
const DEFAULT_PN_LEN: usize = 2;
/// Reserved UDP receive buffer size.
const RECV_BUF_LEN: usize = 4096;
/// Minimal 1-byte marker sent in an Initial handshake packet.
const HELLO_MAGIC: u8 = 0x50;

/// Configuration for a [`PlainEndpoint`].
#[derive(Debug, Clone, Copy)]
pub struct PlainCfg {
  /// Hot-restart routing prefix `(gen, core)` embedded in every server DCID.
  pub route: DcidRoute,
  /// Optional CRC32C packet integrity mode.
  pub mode: PlainMode,
  /// Maximum UDP datagram payload size.
  pub max_udp: usize,
  /// Connection idle timeout hint.
  pub idle_timeout: Duration,
}

impl PlainCfg {
  /// Constructs a default configuration for the given routing slot.
  pub fn new(route: DcidRoute) -> Self {
    Self {
      route,
      mode: PlainMode::Crc32c,
      max_udp: DEFAULT_MAX_UDP,
      idle_timeout: Duration::from_secs(30),
    }
  }

  /// Sets the integrity protection mode.
  pub fn with_mode(mut self, mode: PlainMode) -> Self {
    self.mode = mode;
    self
  }
}

struct StreamState {
  asm: Assembler,
  fin_recv: bool,
  fin_sent: bool,
  closed: bool,
  send_off: u64,
  waker_li: Vec<Waker>,
}

impl StreamState {
  fn new() -> Self {
    Self {
      asm: Assembler::default(),
      fin_recv: false,
      fin_sent: false,
      closed: false,
      send_off: 0,
      waker_li: Vec::new(),
    }
  }

  fn wake_all(&mut self) {
    let li = mem::take(&mut self.waker_li);
    for w in li {
      w.wake();
    }
  }
}

struct ConnState {
  peer_addr: SocketAddr,
  local_dcid: [u8; DCID_LEN],
  peer_dcid: [u8; DCID_LEN],
  is_server: bool,
  established: bool,
  peer_draining: bool,
  closed: bool,
  next_pn: u64,
  largest_recv: Option<u64>,
  next_bidi_id: u64,
  stream_map: HashMap<u64, StreamState>,
  accept_q: VecDeque<u64>,
  accept_waker_li: Vec<Waker>,
  ready_waker_li: Vec<Waker>,
}

impl ConnState {
  fn new(
    peer_addr: SocketAddr,
    local_dcid: [u8; DCID_LEN],
    peer_dcid: [u8; DCID_LEN],
    is_server: bool,
  ) -> Self {
    Self {
      peer_addr,
      local_dcid,
      peer_dcid,
      is_server,
      established: false,
      peer_draining: false,
      closed: false,
      next_pn: 1,
      largest_recv: None,
      // RFC 9000: client-initiated bidi streams = 0, 4, 8...; server = 1, 5, 9...
      next_bidi_id: if is_server { 1 } else { 0 },
      stream_map: HashMap::new(),
      accept_q: VecDeque::new(),
      accept_waker_li: Vec::new(),
      ready_waker_li: Vec::new(),
    }
  }

  fn next_packet_num(&mut self) -> u64 {
    let pn = self.next_pn;
    self.next_pn += 1;
    pn
  }

  fn wake_ready(&mut self) {
    let li = mem::take(&mut self.ready_waker_li);
    for w in li {
      w.wake();
    }
  }

  fn wake_accept(&mut self) {
    let li = mem::take(&mut self.accept_waker_li);
    for w in li {
      w.wake();
    }
  }

  fn close_all(&mut self) {
    self.closed = true;
    self.wake_ready();
    self.wake_accept();
    for st in self.stream_map.values_mut() {
      st.closed = true;
      st.wake_all();
    }
  }
}

type ConnRef = Rc<RefCell<ConnState>>;
type ConnMap = HashMap<[u8; DCID_LEN], ConnRef>;

struct OutPacket<'a> {
  peer_addr: SocketAddr,
  kind: PacketKind,
  dcid: &'a [u8],
  scid: &'a [u8],
  pn: u64,
  payload: &'a [u8],
  mark_drain: bool,
}

struct EndpointInner<D: UdpDriver> {
  sock: Rc<UdpSock<D>>,
  cfg: PlainCfg,
  protect: PlainProtect,
  draining: Cell<bool>,
  conn_map: RefCell<ConnMap>,
  accept_q: RefCell<VecDeque<ConnRef>>,
  accept_waker_li: RefCell<Vec<Waker>>,
}

impl<D: UdpDriver + 'static> EndpointInner<D> {
  fn wake_accept(&self) {
    let li = mem::take(&mut *self.accept_waker_li.borrow_mut());
    for w in li {
      w.wake();
    }
  }

  async fn send_packet(&self, pkt: OutPacket<'_>) -> Result<()> {
    let mut cfg = EncodeCfg {
      kind: pkt.kind,
      dcid: pkt.dcid,
      scid: pkt.scid,
      token: &[],
      pn: pkt.pn,
      pn_len: DEFAULT_PN_LEN,
      pad_to: 0,
    };
    let hlen = header_len(&cfg);
    // Keep at least `pn_len + 4 + SAMPLE_LEN` bytes after `pn_off` so shared
    // `hio_quic_core::packet::{parse, encode_with}` bounds always hold.
    cfg.pad_to = hlen + 4 + SAMPLE_LEN;
    let mut out = Vec::with_capacity(cfg.pad_to.max(hlen + pkt.payload.len().max(MIN_PAYLOAD)) + 8);
    encode_with(
      &self.protect,
      &self.protect,
      pkt.mark_drain,
      &cfg,
      pkt.payload,
      &mut out,
    )?;
    let (res, _) = self.sock.send_to(out, pkt.peer_addr).await;
    res.map_err(Error::from)?;
    Ok(())
  }

  async fn handle_datagram(self: &Rc<Self>, buf: &mut [u8], from: SocketAddr) {
    let Ok(meta) = packet::parse(buf, 0, DCID_LEN) else {
      return;
    };
    match meta.kind {
      PacketKind::Initial => self.handle_initial(buf, &meta, from).await,
      PacketKind::Short => self.handle_short(buf, &meta, from).await,
      _ => {}
    }
  }

  async fn handle_initial(self: &Rc<Self>, buf: &mut [u8], meta: &PacketMeta, from: SocketAddr) {
    let mut dcid = [0_u8; DCID_LEN];
    let mut scid = [0_u8; DCID_LEN];
    if meta.dcid_len != DCID_LEN || meta.scid_len != DCID_LEN {
      return;
    }
    dcid.copy_from_slice(meta.dcid(buf));
    scid.copy_from_slice(meta.scid(buf));
    let pn_bytes = &buf[meta.pn_off..meta.pn_off + DEFAULT_PN_LEN];
    let _pn = decode_pn(
      None,
      u16::from_be_bytes([pn_bytes[0], pn_bytes[1]]) as u64,
      DEFAULT_PN_LEN,
    );
    let hlen = meta.pn_off + DEFAULT_PN_LEN;
    let Ok(plain) = packet::decrypt(&self.protect, &mut buf[..meta.end], hlen, _pn) else {
      return;
    };
    if plain.first().copied() != Some(HELLO_MAGIC) {
      return;
    }

    // Check if this is a server reply matching an existing client connection.
    let existing = self.conn_map.borrow().get(&dcid).cloned();
    if let Some(conn_rc) = existing {
      let mut conn = conn_rc.borrow_mut();
      if !conn.is_server && !conn.established {
        conn.peer_dcid = scid;
        conn.peer_addr = from;
        conn.established = true;
        conn.wake_ready();
      }
      return;
    }

    // Incoming client Initial: reject if this generation is draining.
    if self.draining.get() {
      return;
    }
    let local_dcid = fresh_routed_dcid(self.cfg.route);
    let conn = Rc::new(RefCell::new(ConnState::new(from, local_dcid, scid, true)));
    conn.borrow_mut().established = true;
    self
      .conn_map
      .borrow_mut()
      .insert(local_dcid, Rc::clone(&conn));
    self.accept_q.borrow_mut().push_back(conn);
    self.wake_accept();

    let hello = [HELLO_MAGIC, 0, 0, 0];
    let _ = self
      .send_packet(OutPacket {
        peer_addr: from,
        kind: PacketKind::Initial,
        dcid: &scid,
        scid: &local_dcid,
        pn: 1,
        payload: &hello,
        mark_drain: false,
      })
      .await;
  }

  async fn handle_short(self: &Rc<Self>, buf: &mut [u8], meta: &PacketMeta, from: SocketAddr) {
    let mut dcid = [0_u8; DCID_LEN];
    dcid.copy_from_slice(meta.dcid(buf));
    let Some(conn_rc) = self.conn_map.borrow().get(&dcid).cloned() else {
      return;
    };
    let first = buf[0];
    let pn_len = usize::from(first & 0x3) + 1;
    let mut truncated = 0_u64;
    for b in &buf[meta.pn_off..meta.pn_off + pn_len] {
      truncated = (truncated << 8) | u64::from(*b);
    }
    let largest = conn_rc.borrow().largest_recv;
    let pn = decode_pn(largest, truncated, pn_len);
    let hlen = meta.pn_off + pn_len;
    let Ok(payload_ref) = packet::decrypt(&self.protect, &mut buf[..meta.end], hlen, pn) else {
      return;
    };
    let payload = payload_ref.to_vec();

    let mut need_ack = false;
    {
      let mut conn = conn_rc.borrow_mut();
      conn.peer_addr = from;
      conn.largest_recv = Some(conn.largest_recv.map_or(pn, |v| v.max(pn)));
      if !conn.is_server && first & KEY_PHASE_BIT != 0 {
        conn.peer_draining = true;
      }
      let mut rd = Reader::new(&payload);
      while rd.remaining() > 0 {
        let Ok(fr) = frame::decode_ref(&mut rd) else {
          break;
        };
        match fr {
          FrameRef::Owned(Frame::Padding) | FrameRef::Owned(Frame::Ack { .. }) => {}
          FrameRef::Owned(Frame::Ping) => need_ack = true,
          FrameRef::Stream {
            id,
            offset,
            fin,
            data,
          } => {
            need_ack = true;
            let is_new = !conn.stream_map.contains_key(&id);
            if is_new && conn.is_server && self.draining.get() {
              continue;
            }
            let st = conn.stream_map.entry(id).or_insert_with(StreamState::new);
            let _ = st.asm.insert(offset, data, fin);
            if fin {
              st.fin_recv = true;
            }
            st.wake_all();
            if is_new {
              conn.accept_q.push_back(id);
              conn.wake_accept();
            }
          }
          FrameRef::Owned(Frame::ConnectionClose { .. }) => {
            conn.close_all();
            break;
          }
          _ => {}
        }
      }
    }

    if need_ack {
      let (peer_addr, peer_dcid, ack_pn) = {
        let mut conn = conn_rc.borrow_mut();
        (conn.peer_addr, conn.peer_dcid, conn.next_packet_num())
      };
      let mut ack_buf = Vec::with_capacity(16);
      Frame::Ack {
        delay: 0,
        range_li: vec![AckRange {
          smallest: pn,
          largest: pn,
        }],
      }
      .encode(&mut ack_buf);
      let _ = self
        .send_packet(OutPacket {
          peer_addr,
          kind: PacketKind::Short,
          dcid: &peer_dcid,
          scid: &[],
          pn: ack_pn,
          payload: &ack_buf,
          mark_drain: self.draining.get(),
        })
        .await;
    }
  }
}

/// Per-core `!Send` plaintext QUIC endpoint.
pub struct PlainEndpoint<D: UdpDriver> {
  inner: Rc<EndpointInner<D>>,
  _task: JoinHandle<()>,
}

impl<D: UdpDriver + 'static> PlainEndpoint<D> {
  /// Binds a plaintext QUIC endpoint onto `addr` using `core`.
  pub fn bind(core: NetCore<D>, addr: SocketAddr, mut cfg: PlainCfg) -> Result<Self> {
    if cfg.max_udp == 0 || cfg.max_udp > MAX_UDP {
      cfg.max_udp = DEFAULT_MAX_UDP;
    }
    let sock = Rc::new(UdpSock::bind(core, addr)?);
    let inner = Rc::new(EndpointInner {
      sock: Rc::clone(&sock),
      cfg,
      protect: PlainProtect::new(cfg.mode),
      draining: Cell::new(false),
      conn_map: RefCell::new(HashMap::new()),
      accept_q: RefCell::new(VecDeque::new()),
      accept_waker_li: RefCell::new(Vec::new()),
    });
    let loop_inner = Rc::clone(&inner);
    let task = spawn_local(async move {
      let mut buf = vec![0_u8; RECV_BUF_LEN];
      loop {
        let (res, returned) = loop_inner.sock.recv_from(buf).await;
        buf = returned;
        let Ok((n, from)) = res else {
          break;
        };
        loop_inner.handle_datagram(&mut buf[..n], from).await;
      }
    });
    Ok(Self { inner, _task: task })
  }

  /// Local UDP socket address bound by this endpoint.
  pub fn local_addr(&self) -> Result<SocketAddr> {
    Ok(self.inner.sock.local_addr()?)
  }

  /// Marks this endpoint draining: rejects new connections/streams while existing streams finish.
  pub fn begin_drain(&self) {
    self.inner.draining.set(true);
    self.inner.wake_accept();
  }

  /// Returns `true` after [`Self::begin_drain`] has been called.
  pub fn is_draining(&self) -> bool {
    self.inner.draining.get()
  }

  /// Number of tracked connections currently registered on this endpoint.
  pub fn active_conn_cnt(&self) -> usize {
    self.inner.conn_map.borrow().len()
  }

  /// Accepts the next incoming client connection, or returns `Err(Error::Draining)`.
  pub async fn accept(&self) -> Result<PlainConn<D>> {
    let conn_rc = poll_fn(|cx| {
      if let Some(c) = self.inner.accept_q.borrow_mut().pop_front() {
        return Poll::Ready(Ok(c));
      }
      if self.inner.draining.get() {
        return Poll::Ready(Err(Error::Draining));
      }
      self
        .inner
        .accept_waker_li
        .borrow_mut()
        .push(cx.waker().clone());
      Poll::Pending
    })
    .await?;
    Ok(PlainConn {
      inner: Rc::clone(&self.inner),
      conn: conn_rc,
    })
  }

  /// Connects to a remote plaintext QUIC server endpoint.
  pub async fn connect(&self, server_addr: SocketAddr) -> Result<PlainConn<D>> {
    let local_dcid = fresh_client_dcid();
    let placeholder_peer = fresh_client_dcid();
    let conn_rc = Rc::new(RefCell::new(ConnState::new(
      server_addr,
      local_dcid,
      placeholder_peer,
      false,
    )));
    self
      .inner
      .conn_map
      .borrow_mut()
      .insert(local_dcid, Rc::clone(&conn_rc));

    let hello = [HELLO_MAGIC, 0, 0, 0];
    self
      .inner
      .send_packet(OutPacket {
        peer_addr: server_addr,
        kind: PacketKind::Initial,
        dcid: &placeholder_peer,
        scid: &local_dcid,
        pn: 1,
        payload: &hello,
        mark_drain: false,
      })
      .await?;

    poll_fn(|cx| {
      let mut conn = conn_rc.borrow_mut();
      if conn.established {
        return Poll::Ready(Ok(()));
      }
      if conn.closed {
        return Poll::Ready(Err(Error::Closed));
      }
      conn.ready_waker_li.push(cx.waker().clone());
      Poll::Pending
    })
    .await?;

    Ok(PlainConn {
      inner: Rc::clone(&self.inner),
      conn: conn_rc,
    })
  }
}

/// Active plaintext QUIC connection handle.
#[derive(Clone)]
pub struct PlainConn<D: UdpDriver> {
  inner: Rc<EndpointInner<D>>,
  conn: Rc<RefCell<ConnState>>,
}

impl<D: UdpDriver + 'static> PlainConn<D> {
  /// Returns the remote socket address.
  pub fn peer_addr(&self) -> SocketAddr {
    self.conn.borrow().peer_addr
  }

  /// Returns `true` when the remote server has signaled hot-restart draining.
  pub fn is_peer_draining(&self) -> bool {
    self.conn.borrow().peer_draining
  }

  /// Returns this side's local destination connection ID.
  pub fn local_dcid(&self) -> [u8; DCID_LEN] {
    self.conn.borrow().local_dcid
  }

  /// Returns the peer's destination connection ID.
  pub fn peer_dcid(&self) -> [u8; DCID_LEN] {
    self.conn.borrow().peer_dcid
  }

  /// Opens a new bidirectional stream.
  pub fn open_bidi(&self) -> Result<PlainStream<D>> {
    let mut conn = self.conn.borrow_mut();
    if conn.closed {
      return Err(Error::Closed);
    }
    if !conn.is_server && conn.peer_draining {
      return Err(Error::Draining);
    }
    let id = conn.next_bidi_id;
    conn.next_bidi_id += 4;
    conn.stream_map.insert(id, StreamState::new());
    Ok(PlainStream {
      inner: Rc::clone(&self.inner),
      conn: Rc::clone(&self.conn),
      id,
    })
  }

  /// Accepts the next peer-initiated bidirectional stream.
  pub async fn accept_bidi(&self) -> Result<PlainStream<D>> {
    let id = poll_fn(|cx| {
      let mut conn = self.conn.borrow_mut();
      if let Some(id) = conn.accept_q.pop_front() {
        return Poll::Ready(Ok(id));
      }
      if conn.closed {
        return Poll::Ready(Err(Error::Closed));
      }
      conn.accept_waker_li.push(cx.waker().clone());
      Poll::Pending
    })
    .await?;
    Ok(PlainStream {
      inner: Rc::clone(&self.inner),
      conn: Rc::clone(&self.conn),
      id,
    })
  }

  /// Closes the connection and removes it from the endpoint table.
  pub async fn close(&self) {
    let (local_dcid, peer_addr, peer_dcid, pn) = {
      let mut conn = self.conn.borrow_mut();
      if conn.closed {
        return;
      }
      conn.close_all();
      (
        conn.local_dcid,
        conn.peer_addr,
        conn.peer_dcid,
        conn.next_packet_num(),
      )
    };
    let mut buf = Vec::with_capacity(16);
    Frame::ConnectionClose {
      app: true,
      code: 0,
      frame_type: None,
      reason: String::new(),
    }
    .encode(&mut buf);
    let _ = self
      .inner
      .send_packet(OutPacket {
        peer_addr,
        kind: PacketKind::Short,
        dcid: &peer_dcid,
        scid: &[],
        pn,
        payload: &buf,
        mark_drain: self.inner.draining.get(),
      })
      .await;
    self.inner.conn_map.borrow_mut().remove(&local_dcid);
  }
}

/// Bidirectional stream over a [`PlainConn`].
pub struct PlainStream<D: UdpDriver> {
  inner: Rc<EndpointInner<D>>,
  conn: Rc<RefCell<ConnState>>,
  id: u64,
}

impl<D: UdpDriver + 'static> PlainStream<D> {
  /// Returns the RFC 9000 stream identifier.
  pub fn id(&self) -> u64 {
    self.id
  }

  /// Sends bytes on this stream, splitting into MTU-safe `STREAM` frames.
  pub async fn send(&mut self, data: &[u8]) -> Result<()> {
    if data.is_empty() {
      return Ok(());
    }
    for chunk in data.chunks(MAX_STREAM_CHUNK) {
      self.send_chunk(chunk, false).await?;
    }
    Ok(())
  }

  /// Marks the send half finished (`FIN`).
  pub async fn finish(&mut self) -> Result<()> {
    self.send_chunk(&[], true).await
  }

  /// Sends bytes followed by `FIN`.
  pub async fn send_and_finish(&mut self, data: &[u8]) -> Result<()> {
    if data.is_empty() {
      return self.finish().await;
    }
    let chunk_cnt = data.len().div_ceil(MAX_STREAM_CHUNK);
    for (idx, chunk) in data.chunks(MAX_STREAM_CHUNK).enumerate() {
      let is_last = idx + 1 == chunk_cnt;
      self.send_chunk(chunk, is_last).await?;
    }
    Ok(())
  }

  /// Reads the next contiguous chunk, or returns an empty vector on `FIN`/EOF.
  pub async fn recv_chunk(&mut self, max_len: usize) -> Result<Vec<u8>> {
    poll_fn(|cx| {
      let mut conn = self.conn.borrow_mut();
      let Some(st) = conn.stream_map.get_mut(&self.id) else {
        return Poll::Ready(Ok(Vec::new()));
      };
      let mut buf = vec![0_u8; max_len];
      let n = st.asm.read(&mut buf);
      if n > 0 {
        buf.truncate(n);
        return Poll::Ready(Ok(buf));
      }
      if st.fin_recv && st.asm.complete() || st.closed {
        return Poll::Ready(Ok(Vec::new()));
      }
      st.waker_li.push(cx.waker().clone());
      Poll::Pending
    })
    .await
  }

  /// Reads exactly `len` bytes unless the stream ends early.
  pub async fn recv_exact(&mut self, len: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
      let chunk = self.recv_chunk(len - out.len()).await?;
      if chunk.is_empty() {
        return Err(Error::Short);
      }
      out.extend_from_slice(&chunk);
    }
    Ok(out)
  }

  /// Reads until the peer sends `FIN`.
  pub async fn read_to_end(&mut self) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
      let chunk = self.recv_chunk(4096).await?;
      if chunk.is_empty() {
        return Ok(out);
      }
      out.extend_from_slice(&chunk);
    }
  }

  async fn send_chunk(&mut self, data: &[u8], fin: bool) -> Result<()> {
    let (peer_addr, peer_dcid, pn, offset) = {
      let mut conn = self.conn.borrow_mut();
      if conn.closed {
        return Err(Error::Closed);
      }
      let st = conn
        .stream_map
        .get_mut(&self.id)
        .ok_or(Error::StreamState)?;
      if st.fin_sent {
        return Err(Error::StreamState);
      }
      let off = st.send_off;
      st.send_off += data.len() as u64;
      if fin {
        st.fin_sent = true;
      }
      let pn = conn.next_packet_num();
      (conn.peer_addr, conn.peer_dcid, pn, off)
    };
    let mut payload = Vec::with_capacity(data.len() + 32);
    frame::encode_stream(&mut payload, self.id, offset, fin, data);
    self
      .inner
      .send_packet(OutPacket {
        peer_addr,
        kind: PacketKind::Short,
        dcid: &peer_dcid,
        scid: &[],
        pn,
        payload: &payload,
        mark_drain: self.inner.draining.get(),
      })
      .await
  }
}

fn fresh_routed_dcid(route: DcidRoute) -> [u8; DCID_LEN] {
  let mut suffix = [0_u8; SUFFIX_LEN];
  fastrand::fill(&mut suffix);
  Dcid::from_suffix(route, suffix).encode()
}

fn fresh_client_dcid() -> [u8; DCID_LEN] {
  let mut out = [0_u8; DCID_LEN];
  fastrand::fill(&mut out);
  if out[0] == DCID_TAG {
    out[0] ^= 0x80;
  }
  out
}
