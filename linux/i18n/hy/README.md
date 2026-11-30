[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime-ի Linux backend-ը՝ ուղղակիորեն հիմնված `io_uring`-ի հում kernel ինտերֆեյսի վրա, single-core execution loop-ին ապահովում է topology probing, հիբրիդային wakeup, fixed file slot-եր, TCP, kernel TLS, UDP batch processing և segmentation aggregation, Unix domain socket-եր և ֆայլային ասինխրոն պրիմիտիվներ։

Completion-տիպի kernel request-ները մինչև վերադարձը շարունակում են պահել buffer-ը և descriptor-ի վիճակը, իսկ սովորական system thread-երը չեն պատկանում ոչ մի ring-ի։ `hio_linux`-ը ring instance-ը, in-flight slot-երը և buffer pool-ը ամրացնում է մեկ worker core-ին՝ cross-thread կերպով կիսելով միայն `LinuxWake` wake handle-ը；wakeup-ը առաջնահերթ օգտագործում է ընդհանուր atomic awake flag-ը, նույն process-ի worker core-երը կարող են ուղղակիորեն message ring-ով հանձնել completion event-եր։

## Հիմնական առանձնահատկություններ

- Զրո wrapper-ով kernel ինտերֆեյս. submission queue entry-ները, completion queue entry-ները և shared ring header-ը mapվում են byte-by-byte kernel ABI-ով, ստուգվում են compile-time size և offset assertion-ներով, առանց third-party wrapper library-ների։
- Աստիճանական feature negotiation. ring initialization-ը kernel version-ի աջակցության աստիճանով հետ է գցում `EINVAL` flag-երը, opcode probing-ը և ring descriptor registration-ը best-effort միացվում են և բացակայության դեպքում վերադառնում ընդհանուր ուղի։
- Հիբրիդային cross-core wakeup. `LinuxWake`-ը պահում է awake flag, `eventfd` և target ring descriptor；երբ target core-ը sleeping չէ, system call չի triggerվում, cross-worker-core-երի դեպքում առաջնահերթություն է տրվում `IORING_OP_MSG_RING` zero-handle delivery-ին, իսկ սովորական thread-երը fallback են անում `eventfd`-ին։
- Ասինխրոն cancel և orphan reclamation. երբ `OpFuture`-ի in-flight վիճակը drop է արվում, այն buffer-ի ownership-ը փոխանցում է slot context-ին և queue է անում ասինխրոն cancel, իսկ kernel-ի delayed return-ից հետո ազատում է buffer-ը, bufring-ից վերցված block-ը կամ նոր ստացված descriptor-ը։
- Մեկ ներկայացման սպասում։ Արթնացման պոլինգը և փուլային ներկայացումը մեկazon `submit_and_wait(1, ...)`-ով միասին մտնում են կենգույլ, սպասման ցիկլը ներկայացման համար չի էլ վճարում լրացուցիչ համակարգի կանչ։
- Ժամանակավոր բուֆերի վերաօգտագործում։ Քարճ ճանապարհի բացումը և փոքր արտափոխադիր-միավորված հոսքը միասին օգտագործում են վարորդի ներսի `ScratchPool`-ը, ճանապարհի բուֆերը և `iovec` աղյուսակը վերաօգտագործվում են ցիկլերի ընթացքում, անգործ ժամանակահատվածներին ապաշնորհվում են պահպանման սահմանից ըստ թեմպավորմամբ։
- Մեկանոց օկի հարցում։ Ավարտման իրադարձները մեկazon `get_checked_mut`-ով միաժամանակ զգելի փոփոխությունը ստուգում են և օկը ստանում, ապաշնորհված կամ ժամկետանց ավարտումները ուղղակի անտեսվում են, աղյուսակի կրկնակի հարցում չկա։
- Համաշեղ ոչնչացում։ `LinuxFile`-ը և `LinuxSock`-ը համատեղում են մեկից `Rc<OwnedFd>`-ը, ընթացիկ գործողությունների յուրաքանչյուրը կապակցված է կլոնի հետ։ `Drop`-ը չեղարկված `file_drop` / `sock_drop`-ով զանգի փառապի մեջ անվտանգ ապաշնորհում է, խնդիրների հերթ չի դնում։
- Պայմանավորված անգործ ապաշնորհում։ `has_dirty_reclaim`-ը ճշմարիտ է միայն այն դեպքում, երբ slab-ում ապաշնորհելի էջեր կան, ապաշնորհման փեղ գրանցված է կամ փուլային բուֆերը գերազանցել է պահպանման սահմանը, անմեկանի ցիկլերը անսահմանափակ արգելափակվում են առանց անմեկանի աշխատանքի։
- Օրթոգոնալ feature slice-ներ. `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`-ը յուրաքանչյուրը independently gated compilation ունի；non-Linux target-երը դեռ նորմալ compile են լինում՝ export անելով միայն `LinuxError`։

## Feature gate-եր

| Feature անուն           | Կապակցված միացում                 | Նոր հնարավորություններ                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Լռելյայն դատարկ feature | Ոչ                                | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                      |
| `net`                   | Ոչ                                | sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                   | `net`                             | `TcpDriver` implementation, buffer ring managed receive (ներառյալ `ENOBUFS` refill) և `SEND_ZC` zero-copy write fallback  |
| `ktls`                  | Ոչ (պահանջվում է միացնել `tcp`-ը) | `SOL_TLS` / `TCP_ULP` key installation և `AsKtlsFd`                                                                       |
| `udp`                   | `net`                             | `UdpDriver` implementation, 64-packet batch send/receive, GSO/GRO segmentation aggregation և non-blocking burst fast path |
| `uds`                   | `net`                             | `UdsDriver` implementation, `AF_UNIX` path և abstract socket async connect/send/receive                                   |
| `fs`                    | Ոչ                                | `LinuxFile`, `FsDriver` positioned read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation և directory management      |

Երբ միաժամանակ միացված են `fs`-ը և `tcp`-ը, `LinuxDriver`-ը լրացուցիչ իրականացնում է `SendFileDriver`, pipe pool-ի միջոցով `splice`-ով կատարելով ֆայլից socket zero-copy փոխանցում։

## Ֆայլերի դասավորություն

- `src/lib.rs`. module organization, feature gates և crate root-ի public exports։
- `src/error.rs`. `LinuxError` և conversion դեպի `io::Error`։
- `src/topo.rs`. `LinuxTopo` topology parsing (հետևելով cgroup/cpuset quota-ներին) և `LinuxClock`։
- `src/uring/abi.rs`. `io_uring` kernel struct-եր, հաստատուններ, `op_code` և system call wrapper-ներ։
- `src/uring/ring.rs`. ring-ի memory mapping, submission և completion cursor-ների advancement։
- `src/uring/mod.rs`. `LinuxPlatform` և `LinuxDriver` event loop-ի implementation։
- `src/wake.rs`. atomic awake flag, `eventfd` և message ring wakeup-ի իրականացումը՝ `LinuxWake`։
- `src/cancel.rs`. `UringOp`, `OpFuture` cancellation/reclamation state machine և timeout primitives։
- `src/net.rs`. sparse fixed file slot-եր, `LinuxSock`, `UnboundSock`, `LinuxBufPool` և `NetDriver`։
- `src/bufring.rs`. kernel-registered buffer ring `PbufRing` և slot reclamation։
- `src/tcp.rs`. `TcpDriver`, vectored send/receive և `MSG_FASTOPEN` connection establishment։
- `src/tcp_zc.rs`. managed receive, buffer ring `ENOBUFS` self-healing և `SEND_ZC` zero-copy send։
- `src/ktls.rs`. `SOL_TLS` key struct և `install_ktls_key`։
- `src/udp.rs`. `UdpDriver`, GSO/GRO control message-ների encoding/decoding և unsupported kernel-ի դեպքում ավտոմատ fallback։
- `src/uds.rs`. `UdsDriver` և orphan connection receive descriptor-ների reclamation։
- `src/fs.rs`. `LinuxFile` և `FsDriver` ամբողջական ասինխրոն ֆայլային, directory և synchronization primitive-ներ։
- `src/splice.rs`. pipe pool-ի կառավարում և `SendFileDriver`։
- `examples/wake_cancel.rs`. cross-thread wakeup, ասինխրոն no-op և timeout buffer return-ի demo։

## Օգտագործում և ինտերֆեյս

Հետևյալ ամբողջական runnable օրինակը համապատասխանում է `examples/wake_cancel.rs`-ին.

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

### Հիմնական driver և cross-core wakeup

- `LinuxPlatform`-ը իրականացնում է `Platform`, `new_driver`-ի միջոցով ստեղծելով ընթացիկ thread-ին bindած `Rc<LinuxDriver>` և cross-thread փոխանցելի `LinuxWake`։
- `LinuxDriver`-ը իրականացնում է `IoDriver`-ը (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), և ապահովում է `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, ինչպես նաև վիճակի դիտարկման մեթոդներ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)։
- `LinuxWake`-ը իրականացնում է `RemoteWake`, `wake`-ը նախատեսված է սովորական thread-երի համար, իսկ `wake_from_core`-ը, երբ calling thread-ը պահում է driver-ը, առաջնահերթ ուղղակիորեն message ring-ով է ուղարկում։
- `op_code`-ը բացահայտում է internal probe-երի կողմից օգտագործվող `io_uring` opcode հաստատունները։

### Topology probing և clock

- `LinuxTopo`-ն իրականացնում է `Topology`, ընթերցում է system CPU-երը, NUMA node-երը, SMT group-երը և cpuset/cgroup սահմանափակումները և տրամադրում է core affinity binding։
- `LinuxClock`-ը իրականացնում է `Clock`, `mono_now_ns`-ը վերադարձնում է monotonic nanosecond timestamp։
- `platform::IS_NATIVE`-ը ցույց է տալիս, թե արդյոք ընթացիկ build-ը target է Linux platform-ին։

### Ընդհանուր socket-եր և fixed file table

Պահանջվում է միացնել `net` feature-ը։

- `UnboundSock`-ը wrap է անում կոնկրետ `io_uring` ring-ին չկապված low-level socket descriptor-ները (իրականացնում է `AsRawFd` և `AsFd`, `domain` / `sock_type`-ով դիտելու protocol family-ն ու type-ը), և `sock_adopt`-ով կարող է migration արվել target core։
- `LinuxSock`-ը կրում է optional fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ownership-ի drop-ի ժամանակ ավտոմատ deregister է անում slot-ը և փակում descriptor-ը։
- `LinuxBufPool` և `LinuxManagedBuf`-ը տրամադրում են page-arena-ով կառավարվող receive buffer-ներ；աջակցում են kernel buffer ring registration (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)։
- `LinuxDriver`-ը իրականացնում է `NetDriver`-ը (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, չեղարկված `sock_drop`), և ապահովում է կոշտ ֆայլերի աղյուսակի դիտարկման և պոլինգի հարմարավորություններ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`)։

