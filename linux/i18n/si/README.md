[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime හි Linux backend, `io_uring` raw kernel interfaces මත direct-ly implement කර ඇත; single-core execution loop වෙත topology probing, hybrid wakeup, fixed file slots, TCP, kernel TLS, UDP batching & segmentation aggregation, Unix domain sockets සහ file async primitives provide කරයි.

Completion-type kernel requests return වන තුළ buffer & descriptor state hold කර ඇත, regular system threads ring ට අයත් නොවේ. `hio_linux` ring instances, in-flight slots & buffer pools single worker core වෙත pin කර, thread-cross share කරන්නේ `LinuxWake` wakeup handle පමණි; wakeup priority shared atomic wake flag මාර්ගයෙන් යයි, same-process worker cores message ring මාරිතියෙන් completion events direct-ly deliver කරයි.

## න්‍යායාත්මක ලක්ෂණ

- Zero-encapsulation kernel interfaces: submission queue items, completion queue items & shared ring headers kernel ABI byte-by-byte map වේ, compile-time size & offset assertions මගින් validate කරයි, third-party encapsulation libraries භාවිතා නොකරයි.
- Progressive feature negotiation: ring initialization kernel version support level අනුව `EINVAL` flags ට fall back කරයි, opcode probing & ring descriptor registration best-effort enable කර, absent විට generic path වෙත fall back කරයි.
- Hybrid cross-core wakeup: `LinuxWake` wake flag, `eventfd` & target ring descriptor hold කරයි; target core sleep වී නොමැති විට system call trigger නොවේ, cross worker cores priority `IORING_OP_MSG_RING` zero-handle delivery වෙත යයි, regular threads `eventfd` වෙත fall back කරයි.
- Async cancellation & orphan reclamation: `OpFuture` in-flight state discard වූ විට buffer ownership slot context වෙත transfer කර, async cancellation queue කරයි; kernel delayed return හින්තුව buffer, buffer ring borrowed blocks හෝ new receive descriptors release කරයි.
- තනි submit wait: wake polling සහ staged submissions එකම `submit_and_wait(1, ...)` හරහා kernel එකට ඇතුළු වේ; wait round මත submission සඳහා අමතර syscall එකක් ගෙවනු ලබන්නේ නැත.
- භාවිත buffer නැවත භාවිතය: short-path open සහ small scatter-gather driver තුළ ඇති `ScratchPool` එක පවරා ගනී; path buffer සහ `iovec` table round අනුව reuse වන අතර, idle විට retain limit අනුව throttle reclaim කරයි.
- තනි slot lookup: completion event `get_checked_mut` එකක් භාවිතයෙන් generation සහ slot එකම validate කරයි; released හෝ expired completion සෘජුවම ඉවත් කරනු ලබන අතර, table lookup නැවත නොකරයි.
- Synchronous destructor: `LinuxFile` සහ `LinuxSock` single-core `Rc<OwnedFd>` එක සංවේශ කර ගනී, in-flight operations එකක් එක් clone එකක් රැක ගනී; `Drop` default `file_drop` / `sock_drop` හරහා calling thread එකේ cancellation-safe ලෙස release කරන අතර, task queueing නොකරයි.
- Conditional idle reclaim: `has_dirty_reclaim` slab එකේ reclaimable pages හමු වූ විට, reclaim hook register වී ඇති විට, හෝ staged buffer retain limit ඉක්මවා ගිය විටත් තවම true ලෙස සකසයි; idle loop එක infinite block කළ හැකි අතර idle spin නොකරයි.
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` each independent gate compilation; non-Linux targets normally compile විය හැක, `LinuxError` export පමණි.

## Feature Gating

| Feature Name          | Linked Enable                             | New Capabilities                                                                                                             |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default empty feature | None                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                         |
| `net`                 | None                                      | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                  |
| `tcp`                 | `net`                                     | `TcpDriver` implementation, buffer ring managed receive (including `ENOBUFS` re-supply) & `SEND_ZC` zero-copy write fallback |
| `ktls`                | None (`tcp` simultaneous enable required) | `SOL_TLS` / `TCP_ULP` key installation & `AsKtlsFd`                                                                          |
| `udp`                 | `net`                                     | `UdpDriver` implementation, 64-packet batch send/receive, GSO/GRO segmentation aggregation & non-blocking burst fast path    |
| `uds`                 | `net`                                     | `UdsDriver` implementation, `AF_UNIX` path & abstract namespace socket async connect send/receive                            |
| `fs`                  | None                                      | `LinuxFile`, `FsDriver` pinpoint read/write, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation & directory management          |

`fs` & `tcp` සමග enable කළ විට, `LinuxDriver` අමතරව `SendFileDriver` implement කර, pipeline pool මගින් `splice` තුළින් file-to-socket zero-copy transfer complete කරයි.

## File Layout

- `src/lib.rs`: module organization, feature gating & crate root public export.
- `src/error.rs`: `LinuxError` & `io::Error` වෙත conversion.
- `src/topo.rs`: `LinuxTopo` topology parsing (cgroup/cpuset quota follow) & `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` & system call encapsulation.
- `src/uring/ring.rs`: ring memory mapping, submission & completion cursor advancement.
- `src/uring/mod.rs`: `LinuxPlatform` & `LinuxDriver` event loop implementation.
- `src/wake.rs`: atomic wake flag, `eventfd` & message ring wakeup implementation `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` cancellation reclamation state machine & timeout primitives.
- `src/net.rs`: sparse fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` & `NetDriver`.
- `src/bufring.rs`: kernel registered buffer ring `PbufRing` & slot reclamation.
- `src/tcp.rs`: `TcpDriver`, vector send/receive & `MSG_FASTOPEN` connect.
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-healing & `SEND_ZC` zero-copy send.
- `src/ktls.rs`: `SOL_TLS` key structs & `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encoding/decoding & unavailable kernel auto fallback.
- `src/uds.rs`: `UdsDriver` & orphan connection receive descriptor reclamation.
- `src/fs.rs`: `LinuxFile` & `FsDriver` complete async file, directory & sync primitives.
- `src/splice.rs`: pipeline pool management & `SendFileDriver`.
- `examples/wake_cancel.rs`: cross-thread wakeup, async nop & timeout buffer return demonstration.

## Usage & Interface

පහත complete runnable example `examples/wake_cancel.rs` ට correspondence වේ:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Basic Driver & Cross-Core Wakeup

- `LinuxPlatform` `Platform` implement කර, `new_driver` තුළින් current thread ට bound `Rc<LinuxDriver>` & thread-cross passable `LinuxWake` create කරයි.
- `LinuxDriver` `IoDriver` implement කරයි (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), සහ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` මෙන්ම state observation methods (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ද ලබා දේ.
- `LinuxWake` `RemoteWake` implement කර, `wake` regular threads ට, `wake_from_core` calling thread driver hold කරන විට priority message ring direct delivery වෙත යයි.
- `op_code` internal probe භාවිතා කරන `io_uring` opcode constants expose කරයි.

### Topology Probing & Clock

- `LinuxTopo` `Topology` implement කර, system CPU, NUMA nodes, hyperthread groups & cpuset/cgroup limits read කර, core affinity binding provide කරයි.
- `LinuxClock` `Clock` implement කර, `mono_now_ns` monotonic nanosecond timestamp return කරයි.
- `platform::IS_NATIVE` current build Linux platform වෙත ආවේ හෝ නොවේ ඉදිරිපත් කරයි.

### Generic Sockets & Fixed File Table

`net` feature enable විය යුතුය.

- `UnboundSock` specific `io_uring` ring ට bound නොවන underlying socket descriptor encapsulate කරයි (`AsRawFd` & `AsFd` implement, `domain` / `sock_type` protocol family & type view කරන), `sock_adopt` තුළින් target core වෙත migrate කරයි.
- `LinuxSock` optional fixed file slot index mount කර ඇත (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ownership destructor සමඟ slot auto-unregister & descriptor close කරයි.
- `LinuxBufPool` & `LinuxManagedBuf` page arena managed receive buffers provide කරයි; kernel buffer ring registration support කරයි (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver` implement කරයි (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`), සහ fixed file table observation සහ polling interface (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) ද ලබා දේ.

### TCP Transport & Kernel Crypto

- `tcp` feature enable කළ විට, `LinuxDriver` `TcpDriver` implement කර, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` & `tcp_shutdown` අඩංගුය.
- `tcp` & `ktls` සමග enable කළ විට, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants & `TlsCryptoInfo` series structs export කරයි, `LinuxSock` available `AsKtlsFd` implement තුළින් kernel වෙත send/receive keys inject කරයි.

### UDP Batching & Segmentation Aggregation

`udp` feature enable විය යුතුය.

- `LinuxDriver` `UdpDriver` implement කර, synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet & batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) & non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) අඩංගුය.
- Single batch limit datagrams 64, GSO single-packet payload limit protocol family අනුව IPv4 65507 bytes / native IPv6 65487 bytes වෙත converge (`gso_max_seg` probe fail හෝ degrade විට 1 return); kernel `UDP_SEGMENT` support නොමැති හෝ limit excess error විට auto-split හෝ `sendmmsg` path වෙත switch send කරයි.

### Unix Domain Sockets

`uds` feature enable විය යුතුය.

- `LinuxDriver` `UdsDriver` implement කර, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` & `uds_shutdown` provide කරයි, path & abstract namespace sockets support කරයි.

### File Operations & Zero-Copy Send

- `fs` feature enable කළ විට `LinuxFile` (`raw_fd` සහ `AsRawFd`) export කරන අතර, `LinuxDriver` `FsDriver` implement කරයි: `direct_supported` probe, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` සහ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` හරහා), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ද ලබා දේ.
- `fs` & `tcp` සමග enable කළ විට, `LinuxDriver` `SendFileDriver::send_file_raw` implement කර, core-internal paired pipeline cache කර, `splice` තුළින් file range streaming socket වෙත async transfer කරයි.

### Non-Linux Cross-Build

Non-Linux targets වෙත driver, network & file types export නොකර, `LinuxError` & `From<LinuxError> for io::Error` පමණි, upper workspace macOS, Windows ආදී environments වෙත cross-platform compile & check complete කිරීමට ensure කරයි.
