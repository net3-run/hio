[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime-ийн Linux backend нь `io_uring`-ийн шууд kernel интерфейс дээр үндэслэн хийгдсэн бөгөөд нэг цөмийн гүйлгэх loop-д топологийн илрүүлэлт, нэгдсэн сэслилэлт, тогтмол файл слот, TCP, kernel TLS, UDP-ийн багын боловсруулалт болон сегментийн нэгжлэлт, Unix доменний socket болон файл асинхрон примитивуудыг хангадаг.

Дууссан kernel request-үүд return болтол buffer болон descriptor-ийн төлөвийг хадгалдаг, энгийн систем thread нь аль ч ring-д харьяалагдахгүй. `hio_linux` нь ring instance, in-flight slot болон buffer pool-ийг нэг work core-д тогцуулдаг, thread хооронд зөвхөн `LinuxWake` сэслилэлтийн handle-ийг хуваасан; сэслилэлт нь эхний ээлжээр shared atomic wake flag-ээр явагдах бөгөөд ижил process-ийн work core нь message ring-ээр шууд completion event-ийг хүргэнэ.

## Үндсэн онцлогууд

- Wrapper-гүй kernel интерфейс: SQE, CQE болон shared ring head-ийг kernel ABI-д байт бүрээрээ тодорхойлж, compile-time size болон offset assertion-аар шалгадаг, гуравдугаар талын wrapper library-г ашиглахгүй.
- Нэг алхам алхамаар feature negotiation: ring init-ийн үед kernel version-ийн дэмжлэгийн түвшинд тулгуурлан `EINVAL` flag-аар буцна, opcode probe болон ring descriptor registration-ийг бүрэн ашиглахыг оролдсон бөгөөд барагдахгүй үед нийтлэг замд буцна.
- Nэгдсэн cross-core wake: `LinuxWake` нь wake flag, `eventfd` болон target ring descriptor-ийг агуулна; target core хэвтээгүй үед syscall үүсгэхгүй, cross work-core-д эхний ээлжээр `IORING_OP_MSG_RING` zero-handle delivery-г ашиглах бөгөөд энгийн thread нь `eventfd`-д буцна.
- Асинхрон cancel болон orphan reclaim: `OpFuture` in-flight төлөвт хаягдах үед buffer ownership-ийг slot context-д шилжүүлж async cancel-ыг queue-д оруулна, kernel delay-тэй return болсноос хойш buffer, buffer ring-ийн borrow block эсвэл шинэ receive descriptor-ийг чөлөөлнө.
- Нэг удаагийн илгээлтийн хүлээлт: Ямар polling ба түр хугацааны илгээлт нэг `submit_and_wait(1, ...)`-ээр нийлүүлэгдэн kernel-д орж, хүлээх тойрог илгээлтийн нэмэлт syscall хийхгүй.
- Бичил бүфферийг дахин ашиглах: Богион зам дарааллыг нээх болон жижиг scatter-gather нь driver доторх `ScratchPool`-ийг хамтын ашигладаг; зам бүффер болон `iovec` хүснэгт тойрог бүрт дахин ашиглагдаж, сул байх үед хадгалалтын дээд хэмжээгээр хяналттайгаар чөлөөлөгддөг.
- Нэг удаагийн slot хайлт: Бүрэн дуусах үйл явдал нэг `get_checked_mut`-ээр нэгэн зэрэг үеийг баталгаажуулж slot-ийг авдаг; чөлөөлсөн эсвэл хугацаа нь дууссан бүрэн дуусах үйл явдлыг шууд хаяж, хүснэгтийг давтлан хайхгүй.
- Нийлбэрлэгдсэн задгайлт: `LinuxFile` ба `LinuxSock` нь нэг `Rc<OwnedFd>`-ийг хамтын ашигладаг, явдалтай үйлдлүүд тус бүр нь clone барьдаг; `Drop` нь анхны `file_drop` / `sock_drop`-ээр дуудагч урсгал дотор аюулгүйгаар чөлөөлөгдөн, даалгавар дараалалд оруулахгүй.
- Нөхцөлт сул байдал дахь чөлөөлөлт: `has_dirty_reclaim` нь зөвхөн slab-д чөлөөлж болох хуудас гарсан, чөлөөлөлтийн hook бүртгэгдсэн эсвэл түр хугацааны бүффер хадгалалтын дээд хэмжээг дагаж хэтэрсэн үед л true болгоно; тул сул байдлын хугарч нь хязгааргүйгээр block хийж хугаралгүй явах боломжтой.
- Ортогональ feature slice: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` тус бүдээрээ тусдаа compile gate-д хяналттай; Linux биш target-үүд хэвийн compile болгох бөгөөд зөвхөн `LinuxError`-ийг экспортлоно.

## Feature gate-үүд

| Feature нэр            | Нийтлэн нээх                                         | Шинэ чадвар                                                                                                                 |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default хоосон feature | Өгөгдөхгүй                                           | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                        |
| `net`                  | Өгөгдөхгүй                                           | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                 |
| `tcp`                  | `net`                                                | `TcpDriver` implementation, buffer ring managed receive (`ENOBUFS` refill агуусан) болон `SEND_ZC` zero-copy write fallback |
| `ktls`                 | Өгөгдөхгүй (`tcp`-ийг нэгэн зэрэг нээх шаардлагатай) | `SOL_TLS` / `TCP_ULP` key installation болон `AsKtlsFd`                                                                     |
| `udp`                  | `net`                                                | `UdpDriver` implementation, 64 packet batch I/O, GSO/GRO segment aggregation болон non-blocking burst fast path             |
| `uds`                  | `net`                                                | `UdsDriver` implementation, `AF_UNIX` path болон abstract socket async connect I/O                                          |
| `fs`                   | Өгөгдөхгүй                                           | `LinuxFile`, `FsDriver` fixed-point I/O, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation болон directory management         |

Нэгэн зэрэг `fs` болон `tcp` нээсэн үед, `LinuxDriver` нэмэлтээр `SendFileDriver`-ийг гүйцэтгэнэ, pipe pool-ээр `splice`-ийг ашиглан файл → socket zero-copy шилжүүлгээ бүтээнэ.

## Файлын бүтэц

- `src/lib.rs`: module organization, feature gate болон crate root public export.
- `src/error.rs`: `LinuxError` болон `io::Error` руу хөрвүүлэх.
- `src/topo.rs`: `LinuxTopo` topology parsing (cgroup/cpuset quota-д нийцсэн) болон `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel struct, constant, `op_code` болон syscall wrapper.
- `src/uring/ring.rs`: ring memory mapping, submit болон completion cursor advance.
- `src/uring/mod.rs`: `LinuxPlatform` болон `LinuxDriver` event loop implementation.
- `src/wake.rs`: atomic wake flag, `eventfd` болон message ring wake implementation `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel reclaim state machine болон timeout primitive.
- `src/net.rs`: sparse fixed file slot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` болон `NetDriver`.
- `src/bufring.rs`: kernel registered buffer ring `PbufRing` болон slot reclaim.
- `src/tcp.rs`: `TcpDriver`, vector I/O болон `MSG_FASTOPEN` connect.
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-healing болон `SEND_ZC` zero-copy send.
- `src/ktls.rs`: `SOL_TLS` key struct болон `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encoding/decoding болон дэмжлэгтэйгүй kernel-д автоматаар fallback.
- `src/uds.rs`: `UdsDriver` болон orphan connection receive descriptor reclaim.
- `src/fs.rs`: `LinuxFile` болон `FsDriver` бүрэн асинхрон файл, directory болон sync примитив.
- `src/splice.rs`: pipe pool management болон `SendFileDriver`.
- `examples/wake_cancel.rs`: cross-thread wake, async nop болон timeout buffer return demo.

## Хэрэглээ болон interface

Дараах бүрэн ажиллах жишээ нь `examples/wake_cancel.rs`-тэй мөн бүрт:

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

### Үндсэн driver болон cross-core wake

- `LinuxPlatform` нь `Platform`-ыг гүйцэтгэнэ, `new_driver`-ээр одоогийн thread-д холбогдсон `Rc<LinuxDriver>` болон thread хооронд дамжуулах боломжтой `LinuxWake`-ийг бүрдүүлнэ.
- `LinuxDriver` нь `IoDriver`-ийг (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) гүйцэтгэж, `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` болон төлөв ажиглах арга (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) бий болгоно.
- `LinuxWake` нь `RemoteWake`-ийг гүйцэтгэнэ, `wake` нь энгийн thread-д, `wake_from_core` нь дуудагч thread driver агуулсан үед эхний ээлжээр message ring-ээр шууд хүргэнэ.
- `op_code` нь дотоод probe ашиглах `io_uring` opcode constant-уудыг ил гаргадаг.

### Толологийн илрүүлэлт болон цаг

- `LinuxTopo` нь `Topology`-ийг гүйцэтгэнэ, системийн CPU, NUMA node, SMT group болон cpuset/cgroup хязгаарыг уншина, core affinity binding-ийг бий болгоно.
- `LinuxClock` нь `Clock`-ийг гүйцэтгэнэ, `mono_now_ns` нь монотонон наносекунд хугацааны шинж тэмдгийг буцаана.
- `platform::IS_NATIVE` нь үүнийг Linux платформд зориулсан гэдгийг илэрхийлнэ.

### Нийтлэг socket болон тогтмол файл хуудас

`net` feature-ийг нээх шаардлагатай.

- `UnboundSock` нь тодорхой `io_uring` ring-д холбогдсонгүй өндөр түвшний socket descriptor-ийг хүчингүйлэнэ (`AsRawFd` болон `AsFd`-ийг гүйцэтгэнэ, `domain` / `sock_type` ашиглан protocol family болон type-ийг харах боломжтой), `sock_adopt`-ээр target core-д шилжүүлэх боломжтой.
- `LinuxSock` нь сонголттой тогтмол файл слот индекс агуулдаг (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ownership drop үед автоматаар слот-ийг хасах болон descriptor-ийг хаана.
- `LinuxBufPool` болон `LinuxManagedBuf` нь page arena-ээр удирдагдах receive buffer-ийг бий болгоно; kernel buffer ring registration-ийг дэмждэг (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` нь `NetDriver`-ийг (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, анхны `sock_drop`) гүйцэтгэж, тогтмол файл хүснэгтийн ажиглалт болон polling интерфейс (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) бий болгоно.

### TCP дамжуулалт болон kernel encryption

- `tcp` feature нээсний дараа `LinuxDriver` нь `TcpDriver`-ийг гүйцэтгэнэ, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect-ийг дэмждэг), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` болон `tcp_shutdown`-ийг агуулна.
- `tcp` болон `ktls`-ийг нэгэн зэрэг нээсэн үед `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constant-ууд болон `TlsCryptoInfo` struct үе-ийг экспортлож, `LinuxSock` нь ашиглах боломжтой `AsKtlsFd`-ийг гүйцэтгэн kernel-д收发 key injection хийх боломжийг олгоно.

