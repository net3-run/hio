[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime ਦਾ Linux backend, ਜੋ `io_uring` raw kernel interface 'ਤੇ direct basis 'ਤੇ implement ਕੀਤਾ ਗਿਆ ਹੈ, single-core execution loop ਲਈ topology detection, hybrid wakeup, fixed file slots, TCP, kernel TLS, UDP batching ਤੇ segment aggregation, Unix domain socket ਤੇ file async primitives ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

Completion-type kernel requests return ਹੋਣ ਤੋਂ ਪਹਿਲਾਂ buffers ਤੇ descriptor state 'ਤੇ hold ਕਰਦੇ ਰਹਿੰਦੇ ਹਨ, ਜਦਕਿ normal system threads ਕਿਸੇ ring ਨਾਲ affiliated ਨਹੀਂ ਹੁੰਦੇ। `hio_linux` ring instance, in-flight slots ਤੇ buffer pool ਨੂੰ single worker core 'ਤੇ pin ਕਰਦਾ ਹੈ, ਅਤੇ ਸਿਰਫ਼ cross-thread wakeup handle `LinuxWake` ਨੂੰ share ਕਰਦਾ ਹੈ; wakeup priority shared atomic awake flag ਰਾਹੀਂ ਜਾਂਦਾ ਹੈ, same-process ਦੇ worker cores direct message ring ਰਾਹੀਂ completion events deliver ਕਰ ਸਕਦੇ ਹਨ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- Zero-encapsulation kernel interface: submit queue items, completion queue items ਤੇ shared ring headers kernel ABI ਦੇ ਅਨੁਸਾਰ byte-by-byte map ਕੀਤੇ ਜਾਂਦੇ ਹਨ, compile-time size ਤੇ offset assertions ਨਾਲ verify ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਕਿਸੇ third-party wrapper library ਰਾਹੀਂ ਨਹੀਂ।
- Progressive feature negotiation: ring initialization kernel version support ਦੇ ਹਿਸਾਬ ਨਾਲ `EINVAL` flags 'ਤੇ fallback ਕਰਦਾ ਹੈ, opcode probing ਤੇ ring descriptor registration ਦੋਵੇਂ best-effort basis 'ਤੇ enable ਕੀਤੇ ਜਾਂਦੇ ਹਨ ਤੇ missing ਹੋਣ 'ਤੇ generic path 'ਤੇ fallback ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- Hybrid cross-core wakeup: `LinuxWake` awake flag, `eventfd` ਤੇ target ring descriptor hold ਕਰਦਾ ਹੈ; target core dormant ਨਾ ਹੋਣ 'ਤੇ system call trigger ਨਹੀਂ ਹੁੰਦਾ, cross worker-core priority `IORING_OP_MSG_RING` zero-handle delivery ਰਾਹੀਂ ਜਾਂਦਾ ਹੈ, normal threads `eventfd` 'ਤੇ fallback ਕਰਦੇ ਹਨ।
- Async cancellation ਤੇ orphan reclamation: `OpFuture` in-flight state 'ਚ discard ਕੀਤਾ ਜਾਣ 'ਤੇ buffer ownership slot context 'ਤੇ transfer ਕਰਦਾ ਹੈ ਤੇ async cancel queue 'ਚ enqueue ਕਰਦਾ ਹੈ, kernel delayed return ਤੋਂ ਬਾਅਦ buffers, buffer ring borrowed blocks ਜਾਂ new receive descriptors release ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਇੱਕ-ਦਾਰਾ submit_and_wait: ਆਗਾਹ ਪੋਲਿੰਗ ਅਤੇ ਸਟੈਜਡ ਸਬਮਿਸ਼ਨ ਇੱਕੋ `submit_and_wait(1, ...)` ਰਾਹੀਂ ਕਰਨਲ ਵਿੱਚ ਸ਼ਾਮਲ ਹੁੰਦੇ ਹਨ, ਵੇਂਟ ਰਾਊਂਡ ਸਬਮਿਸ਼ਨ ਲਈ ਵਾਧੂ ਸਿਸਟਮ ਕਾਲ ਦੇ ਨਹੀਂ ਦੇਂਦਾ।
- ਟੈਂਪੋਰਰੀ ਬ੍ਰਾਫ ਦੁਬਾਰਾ ਵਰਤਣ: ਛੋਟੇ ਪਾਥ ਓਪਨਿੰਗ ਅਤੇ ਛੋਟਾ ਸਕੈਟਰ-ਗੱਠਰ ਡ੍ਰਾਈਵਰ ਦੇ ਅੰਦਰ `ScratchPool` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਪਾਥ ਬ੍ਰਾਫ ਅਤੇ `iovec` ਟੇਬਲ ਰਾਊਂਡਾਂ ਨਾਲ ਦੁਬਾਰਾ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਆਡ਼ਲ ਸਮੇਂ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ 'ਤੇ ਥ੍ਰੋਟਲ ਰੀਕਲਾਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- ਇੱਕ-ਦਾਰਾ ਸਲਾਟ ਖੋਜ: ਕੰਪਲੀਸ਼ਨ ਈਵੰਟ ਇੱਕ `get_checked_mut` ਨਾਲ ਟਾਈਰ ਜਾਂਚ ਅਤੇ ਸਲਾਟ ਪ੍ਰਾਪਤੀ ਇੱਕੋ ਵੇਲੇ ਕਰਦਾ ਹੈ, ਰਿਲੀਜ਼ ਹੋਏ ਜਾਂ ਖ਼ਤਮ ਹੋਏ ਕੰਪਲੀਸ਼ਨ ਸਿੱਧਾ ਨਿਕਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਟੇਬਲ ਦੁਬਾਰਾ ਖੋਜਿਆ ਨਹੀਂ ਜਾਂਦਾ।
- ਸੰਕ੍ਰਿਸ਼ਟ ਡਿਸਟ੍ਰਕਸ਼ਨ: `LinuxFile` ਅਤੇ `LinuxSock` ਇੱਕੋ ਕੋਰ `Rc<OwnedFd>` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਚੱਲ ਰਹੀਆਂ ਓਪਰੇਸ਼ਨਾਂ ਹਰ ਇੱਕ ਕਲੋਨ ਹੋਲਡ ਕਰਦੀ ਹੈ; `Drop` ਮੂਲ `file_drop` / `sock_drop` ਰਾਹੀਂ ਕਾਲ ਕਰਨ ਵਾਲੇ ਥ੍ਰੈਡ 'ਤੇ ਸੁਰੱਖਿਅਤ ਢੰਗ ਨਾਲ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੋਅ ਵਿੱਚ ਨਹੀਂ ਢੇਰਦਾ।
- ਸ਼ਰਤੀ ਆਡ਼ਲ ਰੀਕਲਾਮ: `has_dirty_reclaim` ਸਿਰਫ਼ ਤਦ ਸੱਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਜਦੋਂ ਸਲੇਬ ਵਿੱਚ ਰੀਕਲਾਮ-ਯੋਗ ਪੇਜ ਹੋਣ, ਰੀਕਲਾਮ ਹੁੱਕ ਰਿਜਿਸਟਰ ਹੋਵੇ, ਜਾਂ ਸਟੈਜਡ ਬ੍ਰਾਫ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ ਤੋਂ ਉੱਭਰੇ, ਇਸਲਈ ਬਜੀ-ਸਪਿੰਨ ਲੂਪ ਅਨੰਤ ਕਾਲ ਪ੍ਰਤੀ ਠੇਡ ਸਕਦਾ ਹੈ ਬਿਨਾਂ ਚੱਕਰ ਕੱਟੇ।
- Orthogonal feature slicing: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ਸਾਰੇ independent gate basis 'ਤੇ compile ਹੁੰਦੇ ਹਨ; non-Linux targets ਵੀ normal compile ਹੋ ਸਕਦੇ ਹਨ, ਸਿਰਫ਼ `LinuxError` export ਹੁੰਦਾ ਹੈ।

## Feature Gates

| Feature name          | Along-with enable                    | New capability                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default empty feature | None                                 | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                          |
| `net`                 | None                                 | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                   |
| `tcp`                 | `net`                                | `TcpDriver` implementation, buffer ring managed receive (including `ENOBUFS` re-supply) ਤੇ `SEND_ZC` zero-copy write fallback |
| `ktls`                | None (`tcp` also enable ਕਰਨਾ ਲਾਜ਼ਮੀ) | `SOL_TLS` / `TCP_ULP` key install ਤੇ `AsKtlsFd`                                                                               |
| `udp`                 | `net`                                | `UdpDriver` implementation, 64-packet batch send/receive, GSO/GRO segment aggregation ਤੇ non-blocking burst fast path         |
| `uds`                 | `net`                                | `UdsDriver` implementation, `AF_UNIX` path ਤੇ abstract socket async connect/receive                                           |
| `fs`                  | None                                 | `LinuxFile`, `FsDriver` fixed read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation ਤੇ directory management              |

ਜਦੋਂ `fs` ਤੇ `tcp` ਦੋਵੇਂ enable ਹੁੰਦੇ ਹਨ, `LinuxDriver` additional `SendFileDriver` implement ਕਰਦਾ ਹੈ, pipe pool ਰਾਹੀਂ `splice` ਤੋਂ file-to-socket zero-copy transfer complete ਕਰਦਾ ਹੈ।

## File Layout

- `src/lib.rs`: module organization, feature gates ਤੇ crate root public exports।
- `src/error.rs`: `LinuxError` ਤੇ `io::Error` 'ਤੇ conversion।
- `src/topo.rs`: `LinuxTopo` topology parsing (cgroup/cpuset quotas ਦੇ ਅਨੁਸਾਰ) ਤੇ `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` ਤੇ system call wrappers।
- `src/uring/ring.rs`: ring memory mapping, submit ਤੇ completion cursor advance।
- `src/uring/mod.rs`: `LinuxPlatform` ਤੇ `LinuxDriver` event loop implementation।
- `src/wake.rs`: atomic awake flag, `eventfd` ਤੇ message ring wakeup implementation `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel/reclaim state machine ਤੇ timeout primitives।
- `src/net.rs`: sparse fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ਤੇ `NetDriver`।
- `src/bufring.rs`: kernel-registered buffer ring `PbufRing` ਤੇ slot reclamation।
- `src/tcp.rs`: `TcpDriver`, vector send/receive ਤੇ `MSG_FASTOPEN` connect।
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-heal ਤੇ `SEND_ZC` zero-copy send।
- `src/ktls.rs`: `SOL_TLS` key structs ਤੇ `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encode/decode ਤੇ unavailable kernel auto-fallback।
- `src/uds.rs`: `UdsDriver` ਤੇ orphan connection receive descriptor reclamation।
- `src/fs.rs`: `LinuxFile` ਤੇ `FsDriver` full async file, directory ਤੇ sync primitives।
- `src/splice.rs`: pipe pool management ਤੇ `SendFileDriver`।
- `examples/wake_cancel.rs`: cross-thread wakeup, async no-op ਤੇ timeout buffer return demo।

## Usage ਤੇ Interface

ਹੇਠ ਦਿੱਤਾ complete runnable example `examples/wake_cancel.rs` ਨਾਲ corresponding ਹੈ:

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

### Basic Driver ਤੇ Cross-Core Wakeup

- `LinuxPlatform` `Platform` implement ਕਰਦਾ ਹੈ, `new_driver` ਰਾਹੀਂ current thread 'ਤੇ bind ਕੀਤਾ `Rc<LinuxDriver>` ਤੇ cross-thread passable `LinuxWake` create ਕਰਦਾ ਹੈ।
- `LinuxDriver` ਆਪਣੇ ਵਿੱਚ `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ਕਦਮਤਦਾ ਹੈ, ਅਤੇ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ਤੇ ਸਟੇਟ ਜਾਣਕਾਰੀ ਵਿਧੀਆਂ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ਸੰਭਾਲਦਾ ਹੈ।
- `LinuxWake` `RemoteWake` implement ਕਰਦਾ ਹੈ, `wake` normal threads ਲਈ use ਹੁੰਦਾ ਹੈ, `wake_from_core` call thread driver hold ਕਰਦਾ ਹੋਵੇ ਤਾਂ priority message ring direct delivery ਰਾਹੀਂ ਜਾਂਦਾ ਹੈ।
- `op_code` internal probes 'ਤੇ use ਹੋਣ ਵਾਲੇ `io_uring` opcode constants expose ਕਰਦਾ ਹੈ।

### Topology Detection ਤੇ Clock

- `LinuxTopo` `Topology` implement ਕਰਦਾ ਹੈ, system CPU, NUMA nodes, hyperthread groups ਤੇ cpuset/cgroup limits read ਕਰਦਾ ਹੈ ਤੇ core affinity binding ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- `LinuxClock` `Clock` implement ਕਰਦਾ ਹੈ, `mono_now_ns` monotonic nanosecond timestamp return ਕਰਦਾ ਹੈ।
- `platform::IS_NATIVE` current build Linux platform 'ਤੇ targeted ਹੈ ਜਾਂ ਨਹੀਂ, ਇਹ indicate ਕਰਦਾ ਹੈ।

### Generic Socket ਤੇ Fixed File Table

`net` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `UnboundSock` ਕਿਸੇ specific `io_uring` ring ਨਾਲ bind ਨਹੀਂ ਹੋਇਆ underlying socket descriptor ਨੂੰ wrap ਕਰਦਾ ਹੈ (`AsRawFd` ਤੇ `AsFd` implement ਕਰਦਾ ਹੈ, `domain` / `sock_type` protocol family ਤੇ type deਖਣ ਲਈ), `sock_adopt` ਰਾਹੀਂ target core 'ਤੇ migrate ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- `LinuxSock` optional fixed file slot index 'ਤੇ mounted ਹੈ (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ownership deconstruct 'ਤੇ automatically slot unregister ਤੇ descriptor close ਹੁੰਦਾ ਹੈ।
- `LinuxBufPool` ਤੇ `LinuxManagedBuf` page-arena managed receive buffers ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ; kernel buffer ring registration support ਕਰਦੇ ਹਨ (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver` ਆਪਣੇ ਵਿੱਚ `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ਮੂਲ `sock_drop`) ਕਦਮਤਦਾ ਹੈ, ਅਤੇ ਫਿਕਸਡ ਫਾਈਲ ਟੇਬਲ ਜਾਣਕਾਰੀ ਤੇ ਪੋਲਿੰਗ ਇੰਟਰਫੇਸ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) ਸੰਭਾਲਦਾ ਹੈ।

### TCP Transport ਤੇ Kernel Encryption

- `tcp` feature enable ਕਰਨ 'ਤੇ, `LinuxDriver` `TcpDriver` implement ਕਰਦਾ ਹੈ, ਜਿਸ 'ਚ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਤੇ `tcp_shutdown` include ਹਨ।
- ਜਦੋਂ `tcp` ਤੇ `ktls` ਦੋਵੇਂ enable ਹੁੰਦੇ ਹਨ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants ਤੇ `TlsCryptoInfo` series structs export ਹੁੰਦੇ ਹਨ, `LinuxSock` available `AsKtlsFd` implementation ਰਾਹੀਂ kernel 'ਚ send/receive keys inject ਕਰ ਸਕਦਾ ਹੈ।

### UDP Batching ਤੇ Segment Aggregation

`udp` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdpDriver` implement ਕਰਦਾ ਹੈ, ਜਿਸ 'ਚ sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ਤੇ batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ਤੇ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) include ਹਨ।
- Single batch limit 64 datagrams ਹੈ, GSO single-packet payload limit protocol family 'ਤੇ basis 'ਤੇ IPv4 65507 bytes / native IPv6 65487 bytes 'ਤੇ converge ਹੁੰਦਾ ਹੈ (`gso_max_seg` probe fail ਜਾਂ downgrade ਹੋਣ 'ਤੇ 1 return ਹੁੰਦਾ ਹੈ); kernel `UDP_SEGMENT` support ਨਾ ਕਰੇ ਜਾਂ limit-exceed error ਹੋਵੇ ਤਾਂ automatically split ਜਾਂ `sendmmsg` path 'ਤੇ switch ਕਰਕੇ send ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

