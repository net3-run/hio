# hio_linux

hio runtime को Linux backend, जसले `io_uring` completion-type event loop र `epoll` readiness-type event loop दुवै प्रदान गर्छ; सिङ्गल core execution loop को लागि topology probe, cross-thread wakeup, fixed file slot, TCP, kernel TLS, UDP batch र segmentation aggregation, Unix domain socket, र file async primitives प्रदान गर्छ।

एक release ले runtime environment अनुसार backend आफ्टो छान्छ: नयाँ kernel ले `io_uring` लिन्छ, पुरानो kernel वा restricted container ले `epoll` मा fallback गर्छ। दुवै loop ले समान public type share गर्छन्, `LinuxDriver` र सबै handle compilation-time backend enum हुन्, protocol layer ले actual implementation को ज्ञात हुनु पर्दैन।

Completion-type kernel request return भएसम्म buffer र description state हराइरकछ, ordinary system thread कुनै ring मा affiliated हुँदैन। `hio_linux` ले ring instance, in-flight slot र buffer pool सिङ्गल worker core मा pin गर्छ, cross-thread मा केवल wakeup handle `LinuxWake` share गर्छ; wakeup ले shared atomic awake flag बाट प्राथमिकता दिन्छ, same process को worker core ले message ring बाट completion event direct delivery गर्न सक्छ।

## मुख्य विशेषताहरू

