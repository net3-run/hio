[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime ၏ Linux backend ဖြစ်ပြီး `io_uring` raw kernel interface မှတစ်ဆင့် တိုက်ရိုက် implement လုပ်ထားသည်။ single-core execution loop တွင် topology detection၊ hybrid wake-up၊ fixed file slots၊ TCP၊ kernel TLS၊ UDP batching နှင့် segment aggregation၊ Unix domain sockets နှင့် file async primitives များကို supply လုပ်ပေးသည်။

Completion-type kernel requests သည် return မပြုမီ buffer နှင့် descriptor state များကို ထိန်းဆဲဖြစ်ပြီး၊ ordinary system threads များသည် ring များနှင့် associate မရှိကြပါ။ `hio_linux` သည် ring instances၊ in-flight slots နှင့် buffer pools များကို single worker core တစ်ခုတွင် pin လုပ်ထားပြီး၊ cross-thread မျှဝေသော wake-up handle `LinuxWake` သာ share လုပ်သည်။ Wake-up သည် shared atomic awake flag ကို prioritize လုပ်ပြီး၊ same-process worker core များသည် message ring မှတစ်ဆင့် completion events ကို directly post လုပ်နိုင်သည်။

## Key Features

- Zero-wrapper kernel interfaces: submission queue entries၊ completion queue entries နှင့် shared ring heads များကို kernel ABI အရ byte-by-byte map လုပ်ထားပြီး၊ compile-time size နှင့် offset assertions မှ verify လုပ်သည်။ Third-party wrapper libraries မသုံးပါ။
- Progressive feature negotiation: ring initialization သည် kernel version support level အရ `EINVAL` flags ကို fallback လုပ်သည်။ Opcode probing နှင့် ring descriptor registration သည် best-effort ဖြင့် enable လုပ်ပြီး missing ဖြစ်ပါက generic path တွင် fallback လုပ်သည်။
- Hybrid cross-core wake-up: `LinuxWake` သည် awake flag၊ `eventfd` နှင့် target ring descriptor များကို hold လုပ်သည်။ Target core မ sleep ထားပါက system call မ trigger ဖြစ်စေဘဲ၊ cross worker core များအတွက် `IORING_OP_MSG_RING` zero-handle delivery ကို prioritize လုပ်ပြီး၊ ordinary threads သည် `eventfd` တွင် fallback လုပ်သည်။
- Async cancellation နှင့် orphan reclamation: `OpFuture` သည် in-flight state မ drop ဖြစ်ပါက buffer ownership ကို slot context သို့ transfer လုပ်ပြီး async cancellation ကို queue ထည့်သည်။ Kernel delayed return တို့နောက်တွင် buffer၊ buffer ring borrowed blocks သို့မဟုတ် new receive descriptors များကို release လုပ်သည်။
- တစ်ကြိမ်တည်း submit-wait: အသိပေး polling နှင့် stage submit တို့သည် `submit_and_wait(1, ...)` တစ်ခုတည်းဖြင့် kernel သို့ဝင်သွားပြီး၊ wait round တစ်ခုတွင် submit အတွက် syscall ထပ်ပေးစရာမလိုတော့ပါ။
- Scratch buffer ပြန်သုံးခြင်း: ရိုးရှင်းသော path open နှင့် သေးငယ်သော scatter-gather တို့သည် driver အတွင်း `ScratchPool` ကိုအတူသုံးပြီး၊ path buffer နှင့် `iovec` table တို့သည် round တိုင်းပြန်သုံးကာ၊ အားလပ်ချိန်တွင် retain limit အရ throttle လုပ်၍ reclaim လုပ်ပါသည်။
- Slot ရှာဖွေမှုတစ်ကြိမ်: completion event တစ်ခုအတွက် `get_checked_mut` တစ်ကြိမ်ဖြင့် generation စစ်ဆေးခြင်းနှင့် slot ရယူခြင်းတို့ကိုအတူလုပ်ပြီး၊ release သွားပြီးသော သို့မဟုတ် အသက်တမ်းပြီးသော completion တွေကိုတိုက်ရိုက်ပစ်ချကာ table ထပ်ရှာစရာမလိုပါ။
- Synchronous destruct: `LinuxFile` နှင့် `LinuxSock` တို့သည် single-core `Rc<OwnedFd>` ကိုဝေစပ်ပြီး၊ in-flight operation တစ်ခုချင်းစီတွင် clone ထားသည်။ `Drop` သည် default `file_drop` / `sock_drop` မှတစ်ဆင့် calling thread တွင် cancellation-safe ဖြစ်စွာ release လုပ်ပြီး၊ task တင်စရာမလိုပါ။
- Idle reclaim အခြေခံ: `has_dirty_reclaim` သည် slab တွင် reclaim လုပ်နိုင်သော page ရှိသောအခါ၊ reclaim hook ဖြည့်တင်ထားသောအခါ၊ သို့မဟုတ် stage buffer က retain limit ကျော်သွားသောအခါမှသာ true သတ်မှတ်ပြီး၊ idle loop သည် block လုပ်နိုင်သဖြင့် spin မလုပ်တော့ပါ။
- Orthogonal feature slices: `net`၊ `tcp`၊ `udp`၊ `uds`၊ `fs`၊ `ktls` သည် တစ်ခုချင်း별로 independent gate compilation ဖြစ်သည်။ Non-Linux targets များသည်လည်း normally compile လုပ်နိုင်ပြီး၊ `LinuxError` သာ export လုပ်သည်။

## Feature Gates

| Feature Name          | Implied Enable                      | New Capabilities                                                                                                                   |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default empty feature | None                                | `LinuxPlatform`၊ `LinuxDriver`၊ `LinuxWake`၊ `LinuxTopo`၊ `LinuxClock`၊ `LinuxError`                                               |
| `net`                 | None                                | Sparse fixed file slot table၊ `UnboundSock`၊ `LinuxSock`၊ `LinuxBufPool`၊ `LinuxManagedBuf`                                        |
| `tcp`                 | `net`                               | `TcpDriver` implementation၊ buffer ring managed receive (`ENOBUFS` replenishment ဖြစ်ရန်) နှင့် `SEND_ZC` zero-copy write fallback |
| `ktls`                | None (`tcp` enabled ဖြစ်ရန် လိုသည်) | `SOL_TLS` / `TCP_ULP` key installation နှင့် `AsKtlsFd`                                                                            |
| `udp`                 | `net`                               | `UdpDriver` implementation၊ 64-packet batch send/receive၊ GSO/GRO segment aggregation နှင့် non-blocking burst fast path           |
| `uds`                 | `net`                               | `UdsDriver` implementation၊ `AF_UNIX` path နှင့် abstract socket async connect/send/receive                                        |
| `fs`                  | None                                | `LinuxFile`၊ `FsDriver` positional read/write၊ `O_DIRECT`၊ `fsync`/`fdatasync`၊ preallocation နှင့် directory management           |

`fs` နှင့် `tcp` နှစ်ခုလုံး enabled ဖြစ်ပါက `LinuxDriver` သည် `SendFileDriver` ကို additionally implement လုပ်ပြီး၊ pipe pool မှတစ်ဆင့် `splice` ဖြင့် file-to-socket zero-copy transfer ကို complete လုပ်သည်။

## File Layout

- `src/lib.rs`: module organization၊ feature gating နှင့် crate root public exports။
- `src/error.rs`: `LinuxError` နှင့် `io::Error` သို့ conversion။
- `src/topo.rs`: `LinuxTopo` topology parsing (cgroup/cpuset quotas ဖြင့် comply လုပ်သည်) နှင့် `LinuxClock`။
- `src/uring/abi.rs`: `io_uring` kernel structs၊ constants၊ `op_code` နှင့် syscall wrappers။
- `src/uring/ring.rs`: ring memory mapping၊ submission နှင့် completion cursor advancement။
- `src/uring/mod.rs`: `LinuxPlatform` နှင့် `LinuxDriver` event loop implementation။
- `src/wake.rs`: atomic awake flag၊ `eventfd` နှင့် message ring wake-up implementation `LinuxWake`。
- `src/cancel.rs`: `UringOp`၊ `OpFuture` cancellation reclamation state machine နှင့် timeout primitives။
- `src/net.rs`: sparse fixed file slots၊ `LinuxSock`၊ `UnboundSock`၊ `LinuxBufPool` နှင့် `NetDriver`။
- `src/bufring.rs`: kernel-registered buffer ring `PbufRing` နှင့် slot reclamation။
- `src/tcp.rs`: `TcpDriver`၊ vector send/receive နှင့် `MSG_FASTOPEN` connection။
- `src/tcp_zc.rs`: managed receive၊ buffer ring `ENOBUFS` self-healing နှင့် `SEND_ZC` zero-copy send။
- `src/ktls.rs`: `SOL_TLS` key struct နှင့် `install_ktls_key`။
- `src/udp.rs`: `UdpDriver`၊ GSO/GRO control message encode/decode နှင့် unavailable kernel auto-fallback။
- `src/uds.rs`: `UdsDriver` နှင့် orphan connection receive descriptor reclamation။
- `src/fs.rs`: `LinuxFile` နှင့် `FsDriver` full async file၊ directory နှင့် sync primitives။
- `src/splice.rs`: pipe pool management နှင့် `SendFileDriver`။
- `examples/wake_cancel.rs`: cross-thread wake-up၊ async no-op နှင့် timeout buffer return demo။

## Usage and Interface

အောက်ပါ complete runnable example သည် `examples/wake_cancel.rs` နှင့် correspond ဖြစ်သည်-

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

### Basic Driver and Cross-Core Wake-Up

- `LinuxPlatform` သည် `Platform` ကို implement လုပ်ပြီး၊ `new_driver` မှတစ်ဆင့် current thread နှင့် bind လုပ်ထားသော `Rc<LinuxDriver>` နှင့် cross-thread passable `LinuxWake` ကို create လုပ်သည်။
- `LinuxDriver` သည် `IoDriver` ကို implement လုပ်ပြီး (`submit_wait`၊ `flush_submit`၊ `reclaim_idle`၊ `has_dirty_reclaim`၊ `local_wake`)၊ `nop`၊ `timeout_with_buf`၊ `submit_nop`၊ `submit_poll_in`၊ `take_slot_res` တို့နှင့် status observe methods (`setup_flag`၊ `feat_flag`၊ `supports_op`၊ `ring_registered`၊ `no_iowait`၊ `live_slot_cnt`၊ `live_page_cnt`၊ `msg_wake_cnt`၊ `event_wake_cnt`) တို့ကို supply လုပ်ပါသည်။
- `LinuxWake` သည် `RemoteWake` ကို implement လုပ်ပြီး၊ `wake` သည် ordinary threads အတွက်ဖြစ်ကာ၊ `wake_from_core` သည် calling thread သည် driver ကို hold ထားပါက message ring direct delivery ကို prioritize လုပ်သည်။
- `op_code` သည် internal probes များအတွက်သုံးသော `io_uring` opcode constants များကို expose လုပ်သည်။

### Topology Detection and Clock

- `LinuxTopo` သည် `Topology` ကို implement လုပ်ပြီး၊ system CPUs၊ NUMA nodes၊ hyperthreading groups နှင့် cpuset/cgroup limits များကို read လုပ်ကာ core affinity binding ကို provide လုပ်သည်။
- `LinuxClock` သည် `Clock` ကို implement လုပ်ပြီး၊ `mono_now_ns` သည် monotonic nanosecond timestamp ကို return လုပ်သည်။
- `platform::IS_NATIVE` သည် current build သည် Linux platform အတွက်ဖြစ်ခြင်းမဟုတ်ခြင်းကို indicate လုပ်သည်။

### Generic Sockets and Fixed File Table

`net` feature ကို enable လုပ်ရန်လိုသည်။

- `UnboundSock` သည် specific `io_uring` လုံးနှင့် bind မထားသော underlying socket descriptor ကို wrap လုပ်သည် (`AsRawFd` နှင့် `AsFd` implement လုပ်ပြီး၊ `domain` / `sock_type` ဖြင့် protocol family နှင့် type ကို view လုပ်နိုင်သည်)၊ `sock_adopt` မှတစ်ဆင့် target core သို့ migrate လုပ်နိုင်သည်။
- `LinuxSock` သည် optional fixed file slot index များ (`fixed_idx`၊ `raw_fd`၊ `detach_fd`၊ `domain`၊ `sock_type`) ကို mount လုပ်ထားပြီး၊ ownership drop ဖြစ်ချိန်တွင် slot ကို automatically unregister လုပ်ကာ descriptor ကို close လုပ်သည်။
- `LinuxBufPool` နှင့် `LinuxManagedBuf` သည် page arena ဖြင့် manage လုပ်ထားသော receive buffers များကို provide လုပ်သည်။ Kernel buffer ring registration ကို support လုပ်သည် (`pbuf_active`၊ `enobuf_cnt`၊ `alloc`၊ `live_buf_cnt`၊ `live_arena_cnt`၊ `mapped_byte_cnt`၊ `buf_cap`၊ `buf_len`)။
- `LinuxDriver` သည် `NetDriver` ကို implement လုပ်ပြီး (`sock_open`၊ `sock_adopt`၊ `sock_from_std_tcp`၊ `sock_from_std_udp`၊ `buf_pool_new`၊ `sock_close`၊ default `sock_drop`)၊ fixed fd table observe နှင့် polling interface (`fixed_fd_cap`၊ `fixed_fd_live_cnt`၊ `fixed_fd_active`၊ `submit_poll_sock`) တို့ကို supply လုပ်ပါသည်။

### TCP Transfer and Kernel Encryption

- `tcp` feature ကို enable လုပ်ပြီးနောက် `LinuxDriver` သည် `TcpDriver` ကို implement လုပ်ပြီး၊ `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with` (TFO connection ကို support လုပ်သည်)၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown` များကို cover လုပ်သည်။
- `tcp` နှင့် `ktls` နှစ်ခုလုံး enabled ဖြစ်ပါက `install_ktls_key`၊ `SOL_TLS`၊ `TCP_ULP`၊ `TLS_TX`/`TLS_RX`၊ `TLS_1_2_VERSION`/`TLS_1_3_VERSION`၊ `TLS_CIPHER_*` constants နှင့် `TlsCryptoInfo` series structs များကို export လုပ်ပြီး၊ `LinuxSock` သည် `AsKtlsFd` implement ဖြင့် kernel သို့ send/receive keys များကို inject လုပ်နိုင်သည်။

### UDP Batching and Segment Aggregation

`udp` feature ကို enable လုပ်ရန်လိုသည်။

- `LinuxDriver` သည် `UdpDriver` ကို implement လုပ်ပြီး၊ sync configuration (`udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`)၊ async single-packet နှင့် batch send/receive (`udp_recv_from`၊ `udp_send_to`၊ `udp_recv_batch`၊ `udp_send_batch`၊ `udp_send_gso`) နှင့် non-blocking fast path (`try_recv_from`၊ `try_send_to`၊ `try_recv_batch`၊ `try_send_batch`၊ `try_send_gso`) များကို include လုပ်သည်။
- Single batch limit သည် 64 datagrams ဖြစ်ပြီး၊ GSO single-packet payload limit သည် protocol family အရ IPv4 65507 bytes / native IPv6 65487 bytes တွင် converge လုပ်သည် (`gso_max_seg` probe fail သို့မဟုတ် downgrade ဖြစ်ပါက 1 ကို return လုပ်သည်)။ Kernel သည် `UDP_SEGMENT` ကို support မလုပ်ပါသို့မဟုတ် limit-exceeded error ဖြစ်ပါက automatically split သို့မဟုတ် `sendmmsg` path သို့ switch လုပ်ပြီး send လုပ်သည်။

### Unix Domain Sockets

`uds` feature ကို enable လုပ်ရန်လိုသည်။

- `LinuxDriver` သည် `UdsDriver` ကို implement လုပ်ပြီး၊ `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` များကို provide လုပ်ကာ， path နှင့် abstract namespace sockets များကို support လုပ်သည်။

### File Operations and Zero-Copy Send

- `fs` feature ကိုဖွင့်ပြီး `LinuxFile` ကို export လုပ်သည် (`raw_fd` နှင့် `AsRawFd`)၊ `LinuxDriver` သည် `FsDriver` ကို implement လုပ်ပြီး `direct_supported` probe၊ `file_open`၊ `file_read_at`၊ `file_write_at`၊ `file_sync` (`SyncMode::Data` နှင့် `SyncMode::Barrier` တို့သည် `IORING_FSYNC_DATASYNC` ဖြင့်သွားသည်)၊ `file_set_len`၊ `file_alloc`၊ `file_advise`၊ `file_stat`၊ `file_close`၊ default `file_drop`၊ နှင့် `fs_stat`၊ `fs_mkdir`၊ `fs_mkdir_all`၊ `fs_unlink`၊ `fs_rmdir`၊ `fs_rename`၊ `fs_sync_dir`၊ `fs_read_dir` တို့ကို supply လုပ်ပါသည်။
- `fs` နှင့် `tcp` နှစ်ခုလုံး enabled ဖြစ်ပါက `LinuxDriver` သည် `SendFileDriver::send_file_raw` ကို implement လုပ်ပြီး၊ core-internal paired pipes များကို cache ထားကာ `splice` မှတစ်ဆင့် file regions များကို streaming socket သို့ async transfer လုပ်သည်။

### Non-Linux Cross-Compilation

Non-Linux targets များတွင် driver၊ network နှင့် file types များကို export မလုပ်ဘဲ၊ `LinuxError` နှင့် `From<LinuxError> for io::Error` သာ retain လုပ်သည်။ This သည် upper-level workspaces များသည် macOS၊ Windows စသည်တို့တွင် cross-platform compilation နှင့် checking များကို complete လုပ်နိုင်စေသည်။
