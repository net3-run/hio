[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime को Linux backend, `io_uring` मूल kernel interface माथि प्रत्यक्ष रूपमा निर्मित, single-core execution loop को लागि topology detection, hybrid wake, fixed file slots, TCP, kernel TLS, UDP batch processing र segment aggregation, Unix domain sockets र file async primitives प्रदान गर्छ।

Completion-type kernel requests return गर्दा सम्म buffer र descriptor state पकई रहन्छन्, र साधारण system thread ले कुनै पनि ring सम्बन्धित हुँदैन। `hio_linux` ring instances, in-flight slots र buffer pool लाई single worker core मा pin गर्छ, र cross-thread को लागि केवल wake handle `LinuxWake` साझा गर्छ; wake प्रथम shared atomic awake flag प्रयोग गर्छ, र same-process worker core ले directly message ring मार्फत completion event dispatch गर्न सक्छ।

## मुख्य विशेषताहरू

- Zero-wrapper kernel interface: submission queue entries, completion queue entries र shared ring header लाई kernel ABI मा byte-by-byte map गरिन्छ, compile-time size र offset assertions द्वारा validate गरिन्छ, र third-party wrapper library बाट होइन।
- Progressive feature negotiation: ring initialization kernel version support को आधारमा `EINVAL` flags फर्काएर degrade गर्छ, opcode probing र ring descriptor registration दुवै best-effort enable गर्छन् र availability नभए generic path मा fall back गर्छन्।
- Hybrid cross-core wake: `LinuxWake` awake flag, `eventfd` र target ring descriptor पकई राख्छ; target core dormant नभएको बेला system call trigger हुँदैन, cross worker core मा `IORING_OP_MSG_RING` zero-handle delivery ले priority राख्छ, र ordinary thread `eventfd` मा fall back गर्छ।
- Async cancellation र orphan reclaim: `OpFuture` in-flight state discard हुँदा buffer ownership लाई slot context मा hand off गर्छ र async cancel को queue मा राख्छ, kernel late return पछि buffer, buffer ring borrowed block र new receive descriptor release गर्छ।
- एकल-पटक सबमिट प्रतीक्षा: जगाउने पोलिङ र स्टेजेड सबमिट एउटै `submit_and_wait(1, ...)` मार्फत सँगै कर्नेलमा प्रवेश गर्छन्, प्रतीक्षा टर्नले अब सबमिटका लागि थप सिस्टम कल तिर्दैन।
- अस्थायी बफर पुनर्प्रयोग: छोटो-पथ खुलने र सानो स्क्याटर-ग्यटहर ड्राइभभित्रको `ScratchPool` साझा गर्छन्, पथ बफर र `iovec` तालिका चक्र अनुसार पुनर्प्रयोग हुन्छन्, निष्क्रिय अवस्थामा रिटेनसन-सीमा अनुसार रिक्लेम थ्रोटल गरिन्छ।
- एकल स्लट खोज: सम्पन्न इभेन्टले एउटै `get_checked_mut` ले एकासै जनरेसन प्रमाणित गरी स्लट प्राप्त गर्छ, मुक्त भइसकेका वा अवधि सकिन पुगेका कम्प्लेक्सन सिधै खारेज गरिन्छन्, दोहोरो तालिका-खोज हुँदैन।
- सिंक्रनस डिस्ट्रक्सन: `LinuxFile` र `LinuxSock` एक-कोर `Rc<OwnedFd>` साझा गर्छन्, चल्दै गरेका प्रत्येक अपरेसनले क्लोन धेरथुन्छ; `Drop` ले डिफाल्ट `file_drop` / `sock_drop` मार्फत कल गार्ने थ्रेडमा क्यान्सेल-सुरक्षित रूपमा रिहाइन्छ, कुनै कार्य क्युमा जोडिँदैन।
- सशर्त निष्क्रिय रिक्लेम: `has_dirty_reclaim` slab मा रिक्लेमयोग्य पृष्ठ देखिए, रिक्लेम हुक दर्ता गरियो, वा स्टेजेड बफर रिटेनसन-सीमा ओगटियो तब मात्र सत्य हुन्छ; त्यसैले निष्क्रिय-लुपले अमालमा ब्लक हुन सक्छ स्पिनिङ नगराइरहँदा।
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` 각각 independently gated compilation; non-Linux targets ले normally compile गर्न सक्छन्, र केवल `LinuxError` export गर्छन्।

## Feature gating

| Feature name          | Linked enable                      | New capabilities                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default empty feature | None                               | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                      |
| `net`                 | None                               | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                 | `net`                              | `TcpDriver` implementation, buffer ring managed receive (including `ENOBUFS` refill) र `SEND_ZC` zero-copy write fallback |
| `ktls`                | None (`tcp` सँगै enable गर्नुपर्छ) | `SOL_TLS` / `TCP_ULP` key installation र `AsKtlsFd`                                                                       |
| `udp`                 | `net`                              | `UdpDriver` implementation, 64-packet batch send/receive, GSO/GRO segment aggregation र non-blocking burst fast path      |
| `uds`                 | `net`                              | `UdsDriver` implementation, `AF_UNIX` path र abstract socket async connect/receive/send                                   |
| `fs`                  | None                               | `LinuxFile`, `FsDriver` positioned read/write, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation र directory management     |

`fs` र `tcp` दुवै enable गर्दा, `LinuxDriver` additionally `SendFileDriver` implement गर्छ, र pipe pool को सहायताले `splice` मार्फत file-to-socket zero-copy transfer पूरा गर्छ।

## File layout

- `src/lib.rs`: module organization, feature gating र crate root public exports।
- `src/error.rs`: `LinuxError` र `io::Error` मा conversion।
- `src/topo.rs`: `LinuxTopo` topology resolution (cgroup/cpuset quota पालना गर्दै) र `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` र system call wrapper।
- `src/uring/ring.rs`: ring memory mapping, submission र completion cursor advancement।
- `src/uring/mod.rs`: `LinuxPlatform` र `LinuxDriver` event loop implementation।
- `src/wake.rs`: atomic awake flag, `eventfd` र message ring wake implementation `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` cancellation/reclamation state machine र timeout primitives।
- `src/net.rs`: sparse fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` र `NetDriver`।
- `src/bufring.rs`: kernel-registered buffer ring `PbufRing` र slot reclamation।
- `src/tcp.rs`: `TcpDriver`, vector send/receive र `MSG_FASTOPEN` connect।
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-heal र `SEND_ZC` zero-copy send।
- `src/ktls.rs`: `SOL_TLS` key structs र `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encoding/decoding र unavailable kernel को लागि auto fallback।
- `src/uds.rs`: `UdsDriver` र orphan connection receive descriptor reclamation।
- `src/fs.rs`: `LinuxFile` र `FsDriver` full async file, directory र sync primitives।
- `src/splice.rs`: pipe pooling management र `SendFileDriver`।
- `examples/wake_cancel.rs`: cross-thread wake, async no-op र timeout buffer return demonstration।

## Usage र Interface

तलको complete runnable example `examples/wake_cancel.rs` संग match गर्छ:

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

### Basic driver र cross-core wake

- `LinuxPlatform` `Platform` implement गर्छ, र `new_driver` मार्फत current thread मा bound `Rc<LinuxDriver>` र cross-thread passable `LinuxWake` बनाउँछ।
- `LinuxDriver` ले `IoDriver` लागू गर्छ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), र `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` तथा अवस्था-अवलोकन विधिहरू (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) उपलब्ध गराउँछ।
- `LinuxWake` `RemoteWake` implement गर्छ, `wake` ordinary thread को लागि, र `wake_from_core` calling thread ले driver पकई राख्दा message ring direct delivery मा priority दिन्छ।
- `op_code` internal probe ले प्रयोग गर्ने `io_uring` opcode constants expose गर्छ।

### Topology detection र Clock

- `LinuxTopo` `Topology` implement गर्छ, system CPU, NUMA nodes, hyperthreading groups र cpuset/cgroup limits पढ्छ र core affinity binding प्रदान गर्छ।
- `LinuxClock` `Clock` implement गर्छ, `mono_now_ns` monotonic nanosecond timestamp return गर्छ।
- `platform::IS_NATIVE` current build Linux platform को लागि छ भन्ने संकेत गर्छ।

### Generic sockets र Fixed file table

`net` feature enable गर्नुपर्छ।

- `UnboundSock` कुनै specific `io_uring` ring मा bound नभएको underlying socket descriptor लाई wrap गर्छ (`AsRawFd` र `AsFd` implement गर्छ, `domain` / `sock_type` बाट protocol family र type हेर्न सकिन्छ), र `sock_adopt` मार्फत target core मा migrate गर्न सकिन्छ।
- `LinuxSock` optional fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) mount गर्छ, र ownership destructors मा auto slot deregistration र descriptor close हुन्छ।
- `LinuxBufPool` र `LinuxManagedBuf` page arena managed receive buffers प्रदान गर्छन्; kernel buffer ring registration support गर्छ (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver` ले `NetDriver` लागू गर्छ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, डिफाल्ट `sock_drop`), र स्थिर फाइल-तालिका अवलोकन तथा पोलिङ इन्टरफेस (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) उपलब्ध गराउँछ।

