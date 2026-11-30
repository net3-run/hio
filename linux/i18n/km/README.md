[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

ខាងក្រោយ Linux សម្រាប់ hio runtime ដែលកសាងផ្ទាល់លើចំណុចចូល kernel ដើមរបស់ `io_uring` ផ្ដល់ជូនមូលដ្ឋានគ្រីណា ប្រភេទរួម, ការដោះលែងប្រភេទរួម, គម្រោងជានិចរួម, TCP, គ្រឹម TLS, UDP ប្រភេទរួម និងការបំបែកកំណត់, Unix ដូមស៉ុក និងសាវរណាសិចជានិចរួម។

សំណើសម្រាប់ kernel ប្រភេទសម្រេច រក្សា buffer និងស្ថានភាព descriptor រហូតដល់វេលាត្រឡប់ ខណៈធនធានរបស់ស្រឡម័រធម្មជាតិមិនប្រព្រឹត្តទៅក្នុងរងណាមួយ។ `hio_linux` កក់រាវ, in-flight slot និង buffer pool នឹងក្នុងណុយខាងមុខមួយ ចែករំណែកតែ wake handle `LinuxWake` រវាងធនធាន; ការដោះលែងផ្តល់អាទិភាពទៅ atomic awake flag រួម, ណុយខាងមុខក្នុងសំណួរដូចគ្នាអាចផ្ញើ completion event តាមរងសារផ្ទាល់។

## មូលដ្ឋានគុណសម្បត្តិ

- ចំណុចចូល kernel គ្មានការកកស្រែ: submission queue entry, completion queue entry និងរងសំណួររួម ត្រូវបានបំលែង byte-by-byte តាម kernel ABI ត្រូវបានផ្ទៀងផ្ទាត់ដោយ compile-time size និង offset ព្រាកាម មិនឆ្លងកាត់ត្រីភាគី library ណាមួយ។
- ការសន្សព្ទ់ពិសេសជានិចរួម: ការកសាងរងតាមវេសិន kernel គាំទ្រ ត្រឡប់ `EINVAL` flag, opcode ការកំណត់ និងរង descriptor ចាត់សរសេរ សុទ្ធតែព្យាយាមបើក ហើយកាលតម្លៃវិសាសយ ត្រឡប់ទៅផ្លូវធម្មជាតិ។
- ការដោះលែងរវាងណុយប្រភេទរួម: `LinuxWake` រក្សា awake flag, `eventfd` និង target ring descriptor; កាលណុយ target មិនត្រង់ មិនប្រើ system call, រវាងណុយខាងមុខទទួលព្រឹត្តហេតុ `IORING_OP_MSG_RING` zero-handle ផ្ទាល់, ធនធានធម្មជាតិ ត្រឡប់ទៅ `eventfd`។
- ការបោះបង់ជានិចរួម និងការសម្តារពព្រល: `OpFuture` កាល in-flight state ត្រូវបានដកចេញ ប្តូរ buffer ownership ទៅ slot context ហើយ queue ការបោះបង់ជានិចរួម, kernel ពេលវេលាវិវត្តបន្ទាប់ ដោះសាយ buffer, buffer ring loan block ឬ new receive descriptor។
- ការរង់ចាំ submit ម្តងតែម្តង៖ ការ poll ជំរុញ និងការ submit ប្រមូលទុក ចូលក្នុង kernel តាមរយៈ `submit_and_wait(1, ...)` ដដែលមួយ មូលជុំរង់ចាំមិនចាំបាច់បង់ system call បន្ថែមសម្រាប់ការ submit ទៀតទេ។
- ការប្រើឡើងវិញ buffer ស្លាប់៖ ការបើកផ្លូវខ្លី និង scatter-gather តូច ចែករំលែក `ScratchPool` នៅក្នុង driver buffer ផ្លូវ និងតារាង `iovec` ត្រូវបានប្រើឡើងវិញតាមមូលជុំ ពេលក្លែក វិញយកដោយកំណត់ throttle នៅព្រំដែន reserve។
- ការរក slot ម្តងតែម្តង៖ ព្រឹត្តការណ៍ completion ប្រើ `get_checked_mut` ម្តងតែម្តង ដើម្បីផ្ទៀងផ្ទាត់ generation និងយក slot ក្នុងពេលជាមួយគ្នា completion ដែលបានរំដោះ ឬផុតកាលកើត ត្រូវបោះចោលតែម្តង មិនរកតារាងម្តងទៀតទេ។
- ការពុតបែកសញ្ញាដោយសមកាលករណ៍៖ `LinuxFile`  និង `LinuxSock` ចែករំលែក `Rc<OwnedFd>` មួយស្លឹក ប្រតិបត្តិការ in-flight នីមួយៗមាន clone របស់វា `Drop` តាមរយៈ `file_drop` / `sock_drop` លើកចេញខ្លះ រំដោះដោយ cancel-safe លើ thread ដែលបានកីក មិនដាក់ task ចូល queue ទេ។
- ការវិញយក idle ដោយលក្ខខណ្ឌ៖ `has_dirty_reclaim` ត្រូវបានដាក់ true តែនៅពេល slab មាន page ដែលអាចវិញយកបាន បានចុះឈ្មោះ reclaim hook ឬ buffer ប្រមូលទុកលើសព្រំដែន reserve spin loop ដូច្នេះអាច block រហូតដល់គ្មានដែនកំណត់ ដោយមិន spin។
- ពិសេស orthogonal slice: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` សុទ្ធតែដាច់ដោយឡែក gate compile; target មិនមែន Linux នៅតែ compile ធម្មជាតិ តែ export `LinuxError` ប៉ុណ្ណោះ។

## ពិសេស gate

| ឈ្មោះពិសេស | កកើតបើក                        | សមត្ថភាពថ្មី                                                                                                   |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ពិសេសទទេ   | គ្មាន                          | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                           |
| `net`      | គ្មាន                          | sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                    |
| `tcp`      | `net`                          | `TcpDriver` កសាង, buffer ring គ្រប់គ្រង receive (រួម `ENOBUFS` បំពេញ) និង `SEND_ZC` zero-copy ឆ្លើយតប          |
| `ktls`     | គ្មាន (ត្រូវបើក `tcp` មួយក្តី) | `SOL_TLS` / `TCP_ULP` key install និង `AsKtlsFd`                                                               |
| `udp`      | `net`                          | `UdpDriver` កសាង, 64 ប៉ាខ receive/send, GSO/GRO បំបែកកំណត់ និង non-blocking burst fast path                    |
| `uds`      | `net`                          | `UdsDriver` កសាង, `AF_UNIX` path និង abstract socket កត់សរសេរ receive/send ជានិចរួម                            |
| `fs`       | គ្មាន                          | `LinuxFile`, `FsDriver` កត់សរសេរ read/write, `O_DIRECT`, `fsync`/`fdatasync`, ព្យាករណ៍ និង directory គ្រប់គ្រង |

កាលបើក `fs` និង `tcp` មួយក្តី, `LinuxDriver` កសាង `SendFileDriver` បន្ថែម ប្រើ pipe pool តាម `splice` ដំណើរការ file-to-socket zero-copy ផ្ទេរ។

## រចនាបទ file

- `src/lib.rs`: រៀបចំ module, ពិសេស gate និង crate root ព្រឹត្ត export។
- `src/error.rs`: `LinuxError` និង បំលែងទៅ `io::Error`។
- `src/topo.rs`: `LinuxTopo` កំណត់ទម្រង់សាងសង់ (ឈរតាម cgroup/cpuset quota) និង `LinuxClock`។
- `src/uring/abi.rs`: `io_uring` kernel structure, constant, `op_code` និង system call កកស្រែ។
- `src/uring/ring.rs`: រង memory mapping, submit និង completion cursor advance។
- `src/uring/mod.rs`: `LinuxPlatform` និង `LinuxDriver` ព្រឹត្ត loop កសាង។
- `src/wake.rs`: atomic awake flag, `eventfd` និង message ring ដោះលែង កសាង `LinuxWake`។
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel reclaim state machine និង timeout ឧបករណ៍។
- `src/net.rs`: sparse fixed file slot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` និង `NetDriver`។
- `src/bufring.rs`: kernel ចាត់សរសេរ buffer ring `PbufRing` និង slot ត្រឡប់។
- `src/tcp.rs`: `TcpDriver`, vector send/receive និង `MSG_FASTOPEN` កត់សរសេរ។
- `src/tcp_zc.rs`: គ្រប់គ្រង receive, buffer ring `ENOBUFS` ខ្លួនឯង និង `SEND_ZC` zero-copy ផ្ញើ។
- `src/ktls.rs`: `SOL_TLS` key structure និង `install_ktls_key`។
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message បំលែង និង kernel មិនឆាប់ ដងវិជ្ជមាន កែតម្រូវ។
- `src/uds.rs`: `UdsDriver` និង orphan connection receive descriptor ត្រឡប់។
- `src/fs.rs`: `LinuxFile` និង `FsDriver` ពេញលេញ file, directory និង sync ឧបករណ៍ជានិចរួម។
- `src/splice.rs`: pipe pool គ្រប់គ្រង និង `SendFileDriver`។
- `examples/wake_cancel.rs`: cross-thread ដោះលែង, ជានិចរួម nop និង timeout buffer ត្រឡប់ បង្ហាញ។

## ប្រើប្រាស់ និង interface

ដើម ចាក់ ដ៏ពេញលេញខាងក្រោម ឆ្លើយតបនឹង `examples/wake_cancel.rs`:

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

### មូលដ្ឋាន driver និង cross-core ដោះលែង

- `LinuxPlatform` កសាង `Platform`, តាមរយៈ `new_driver` កើត `Rc<LinuxDriver>` ច្រានទៅ thread បច្ចុប្បន្ន និង `LinuxWake` ដែលអាចផ្ទេររវាង thread។
- `LinuxDriver` អនុវត្តន៍ `IoDriver` (`submit_wait` `flush_submit` `reclaim_idle` `has_dirty_reclaim` `local_wake`) ព្រមទាំងផ្តល់ `nop` `timeout_with_buf` `submit_nop` `submit_poll_in` `take_slot_res` និងវិធីសាស្ត្រសង្កេតដឹងស្ថានភាព (`setup_flag` `feat_flag` `supports_op` `ring_registered` `no_iowait` `live_slot_cnt` `live_page_cnt` `msg_wake_cnt` `event_wake_cnt`)។
- `LinuxWake` កសាង `RemoteWake`, `wake` សម្រាប់ធនធានធម្មជាតិប្រើ, `wake_from_core` កាល thread ហៅ រក្សា driver ព្រឹត្ត ឆ្លើយតប message ring ផ្ទាល់ជាទីស្និទ្ធ។
- `op_code` បង្ហាញ `io_uring` opcode constant ដែល internal probe ប្រើ។

### ការកំណត់ទម្រង់សាងសង់ និងម៉ាស៊ីន

- `LinuxTopo` កសាង `Topology`, អាន system CPU, NUMA ក្នុង, ព្យាករណ៍ group និង cpuset/cgroup កំណត់ ហើយផ្ដល់ core affinity ច្រាន។
- `LinuxClock` កសាង `Clock`, `mono_now_ns` ត្រឡប់ monotonic វិនាសកិច្ច ពេលវេលា។
- `platform::IS_NATIVE` បង្ហាញថា build បច្ចុប្បន្ន មានគោលដៅ Linux កំណត់។

### បទព្រឹត្ត socket និង fixed file table

ត្រូវបើក `net` ពិសេស។

- `UnboundSock` កកស្រែ socket កំណត់ មិនច្រានទៅ `io_uring` រងជាក់លាក់ (កសាង `AsRawFd` និង `AsFd`, `domain` / `sock_type` មើល protocol family និង type) អាច ផ្ទេរទៅ target core តាមរយៈ `sock_adopt`។
- `LinuxSock` កត់សរសេរ optional fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) បើក ownership ដំឡើង ដងវិជ្ជមាន បំលែង slot ហើយ close descriptor ដោយស្វ័យប្រវត្តិ។
- `LinuxBufPool` និង `LinuxManagedBuf` ផ្ដល់ page arena គ្រប់គ្រង receive buffer; គាំទ្រ kernel buffer ring ចាត់សរសេរ (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)។
- `LinuxDriver` អនុវត្តន៍ `NetDriver` (`sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` ឬ `sock_drop` លើកចេញខ្លះ) ព្រមទាំងផ្តល់ ឯកសារសង្កេតដឹង fixed file table និងឯកសារ poll (`fixed_fd_cap` `fixed_fd_live_cnt` `fixed_fd_active` `submit_poll_sock`)។