### UDP багын боловсруулалт болон сегментийн нэгжлэлт

`udp` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdpDriver`-ийг гүйцэтгэнэ, sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet болон batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) болон non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) агуулна.
- Нэг batch-ийн дээд хязгаар нь 64 датаграм, GSO single-packet payload хязгаар нь protocol family-д тулгуурлан IPv4 65507 byte / native IPv6 65487 byte руу нэгжлөгдөнө (`gso_max_seg` probe хэцүү эсвэл downgrade хийсний дараа 1 буцана); kernel нь `UDP_SEGMENT`-ийг дэмжэхгүй эсвэл хязгаарыг бэхлээгүй үед автоматаар хувааж эсвэл `sendmmsg` замд шилжинэ.

### Unix доменний socket

`uds` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdsDriver`-ийг гүйцэтгэнэ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` болон `uds_shutdown`-ийг бий болгоно, path болон abstract namespace socket-ийг дэмждэг.

### Файл үйлдэл болон zero-copy илгээ

- `fs` шинж чанарыг идэвхжүүлбэл `LinuxFile`-ийг (`raw_fd` ба `AsRawFd`) экспортлож, `LinuxDriver` нь `FsDriver`-ийг гүйцэтгэн `direct_supported` судалгаа, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ба `SyncMode::Barrier` нь `IORING_FSYNC_DATASYNC`-ээр явдаг), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, анхны `file_drop`, мөн `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` бий болгоно.
- `fs` болон `tcp`-ийг нэгэн зэрэг нээсэн үед, `LinuxDriver` нь `SendFileDriver::send_file_raw`-ийг гүйцэтгэнэ, core дотор хос pipe-ийг cache-д ашиглан `splice`-ээр асинхрон файл бүсийг streaming socket-д шилжүүлнэ.

### Linux биш cross-build

Linux биш target-үүдэд driver, network болон файл type-үүдийг экспортлохгүй, зөвхөн `LinuxError` болон `From<LinuxError> for io::Error`-ийг хадгалж, дээд түвшний workspace нь macOS, Windows гэх мэт орчинд cross-platform compile болон check-ийг гүйцэтгэх боломжийг хангана.