### TCP transport և kernel encryption

- `tcp` feature-ը միացնելուց հետո `LinuxDriver`-ը իրականացնում է `TcpDriver`, ներառյալ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (աջակցում է TFO connection establishment), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` և `tcp_shutdown`։
- Երբ միաժամանակ միացված են `tcp`-ը և `ktls`-ը, export են արվում `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` հաստատունները և `TlsCryptoInfo` series struct-երը, `LinuxSock`-ը տրամադրում է օգտագործելի `AsKtlsFd` implementation՝ kernel-ին TX/RX key-եր ներարկելու համար։

### UDP batching և segmentation aggregation

Պահանջվում է միացնել `udp` feature-ը։

- `LinuxDriver`-ը իրականացնում է `UdpDriver`, ներառյալ synchronous configuration-ը (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ասինխրոն single-packet և batch send/receive-ը (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) և non-blocking fast path-ը (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)։
- Մեկ batch-ի վերին սահմանը 64 datagram է, GSO single-packet payload-ի վերին սահմանը՝ ըստ protocol family-ի, համընկնում է IPv4-ի 65507 byte / native IPv6-ի 65487 byte-ի (`gso_max_seg` probe-ի failure կամ degradation-ից հետո վերադարձնում է 1)；երբ kernel-ը չի աջակցում `UDP_SEGMENT`-ին կամ over-limit error է վերադարձնում, ավտոմատ segmentation է անում կամ անցնում `sendmmsg` path-ով ուղարկելու։

### Unix domain socket-եր

Պահանջվում է միացնել `uds` feature-ը։

- `LinuxDriver`-ը իրականացնում է `UdsDriver`, տրամադրում է `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` և `uds_shutdown`, աջակցում է pathname և abstract namespace socket-ներին։

### Ֆայլային գործողություններ և zero-copy send

- `fs` բնութագրի ակտիվացման դեպքում արտահանում է `LinuxFile` (`raw_fd` և `AsRawFd`), `LinuxDriver`-ը իրականացնում է `FsDriver`-ը, ապահովում է `direct_supported` բացահայտում, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` և `SyncMode::Barrier` անցնում են `IORING_FSYNC_DATASYNC`-ով), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, չեղարկված `file_drop`, ինչպես նաև `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`։
- Երբ միաժամանակ միացված են `fs`-ը և `tcp`-ը, `LinuxDriver`-ը իրականացնում է `SendFileDriver::send_file_raw`, core-ի ներսում cache է անում paired pipe-երը և `splice`-ի միջոցով ասինխրոն տեղափոխում ֆայլային interval-ները streaming socket։

### Ոչ Linux cross build

Ոչ Linux target-երի դեպքում չեն export արվում driver-ը, network-ը և file type-երը, պահպանվում են միայն `LinuxError`-ը և `From<LinuxError> for io::Error`-ը, ինչը երաշխավորում է, որ վերին workspace-ը կարող է ավարտել cross-platform compile-ն ու checks-ը macOS, Windows և այլ միջավայրերում։
