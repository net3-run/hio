[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime యొక్క Linux backend, ఇది `io_uring` మూల కర్నెల్ ఇంటర్ఫేస్‌ల మీద ప్రత్యక్షంగా నిర్మించబడింది; single-core execution loop కు topology detection, hybrid wakeup, fixed file slots, TCP, kernel TLS, UDP batch processing and segment aggregation, Unix domain sockets, file async primitives అందిస్తుంది.

Completion-type kernel requests return అవే వరకు bufferలు, descriptor states ను పట్టుకుని ఉంటాయి; ordinary system threads ఏ ring కి అనుబంధించబడలేదు. `hio_linux` ring instances, in-flight slots, buffer pools ను single working core కి fixed చేసి, thread-crossing లో wakeup handle `LinuxWake` మాత్రమే share చేస్తుంది. Wakeup shared atomic awake flag ద్వారా priority తో వెళ్తుంది; same-process working cores message ring ద్వారా completion events ను directగా deliver చేయగలవు.

## కేంద్ర లక్షణాలు

- Zero-wrapper kernel interfaces: submission queue items, completion queue items, shared ring headers - అన్నీ kernel ABI తో byte-by-byte mapping చేయబడతాయి, compile-time size and offset assertions ద్వారా verify చేయబడతాయి, third-party wrapper libraries ద్వారా వెళ్లవు.
- Progressive feature negotiation: ring initialization kernel version support స్థాయిని బట్టి `EINVAL` flags ను fallback చేస్తుంది; opcode probing, ring descriptor registration - రెండూ best-effort తో enable చేయబడి, unavailability వల్ల generic paths కి fallback అవుతాయి.
- Hybrid cross-core wakeup: `LinuxWake` awake flag, `eventfd`, target ring descriptor లను కలిగి ఉంది; target core sleeping కానప్పుడు system call trigger అవ్వదు, cross working cores `IORING_OP_MSG_RING` zero-handle delivery priority తో వెళ్తుంది, ordinary threads `eventfd` కి fallback అవుతాయి.
- Async cancellation and orphan reclamation: `OpFuture` in-flight state లో discard అయినప్పుడు buffer ownership ను slot context కి hand-off చేసి async cancellation queue లో enqueue చేస్తుంది, kernel delayed return తర్వాత bufferలు, buffer ring borrowed blocks, లేదా new receive descriptors ను release చేస్తుంది.
- ఒకే సబ్మిషన్‌తో వేచి ఉండటం: వేక్‌అప్ పోలింగ్ మరియు స్టేజ్ చేసిన సబ్మిషన్‌లు ఒకే `submit_and_wait(1, ...)` ద్వారా కెర్నల్‌లోకి వెళ్తాయి, వెయిట్ రౌండ్‌లలో సబ్మిషన్ కోసం ఇకపై అదనంగా ఒక సిస్టమ్ కాల్ ఖర్చు పడదు。
- తాత్కాలిక బఫర్‌ల పునర్వినియోగం: చిన్న పాత్‌లను తెరిచే ఆపరేషన్‌లు మరియు చిన్న స్కాటర్-గదర్ ఆపరేషన్‌లు డ్రైవర్‌లోని `ScratchPool`ను ఉమ్మడిగా వాడతాయి, పాత్ బఫర్‌లు మరియు `iovec` పట్టికలు రౌండ్‌ల వారీగా పునర్వినియోగం అవుతాయి, ఖాళీ సమయంలో నిలుపుకోలు పరిమితి ఆధారంగా నియంత్రిత వేగంతో రీక్లెయిమ్ చేయబడతాయి。
- ఒకేసారి స్లాట్ శోధన: కంప్లీషన్ ఈవెంట్‌లు ఒకే `get_checked_mut`తో జనరేషన్‌ను ధృవీకరించడంతో పాటు స్లాట్‌ను కూడా పొందుతాయి, ఇప్పటికే విడుదలయిన లేదా కాలంచెల్లిన కంప్లీషన్‌లను మళ్లీ పట్టికలో శోధించకుండా నేరుగా విస్మరిస్తాయి。
- సింక్రనస్ డిస్ట్రక్షన్: `LinuxFile` మరియు `LinuxSock` సింగిల్-కోర్ `Rc<OwnedFd>`ను పంచుకుంటాయి, ప్రోగ్రెస్‌లో ఉన్న ఆపరేషన్‌లు ఒక్కొక్కటి దాని క్లోన్‌ను కలిగి ఉంటాయి; `Drop`, డిఫాల్ట్ `file_drop` / `sock_drop` ద్వారా కాలింగ్ థ్రెడ్‌లో రద్దు చేసి, టాస్క్‌లను క్యూలో పెట్టకుండా సురక్షితంగా విడుదల చేస్తుంది。
- షరతులతో కూడిన ఐడిల్ రీక్లెయిమ్: slabలో రీక్లెయిమ్ చేయగల పేజీలు కనిపించినప్పుడు, రీక్లెయిమ్ హుక్ నమోదై ఉన్నప్పుడు లేదా స్టేజింగ్ బఫర్ నిలుపుకోలు పరిమితిని మించినప్పుడు మాత్రమే `has_dirty_reclaim` నిజం అవుతుంది, ఫలితంగా ఐడిల్ లూప్ ఖాళీగా తిరుగుతూ ఉండకుండా అనిర్దిష్ట కాలం బ్లాక్ అవ్వగలదు。
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` - ప్రతి ఒక్కటి independent గా gated compilation; non-Linux targets కంపైల్ అవడం కొనసాగుతుంది, `LinuxError` మాత్రమే export అవుతుంది.

## ఫీచర్ గేటింగ్

| ఫీచర్ నామం          | పాటు యాక్టివేట్                         | కొత్త సామర్థ్యాలు                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| డిఫాల్ట్ ఖాళీ ఫీచర్ | ఏదీ లేదు                                | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                             |
| `net`               | ఏదీ లేదు                                | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                      |
| `tcp`               | `net`                                   | `TcpDriver` implementation, buffer ring managed receive (`ENOBUFS` replenishment సహితం) మరియు `SEND_ZC` zero-copy write fallback |
| `ktls`              | ఏదీ లేదు (`tcp` కూడా యాక్టివేట్ చేయాలి) | `SOL_TLS` / `TCP_ULP` key installation మరియు `AsKtlsFd`                                                                          |
| `udp`               | `net`                                   | `UdpDriver` implementation, 64-packet batch send/receive, GSO/GRO segment aggregation మరియు non-blocking burst fast path         |
| `uds`               | `net`                                   | `UdsDriver` implementation, `AF_UNIX` path మరియు abstract socket async connect/receive/send                                      |
| `fs`                | ఏదీ లేదు                                | `LinuxFile`, `FsDriver` pinned read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation మరియు directory management             |

`fs` మరియు `tcp` రెండూ enable చేసినప్పుడు, `LinuxDriver` అదనంగా `SendFileDriver` ని implement చేస్తుంది, pipe pool ద్వారా `splice` తో file-to-socket zero-copy transfer ను complete చేస్తుంది.

## ఫైల్ లేఅౌట్

- `src/lib.rs`: module organization, feature gating మరియు crate root public exports.
- `src/error.rs`: `LinuxError` మరియు `io::Error` కు conversion.
- `src/topo.rs`: `LinuxTopo` topology resolution (cgroup/cpuset quotas ని follow చేస్తూ) మరియు `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` మరియు system call wrappers.
- `src/uring/ring.rs`: ring memory mapping, submission మరియు completion cursor advancement.
- `src/uring/mod.rs`: `LinuxPlatform` మరియు `LinuxDriver` event loop implementation.
- `src/wake.rs`: atomic awake flag, `eventfd` మరియు message ring wakeup implementation `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` cancellation reclamation state machine మరియు timeout primitives.
- `src/net.rs`: sparse fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` మరియు `NetDriver`.
- `src/bufring.rs`: kernel registered buffer ring `PbufRing` మరియు slot reclamation.
- `src/tcp.rs`: `TcpDriver`, vector send/receive మరియు `MSG_FASTOPEN` connect.
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-healing మరియు `SEND_ZC` zero-copy send.
- `src/ktls.rs`: `SOL_TLS` key structs మరియు `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encoding/decoding మరియు unavailable kernel auto-fallback.
- `src/uds.rs`: `UdsDriver` మరియు orphan connection receive descriptor reclamation.
- `src/fs.rs`: `LinuxFile` మరియు `FsDriver` full async file, directory, sync primitives.
- `src/splice.rs`: pipe pool management మరియు `SendFileDriver`.
- `examples/wake_cancel.rs`: cross-thread wakeup, async nop మరియు timeout buffer return demo.

## ఉపయోగం మరియు ఇంటర్ఫేస్‌లు

క్రింద complete runnable example `examples/wake_cancel.rs` కు correspond అవుతుంది:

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

### ముఖ్య తుది driver మరియు cross-core wakeup

- `LinuxPlatform` `Platform` ని implement చేసి, `new_driver` ద్వారా current thread కి bound `Rc<LinuxDriver>` మరియు thread-crossing `LinuxWake` ని create చేస్తుంది.
- `LinuxDriver`, `IoDriver`ను అమలు చేస్తుంది（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`）, అలాగే `nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res` మరియు స్థితిని గమనించే పద్ధతులను（`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_slot_cnt`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）అందిస్తుంది。
- `LinuxWake` `RemoteWake` ని implement చేస్తుంది, `wake` ordinary threads కు, `wake_from_core` calling thread driver ను hold చేసినప్పుడు message ring direct delivery priority తో వెళ్తుంది.
- `op_code` internal probing లో ఉపయోగించే `io_uring` opcode constants ను expose చేస్తుంది.

### Topology detection మరియు clock

- `LinuxTopo` `Topology` ని implement చేసి, system CPU, NUMA nodes, SMT groups, cpuset/cgroup limits ను read చేసి core affinity binding ని అందిస్తుంది.
- `LinuxClock` `Clock` ని implement చేస్తుంది, `mono_now_ns` monotonic nanosecond timestamp ను return చేస్తుంది.
- `platform::IS_NATIVE` current build Linux platform కు targeted అని సూచిస్తుంది.

### General sockets మరియు fixed file table

`net` feature ను enable చేయాలి.

- `UnboundSock` specific `io_uring` ring కి bound కాని underlying socket descriptor ను encapsulate చేస్తుంది (`AsRawFd` మరియు `AsFd` implement చేసి, `domain` / `sock_type` protocol family మరియు type చూపిస్తుంది), `sock_adopt` ద్వారా target core కు migrate చేయవచ్చు.
- `LinuxSock` optional fixed file slot index ను attach చేస్తుంది (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ownership destruct తో automatic గా slot deregister మరియు descriptor close అవుతుంది.
- `LinuxBufPool` మరియు `LinuxManagedBuf` page arena managed receive buffers ని అందిస్తాయి; kernel buffer ring registration ను support చేస్తాయి (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver`, `NetDriver`ను అమలు చేస్తుంది（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、డిఫాల్ట్ `sock_drop`）, అలాగే ఫిక్స్డ్ ఫైల్ పట్టిక పరిశీలన మరియు పోలింగ్ ఇంటర్‌ఫేస్‌లను（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`、`submit_poll_sock`）అందిస్తుంది。

### TCP transfer మరియు kernel encryption

- `tcp` feature enable చేసిన తర్వాత, `LinuxDriver` `TcpDriver` ని implement చేస్తుంది, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support తో), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown` ని కలిగి ఉంటుంది.
- `tcp` మరియు `ktls` రెండూ enable చేసినప్పుడు, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants మరియు `TlsCryptoInfo` series structs export అవుతాయి, `LinuxSock` `AsKtlsFd` implement చేసి kernel కు transmit/receive keys ని inject చేయగలుగుతుంది.

### UDP batch processing and segment aggregation

`udp` feature ను enable చేయాలి.

- `LinuxDriver` `UdpDriver` ని implement చేస్తుంది, synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet and batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) మరియు non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ని కలిగి ఉంటుంది.
- Single batch limit 64 datagrams; GSO single-payload limit protocol family మేరకు IPv4 65507 bytes / native IPv6 65487 bytes కు converge అవుతుంది (`gso_max_seg` probe failure లేదా downgrade తర్వాత 1 return అవుతుంది); kernel `UDP_SEGMENT` ని support చేయకపోతే లేదా limit exceeded error వస్తే automatic గా split లేదా `sendmmsg` path కు switch చేసి send చేస్తుంది.

### Unix domain sockets

`uds` feature ను enable చేయాలి.

- `LinuxDriver` `UdsDriver` ని implement చేస్తుంది, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` ని అందిస్తుంది, path మరియు abstract namespace sockets ను support చేస్తుంది.

### File operations and zero-copy send

- `fs` ఫీచర్‌ను ప్రారంభిస్తే `LinuxFile`（`raw_fd` మరియు `AsRawFd`）ఎగుమతి అవుతుంది, `LinuxDriver`, `FsDriver`ను అమలు చేసి, `direct_supported` ప్రోబ్、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`SyncMode::Data` మరియు `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ద్వారా వెళ్తాయి）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、డిఫాల్ట్ `file_drop`, అలాగే `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`ను అందిస్తుంది。
- `fs` మరియు `tcp` రెండూ enable చేసినప్పుడు, `LinuxDriver` `SendFileDriver::send_file_raw` ని implement చేసి, per-core paired pipe pool ను cache చేసి `splice` ద్వారా file range ని asyncగా stream socket కు搬运 చేస్తుంది.

### Non-Linux cross-build

Non-Linux targets లో drivers, network, file types export అవ్వవు, `LinuxError` మరియు `From<LinuxError> for io::Error` మాత్రమే remain అవుతాయి, upper-level workspaces macOS, Windows మొదలైన environments లో cross-platform compilation మరియు checking complete చేయగలవు.
