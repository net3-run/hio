[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

ຫຼັງ Linux ຂອງ hio runtime ສ້າງແນ່ນອນຈາກ interface kernel ບົກວ່ອງ `io_uring`, ປະກອບການສອບທົດ topology, ການຕື່ນແບບປະສົມ, ສະໜາມໄຟລ໌ຄົງທີ່, TCP, TLS ໃນ kernel, UDP batch ແລະ ການລວມ segmentation, Unix domain socket ແລະ ພື້ນຖານ file asynchronous ໃຫ້ກັບ execution loop ເທດ core ຫົດ

ບົດເຫມາວ kernel ແບບ completion ຈະຮັບ buffer ແລະ ສະຖານະ descriptor ໄວ້ຕະຫຼອດຈົນກ່ອນຄືນຜົນ, ສ່ວນ thread ທົ່ວໄປຂອງ system ບໍ່ກ່ຽວຂ້ອງກັບ ring ເດັ່ນໃດ. `hio_linux` ຕິດ ring instance, in-flight slot ແລະ buffer pool ໃສ່ core ຫຼ້າງດຽວ, ການແບ່ງປັນຂ້າມ thread ມີພຽງ wake handle `LinuxWake` ເທົ່ານັ້ນ; ການຕື່ນຈະໃຊ້ shared atomic flag ກ່ອນ, worker core ໃນ process ດຽວກັນສາມາດ post completion event ຜ່ານ message ring ໂດຍກົງ

## ຄຸນສົມບັດຫຼັກ

- ບໍ່ໃຊ້ wrapper ຂອງ kernel interface: submission queue entry, completion queue entry ແລະ shared ring head ສະທ້ອນຕາມ kernel ABI ທຸກ byte, ກວດສອບຜ່ານ compile-time size ແລະ offset assertions, ບໍ່ຜ່ານ library ຈາກພາກສາມ
- ການປຽບປະສັງຄຸນສົມບັດແບບເລືອດເຊິ່ງ: ການ init ring ຈະ fallback flag `EINVAL` ຕາມ version ຂອງ kernel, opcode probe ແລະ ring descriptor registration ທຸກຂໍ້ຈະ enable ເມື່ອສາມາດໄດ້ ແລະ ກັບກ່ອນໄປ generic path ເມື່ອບໍ່ມີ
- ການຕື່ນຂ້າມ core ແບບປະສົມ: `LinuxWake` ຮັບ clear flag, `eventfd` ແລະ target ring descriptor; ເມື່ອ target core ບໍ່ແມ່ນ idle ຈະບໍ່ trigger system call, ຂ້າມ worker core ຈະໃຊ້ `IORING_OP_MSG_RING` zero-handle delivery ກ່ອນ, thread ທົ່ວໄປຈະ fallback `eventfd`
- ການຍົກເລີກ async ແລະ ການກວກແກ້ orphan: `OpFuture` ເມື່ອຖືກ drop ໃນ in-flight state ຈະ hand over buffer ownership ໄປຫາ slot context ແລະ queue async cancel, ເມື່ອ kernel delay-return ຈຶ່ງ release buffer, buffer ring borrowed block ຫຼື new receive descriptor
- ສົມທົບ-ລໍຖ້າຮອບດຽວ: ການຕັ້ງສະຖານະເຕືອນ ແລະ ການສົ່ງເຂົ້າສະໜາມຊົ່ວ່າງ ເຂົ້າສູ່ kernel ຮ່ວມກັນຜ່ານ `submit_and_wait(1, ...)` ດຽວກັນ, ຮອບລໍຖ້າບໍ່ຕ້ອງຈ່າຍ syscall ເພີ່ມອີກຄັ້ງສຳລັບການສົ່ງເຂົ້າ.
- ໃຊ້ຄືນ buffer ຊົ່ວ່າງ: ການເປີດ path ສັ້ນ ແລະ scatter-gather ບໍລິມາດນ້ອຍ ໃຊ້ຮ່ວມ `ScratchPool` ໃນ driver, path buffer ແລະ ຕາຕະລາງ `iovec` ຖືກໃຊ້ຄືນຕາມທຸກຮອບ, ເວລາໄດ້ວ ຈະຖືກລະລາຍຢ່າງເປັນຂັ້ນຕອນຕາມຂີດຈຳກັດເກັບຮັກສາ.
- ຄົ້ນຫາ slot ຄັ້ງດຽວ: ເຫດການສຳເລັດໃຊ້ `get_checked_mut` ຄັ້ງດຽວ ກວດສອບ generation ແລະ ເອີ້ນ slot ຕົ້ນຕໍ່, ເຫດການທີ່ຖືກລະລາຍ ຫຼື ຜ່າສະໄໝ ຈະຖືກຖ່າຍບໍ່ມີການຄົ້ນຫາຕາຕະລາງຊ້ຳ.
- ທຳລາຍໂດຍປະສານ: `LinuxFile` ແລະ `LinuxSock` ໃຊ້ຮ່ວມ `Rc<OwnedFd>` ໜ່ວຍດຽວ, ຂໍ້ມູນ in-flight ແຕ່ລະອັນຖື clone; `Drop` ແລ່ນຜ່ານ `file_drop` / `sock_drop` ທຳມະດາ ແລ້ວລະລາຍຢ່າງປອດໄພໃນ thread ທີ່ເອີ້ນ ໂດຍບໍ່ຕ້ອງແຈ້ງເພີ່ມໜ້າທີ່.
- ລະລາຍ idle ທີ່ມີເງື່ອນໄຂ: `has_dirty_reclaim` ຈະຖືກຕັ້ງເປັນ true ອີກທາງແດນໃດໜຶ່ງ: slab ມີໜ້າທີ່ທີ່ສາມາດລະລາຍໄດ້, ມີ reclaim hook ທີ່ຖືກຈັດທະນາ, ຫຼື buffer ຊົ່ວ່າງເກີນຂີດຈຳກັດເກັບຮັກສາ, ດັ່ງນັ້ນ loop ໄດ້ວ ສາມາດ block ຖາວອນໂດຍບໍ່ຕ້ອງ spin.
- ຊິ້ນໜາສາເຂດຄຸນສົມບັດ orthogonally: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ທຸກຂໍ້ gate ການ compile ໂດຍຕົນເອງ; non-Linux targets ຍັງ compile ໄດ້ປົກກະຕິ, ອອກສ່ວນພຽງ `LinuxError` ເທົ່ານັ້ນ

## Feature gate

| ຊື່ feature | Enable ດ້ວຍ                    | ຄວາມສາມາດໃໝ່                                                                                                     |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Feature ຖານ | ບໍ່ມີ                          | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                             |
| `net`       | ບໍ່ມີ                          | Sparse fixed file slot table, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                      |
| `tcp`       | `net`                          | implement `TcpDriver`, managed buffer ring receive (ລວມ `ENOBUFS` refill) ແລະ `SEND_ZC` zero-copy write fallback |
| `ktls`      | ບໍ່ມີ (ຕ້ອງ enable `tcp` ພ້ອມ) | key installation ຂອງ `SOL_TLS` / `TCP_ULP` ແລະ `AsKtlsFd`                                                        |
| `udp`       | `net`                          | implement `UdpDriver`, 64-packet batch send/recv, GSO/GRO segmentation ແລະ non-blocking burst fast path          |
| `uds`       | `net`                          | implement `UdsDriver`, `AF_UNIX` path ແລະ abstract socket async connect/send/recv                                |
| `fs`        | ບໍ່ມີ                          | `LinuxFile`, `FsDriver` pwrite/pread, `O_DIRECT`, `fsync`/`fdatasync`, preallocation ແລະ directory management    |

ເມື່ອ enable `fs` ແລະ `tcp` ພ້ອມກັນ, `LinuxDriver` ຈະ implement `SendFileDriver` ເພີ່ມ, ໃຊ້ pipe pool ຜ່ານ `splice` ເຮັດ file-to-socket zero-copy transfer

## ແຜນທີ່ file

- `src/lib.rs`: module organization, feature gate ແລະ public exports ຂອງ crate root
- `src/error.rs`: `LinuxError` ແລະ conversion ໄປ `io::Error`
- `src/topo.rs`: `LinuxTopo` topology resolution (ຮັບ cgroup/cpuset quotas) ແລະ `LinuxClock`
- `src/uring/abi.rs`: `io_uring` kernel structs, constants, `op_code` ແລະ syscall wrappers
- `src/uring/ring.rs`: ring memory mapping, submit ແລະ completion cursor advancement
- `src/uring/mod.rs`: `LinuxPlatform` ແລະ `LinuxDriver` event loop implementation
- `src/wake.rs`: atomic clear flag, `eventfd` ແລະ message ring wake implementation `LinuxWake`
- `src/cancel.rs`: `UringOp`, `OpFuture` cancel/reclaim state machine ແລະ timeout primitives
- `src/net.rs`: sparse fixed file slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ແລະ `NetDriver`
- `src/bufring.rs`: kernel-registered buffer ring `PbufRing` ແລະ slot reclamation
- `src/tcp.rs`: `TcpDriver`, vectored send/recv ແລະ `MSG_FASTOPEN` connect
- `src/tcp_zc.rs`: managed receive, buffer ring `ENOBUFS` self-heal ແລະ `SEND_ZC` zero-copy send
- `src/ktls.rs`: `SOL_TLS` key structs ແລະ `install_ktls_key`
- `src/udp.rs`: `UdpDriver`, GSO/GRO control message encode/decode ແລະ automatic fallback ເມື່ອ kernel ບໍ່ support
- `src/uds.rs`: `UdsDriver` ແລະ orphan connection receive descriptor reclamation
- `src/fs.rs`: `LinuxFile` ແລະ `FsDriver` ທຸກ async file, directory ແລະ sync primitives
- `src/splice.rs`: pipe pool management ແລະ `SendFileDriver`
- `examples/wake_cancel.rs`: cross-thread wake, async nop ແລະ timeout buffer return demonstration

## ການໃຊ້ ແລະ interface

ຕົວຢ່າງແບບ full-runnable ຕາມນີ້ກ່ຽວກັບ `examples/wake_cancel.rs`:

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

### ການຕໍ່ driver ຫຼັກ ແລະ cross-core wake

- `LinuxPlatform` implement `Platform`, ໃຊ້ `new_driver` ສ້າງ `Rc<LinuxDriver>` ທີ່ bind ກັບ thread ທີ່ກຳລັງໃຊ້ ແລະ `LinuxWake` ທີ່ສາມາດ pass ຂ້າມ thread
- `LinuxDriver` ປະຕິບັດຕາມ `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ແລະ ໃຫ້ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ພ້ອມທັງ methodology ການສັງເກດສະຖານະ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implement `RemoteWake`, `wake` ໃຊ້ໄດ້ກັບ thread ທົ່ວໄປ, `wake_from_core` ເມື່ອ thread ທີ່ call ຮັບ driver ຈະໃຊ້ message ring direct post ກ່ອນ
- `op_code` ອອກສ່ວນ `io_uring` opcode constants ທີ່ internal probe ໃຊ້

### Topology probing ແລະ clock

- `LinuxTopo` implement `Topology`, ຕົກລົງ system CPU, NUMA nodes, SMT groups ແລະ cpuset/cgroup limits ແລະ ປະກອບ core affinity binding
- `LinuxClock` implement `Clock`, `mono_now_ns` ຄືນ monotonic nanosecond timestamp
- `platform::IS_NATIVE` ສະແດງວ່າ build ນີ້ target ເປັນ Linux platform ຫຼືບໍ່

### General socket ແລະ fixed file table

ຕ້ອງ enable `net` feature

- `UnboundSock` ຜູກຕັ້ງ underlying socket descriptor ທີ່ຍັງບໍ່ bind ກັບ ຮຽງ `io_uring` ເດັ່ນໃດ (implement `AsRawFd` ແລະ `AsFd`, ກວດ `domain` / `sock_type` ເພື່ອເບິ່ງ protocol family ແລະ type), ສາມາດ migrate ໄປ target core ຜ່ານ `sock_adopt`
- `LinuxSock` ມີ optional fixed file slot index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ເມື່ອ ownership drop ຈະ unregister slot ແລະ close fd ອັດຕະໂນມັດ
- `LinuxBufPool` ແລະ `LinuxManagedBuf` ປະກອບ receive buffers ທີ່ manage ຜ່ານ page arena; support kernel buffer ring registration (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)
- `LinuxDriver` ປະຕິບັດຕາມ `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ມີ `sock_drop` ທຳມະດາ), ແລະ ໃຫ້ interface ການສັງເກດ fd table ຄົງ ພ້ອມທັງ poll (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP transfer ແລະ kernel crypto

- ເມື່ອ enable `tcp` feature, `LinuxDriver` ຈະ implement `TcpDriver`, ລວມ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (support TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`
- ເມື່ອ enable `tcp` ແລະ `ktls` ພ້ອມກັນ, ອອກສ່ວນ `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants ແລະ `TlsCryptoInfo` struct series, `LinuxSock` ສາມາດໃຊ້ `AsKtlsFd` ເພື່ອ inject send/recv keys ໄປໃນ kernel

### UDP batching ແລະ segment aggregation

ຕ້ອງ enable `udp` feature

- `LinuxDriver` implement `UdpDriver`, ລວມ sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ແລະ batch send/recv (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະ non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- Single-batch cap ເປັນ 64 datagrams, GSO single-packet payload cap ປະກອບຕາມ protocol family: IPv4 65507 bytes / native IPv6 65487 bytes (`gso_max_seg` probe ທີ່ລົ້ມເຫຼວ ຫຼື fallback ຈະຄືນ 1); ເມື່ອ kernel ບໍ່ support `UDP_SEGMENT` ຫຼື overflow error ຈະ auto-split ຫຼື switch ໄປ `sendmmsg` path

### Unix domain socket

ຕ້ອງ enable `uds` feature

- `LinuxDriver` implement `UdsDriver`, ປະກອບ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`, support path ແລະ abstract namespace sockets

### File operations ແລະ zero-copy send

- ເມື່ອເປີດ feature `fs` ແລ້ວ ຈະ export `LinuxFile` (`raw_fd` ແລະ `AsRawFd`), `LinuxDriver` ປະຕິບັດຕາມ `FsDriver`, ໃຫ້ ກວດວ່າ `direct_supported` ມີບໍ່, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ແລະ `SyncMode::Barrier` ລ້າງຜ່ານ `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ມີ `file_drop` ທຳມະດາ, ພ້ອມທັງ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- ເມື່ອ enable `fs` ແລະ `tcp` ພ້ອມກັນ, `LinuxDriver` implement `SendFileDriver::send_file_raw`, cache in-core pipe pairs ແລະ ໃຊ້ `splice` ສືບ file ranges ໄປຫາ stream sockets ແບບ async

### Non-Linux cross-build

ເມື່ອ non-Linux targets ບໍ່ອອກສ່ວນ driver, network ແລະ file types, ສຳຮັບພຽງ `LinuxError` ແລະ `From<LinuxError> for io::Error`, ໃຫ້ upper-level workspace ສາມາດ compile ແລະ check cross-platform ໄດ້ໃນ macOS, Windows ແລະ ເພື່ອນໆ
