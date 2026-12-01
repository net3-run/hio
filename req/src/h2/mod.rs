//! Single-core HTTP/2 client multiplexer.
//!
//! One reader task and one writer task own the two halves of the transport; no
//! per-stream task exists. Incoming frames land directly in the per-stream slot
//! that a [`H2Stream`] polls, so a hundred concurrent exchanges share exactly two
//! futures. Connection and stream flow-control windows are plain `Cell` values
//! guarded by `RefCell`, and a small generation-based `Gate` wakes blocked
//! senders without atomics, locks or lost wakeups.
//!
//! The client advertises a 4 KB HPACK table with push disabled, acknowledges
//! peer settings, and rejects a push promise. Stream
//! cancellation is synchronous: dropping a half-open stream queues
//! `RST_STREAM(CANCEL)`, releases every queued frame view, and flushes the
//! connection credit it still owes before the writer drains the queue.

use hio_trait::{AsyncReadRent, AsyncWriteRent};

pub(crate) use self::head::is_bad_field;
pub use self::{
  conn::H2Conn,
  head::{H2Field, H2Head},
  stream::H2Stream,
};

mod conn;
mod frame;
mod head;
mod proto;
mod pump;
mod state;
mod stream;

/// Client connection preface of RFC 9113 section 3.4.
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Largest frame this client advertises through `SETTINGS_MAX_FRAME_SIZE`.
const MAX_FRAME_SIZE: usize = 16_384;

/// Largest header block this client assembles across `CONTINUATION` frames.
const MAX_HEADER_BLOCK: usize = 64 * 1024;

/// Largest number of frames one header block may span.
///
/// The byte limit alone cannot stop a peer that drips nine-byte zero-length
/// `CONTINUATION` frames, because every one of them appends to the assembly
/// buffer. A block of `MAX_HEADER_BLOCK` needs at most
/// `MAX_HEADER_BLOCK / MAX_FRAME_SIZE` fragments on the wire, so the small
/// slack is all a well-behaved peer can ever spend.
const MAX_HEAD_FRAG: usize = (MAX_HEADER_BLOCK / MAX_FRAME_SIZE) + 4;

/// Initial flow-control window of the connection and of every new stream.
const INITIAL_WINDOW: i64 = 65_535;

/// Largest value a 31-bit flow-control window or stream identifier may hold.
const MAX_WINDOW: i64 = 0x7fff_ffff;

/// Largest legal stream identifier.
const MAX_STREAM_ID: u32 = 0x7fff_ffff;

/// Length of one frame header.
const FRAME_HEAD_LEN: usize = 9;

/// Largest number of informational `1xx` heads one stream may carry.
///
/// The application never sees them, so the cap is the only bound on the work a
/// peer can force for one stream: without it a peer could spend the connection
/// on header blocks that are decoded and dropped.
const MAX_INFO_CNT: usize = 8;

/// Bytes one read-ahead window holds.
///
/// Two maximum-sized frames fit with their headers, so a full frame never
/// forces the window to grow (and copy its pending prefix) on every read.
const READ_AHEAD: usize = 2 * (MAX_FRAME_SIZE + FRAME_HEAD_LEN);

/// Spare bytes a refill keeps writable, so the transport never gets a tiny slice.
const MIN_READ: usize = 4096;

/// `DATA` frame type.
const FRAME_DATA: u8 = 0x0;
/// `HEADERS` frame type.
const FRAME_HEADER: u8 = 0x1;
/// `PRIORITY` frame type.
const FRAME_PRIORITY: u8 = 0x2;
/// `RST_STREAM` frame type.
const FRAME_RST_STREAM: u8 = 0x3;
/// `SETTINGS` frame type.
const FRAME_SETTING: u8 = 0x4;
/// `PUSH_PROMISE` frame type.
const FRAME_PUSH_PROMISE: u8 = 0x5;
/// `PING` frame type.
const FRAME_PING: u8 = 0x6;
/// `GOAWAY` frame type.
const FRAME_GOAWAY: u8 = 0x7;
/// `WINDOW_UPDATE` frame type.
const FRAME_WINDOW_UPDATE: u8 = 0x8;
/// `CONTINUATION` frame type.
const FRAME_CONTINUATION: u8 = 0x9;

/// `END_STREAM` flag.
const FLAG_END_STREAM: u8 = 0x1;
/// `ACK` flag of `SETTINGS` and `PING`.
const FLAG_ACK: u8 = 0x1;
/// `END_HEADERS` flag.
const FLAG_END_HEADER: u8 = 0x4;
/// `PADDED` flag.
const FLAG_PADDED: u8 = 0x8;
/// `PRIORITY` flag of a `HEADERS` frame.
const FLAG_PRIORITY: u8 = 0x20;

/// `NO_ERROR` code.
const CODE_NO_ERROR: u32 = 0x0;
/// `PROTOCOL_ERROR` code.
const CODE_PROTOCOL: u32 = 0x1;
/// `INTERNAL_ERROR` code.
pub(crate) const CODE_INTERNAL: u32 = 0x2;
/// `FLOW_CONTROL_ERROR` code.
const CODE_FLOW: u32 = 0x3;
/// `STREAM_CLOSED` code.
const CODE_STREAM_CLOSED: u32 = 0x5;
/// `FRAME_SIZE_ERROR` code.
const CODE_FRAME_SIZE: u32 = 0x6;
/// `REFUSED_STREAM` code.
pub(crate) const CODE_REFUSED: u32 = 0x7;
/// `CANCEL` code.
pub const CODE_CANCEL: u32 = 0x8;
/// `COMPRESSION_ERROR` code.
const CODE_COMPRESSION: u32 = 0x9;
/// `ENHANCE_YOUR_CALM` code.
pub(crate) const CODE_CALM: u32 = 0xb;

