[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

`hio` runtime ၏ macOS backend ၊ `kqueue` ၏ `kevent64` interface ကို တိုက်ရိုက် implement လုပ်ထားပြီး single-core execution loop အတွက် topology နဲ့ QoS management ၊ cross-thread wakeup ၊ socket readiness cache ၊ TCP, UDP, Unix domain sockets နဲ့ on-demand file pool ကို supply လုပ်ပေးသည်။

macOS မှာ `eventfd` မရှိပါ ၊ socket ပေါ် async submit မလုပ်နိုင်ပါ။ `hio_mac` က `kqueue` descriptor တစ်ခုနဲ့ loop ကို carry လုပ်ပြီး submit, harvest, wakeup တို့အားလုံး same path မှာ converge လုပ်သည်။ Regular files မှာ `kqueue` နဲ့ drive မလုပ်နိုင်ပါ ၊ on-demand file pool thread အထောက်အခံ ပေးသည်။

## အဓိကလက္ခဏာများ

- Single-descriptor event loop: submission၊ completion reaping နှင့် wake-up များသည် `kqueue` တစ်ခုတည်းကို အသုံးပြုကြသည်။ ပြောင်းလဲမှုများကို 128 ခုစီ batch လောက် kernel သို့ ပေးပို့ပြီး `EV_ERROR` ပြန်ကြားချက်ကို ဖတ်သည်။ event batch တစ်ခု၏ အများဆုံးအရေအတွက်လည်း 128 ဖြစ်သည်။
- Edge-triggered readiness: first adoption ၌ `EVFILT_READ` နဲ့ `EVFILT_WRITE` (`EV_CLEAR`) ကို temporarily stage လုပ်ပြီး next `submit_wait` ၌ batch submit registration လုပ်သည်။ Steady-state send/receive မှာ change submit မလုပ်တော့ပါ။ Each socket မှာ `Rc<SockReady>` single-core cache ကို direct connect လုပ်ပြီး hot path မှာ lock-free ဖြစ်သည်။
- Cross-thread wake-up: `MacWake` တွင် shared awake flag နှင့် မှတ်ပုံတင်ထားသည့် `EVFILT_USER` ပါဝင်သည်။ target loop အလုပ်လုပ်နေစဉ် flag ကိုသာ ပြောင်းလဲပြီး target အိပ်နေသည့်အခါ သို့မဟုတ် အိပ်တော့မည့်အခါမှသာ `NOTE_TRIGGER` ဖြင့် kernel ထဲ ဝင်ရောက်သည်။
- QoS placement: `MacTopo` သည် `hw.perflevel*` မှ performance core နှင့် efficiency core များကို parse လုပ်ပြီး placement လုပ်သည့်အခါ `pthread` QoS class ကို သတ်မှတ်ကာ Mach cache affinity hint ကို ထပ်မံပူးတွဲပေးသည်။
- Optional disk pool: `FsPool` က first file operation ၌ start လုပ်ပြီး worker thread မှာ `QOS_CLASS_USER_INITIATED` နဲ့ performance core ပေါ် stay လုပ်သည် ၊ synchronous burst မှာ cross-cluster wakeup latency မပေးရအောင် လုပ်သည်။ Core နဲ့ worker thread မှာ 128-byte aligned SPSC ring နှစ်ခုနဲ့ communicate လုပ်ပြီး ring slot ကို single cache line (`FsOp` ≤ 48 bytes, `SubJob` နဲ့ `DoneJob` ≤ 64 bytes) မှာ limit လုပ်ထားသည်။ Idle `OpenPath` နဲ့ `IovSet` box များကို pool ထဲ ပြန် reuse လုပ်သည်။
- Synchronous destruction: `MacFile` နဲ့ `MacSock` ၏ `Drop` မှာ default `file_drop` / `sock_drop` နဲ့ calling thread မှာ descriptor နဲ့ readiness registration ကို direct release လုပ်သည် ၊ task မ allocate လုပ်ပါ ၊ loop လည်နေခြင်းကို မ rely လုပ်ပါ။
- Orthogonal feature slice များ: `net`၊ `tcp`၊ `udp`၊ `uds`၊ `fs` တို့ကို သီးခြားစီ gate လုပ်ထားပြီး သက်ဆိုင်ရာ primitive များကို လိုအပ်သလို ထည့်သွင်းနိုင်သည်။

## Feature Gate များ

| ဂုဏ်သတ္တိအမည် | အလိုအလျောက်ဖွင့် | အသစ်ထည့်သွင်းနိုင်စွမ်း                                                                                          |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| မူလအလွတ်ဂုဏ်သတ္တိ | မရှိ | `MacPlatform`၊ `MacDriver`၊ `MacWake`၊ `MacTopo`၊ `MacClock`၊ `mono_now_ns`၊ `AuxDrain`၊ `MacError`  |
| `net`      | မရှိ | `UnboundSock`၊ `MacSock`၊ `MacBufPool`၊ `MacManagedBuf`၊ ဆာကက်ဆော့စ်အသင့်ဖြစ်ရန်စာမူ                                |
| `tcp`      | `net`    | `TcpDriver` လုပ်ဆောင်မှု၊ `connectx` ချိတ်ဆက်ခြင်း၊ vectorပေးပို့/လက်ခံ၊ `kevent64_s::data` သတိပေးချက်အရ managed receive packet                    |
| `udp`      | `net`    | `UdpDriver` လုပ်ဆောင်မှု၊ 64 packet batchပေးပို့/လက်ခံ၊ ECNပေးပို့/လက်ခံ၊ connected socket destinationစစ်ဆေးခြင်း                                        |
| `uds`      | `net`    | `UdsDriver`၊ `UdsHandlePassDriver` (`SCM_RIGHTS` handleအများအပြား atomic ချိတ်ဆက်)                                    |
| `fs`       | မရှိ | `MacFile`၊ `FsOp`၊ `FsPool`၊ async fileအစီအစဉ်လုံးနှင့် `FsExtDriver`၊ `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | မရှိ | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) နှင့် `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | မရှိ | `ShmDriver` နှင့် `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | မရှိ | `ProcSpawnDriver` (`posix_spawnp` whitelist မျိုးရိုးဇာတ်၊ `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | မရှိ | `TtyDriver` နှင့် `MacRawGuard`                                                                         |
| `signal`   | မရှိ | `SignalDriver` နှင့် `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` နှင့် `tcp` ကို တစ်ပြိုင်နက် ဖွင့်ထားပါက `MacDriver` သည် `SendFileDriver` ကို ထပ်မံ implement လုပ်ပြီး Darwin `sendfile` မှတဆင့် file range ကို socket ထဲသို့ ပေးပို့သည်။

## ဖိုင်ဖွဲ့စည်းပုံ

- `src/lib.rs`: module ဖွဲ့စည်းမှု၊ feature gate များနှင့် crate root ၏ public export များ။
- `src/error.rs`: `MacError` နှင့် `io::Error` သို့ ပြောင်းလဲမှု။
- `src/topo.rs`: `MacTopo` topology parsing နှင့် QoS placement၊ `MacClock`၊ `mono_now_ns`။
- `src/wake.rs`: shared awake flag နှင့် `EVFILT_USER` wake-up ကို implement လုပ်ထားသည့် `MacWake`။
- `src/kqueue.rs`: `MacPlatform`၊ `MacDriver`၊ `AuxDrain` နှင့် `kevent64` event loop။
- `src/net.rs`: `UnboundSock`၊ `MacSock`၊ `MacBufPool`၊ `MacManagedBuf`၊ socket address encoding နှင့် readiness စောင့်ဆိုင်းမှု။
- `src/tcp.rs`: `TcpDriver`၊ `connectx` ဖြင့် connection တည်ဆောက်မှု၊ vectored ပေးပို့/လက်ခံရရှိမှု၊ managed packet လက်ခံရရှိမှုနှင့် `sendfile`။
- `src/udp.rs`: `UdpDriver`၊ `MsghdrX`၊ `recvmsg_x`/`sendmsg_x` batch processing နှင့် packet-by-packet fallback။
- `src/uds.rs`: `UdsDriver`၊ Unix domain address encoding နှင့် ခါစ သွားသော path ပြန်လည်ရှင်းလင်းမှု။
- `src/fs_pool.rs`: `FsPool`၊ single-producer single-consumer ring၊ `FsOp`၊ `FsFuture`၊ `FsOutcome`။
- `src/fs.rs`: `MacFile`၊ `FsDriver` နှင့် `SendFileDriver`။
- `examples/wake_cancel.rs`: cross-thread wake-up၊ auxiliary drain၊ staged submission နှင့် idle reclaim စသည်တို့၏ သရုပ်ပြမှု။

## အသုံးပြုနည်းနှင့် Interface များ

အောက်ပါ အပြည့်အစုံ run လုပ်နိုင်သော ဥပမာသည် `examples/wake_cancel.rs` နှင့် ကိုက်ညီသည်:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### အခြေခံ Driver နှင့် Cross-thread Wake-up

- `MacPlatform` သည် `Platform` ကို implement လုပ်ပြီး `probe_topo` က `MacTopo` ကို return လုပ်ကာ `new_driver` က လက်ရှိ thread နှင့် bind လုပ်ထားသည့် `Rc<MacDriver>` နှင့် thread များအကြား လွှဲပြောင်းနိုင်သော `MacWake` ကို ဖန်တီးသည်။ `MacDriver::new` ကိုလည်း အတူတူအသုံးပြုနိုင်သည်။
- `MacDriver` သည် `IoDriver` ကို implement လုပ်ပြီး `flush_submit`၊ `submit_wait`၊ `reclaim_idle` နှင့် `local_wake` ကို ပံ့ပိုးပေးသည်။ `submit_wait(None)` သည် ပြီးစီးမှု၊ wake-up သို့မဟုတ် signal တစ်ခုခု ရရှိသည်အထိ စောင့်ဆိုင်းပြီး `Some(d)` က စောင့်ဆိုင်းချိန်ကို ကန့်သတ်သည်။ `i32::MAX` စက္ကန့်ထက် ကျော်လွန်သော timeout များကို ဖြတ်တောက်သတ်မှတ်သည်။
- `MacDriver` တွင် `cfg`၊ `kq_fd`၊ `wake_event_cnt`၊ `pending_change_cnt` နှင့် `register_aux_drain` လည်း ပါဝင်သည်။ `net` ကို ဖွင့်ပါက `ready_live_cnt` နှင့် `ready_seg_cnt` ကို ပံ့ပိုးပေးပြီး `fs` ကို ဖွင့်ပါက `fs_pool_started` နှင့် `fs_pool` ကို ပံ့ပိုးပေးသည်။
- `AuxDrain::drain` သည် ယခုအကြိမ်တွင် လုပ်ဆောင်ပြီးသော entry အရေအတွက်ကို return လုပ်သည်။ `submit_wait` သည် အိပ်မည့်အချိန်မတိုင်မီနှင့် return လုပ်ပြီးနောက် မှတ်ပုံတင်ထားသည့် source များကို တစ်ကြိမ်စီ drain လုပ်သောကြောင့် core thread မှ ထည့်သွင်းသည့် entry များအတွက် timer ကို စောင့်ရန် မလိုအပ်ပဲ အခြား thread များမှ ထည့်သွင်းသည့် entry များသည် wake-up နှင့်အတူ ရောက်ရှိလာသည်။
- `MacWake` သည် `RemoteWake` ကို implement လုပ်ပြီး `wake` ကို မည်သည့် thread မှမဆို ခေါ်ယူနိုင်သည်။ handle ပိတ်သွားပြီးနောက် ခေါ်ယူမှုများသည် no-op ဖြစ်သွားသည်။ target loop အလုပ်လုပ်နေစဉ် shared flag ကိုသာ သတ်မှတ်ပြီး target idle အခြေအနေတွင်ရှိမှသာ `EVFILT_USER` ကို trigger လုပ်သည်။

### Topology စစ်ဆေးရှာဖွေမှုနှင့် Clock

- `MacTopo` သည် `Topology` ကို implement လုပ်ပြီး `hw.nperflevels` နှင့် `hw.perflevel{level}.logicalcpu`၊ `hw.perflevel{level}.physicalcpu` တို့ကို ဖတ်ရှုပြီး level သုညကို performance core အဖြစ်လည်းကောင်း၊ ကျန်အရာများကို efficiency core အဖြစ်လည်းကောင်း မှတ်သားသည်။ ယခု tree မရှိပါက `hw.logicalcpu`၊ `hw.ncpu` နှင့် `hw.physicalcpu` သို့ fallback လုပ်သည်။
- `pin_current` သည် core အမျိုးအစားအလိုက် `QOS_CLASS_USER_INTERACTIVE` သို့မဟုတ် `QOS_CLASS_UTILITY` ကို သတ်မှတ်ပြီး `thread_affinity_policy` ဖြင့် cache affinity tag ကို ရေးသားသည်။ `pin_verify` သည် affinity policy ကို ပြန်လည်ဖတ်ရှုပြီး kernel က query ကို မပံ့ပိုးပါက လက်ရှိ thread ၏ QoS hint ကို အစားထိုးအသုံးပြုသည်။
- `MacClock` သည် `Clock` ကို implement လုပ်ပြီး `now_ns` နှင့် `mono_now_ns` နှစ်ခုလုံးက `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ကို ဖတ်ရှုသည်။ ဤ clock ကို commpage မှ ပံ့ပိုးပေးသောကြောင့် sample ယူသည့်အခါ system call ထဲ ဝင်ရောက်ရန် မလိုအပ်ပဲ process သက်တမ်းတလျှောက် monotonic အနေဖြင့် တည်ငြိမ်သည်။
- `platform` module သည် macOS build များတွင်သာ ရှိပြီး `IS_NATIVE` သည် အမြဲတမ်း true ဖြစ်သည်။

### ယေဘုယျ Socket နှင့် Buffer များ

`net` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `UnboundSock` သည် loop တစ်ခုခု၏ ပိုင်ဆိုင်မှုအောက်သို့ မရောက်ရသေးသော descriptor ကို encapsulate လုပ်ပြီး `AsRawFd` နှင့် `AsFd` ကို implement လုပ်သည်။ `domain` နှင့် `sock_type` ဖြင့် protocol family နှင့် အမျိုးအစားကို ကြည့်ရှုနိုင်ပြီး core များအကြား value အနေဖြင့် လွှဲပြောင်းနိုင်သည်။
- `MacSock` သည် loop မှ လက်ခံယူထားပြီးသော socket ဖြစ်ပြီး `raw_fd`၊ `domain`၊ `sock_type` နှင့် `AsRawFd` ကို ပံ့ပိုးပေးသည်။ ဤအမျိုးအစားကို thread များအကြား လွှဲပြောင်း၍ မရပဲ destructor လုပ်ဆောင်သည့်အခါ readiness slot ကို ပြန်လည်ပေးအပ်သည်။
- `MacBufPool` သည် `buf_cap`၊ `buf_len`၊ `live_block_cnt`၊ `total_arena_cnt` နှင့် `mapped_byte_cnt` ကို ပံ့ပိုးပေးပြီး `MacManagedBuf` သည် `len`၊ `cap`၊ `is_empty`၊ `class`၊ `as_slice` ကို ပံ့ပိုးပေးကာ `Deref<[u8]>`၊ `AsRef<[u8]>`၊ `IoBuf`၊ `IoBufMut` နှင့် `SetLen` ကို implement လုပ်သည်။
- `MacDriver` က `NetDriver` ကို implement လုပ်ပြီး `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` နဲ့ default `sock_drop` ကို provide လုပ်သည်။ New descriptor များအားလုံး non-blocking, `FD_CLOEXEC` နဲ့ `SO_NOSIGPIPE` သတ်မှတ်ပြီး `SockCfg` အတိုင်း address reuse, `TCP_NODELAY`, send/receive buffer နဲ့ `IPV6_V6ONLY` ကို apply လုပ်သည်။
- Address encoding လုပ်သည့်အခါ `sin_len` သို့မဟုတ် `sin6_len` ကို ရေးသားပြီး decoding လုပ်သည့်အခါ address family နှင့် သက်ဆိုင်ရာ variant ကို လုံလောက်စွာ လွှမ်းခြုံနိုင်သည့် length ရှိမရှိကို ဦးစွာစစ်ဆေးပြီးမှ field များကို ဖတ်ရှုသည်။

### TCP Transport နှင့် File ပေးပို့မှု

- `tcp` feature ကို ဖွင့်ပြီးနောက် `MacDriver` သည် `TcpDriver` ကို implement လုပ်သည်: `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with`၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown`။
- `tcp_connect_with` သည် `connectx` ကို ဦးစားပေးခေါ်ယူပြီး ပထမဆုံး packet ကို SYN နှင့်အတူ ပေးပို့သည်။ kernel က ယင်းခေါ်ယူမှုကို ငြင်းဆန်ပါက ပုံမှန် `connect` နှင့် ပေးပို့မှုသို့ fallback လုပ်သည်။ Asynchronous connection တည်ဆောက်မှု ပြီးစီးပြီးနောက် `SO_ERROR` ဖြင့် အောင်မြင်မှုနှင့် ငြင်းဆန်မှုကို ခွဲခြားသည်။
- Vectored ပေးပို့/လက်ခံရရှိမှုတွင် `readv` နှင့် `writev` ကို အသုံးပြုသည်။ `iovec` 16 ခုအထိ stack ပေါ်တွင် ထားရှိပြီး ကျော်လွန်ပါက heap သို့ ရွှေ့ပြောင်းကာ `IOV_MAX` ဖြင့် ကန့်သတ်ထားသည်။ `tcp_send_zc` တွင် Darwin ပေါ်ရှိ zero-copy path မရှိသောကြောင့် `tcp_send` နှင့် အတူတူဖြစ်သည်။
- `tcp_recv_managed` သည် readiness event နှင့်အတူပါလာသည့် byte hint ကို ဖတ်ရှုပြီး လိုအပ်ပါက `FIONREAD` နှင့် `MSG_PEEK` တစ်ကြိမ်ဖြင့် ပြန်လည်စစ်ဆေးကာ hint အတိုင်း အသေးဆုံးအရွယ်အစား pool block ကို ချေးယူသည်။ Hint တွင် data မရှိပါက pool block ကို ပြန်လည်ပေးအပ်ပြီး ထပ်မံအိပ်စက်သည်။
- `fs` နှင့် `tcp` ကို တစ်ပြိုင်နက် ဖွင့်ထားပါက `MacDriver::send_file_fd` နှင့် `SendFileDriver::send_file_raw` တို့သည် `sendfile` ကို အသုံးပြု၍ file range ကို ကူးပြောင်းပေးသည်။ Kernel သည် `EAGAIN` သို့မဟုတ် signal ဖြင့် အ�interrupt ခံရသည့်အခါတွင်ပင် ရှေ့သို့ တိုးတက်သွားပြီးသော byte အရေအတွက်ကို ရေးသားပေးသောကြောင့် loop သည် ယင်းအတိုင်း offset ကို ရှေ့သို့ တိုးသည်။ Length သုညဖြစ်သော request များကို ခေါ်ယူမှုမပြုလုပ်မီ တိုက်ရိုက် return လုပ်သည်။

### UDP Batch Processing နှင့် ECN

`udp` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `MacDriver` သည် `UdpDriver` ကို implement လုပ်ပြီး synchronous configuration (`udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`)၊ asynchronous single-packet နှင့် batch ပေးပို့/လက်ခံရရှိမှု (`udp_recv_from`၊ `udp_send_to`၊ `udp_recv_batch`၊ `udp_send_batch`၊ `udp_send_gso`) နှင့် non-blocking fast path (`try_recv_from`၊ `try_send_to`၊ `try_recv_batch`၊ `try_send_batch`၊ `try_send_gso`) တို့ ပါဝင်သည်။
- Batch တစ်ခုတွင် datagram အများဆုံး 64 ခု ပါဝင်နိုင်သည်။ `recvmsg_x` နှင့် `sendmsg_x` ကို ပထမဆုံးအသုံးပြုသည့်အခါ `dlsym(RTLD_DEFAULT, ...)` မှတဆင့် resolve လုပ်ပြီး process အလိုက် cache လုပ်ထားသည်။ Symbol မရှိပါက သို့မဟုတ် `ENOSYS`၊ `ENOTSUP`၊ `EOPNOTSUPP` return လုပ်ပါက packet-by-packet အနေဖြင့် `recvmsg` နှင့် `sendmsg` သို့ fallback လုပ်သည်။ Debug build တွင် `HIO_MAC_UDP_NO_MSG_X` ကို သတ်မှတ်ပေးခြင်းဖြင့် fallback path ကို အတင်းအကျပ်အသုံးပြုစေနိုင်သည်။
- `MsghdrX` ကို XNU ၏ `struct msghdr_x` အတိုင်း declare လုပ်ထားပြီး compile-time assertion များက public `msghdr` ၏ field offset တစ်ခုချင်းစီနှင့် စုစုပေါင်း size၊ alignment တို့ကို ယင်း structure ပေါ်တွင် တိကျစွာ ချိန်ညှိထားသည်။
- လက်ခံဘက်တွင် `IP_RECVTOS` သို့မဟုတ် `IPV6_RECVTCLASS` မှတဆင့် packet တစ်ခုချင်းစီ၏ traffic class ကို ဖတ်ရှုပြီး bit နိမ့်နှစ်ခုကို ECN codepoint အဖြစ် ယူဆသည်။ `set_tos_ecn` သည် `IP_TOS` နှင့် `IPV6_TCLASS` သို့ အသီးသီး ရေးသားသည်။
- Connected socket ၏ batch ပေးပို့မှုတွင် `getpeername` ဖြင့် peer ကို ဦးစွာဖတ်ရှုပြီး packet တစ်ခုချင်းစီနှင့် နှိုင်းယှဉ်စစ်ဆေးကာ မကိုက်ညီပါက `EISCONN` ကို အစီရင်ခံပေးသည်။ ဤသို့လုပ်ခြင်းဖြင့် `sendmsg_x` က connected fast path တွင် destination address ကို တိတ်တဆိတ် လျစ်လျူရှုသွားခြင်းကို ကာကွယ်ပေးသည်။
- `set_gro` သည် request ကို လက်ခံသော်လည်း merging ကို မလုပ်ဆောင်ပဲ `gso_max_seg` က 1 ကို return လုပ်သည်။ `udp_send_gso` သည် segment တစ်ခုချင်းစီကို သီးခြား datagram အဖြစ် batch ခေါ်ယူမှုသို့ ပေးပို့သည်။

### Unix Domain Socket များ

`uds` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `MacDriver` သည် `UdsDriver` ကို implement လုပ်ပြီး `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` ကို ပံ့ပိုးပေးသည်။
- Path သည် အလွတ်မဟုတ်သော filesystem path ဖြစ်ရမည်။ ပထမဆုံး byte သည် NUL ဖြစ်သော abstract name များကို ငြင်းဆန်ပြီး path အတွင်းရှိ NUL များနှင့် အဆုံးသတ် NUL အပါအဝင် path ကို `sun_path` အတွင်း မထည့်နိုင်သော length များကလည်း error ဖြစ်စေသည်။ Encoding လုပ်သည့်အခါ `sun_len` ကို ရေးသားပြီး length တွင် address family၊ path နှင့် အဆုံးသတ် NUL ပါဝင်သည်။
- `uds_bind` သည် `EADDRINUSE` ကို ကြုံတွေ့ပါက datagram probe ဖြင့် ယင်း path သို့ ဦးစွာ ချိတ်ဆက်ကြည့်သည်။ Socket file အဖြစ်ဆက်လက်တည်ရှိနေပြီး `ECONNREFUSED` return လုပ်သည့် ခါစ သွားသော entry များကိုသာ ဖျက်ပစ်ပြီး ပြန်လည်ကြိုးစားသည်။ လက်ရှိအလုပ်လုပ်နေသော listener၊ regular file၊ directory နှင့် symbolic link များကို မူလအတိုင်း ထားရှိသည်။

### File Operation များနှင့် Disk Pool

`fs` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `MacFile` သည် `raw_fd`၊ `AsRawFd` နှင့် `Debug` ကို ပံ့ပိုးပေးသည်။ Descriptor ကို `Rc<OwnedFd>` အဖြစ် သိမ်းဆည်းထားပြီး in-flight operation များက မိမိတို့ကိုယ်ပိုင် clone များကို ကိုင်ထားသောကြောင့် future ကို cancel လုပ်ပြီး handle ကို စွန့်ပစ်ပြီးနောက်တွင်ပင် နောက်ဆုံး ပိုင်ဆိုင်သူမှ ပိတ်ပစ်သည်။
- `FsPool` ကို `MacDriver::fs_pool` မှ လိုအပ်သလို စတင်ပေးသည်။ `submit` က `FsFuture` ကို return လုပ်ပြီး `submit_batch` က input အစီအစဉ်အတိုင်း စီထားသည့် `Vec<FsFuture<R>>` ကို return လုပ်ကာ ၎င်းတို့၏ output များသည် `(FsOutcome, R)` ဖြစ်သည်။ `live_slot_cnt`၊ `in_flight_cnt`၊ `skipped_cancel_cnt` နှင့် `worker_qos` ကို စောင့်ကြည့်လေ့လာရန် အသုံးပြုနိုင်သည်။
- `FsOp` သည် `nop`၊ `callback` နှင့် descriptor နှင့် buffer များ ဆက်လက်တည်ရှိနေမည်ကို ခေါ်ယူသူမှ အာမခံရမည့် unsafe constructor `read_at`၊ `write_at` တို့ကို ပံ့ပိုးပေးသည်။ Future ကို အစောပိုင်း စွန့်ပစ်ပါက ring slot cancellation flag အတိုင်း short-circuit လုပ်ပြီး စွန့်လွှတ်ခံထားရသော payload ကို slot အနားတွင် ခေတ္တထားရှိကာ core thread မှ completion event များကို drain လုပ်သည့်အခါ release လုပ်ပေးသည်။
- Core thread နှင့် worker thread အကြားတွင် 256-slot single-producer single-consumer ring နှစ်ခု ရှိပြီး index နှစ်ခုစလုံးသည် 128-byte cache line တစ်ခုစီကို သီးခြားယူထားသည်။ Worker thread အိပ်စက်ခြင်းသို့ မဝင်မီနှင့် core thread doorbell signal မပေးမီ `SeqCst` fence ကို လုပ်ဆောင်ပေးခြင်းဖြင့် ARM64 ပေါ်တွင် store နှင့် load reordering ကြောင့် wake-up ပျောက်ဆုံးခြင်းကို တားဆီးသည်။ Worker thread သည် operation panic ကို capture လုပ်ပြီး error completion ကို ထုတ်ပြန်သောကြောင့် ring slot များ အမြဲတမ်း ပျောက်ဆုံးသွားခြင်းကို ကာကွယ်ပေးသည်။
- `MacDriver` က `FsDriver` ကို implement လုပ်သည်: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop` နဲ့ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`။
- Darwin တွင် `O_DIRECT` မရှိသော်လည်း `direct_supported` သည် true ကို return လုပ်ပြီး ဖွင့်သည့်အခါ `F_NOCACHE` ဖြင့် ယင်း descriptor ၏ unified buffer cache ကို ပိတ်သည်။ ယင်း hint ကို ငြင်းဆန်ပါက ဖွင့်မှု မအောင်မြင်ပါ။ `no_cache` သည် cache ကို အတတ်နိုင်ဆုံး ပိတ်ရန်သာ ကြိုးစားသည်။ ပုံမှန် read/write များကို `pread` နှင့် `pwrite` ဖြင့် worker thread သို့ အသီးသီး လွှဲပြောင်းပေးပြီး တစ်ကြိမ်လျှင် အရှည်သည် `i32::MAX` ထက် မကျော်ပါ။ `O_APPEND` ပါဝင်သော handle များအတွက်မူ XNU သည် `pwrite` တွင် append semantics ကို စွန့်ပစ်သောကြောင့် `write` ကို အစားထိုးအသုံးပြုသည်။
- `file_sync` ၏ `SyncMode::Data` နှင့် `SyncMode::Barrier` သည် `F_BARRIERFSYNC` ကို အသုံးပြုပြီး `SyncMode::Full` သည် `F_FULLFSYNC` ကို အသုံးပြုသည်။ Volume က သက်ဆိုင်ရာ command ကို မပံ့ပိုးပါက `fsync` သို့ fallback လုပ်သည်။ `fs_sync_dir` သည် directory ကို `O_DIRECTORY` ဖြင့် ဖွင့်ပြီးနောက် `F_FULLFSYNC` ကို လုပ်ဆောင်သည်။
- `file_alloc` သည် `F_PREALLOCATE` နှင့် `F_PEOFPOSMODE` ကို အသုံးပြု၍ target အဆုံးအထိ နေရာကြိုတင်သတ်မှတ်ပေးပြီး ဦးစွာ contiguous ဖြစ်ရန် တောင်းဆိုကာ မအောင်မြင်ပါက contiguity လိုအပ်ချက်ကို ဖယ်ရှားပြီး ပြန်လည်ကြိုးစားသည်။ `file_advise` သည် `F_RDAHEAD` ဖြင့် sequential read-ahead ကို ဖွင့်/ပိတ်ပြီး `Advise::DontNeed` ကို တိုက်ရိုက် return လုပ်သည်။

### macOS မဟုတ်သော Cross-build

macOS မဟုတ်သော target များတွင် driver၊ network နှင့် file module များကို compile မလုပ်ပဲ `MacError` နှင့် `From<MacError> for io::Error` ကိုသာ export လုပ်ပြီး `platform` module လည်း မရှိပါ။ ထို့ကြောင့် အထပ်ပေါ်ရှိ workspace များသည် Linux၊ Windows ကဲ့သို့သော ပတ်ဝန်းကျင်များတွင် cross-platform compilation နှင့် checking ကို ပြီးမြောက်စွာ လုပ်ဆောင်နိုင်သည်။