### Unix Domain Socket

`uds` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdsDriver` implement ਕਰਦਾ ਹੈ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, path ਤੇ abstract namespace sockets support ਕਰਦਾ ਹੈ।

### File Operations ਤੇ Zero-Copy Send

- `fs` ਫੀਚਰ ਚਾਲੂ ਕਰਨ 'ਤੇ `LinuxFile` (`raw_fd` ਅਤੇ `AsRawFd`) ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ, `LinuxDriver` `FsDriver` ਕਦਮਤਦਾ ਹੈ, `direct_supported` ਪ੍ਰੋਬ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ਅਤੇ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ਰਾਹੀਂ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਮੂਲ `file_drop`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ਸੰਭਾਲਦਾ ਹੈ।
- ਜਦੋਂ `fs` ਤੇ `tcp` ਦੋਵੇਂ enable ਹੁੰਦੇ ਹਨ, `LinuxDriver` `SendFileDriver::send_file_raw` implement ਕਰਦਾ ਹੈ, cached per-core paired pipes ਰਾਹੀਂ `splice` ਤੋਂ file range ਨੂੰ streaming socket 'ਤੇ async transfer ਕਰਦਾ ਹੈ।

### Non-Linux Cross Build

Non-Linux targets 'ਤੇ driver, network ਤੇ file types export ਨਹੀਂ ਹੁੰਦੇ, ਸਿਰਫ਼ `LinuxError` ਤੇ `From<LinuxError> for io::Error` ਰਹਿੰਦੇ ਹਨ, ਤਾਂ ਜੋ upper-layer workspace macOS, Windows ਆਦਿ environments 'ਚ cross-platform compile ਤੇ check complete ਕਰ ਸਕੇ।
