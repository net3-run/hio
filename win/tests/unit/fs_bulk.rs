//! In-crate assertion of the bulk directory batch parser.
//!
//! `parse_batch` is private, so the short trailing record is fed to it as a
//! synthetic kernel batch.

use core::mem::{offset_of, size_of};

use windows_sys::Win32::Storage::FileSystem::FILE_ID_BOTH_DIR_INFO;

use super::*;

/// A last batch entry ends right after its one-unit name, at 106 bytes, so
/// parsing must not require the struct's 112-byte tail padding.
#[test]
fn parse_batch_one_unit_name_without_tail_padding() {
  let name_byte = size_of::<u16>();
  let mut buf = vec![0u8; FIXED_INFO_SIZE + name_byte];
  let length_off = offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength);
  buf[length_off..length_off + size_of::<u32>()].copy_from_slice(&(name_byte as u32).to_le_bytes());
  buf[FIXED_INFO_SIZE..].copy_from_slice(&u16::from(b'a').to_le_bytes());

  let mut out_li = Vec::new();
  parse_batch(&buf, &mut out_li).expect("a 106-byte last entry must parse");
  assert_eq!(out_li.len(), 1, "the single entry is collected");
  assert_eq!(out_li[0].name.as_bytes(), b"a", "the name decodes");
}
