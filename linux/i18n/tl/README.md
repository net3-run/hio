[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Ang Linux backend ng hio runtime, inimplementa nang direktang nakabatay sa `io_uring` raw kernel interface; nagpapakala ng topological discovery, hybrid wake, fixed file slots, TCP, kernel TLS, UDP batch at segment aggregation, Unix domain sockets, at file async primitives sa single-core execution loop.

Ang completion-type na kernel requests ay may hawak pa rin ang buffer at descriptor status hangga't bago ang pagbalik, habang ang ordinaryong system threads ay hindi naka-attach sa anumang ring. Ang `hio_linux` ay nagpapa-fixed ng ring instance, in-flight slots, at buffer pool sa isang worker core lamang, nagbabahagi ng cross-thread na wake handle `LinuxWake` lamang; ang wake ay prioridad na gumamit ng shared atomic wake flag, at ang worker core sa parehong process ay maaaring direktang mag-deliver ng completion events sa pamamagitan ng message ring.

## Mga Pangunahing Katangian

- Zero-encapsulation na kernel interface: Ang submission queue items, completion queue items, at shared ring headers ay na-mapa byte-by-byte ayon sa kernel ABI, na-verify sa pamamagitan ng compile-time na size at offset assertions, walang paggamit ng third-party encapsulation library.
- Progressive na feature negotiation: Ang ring initialization ay may fallback ng `EINVAL` flags ayon sa antas ng suporta ng kernel version; ang opcode probing at ring descriptor registration ay ini-try na i-enable at bumabalik sa generic path kapag kulang.
- Hybrid na cross-core wake: Ang `LinuxWake` ay may hawak ang wake flag, `eventfd`, at target ring descriptor; kapag hindi natutulog ang target core, walang system call na triggered; ang cross-worker core ay prioridad na gumamit ng `IORING_OP_MSG_RING` zero-handle delivery, habang ang ordinaryong thread ay fallback sa `eventfd`.
- Async na cancel at orphan reclaim: Ang `OpFuture` kapag na-drop ang in-flight na estado, inilalipat ang buffer ownership sa slot context at nag-a-queue ng async cancel; pagkatapos ng delayed return ng kernel, nilalaya ang buffer, buffer ring na borrow block, o bagong incoming descriptor.
- Isang submit-and-wait: Ang wake polling at ang staged submit ay pumasok sa kernel nang sabay sa iisang `submit_and_wait(1, ...)`, kaya hindi na nagbabayad ng karagdagang system call ang bawat wait round para sa submit.
- Pagbabalik-gamit ng temp buffers: Ang short-path open at maliit na scatter-gather ay nagbabahagi ng `ScratchPool` sa loob ng driver; ang path buffers at `iovec` tables ay inuulit-gamit sa bawat round, at ang pag-recycle kapag idle ay iniaangkop base sa retention cap.
- Isang slot lookup: Ang completion events ay gumagamit ng isang `get_checked_mut` upang sabay na i-verify ang generation at kunin ang slot; ang freed o expired na completion ay direkta nang tinatago, walang paulit na pag-tingin sa table.
- Synchronous destruction: Ang `LinuxFile` at `LinuxSock` ay nagbabahagi ng isang-core `Rc<OwnedFd>`; ang bawat in-flight operation ay may sariling clone; ang `Drop` ay ligtas na nagre-release gamit ang default na `file_drop` / `sock_drop` sa calling thread, cancellation-safe, at walang nagq-queue na tasks.
- Conditional na idle reclamation: Ang `has_dirty_reclaim` ay naka-true lamang kapag may reclaimable pages na sa slab, may naka-register na reclaim hook, o lumalampas ang staging buffer sa retention cap, kaya ang idle loop ay maaaring mag-block nang walang hanggan nang walang spinning.
- Orthogonal na feature slices: Ang `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ay indibidwal na gated compilation; ang non-Linux targets ay maa pa ring ma-compile nang normal, nag-e-export lamang ng `LinuxError`.

## Mga Feature Gate

| Feature name             | Kasamang -i-enable                 | Bagong kakayahan                                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default na empty feature | Wala                               | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                              |
| `net`                    | Wala                               | Sparse na fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                    |
| `tcp`                    | `net`                              | `TcpDriver` implementation, buffer ring na managed receive (kasama ang `ENOBUFS` re-supply) at `SEND_ZC` zero-copy write fallback |
| `ktls`                   | Wala (kailangan ng kasamang `tcp`) | `SOL_TLS` / `TCP_ULP` key installation at `AsKtlsFd`                                                                              |
| `udp`                    | `net`                              | `UdpDriver` implementation, 64-packet batch send/recv, GSO/GRO segment aggregation at non-blocking burst fast path                |
| `uds`                    | `net`                              | `UdsDriver` implementation, `AF_UNIX` path at abstract namespace na socket na async connect/send/recv                             |
| `fs`                     | Wala                               | `LinuxFile`, `FsDriver` pinpoint read/write, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation at directory management              |

Kapag pinagsama na -i-enable ang `fs` at `tcp`, ang `LinuxDriver` ay nag-a-add ng `SendFileDriver`, gumagamit ng pipe pool upang ma-completa ang file-to-socket zero-copy transfer sa pamamagitan ng `splice`.

## File Layout

- `src/lib.rs`: Module organization, feature gating at crate root public exports.
- `src/error.rs`: `LinuxError` at conversion papatong `io::Error`.
- `src/topo.rs`: `LinuxTopo` topology resolution (sumusunod sa cgroup/cpuset quotas) at `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` at system call wrappers.
- `src/uring/ring.rs`: Ring memory mapping, submission at completion cursor advancement.
- `src/uring/mod.rs`: `LinuxPlatform` at `LinuxDriver` event loop implementation.
- `src/wake.rs`: Atomic wake flag, `eventfd` at message ring na wake implementation `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel reclaim state machine at timeout primitives.
- `src/net.rs`: Sparse na fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` at `NetDriver`.
- `src/bufring.rs`: Kernel-registered na buffer ring `PbufRing` at slot reclaim.
- `src/tcp.rs`: `TcpDriver`, vector I/O at `MSG_FASTOPEN` connect.
- `src/tcp_zc.rs`: Managed receive, buffer ring `ENOBUFS` self-healing at `SEND_ZC` zero-copy send.
- `src/ktls.rs`: `SOL_TLS` key structs at `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encode/decode at auto-fallback para sa hindi na-s suport ng kernel.
- `src/uds.rs`: `UdsDriver` at orphan connection incoming descriptor reclaim.
- `src/fs.rs`: `LinuxFile` at `FsDriver` full set ng async file, directory at sync primitives.
- `src/splice.rs`: Pipe pool management at `SendFileDriver`.
- `examples/wake_cancel.rs`: Cross-thread wake, async no-op at timeout buffer return demo.

## Paggamit at Interface

Ang mga sumusunang fully runnable na example ay kumakatawan sa `examples/wake_cancel.rs`:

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

### Basic Driver at Cross-core Wake

- Ang `LinuxPlatform` in-implements ang `Platform`, sa pamamagitan ng `new_driver` ay nag-a-create ng current-thread bound na `Rc<LinuxDriver>` at cross-thread transferable na `LinuxWake`.
- Ang `LinuxDriver` ay nag-iimplement ng `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), at naglalaman ng `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` at mga status observation methods (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- Ang `LinuxWake` in-implements ang `RemoteWake`, ang `wake` ay para sa ordinaryong thread, ang `wake_from_core` ay kapag ang calling thread ay may hawak ang driver, prioridad na gumamit ng message ring direct delivery.
- Ang `op_code` ay nagpapakita ng `io_uring` opcode constants na ginagamit ng internal probes.

### Topological Discovery at Clock

- Ang `LinuxTopo` in-implements ang `Topology`, bumabasa ng system CPUs, NUMA nodes, hyperthread groups at cpuset/cgroup limits at nagpapakala ng core affinity binding.
- Ang `LinuxClock` in-implements ang `Clock`, ang `mono_now_ns` ay bumabalik ng monotonic nanosecond timestamp.
- Ang `platform::IS_NATIVE` ay nagpapakita kung ang kasalukuyang build ay nakadirekta sa Linux platform.

### Generic Sockets at Fixed File Table

Kailangan ng `net` feature.

- Ang `UnboundSock` ay nag-encapsulate ng unbound na base socket descriptor na hindi naka-attach sa specific `io_uring` ring (in-implements ang `AsRawFd` at `AsFd`, `domain` / `sock_type` para sa protocol family at type viewing), maaaring i-migrate sa target core sa pamamagitan ng `sock_adopt`.
- Ang `LinuxSock` ay may optional na fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), kapag na-destruct ang ownership ay awtomatikong na-deregister ang slot at na-close ang descriptor.
- Ang `LinuxBufPool` at `LinuxManagedBuf` ay nagpapakala ng page-arena managed na receive buffers; sumusuporta sa kernel buffer ring registration (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- Ang `LinuxDriver` ay nag-iimplement ng `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default na `sock_drop`), at naglalaman ng fixed file table observation at polling interface (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP Transfer at Kernel Encryption

- Pagkatapos i-enable ang `tcp` feature, ang `LinuxDriver` in-implements ang `TcpDriver`, kasama ang `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (sumusuporta TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` at `tcp_shutdown`.
- Kapag pinagsama na -i-enable ang `tcp` at `ktls`, nag-e-export ng `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants at `TlsCryptoInfo` struct series, ang `LinuxSock` ay nagpapakala ng available `AsKtlsFd` na in-implements upang ma-inject sa kernel ang tx/rx keys.

### UDP Batch at Segment Aggregation

Kailangan ng `udp` feature.

- Ang `LinuxDriver` in-implements ang `UdpDriver`, kasama ang sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet at batch send/recv (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) at non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang single-batch limit ay 64 datagrams; ang GSO single-packet payload limit ay ayon sa protocol family: IPv4 65507 bytes / native IPv6 65487 bytes (kapag nabigo ang `gso_max_seg` probe o na-downgrade, bumabalik ng 1); kapag hindi na-s suport ng kernel ang `UDP_SEGMENT` o nasa limit error, awtomatikong i-split o i-switch sa `sendmmsg` path.

### Unix Domain Sockets

Kailangan ng `uds` feature.

- Ang `LinuxDriver` in-implements ang `UdsDriver`, nagpapakala ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` at `uds_shutdown`, sumusuporta sa path at abstract namespace sockets.

### File Operations at Zero-copy Send

- Pag naka-on ang `fs` feature, inilalabas ang `LinuxFile` (`raw_fd` at `AsRawFd`), at ang `LinuxDriver` ay nag-iimplement ng `FsDriver`, na naglalaman ng `direct_supported` detection, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (ang `SyncMode::Data` at `SyncMode::Barrier` ay dumadaan sa `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kapag pinagsama na -i-enable ang `fs` at `tcp`, ang `LinuxDriver` in-implements ang `SendFileDriver::send_file_raw`, nag-cache ng in-core paired pipes at sa pamamagitan ng `splice` ay async na inilaligtas ang file range papatong sa streaming socket.

### Non-Linux Cross-build

Sa non-Linux targets, walang exports ng driver, network at file types; natatapos lang ang `LinuxError` at `From<LinuxError> for io::Error`, upang ang upper workspace ay ma-compile at ma-check sa macOS, Windows at ibang environment.