/// `SETTINGS_HEADER_TABLE_SIZE` identifier.
const SETTING_HEADER_TABLE: u16 = 0x1;
/// `SETTINGS_ENABLE_PUSH` identifier.
const SETTING_ENABLE_PUSH: u16 = 0x2;
/// `SETTINGS_MAX_CONCURRENT_STREAMS` identifier.
const SETTING_MAX_STREAM: u16 = 0x3;
/// `SETTINGS_INITIAL_WINDOW_SIZE` identifier.
const SETTING_INITIAL_WINDOW: u16 = 0x4;
/// `SETTINGS_MAX_FRAME_SIZE` identifier.
const SETTING_MAX_FRAME: u16 = 0x5;
/// `SETTINGS_MAX_HEADER_LIST_SIZE` identifier.
const SETTING_MAX_HEAD: u16 = 0x6;

/// Frame header announcing more bytes than this client accepts.
const TXT_FRAME_SIZE: &str = "frame exceeds the advertised maximum size";
/// Malformed padding of a `DATA` or `HEADERS` frame.
const TXT_PADDING: &str = "invalid frame padding";
/// Frame that a stream zero must not carry.
const TXT_STREAM_ZERO: &str = "frame requires a non-zero stream";
/// Header block spread across too many bytes.
const TXT_HEAD_BLOCK: &str = "header block exceeds the assembly limit";
/// Header block assembled from too many `CONTINUATION` fragments.
const TXT_HEAD_FRAG: &str = "header block spans too many fragments";
/// Frame addressed to a stream that was never opened.
const TXT_IDLE_STREAM: &str = "frame on an idle stream";
/// Header field list that is not a response head.
const TXT_BAD_HEAD: &str = "malformed response header list";
/// Connection that is already closed or failed.
const TXT_CLOSED: &str = "HTTP/2 connection is closed";
/// Connection that received `GOAWAY` refuses new streams.
const TXT_GOAWAY: &str = "HTTP/2 connection received GOAWAY";
/// `send_data` called after the local side already ended.
const TXT_LOCAL_END: &str = "stream already sent END_STREAM";
/// `send_data` resumed with a buffer that does not repeat the queued prefix.
const TXT_SEND_RESUME: &str = "body does not repeat the bytes already queued";
/// Response stream that ended before a head arrived.
const TXT_NO_HEAD: &str = "stream ended before a response head";
/// Peer announced push although the client disabled it.
const TXT_PUSH_OFF: &str = "PUSH_PROMISE received with push disabled";
/// Peer sent a frame type that must not appear on the wire.
const TXT_PEER_SETTING: &str = "peer sent a client-only setting";
/// `CONTINUATION` arrived without an open header block.
const TXT_NO_PENDING: &str = "CONTINUATION without a pending header block";
/// Two header frames were interleaved on one connection.
const TXT_INTERLEAVE: &str = "header block interleaved with another frame";
/// Stream window update that would overflow a 31-bit window.
const TXT_WINDOW_OVER: &str = "flow-control window overflow";
/// Zero increment in a `WINDOW_UPDATE` frame.
const TXT_WINDOW_ZERO: &str = "zero WINDOW_UPDATE increment";
/// `DATA` that arrives after the peer already ended the stream.
const TXT_DATA_CLOSED: &str = "DATA on a half-closed stream";
/// `HEADERS` that arrives after the peer already ended the stream.
const TXT_HEAD_CLOSED: &str = "HEADERS on an ended stream";
/// Trailer section that does not carry `END_STREAM`.
const TXT_TRAILER_END: &str = "trailer section without END_STREAM";
/// Informational `1xx` head that also carries `END_STREAM`.
const TXT_INFO_END: &str = "informational response with END_STREAM";
/// Stream that received more informational heads than any peer may send.
const TXT_INFO_FLOOD: &str = "too many informational responses";
/// `SETTINGS` payload whose length is not a multiple of six.
const TXT_SETTING_LEN: &str = "SETTINGS payload length is not a multiple of six";
/// Transport failure reported to every stream of a broken connection.
const TXT_TRANSPORT: &str = "transport failure";
/// Peer closing the connection before every stream finished.
const TXT_LINK_EOF: &str = "connection closed by the peer";
/// Frames coalesced into one vectored write.
const WRITE_BATCH_CNT: usize = 64;
/// Payload bytes coalesced into one vectored write.
const WRITE_BATCH_BYTES: usize = 64 * 1024;
/// New request above `SETTINGS_MAX_CONCURRENT_STREAMS`.
const TXT_MAX_STREAM: &str = "peer concurrent stream limit reached";
/// Request head above the peer advertised `SETTINGS_MAX_HEADER_LIST_SIZE`.
const TXT_HEAD_LIMIT: &str = "request head exceeds the peer header list limit";
/// Full-duplex byte stream that can be split into owned halves.
///
/// The reader and writer tasks each own one half for their whole life, so the
/// multiplexer never needs a borrow across an await. A tuple of two halves and
/// every transport that provides its own owned split can implement this trait.
pub trait H2Io: Sized + 'static {
  /// Owned reading half.
  type Rx: AsyncReadRent + 'static;
  /// Owned writing half.
  type Tx: AsyncWriteRent + 'static;

  /// Splits the transport into its two owned halves.
  fn into_half(self) -> (Self::Rx, Self::Tx);
}

impl<R, W> H2Io for (R, W)
where
  R: AsyncReadRent + 'static,
  W: AsyncWriteRent + 'static,
{
  type Rx = R;
  type Tx = W;

  #[inline]
  fn into_half(self) -> (R, W) {
    self
  }
}