### TCP ផ្ទេរ និង kernel មកស្រមើលមកស្រមា

- បើក `tcp` ពិសេស ក្រោយ, `LinuxDriver` កសាង `TcpDriver`, រួម `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (គាំទ្រ TFO កត់សរសេរ), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` និង `tcp_shutdown`។
- បើក `tcp` និង `ktls` មួយក្តី, export `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constant និង `TlsCryptoInfo` structure គ្រួសារ, `LinuxSock` ផ្ដល់ `AsKtlsFd` ដែលអាច ចាក់ key ទៅ kernel។

### UDP ប្រភេទរួម និង បំបែកកំណត់

ត្រូវបើក `udp` ពិសេស។

- `LinuxDriver` កសាង `UdpDriver`, រួម sync កំណត់ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ជានិចរួម single-packet និង batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) និង non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)។
- Single-batch កំណត់ 64 datagram, GSO ឆ្លើយតប បំបែកតាម protocol family កំណត់ទៅ IPv4 65507 byte / native IPv6 65487 byte (`gso_max_seg` probe បរាជ័យ ឬ ថយចុះ ក្រោយ ត្រឡប់ 1); kernel មិនគាំទ្រ `UDP_SEGMENT` ឬ លើស កំណត់ ពេល ឆ្លើយតប ដោយស្វ័យប្រវត្តិ បំបែក ឬ ផ្លាស់ប្តូរ `sendmmsg` path ផ្ញើ។

### Unix ដូម socket

ត្រូវបើក `uds` ពិសេស។

- `LinuxDriver` កសាង `UdsDriver`, ផ្ដល់ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` និង `uds_shutdown`, គាំទ្រ path និង abstract namespace socket។

### File ប្រតិបត្តិការ និង zero-copy send

- បើបើក feature `fs` នាំចេញ `LinuxFile` (`raw_fd` ព្រមទាំង `AsRawFd`) `LinuxDriver` អនុវត្តន៍ `FsDriver` ផ្តល់ ការរកឃើញ `direct_supported` `file_open` `file_read_at` `file_write_at` `file_sync` (`SyncMode::Data` និង `SyncMode::Barrier` ទៅ `IORING_FSYNC_DATASYNC`) `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` ឬ `file_drop` លើកចេញខ្លះ ព្រមទាំង `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`។
- បើក `fs` និង `tcp` មួយក្តី, `LinuxDriver` កសាង `SendFileDriver::send_file_raw`, cache ក្នុង core pipe គូ និងតាម `splice` ផ្ទេរ file region ទៅ stream socket ជានិចរួម។

### មិនមែន Linux cross-build

កាល target មិនមែន Linux, មិន export driver, network និង file type, តែ រក្សា `LinuxError` និង `From<LinuxError> for io::Error`, ធានា upper workspace អាច ដំណើរការ cross-platform ក្នុង macOS, Windows និង environment ផ្សេងៗ បាន។
