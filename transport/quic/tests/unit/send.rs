#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC constructors take a shared Arc<ClientConfig>"
)]
use std::sync::Arc;

use rustls::{ClientConfig, RootCertStore};

use super::*;
use crate::{
  config::{ClientCfg, EndpointCfg},
  crypto::provider,
  varint::Reader,
};

/// Client policy with a TLS configuration that never dials.
#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC constructors take a shared Arc<ClientConfig>"
)]
fn client_cfg() -> ClientCfg {
  let tls = ClientConfig::builder_with_provider(Arc::new(provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(RootCertStore::empty())
    .with_no_client_auth();
  ClientCfg {
    cfg: EndpointCfg::default(),
    tls: Arc::new(tls),
  }
}

#[test]
fn application_space_crypto_is_packed_after_the_handshake() {
  let now = Instant::now();
  let addr = "127.0.0.1:4433".parse().expect("loopback address");
  let mut conn =
    Conn::new_client(&client_cfg(), addr, "localhost", now).expect("client connection");
  conn.established = true;
  conn.state = State::Established;
  conn.crypto_send[SPACE_DATA] = b"ticket".to_vec();
  let mut record = Vec::new();
  conn.pack_crypto(SPACE_DATA, 1000, &mut record);
  assert_eq!(conn.crypto_sent[SPACE_DATA], 6);
  assert!(matches!(
    record.as_slice(),
    [Frame::CryptoRef { offset: 0, len: 6 }]
  ));
  let mut decoded = Reader::new(&conn.frame_scratch);
  assert!(matches!(
    frame::decode_ref(&mut decoded).expect("decode"),
    frame::FrameRef::Crypto { offset: 0, data } if data == b"ticket"
  ));
}

#[test]
fn only_streams_with_work_are_queued_and_reaped() {
  use crate::stream::Stream;

  let now = Instant::now();
  let addr = "127.0.0.1:4433".parse().expect("loopback address");
  let mut conn =
    Conn::new_client(&client_cfg(), addr, "localhost", now).expect("client connection");
  conn.established = true;
  conn.send_max_data = u64::MAX;
  // A large table whose streams have nothing to send must not be scanned.
  for index in 0..10_000_u64 {
    let id = index * 4 + 1;
    conn.stream.insert(id, Stream::recv_only(id, 64 * 1024));
  }
  for index in 0..3_u64 {
    let id = index * 4;
    conn.stream.insert(id, Stream::send_only(id, u64::MAX));
    conn.write_stream(id, b"payload").expect("write");
  }
  assert_eq!(conn.send_ready.len(), 3);
  let mut record = Vec::new();
  conn.pack_stream(10_000, &mut record);
  assert_eq!(record.len(), 3);
  assert!(
    record
      .iter()
      .all(|frame| matches!(frame, Frame::StreamRef { .. }))
  );
  assert!(conn.send_ready.is_empty());

  // Reclaiming follows state transitions too, not the table size.
  conn.mark_done(1);
  assert_eq!(conn.done_cand.len(), 1);
  conn.reap_stream();
  assert!(conn.done_cand.is_empty());
  assert!(conn.stream.contains_key(&1));
}

/// Client connection with one send stream blocked by the given limits.
fn blocked_send(conn_max: u64, stream_max: u64) -> Conn {
  use crate::stream::Stream;

  let now = Instant::now();
  let addr = "127.0.0.1:4433".parse().expect("loopback address");
  let mut conn =
    Conn::new_client(&client_cfg(), addr, "localhost", now).expect("client connection");
  conn.established = true;
  conn.state = State::Established;
  conn.send_max_data = conn_max;
  conn.stream.insert(0, Stream::send_only(0, stream_max));
  conn.write_stream(0, b"payload").expect("write");
  let mut record = Vec::new();
  conn.pack_stream(4096, &mut record);
  conn
}

/// Decodes every frame left in the connection's frame scratch.
fn scratch_frames(conn: &Conn) -> Vec<Frame> {
  let mut rd = Reader::new(&conn.frame_scratch);
  let mut li = Vec::new();
  while !rd.is_empty() {
    li.push(owned(frame::decode_ref(&mut rd).expect("decode")));
  }
  li
}

/// Materializes a borrowed frame so tests can compare it with [`Frame`].
fn owned(frame: frame::FrameRef<'_>) -> Frame {
  match frame {
    frame::FrameRef::Crypto { offset, data } => Frame::Crypto {
      offset,
      data: data.to_vec(),
    },
    frame::FrameRef::Stream {
      id,
      offset,
      fin,
      data,
    } => Frame::Stream {
      id,
      offset,
      fin,
      data: data.to_vec(),
    },
    frame::FrameRef::Owned(frame) => frame,
  }
}

#[test]
fn connection_block_reports_only_data_blocked() {
  let conn = blocked_send(0, 1000);
  let frames = scratch_frames(&conn);
  assert_eq!(frames, [Frame::DataBlocked(0)]);
}

#[test]
fn stream_block_reports_only_stream_data_blocked() {
  let conn = blocked_send(1000, 0);
  let frames = scratch_frames(&conn);
  assert_eq!(frames, [Frame::StreamDataBlocked { id: 0, limit: 0 }]);
}

#[test]
fn datagram_buffer_is_reused_after_recycling() {
  let mut pool = Vec::new();
  let mut datagram = take_buf(&mut pool, 1200);
  datagram.extend_from_slice(b"payload");
  let ptr = datagram.as_ptr();
  let capacity = datagram.capacity();
  recycle_buf(&mut pool, datagram);
  let reused = take_buf(&mut pool, 1200);
  assert_eq!(reused.as_ptr(), ptr, "the pooled allocation is reused");
  assert_eq!(reused.capacity(), capacity);
  assert!(reused.is_empty());
}

#[test]
fn too_small_buffer_is_rebuilt_instead_of_grown() {
  let mut pool = vec![Vec::with_capacity(8)];
  let buf = take_buf(&mut pool, 1200);
  assert!(buf.capacity() >= 1200);
  assert!(pool.is_empty());
}

#[test]
fn both_path_validation_frames_pad_to_the_minimum_initial_size() {
  let min = packet::MIN_INITIAL_DATAGRAM;
  assert_eq!(path_pad(&Frame::PathChallenge([0; 8])), min);
  assert_eq!(path_pad(&Frame::PathResponse([0; 8])), min);
  assert_eq!(path_pad(&Frame::Ping), 0);
}