### TCP transport र Kernel encryption

- `tcp` feature enable गर्दा, `LinuxDriver` `TcpDriver` implement गर्छ, जुन `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown` समावेश गर्छ।
- `tcp` र `ktls` दुवै enable गर्दा, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants र `TlsCryptoInfo` series structs export गर्छ, र `LinuxSock` `AsKtlsFd` implement मार्फत kernel मा send/receive keys inject गर्न सक्छ।

### UDP batch processing र Segment aggregation

`udp` feature enable गर्नुपर्छ।

- `LinuxDriver` `UdpDriver` implement गर्छ, synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet र batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) र non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) समावेश गर्छ।
- Single batch को upper limit 64 datagrams हो, GSO single-packet payload limit protocol family अनुसार IPv4 65507 bytes / native IPv6 65487 bytes मा converge गर्छ (`gso_max_seg` probe fail वा degrade भए 1 return गर्छ); kernel ले `UDP_SEGMENT` support गर्दैन वा limit exceeded error आए automatic split वा `sendmmsg` path मा switch गर्छ।

### Unix domain sockets

`uds` feature enable गर्नुपर्छ।

- `LinuxDriver` `UdsDriver` implement गर्छ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` र `uds_shutdown` प्रदान गर्छ, path र abstract namespace sockets support गर्छ।

### File operations र Zero-copy send

- `fs` फिचर चालू गर्दा `LinuxFile` (`raw_fd` र `AsRawFd`) निर्यात गरिन्छ, `LinuxDriver` ले `FsDriver` लागू गर्छ, र `direct_supported` प्रोब, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` र `SyncMode::Barrier` ले `IORING_FSYNC_DATASYNC` मार्फत जान्छन्), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डिफाल्ट `file_drop`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` उपलब्ध गराउँछ।
- `fs` र `tcp` दुवै enable गर्दा, `LinuxDriver` `SendFileDriver::send_file_raw` implement गर्छ, cached in-core paired pipes प्रयोग गरी `splice` मार्फत file ranges लाई streaming socket मा async transfer गर्छ।

### Non-Linux cross-compilation

Non-Linux targets मा driver, network र file types export हुँदैनन्, केवल `LinuxError` र `From<LinuxError> for io::Error` रहन्छ, जुन upper-level workspace लाई macOS, Windows र अन्य environments मा cross-platform compilation र checks पूरा गर्न सहयोग गर्छ।
