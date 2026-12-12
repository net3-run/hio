//! Wire-frame codec: roundtrip, zero-copy payloads and malformed input.

use hio_api_core::{Frame, FrameErr, FrameReader, FrameRef, State, decode_frame_li};

/// Encodes `frame_li` back to back.
fn encode(frame_li: &[Frame]) -> Vec<u8> {
  let mut out = Vec::new();
  for frame in frame_li {
    frame.encode_into(&mut out);
  }
  out
}

#[test]
fn roundtrip_keeps_frame_order() {
  let frame_li = [
    Frame::new(0, State::Ok, vec![1, 2, 3]),
    Frame::new(7, State::StreamItem, vec![9; 200]),
    Frame::new(3, State::StreamEnd, Vec::new()),
    Frame::new(4, State::Err, b"bad".to_vec()),
  ];
  let raw = encode(&frame_li);
  let parsed = decode_frame_li(&raw).expect("frames");
  assert_eq!(parsed.len(), frame_li.len());
  for (got, want) in parsed.iter().zip(&frame_li) {
    assert_eq!(got.call_id, want.call_id);
    assert_eq!(got.state, want.state);
    assert_eq!(got.payload, want.payload.as_slice());
  }
}

#[test]
fn payload_is_a_slice_of_the_source_buffer() {
  let raw = encode(&[Frame::new(1, State::Ok, (0..=255).collect())]);
  let parsed = decode_frame_li(&raw).expect("frames");
  let payload = parsed[0].payload;
  // The payload must borrow the source buffer instead of copying it.
  assert_eq!(payload.as_ptr(), raw[raw.len() - payload.len()..].as_ptr());
}

#[test]
fn truncated_input_reports_once() {
  let mut raw = encode(&[Frame::new(1, State::Ok, vec![1, 2, 3])]);
  raw.pop();
  let err = decode_frame_li(&raw).expect_err("truncated");
  assert_eq!(err, FrameErr::Truncated);

  // A frame header cut before the payload length.
  assert_eq!(
    decode_frame_li(&[0x01, 0x00]).expect_err("short header"),
    FrameErr::Truncated
  );
}

#[test]
fn unknown_state_is_rejected() {
  assert_eq!(
    decode_frame_li(&[0x00, 0x09, 0x00]).expect_err("bad state"),
    FrameErr::BadState(9)
  );
}

#[test]
fn oversized_varint_is_rejected() {
  // A six-byte varint holding a value wider than `u32`.
  let wide = [0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];
  assert_eq!(
    decode_frame_li(&wide).expect_err("wide id"),
    FrameErr::Overflow
  );
  // Ten continuation bytes overflow the `u64` accumulator.
  let endless = [0x80; 10];
  assert_eq!(
    decode_frame_li(&endless).expect_err("endless varint"),
    FrameErr::Overflow
  );
}

#[test]
fn non_canonical_varint_is_rejected() {
  // `[0x80, 0x00]` and `[0x81, 0x00]` carry a redundant trailing zero byte.
  assert_eq!(
    decode_frame_li(&[0x80, 0x00]).expect_err("overlong zero"),
    FrameErr::NonCanonical
  );
  assert_eq!(
    decode_frame_li(&[0x81, 0x00]).expect_err("overlong one"),
    FrameErr::NonCanonical
  );
}

#[test]
fn failed_frame_decode_keeps_the_cursor() {
  // Call id 0 followed by an unknown state byte.
  let raw = [0x00, 0x09];
  let mut pos = 0;
  assert_eq!(
    FrameRef::decode(&raw, &mut pos).expect_err("bad state"),
    FrameErr::BadState(9)
  );
  assert_eq!(pos, 0, "a failed decode must not advance the caller cursor");
}

#[test]
fn frame_reader_reports_the_next_offset() {
  let raw = encode(&[Frame::new(9, State::Ok, b"xy".to_vec())]);
  let mut reader = FrameReader::new(&raw);
  assert_eq!(reader.pos(), 0);
  let frame = reader.next().expect("frame").expect("decoded");
  assert_eq!(frame.call_id, 9);
  assert_eq!(reader.pos(), raw.len());
  assert!(reader.next().is_none());
}

#[test]
fn frame_ref_decode_advances_the_cursor() {
  let raw = encode(&[
    Frame::new(5, State::Ok, b"abc".to_vec()),
    Frame::new(6, State::StreamEnd, Vec::new()),
  ]);
  let mut pos = 0;
  let first = FrameRef::decode(&raw, &mut pos).expect("first");
  assert_eq!(first.call_id, 5);
  assert_eq!(first.payload, b"abc");
  let second = FrameRef::decode(&raw, &mut pos).expect("second");
  assert_eq!(second.call_id, 6);
  assert_eq!(second.state, State::StreamEnd);
  assert_eq!(pos, raw.len());
}
