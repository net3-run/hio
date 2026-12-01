use std::{mem::size_of, ptr};

use windows_sys::Win32::Networking::WinSock::{IPPROTO_UDP, UDP_COALESCED_INFO, UDP_SEND_MSG_SIZE};

use super::{
  CMSGHDR, CTRL_DATA_OFF, CTRL_WORD_CNT, IP_TOS, IPPROTO_IP, IPPROTO_IPV6, IPV6_TCLASS, WSABUF,
  WSAMSG, cmsg_align, cmsg_len, cmsg_space, decode_ctrl, put_u32_cmsg,
};

/// Builds one message header over `len` bytes of `ctrl`.
fn msg_of(ctrl: &mut [u64; CTRL_WORD_CNT], len: usize) -> WSAMSG {
  WSAMSG {
    name: ptr::null_mut(),
    namelen: 0,
    lpBuffers: ptr::null_mut(),
    dwBufferCount: 0,
    Control: WSABUF {
      len: len as u32,
      buf: ctrl.as_mut_ptr().cast(),
    },
    dwFlags: 0,
  }
}

/// Reads the header of the first control message.
fn head_of(ctrl: &[u64; CTRL_WORD_CNT]) -> CMSGHDR {
  // SAFETY: the buffer starts with one header the encoder wrote.
  unsafe { ctrl.as_ptr().cast::<CMSGHDR>().read_unaligned() }
}

/// Reads the `u32` payload of the first control message.
fn value_of(ctrl: &[u64; CTRL_WORD_CNT]) -> u32 {
  // SAFETY: the payload follows the header at the aligned data offset.
  unsafe {
    ctrl
      .as_ptr()
      .cast::<u8>()
      .add(CTRL_DATA_OFF)
      .cast::<u32>()
      .read_unaligned()
  }
}

#[test]
fn layout_matches_windows_macro() {
  assert_eq!(CTRL_DATA_OFF, 16);
  assert_eq!(cmsg_len(4), 20);
  assert_eq!(cmsg_space(4), 24);
}

#[test]
fn encode_writes_one_u32_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_SEND_MSG_SIZE, 1400);
  assert_eq!(len, 24);
  let hdr = head_of(&ctrl);
  assert_eq!(hdr.cmsg_len, 20);
  assert_eq!(hdr.cmsg_level, IPPROTO_UDP);
  assert_eq!(hdr.cmsg_type, UDP_SEND_MSG_SIZE);
  assert_eq!(value_of(&ctrl), 1400);
}

#[test]
fn decode_reads_the_coalesced_size() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 1200);
  let msg = msg_of(&mut ctrl, len);
  assert_eq!(decode_ctrl(&msg), (1200, 0));
}

#[test]
fn decode_clamps_the_coalesced_size() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(
    &mut ctrl,
    IPPROTO_UDP,
    UDP_COALESCED_INFO as i32,
    u32::from(u16::MAX) + 1,
  );
  let msg = msg_of(&mut ctrl, len);
  assert_eq!(decode_ctrl(&msg), (u16::MAX, 0));
}

#[test]
fn decode_reads_the_ecn_bits() {
  for (level, kind) in [(IPPROTO_IP, IP_TOS), (IPPROTO_IPV6, IPV6_TCLASS)] {
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let len = put_u32_cmsg(&mut ctrl, level, kind, 0xab);
    let msg = msg_of(&mut ctrl, len);
    assert_eq!(decode_ctrl(&msg), (0, 0xab & 0x03));
  }
}

/// Writes one `u32` message at byte offset `off` of `ctrl`.
///
/// The offset is the one the decoder steps to, which is only eight-aligned on
/// a 64-bit target, so the header is written unaligned.
fn put_msg_at(
  ctrl: &mut [u64; CTRL_WORD_CNT],
  off: usize,
  level: i32,
  kind: i32,
  val: u32,
) -> usize {
  // SAFETY: `off` starts a message inside `ctrl`, and one header with its
  // four-byte payload stays inside the buffer.
  unsafe {
    let base = ctrl.as_mut_ptr().cast::<u8>().add(off);
    base.cast::<CMSGHDR>().write_unaligned(CMSGHDR {
      cmsg_len: cmsg_len(size_of::<u32>()),
      cmsg_level: level,
      cmsg_type: kind,
    });
    base.add(CTRL_DATA_OFF).cast::<u32>().write_unaligned(val);
  }
  cmsg_space(size_of::<u32>())
}

#[test]
fn decode_walks_every_control_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let second_off = cmsg_align(cmsg_len(size_of::<u32>()));
  put_msg_at(&mut ctrl, 0, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  let second = put_msg_at(&mut ctrl, second_off, IPPROTO_IP, IP_TOS, 0x03);
  let msg = msg_of(&mut ctrl, second_off + second);
  assert_eq!(decode_ctrl(&msg), (900, 3));
}

#[test]
fn decode_skips_an_unknown_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let second_off = cmsg_align(cmsg_len(size_of::<u32>()));
  put_msg_at(&mut ctrl, 0, 0x7fff, 0x7fff, 5);
  let second = put_msg_at(
    &mut ctrl,
    second_off,
    IPPROTO_UDP,
    UDP_COALESCED_INFO as i32,
    700,
  );
  let msg = msg_of(&mut ctrl, second_off + second);
  assert_eq!(decode_ctrl(&msg), (700, 0));
}

#[test]
fn decode_ignores_a_short_buffer() {
  for len in [0usize, 4, CTRL_DATA_OFF - 1] {
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let msg = msg_of(&mut ctrl, len);
    assert_eq!(decode_ctrl(&msg), (0, 0));
  }
}

#[test]
fn decode_ignores_a_header_below_the_data_offset() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let _ = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  // A corrupt length that does not even cover the header must stop the walk
  // instead of reading a payload that is not there.
  // SAFETY: the buffer starts with the header the encoder wrote.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: CTRL_DATA_OFF - 1,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    })
  };
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}

#[test]
fn decode_ignores_a_message_past_the_filled_bytes() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let _ = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  // The declared length reaches twice as far as the buffer the kernel filled,
  // so the walk must reject the message before reading its payload.
  // SAFETY: the buffer starts with the header the encoder wrote.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: 4096,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    })
  };
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}

#[test]
fn decode_ignores_a_truncated_payload() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  // A whole header followed by only one payload byte.
  // SAFETY: four words hold the whole message that is declared here.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: CTRL_DATA_OFF + 1,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    });
  }
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}
