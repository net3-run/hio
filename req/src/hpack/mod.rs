//! RFC 7541 HPACK codec with a strictly bounded dynamic table.
//!
//! The static table is a compile-time array and every lookup the encoder needs
//! is a `match`, so encoding a common field never scans or allocates. The
//! Huffman decoder drives a 12-bit `FAST_TABLE` DFA that decodes one or two
//! symbols per lookup and falls back to a canonical bit walk for longer codes,
//! which validates padding, rejects an embedded EOS symbol and caps the expanded
//! size so a small block cannot inflate into a header bomb.
//!
//! The dynamic table keeps entry bytes inside one `LocalBufMut` and only rings
//! compact descriptors, so a header entry costs no `String` allocation. A
//! 256-bucket name-hash chain over entry names makes both the exact and the
//! name-only lookup a single walk, and its size never exceeds
//! [`MAX_DYNAMIC_TABLE_SIZE`], the value advertised in the HTTP/2
//! `SETTINGS_HEADER_TABLE_SIZE` parameter.

pub use self::{
  codec::{HpackDecoder, HpackEncoder, HpackField},
  huffman::{huffman_decode, huffman_encode, huffman_encode_into, huffman_len},
  table::{DynTable, STATIC_TABLE, static_entry, static_index, static_match},
};

mod codec;
mod huffman;
mod table;

/// Largest dynamic table this codec accepts or advertises.
pub const MAX_DYNAMIC_TABLE_SIZE: usize = 4096;

/// Per-entry overhead RFC 7541 assigns to every dynamic table entry.
pub(crate) const ENTRY_OVERHEAD: usize = 32;