- Dual backend auto-adaptation: `LinuxBackend` ले auto, forced `io_uring`, र forced `epoll` मा भेद गर्छ; auto mode ले probe conclusion लाई process-level tri-state cache (अज्ञात, उपलब्ध, उपलब्ध छैन) मा राख्छ। अज्ञात हुँदा पहिले `io_uring_disabled` हेरेर actual ring बनाउँछ, सफल भए उपलब्ध record, capability reject भए उपलब्ध छैन record; उपलब्ध हुँदा direct ring बनाउँछ, runtime मा disable भए उपलब्ध छैन record; उपलब्ध छैन हुँदा direct `epoll` लिन्छ। transient resource shortage मा केवल fallback, cache परिवर्तन गर्दैन।
- Fail भए fallback: `io_uring_setup` ले `ENOSYS`, `EPERM`, `EACCES`, वा `EINVAL` return गर्दा permanent उपलब्ध छैन record र `epoll` मा switch; `io_uring_disabled=2` system probe गर्दैन। transient shortage बाहेकका अन्य error लाई as-is upthrow र cache गर्दैन।
- Handle cross-backend immediate error: `epoll` loop को socket वा file लाई `io_uring` driver मा दिँदा `InvalidInput` पाइन्छ, त्यो loop मा affiliated नभएको descriptor छुन्छैन।
- Zero-wrapper kernel interface: submission queue entries, completion queue entries र shared ring header लाई kernel ABI मा byte-by-byte map गरिन्छ, compile-time size र offset assertions द्वारा validate गरिन्छ, र third-party wrapper library बाट होइन।
- Progressive feature negotiation: ring initialization kernel version support को आधारमा `EINVAL` flags फर्काएर degrade गर्छ, opcode probing र ring descriptor registration दुवै best-effort enable गर्छन् र availability नभए generic path मा fall back गर्छन्।
- Hybrid cross-core wake: `LinuxWake` awake flag, `eventfd` र target ring descriptor पकई राख्छ; target core dormant नभएको बेला system call trigger हुँदैन, cross worker core मा `IORING_OP_MSG_RING` zero-handle delivery ले priority राख्छ, र ordinary thread `eventfd` मा fall back गर्छ।
- Async cancellation र orphan reclaim: `OpFuture` in-flight state discard हुँदा buffer ownership लाई slot context मा hand off गर्छ र async cancel को queue मा राख्छ, kernel late return पछि buffer, buffer ring borrowed block र new receive descriptor release गर्छ।
- एकल-पटक सबमिट प्रतीक्षा: जगाउने पोलिङ र स्टेजेड सबमिट एउटै `submit_and_wait(1, ...)` मार्फत सँगै कर्नेलमा प्रवेश गर्छन्, प्रतीक्षा टर्नले अब सबमिटका लागि थप सिस्टम कल तिर्दैन।
- अस्थायी बफर पुनर्प्रयोग: छोटो-पथ खुलने र सानो स्क्याटर-ग्यटहर ड्राइभभित्रको `ScratchPool` साझा गर्छन्, पथ बफर र `iovec` तालिका चक्र अनुसार पुनर्प्रयोग हुन्छन्, निष्क्रिय अवस्थामा रिटेनसन-सीमा अनुसार रिक्लेम थ्रोटल गरिन्छ।
- एकल स्लट खोज: सम्पन्न इभेन्टले एउटै `get_checked_mut` ले एकासै जनरेसन प्रमाणित गरी स्लट प्राप्त गर्छ, मुक्त भइसकेका वा अवधि सकिन पुगेका कम्प्लेक्सन सिधै खारेज गरिन्छन्, दोहोरो तालिका-खोज हुँदैन।
- सिंक्रनस डिस्ट्रक्सन: `LinuxFile` र `LinuxSock` एक-कोर `Rc<OwnedFd>` साझा गर्छन्, चल्दै गरेका प्रत्येक अपरेसनले क्लोन धेरथुन्छ; `Drop` ले डिफाल्ट `file_drop` / `sock_drop` मार्फत कल गार्ने थ्रेडमा क्यान्सेल-सुरक्षित रूपमा रिहाइन्छ, कुनै कार्य क्युमा जोडिँदैन।
- सशर्त निष्क्रिय रिक्लेम: `has_dirty_reclaim` slab मा रिक्लेमयोग्य पृष्ठ देखिए, रिक्लेम हुक दर्ता गरियो, वा स्टेजेड बफर रिटेनसन-सीमा ओगटियो तब मात्र सत्य हुन्छ; त्यसैले निष्क्रिय-लुपले अमालमा ब्लक हुन सक्छ स्पिनिङ नगराइरहँदा।
- Orthogonal feature slices: `uring`, `poll` र `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` सबै independently gated compilation; non-Linux target मा empty crate compile हुन्छ, upper layer workspace ले cross-platform check पूरा गर्न सक्छ।
- Hardware र environment probe: `tune` module ले `topology/core_type` र `cpu_capacity` पढेर Perf/Eff core भेद गर्छ (file नभए वा value अज्ञात भए सबै Perf मान्छ), current process को cgroup v2 `cpu.max` (वा v1 `cpu,cpuacct` mount तहको `cpu.cfs_quota_us`) ancestor chain बाट CPU quota decide गर्छ, र ACPI platform level वा battery state बाट low-power mode decide गर्छ; `profile_env` ले result लाई `ProfileEnv` मा assemble गर्छ। `probe_eff_cpu_li` ले same probe मा energy-efficiency core list दिन्छ, `confine_eff_cpu` ले blocking worker लाई त्यो set मा confine गर्छ, `bind_local_numa` ले पहिलो permitted core को NUMA node मा `MPOL_PREFERRED` set गर्छ, topology already holding caller ले `bind_local_numa_node` use गरेर direct node specify गर्छ; kernel support नभए, permission नपुगे वा node out-of-bounds भए `false` return गर्छ, fail गर्दैन।
- Shared Linux primitives: topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch, र kernel TLS ले [hio_linux_sys](https://docs.rs/hio_linux_sys) मा centralized implementation, यो crate ले contract binding र re-export मात्र गर्छ।

## Feature gating

| feature नाम   | साथै on हुने              | नयाँ capability                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| default feature | `uring`, `poll`       | dual backend selectable                                                                                   |
| `uring`  | none                    | `io_uring` completion-type loop, raw ring opcode `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` readiness-type loop                                                                             |
| `net`    | none                    | दुई backend share गर्ने `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fixed file slot table |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer ring managed receive (सहित `ENOBUFS` refill) र `SEND_ZC`, `epoll` readiness-driven send/receive   |
| `ktls`   | none                    | `SOL_TLS` / `TCP_ULP` key installation; `tcp` साथै on भए `LinuxSock` ले `AsKtlsFd` implement                      |
| `udp`    | `net`                 | `UdpDriver`, 64-packet batch send/receive र non-blocking burst fast path; `io_uring` मा GSO/GRO segmentation aggregation                   |
| `uds`    | `net`                 | `UdsDriver` implementation, `AF_UNIX` path र abstract socket async connect/send/receive                                       |
| `fs`     | none                    | `LinuxFile`, `FsDriver` fixed read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation र directory management            |
| `signal` | none                    | `SignalDriver`, `LinuxSignal`; दुई backend share `sigaction` handler र wakeup descriptor slot                   |
| `shm`    | none                    | `ShmDriver` र `LinuxShm`                                                                      |
| `proc`   | none                    | `ProcSpawnDriver`, `proc_spawn` र `proc_kill`                                                  |
| `tty`    | none                    | `TtyDriver` र `LinuxRawGuard`                                                                 |
| `watch`  | none                    | `WatchDriver`, directory watch, process exit wait र raw descriptor wait                                           |

कमति `uring` वा `poll` मध्ये एक आवश्यक, अन्यथा Linux target compile fail। `fs` र `tcp` दुवै on भए, `LinuxDriver` ले `SendFileDriver` additionally implement: `io_uring` ले pipe pool `splice` लिन्छ, `epoll` ले `sendfile` लिन्छ।

## File layout

यो crate ले backend selection र portable handle layer मात्र राख्छ, दुई event loop को implementation आफ्नै backend crate मा हुन्छ।

- `src/lib.rs`: module organization, feature gating र crate root public exports।
- `src/tune.rs`: P/E core type र energy-efficiency core list, cgroup CPU quota, low-power state र NUMA local binding probe।
- `src/select/mod.rs`: `LinuxBackend` selection, one-time probe, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` र सबै handle enum को contract forwarding।
- `src/select/net.rs`: दुई backend share गर्ने `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, र `LinuxSock` को `AsKtlsFd` key installation।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: सबै driver contract लाई current backend अनुसार `io_uring` वा `epoll` मा forward गर्छ।
- topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch, र kernel TLS ले hio_linux_sys ले implement, crate root ले `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` र kTLS interface re-export मात्र गर्छ।
- `io_uring` completion-type implementation (kernel ABI, ring, cancel, wakeup, socket, buffer ring र file primitives) [hio_uring](https://docs.rs/hio_uring) मा हुन्छ।
- `epoll` readiness-type implementation [hio_epoll](https://docs.rs/hio_epoll) मा हुन्छ।
- `examples/wake_cancel.rs`: cross-thread wake, async no-op र timeout buffer return demonstration।

## Usage र Interface

तलको complete runnable example `examples/wake_cancel.rs` संग match गर्छ:

```rust
//! Single Linux event loop मा mixed wakeup, async no-op र timeout buffer return।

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Demo execution।
  pub fn run() -> io::Result<()> {
    // Raw no-op र timeout slot केवल completion-type backend मा हुन्छ।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ordinary system thread ring hold गर्दैन, त्यसैले event count मात्र बढाउन सक्छ।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Async no-op same loop बाट complete हुन्छ।
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout buffer लाई alive राख्छ, expiry पछि as-is return गर्छ।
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

### Backend Selection

- `LinuxBackend::Auto` default auto probe: environment variable `HIO_LINUX_BACKEND` priority, त्यसपछि `/proc/sys/kernel/io_uring_disabled` read, अन्त्यमा one-time actual `io_uring_setup` verify; successfully established ring direct use, additionally probe ring बनाउँदैन।
- `HIO_LINUX_BACKEND` ले `auto`, `uring`, `io_uring`, `epoll`, र `poll` accept गर्छ, अन्य value ले `InvalidInput` return गर्छ।
- `LinuxDriver::with_backend` ले explicitly backend force गर्न सकिन्छ; compiled-in नभएको backend मा `Unsupported` return गर्छ।
- `LinuxDriver::backend` ले actually use भएको `IoUring` वा `Epoll` return गर्छ।
- `LinuxPlatform::new_driver` ले `LinuxDriver::new` सँग equivalent, auto mode use गर्छ।

### Basic driver र cross-core wake

- `LinuxPlatform` `Platform` implement गर्छ, र `new_driver` मार्फत current thread मा bound `Rc<LinuxDriver>` र cross-thread passable `LinuxWake` बनाउँछ।
- `LinuxDriver` ले `IoDriver` implement गर्छ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), र `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` र state observation method (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) प्रदान गर्छ।`epoll` backend मा raw ring slot छैन, यी observation method zero वा `false` return गर्छन्, submit method ले `Unsupported` return गर्छ।
- `LinuxWake` ले `RemoteWake` implement गर्छ, `wake` ordinary thread को लागि, `wake_from_core` calling thread ले driver hold गर्दा र दुईवटै side `io_uring` हुँदा message ring direct delivery priority, अन्यथा `eventfd` fallback।
- `op_code` internal probe ले प्रयोग गर्ने `io_uring` opcode constants expose गर्छ।

### Topology detection र Clock

- `LinuxTopo` `Topology` implement गर्छ, system CPU, NUMA nodes, hyperthreading groups र cpuset/cgroup limits पढ्छ र core affinity binding प्रदान गर्छ।
- `LinuxClock` `Clock` implement गर्छ, `mono_now_ns` monotonic nanosecond timestamp return गर्छ।
- `platform::IS_NATIVE` current build Linux platform को लागि छ भन्ने संकेत गर्छ।

### Generic sockets र Fixed file table

`net` feature enable गर्नुपर्छ।

- `UnboundSock` ले specific event loop मा bind नभएको underlying socket descriptor wrap गर्छ (`AsRawFd` र `AsFd` implement, `domain` / `sock_type` ले protocol family र type हेर्छ), `sock_adopt` बाट target core मा migrate गर्न सकिन्छ।
- `LinuxSock` `io_uring` वा `epoll` variant बाट बनन्छ, `raw_fd`, `domain`, `sock_type`, र `detach_fd` प्रदान गर्छ; `io_uring` variant मा fixed file slot index `fixed_idx` पनि छ, ownership drop भए automatic slot unregister र descriptor close।
- `LinuxBufPool` र `LinuxManagedBuf` ले page-arena managed receive buffer प्रदान गर्छन्, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` observe गर्छ; `io_uring` variant मा `pbuf_active`, `enobuf_cnt` र direct `alloc` पनि छ, `epoll` variant ले kernel byte hint अनुसार on-demand rent गर्छ।
- `LinuxDriver` को दुईवटै backend ले `NetDriver` implement गर्छ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` मा zero return गर्छ।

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

- `fs` feature on भए `LinuxFile` (`raw_fd` र `AsRawFd`) export हुन्छ, `LinuxDriver` ले `FsDriver` implement गर्छ, `Cap::direct_io` सत्य, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` मा `SyncMode::Data` र `SyncMode::Barrier` ले `IORING_FSYNC_DATASYNC` लिन्छन्, `epoll` मा corresponding `fdatasync`, `SyncMode::Full` ले `fsync` लिन्छ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, र `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `fs` र `tcp` दुवै on भए, `LinuxDriver` ले `SendFileDriver::send_file_raw` implement गर्छ: `io_uring` ले in-core paired pipe cache र `splice` बाट async file region streaming socket मा transport गर्छ, `epoll` ले `sendfile(2)` बाट same zero-copy send गर्छ।
- `io_uring` ले fixed buffer support गर्छ: `register_buf_li` ले `IoSliceRaw` list बाट `IORING_REGISTER_BUFFERS` register गर्छ, `file_read_fixed_at` र `file_write_fixed_at` ले slot index अनुसार `READ_FIXED` / `WRITE_FIXED` लिन्छन्, every transfer को page lock overhead बचाउँछ; `unregister_buf_li` ले unregister, driver drop भए ring close भन्दा before automatic unregister।
- `register_buf_li` `unsafe` method हो: register period मा buffer address र length valid हुनुपर्छ, free वा reallocation हुनहुँदैन।`epoll` backend मा fixed buffer table छैन, registration ले `Unsupported` return गर्छ, unregistration no-op हो।

### Non-Linux cross-compilation

Non-Linux target मा driver, network र file type export हुँदैन, crate body खाली हुन्छ, upper layer workspace ले macOS, Windows र अन्य environment मा cross-platform compile र check पूरा गर्न सक्छ।
