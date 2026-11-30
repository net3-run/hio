[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio රන්වේගයේ macOS පසුබිම, `kqueue` හි `kevent64` අතුරුමුහුණ මත සෘජුවම ක්‍රියාත්මක කරන, එක-නියුකල් චක්‍රයට ඛණ්ඩ සහ QoS කළමනාකරණය, හරස්-ඛණ්ඩ භීත කිරීම, සොකට් සූදානම් කැෂ්, TCP, UDP, Unix භූමි සොකට් සහ අවශ්‍යතාවයට අනුව ආරම්භ වන ග්‍රන්ථල පුළ සපයයි.

macOS එකේ `eventfd` නොමැත, සොකට් වලට අසංවාදී ඉදිරිපත් කිරීම්වලත් සිදු කළ නොහැක. `hio_mac` එකක් `kqueue` විස්ථාරකය මගින් චක්‍රය පවත්වා ගනී; ඉදිරිපත් කිරීම, අස්සාහීම සහ භීත කිරීම යන මුළුමයම එකම මාර්ගයකට සංයෝජනය වේ; සාමාන්‍ය ග්‍රන්ථල `kqueue` මගින් චක්‍රීකරණය කළ නොහැක, අවශ්‍යතාවයට අනුව ආරම්භ වන ග්‍රන්ථල පුළ ඛණ්ඩයට භාර දේ.

## මූලික ලක්ෂණ

- විස්තාරකය එකම ප්‍රතිච්ඡා චක්‍රය: ඉදිරිපත් කිරීම, රැස් කිරීම සහ සූදානම් කිරීම එකම `kqueue` හෙළයි; වෙනස් 128 ක කණ්ඩායම්වලින් න්‍යෂ්ත්‍රයට යවන අතර `EV_ERROR` ප්‍රතිලිපි කියවන අතර, ප්‍රතිච්ඡා කණ්ඩායම් උපරිමය ද 128.
- අන්ත-ආකෘති සූදානම්කම: පළමු ග්‍රහණයේදී `EVFILT_READ` සහ `EVFILT_WRITE` (`EV_CLEAR`) අභ්‍යන්තරයක තබා ගනී, ඊළඟ `submit_wait` චක්‍රය සමඟ තහවුරු කිරීම සමූහයක් ලෙස ඉදිරිපත් කරයි; ස්ථාවර-අවස්ථා ප්‍රතිදානය/සම්පාදනය තවදුරටත් වෙනස්කම් ඉදිරිපත් නොකරයි; සෑම සොකට් එකකටම `Rc<SockReady>` එක-නියුකල් කැෂ් එකට සෘජුව සම්බන්ධ වේ, උෂ්ණ මාර්ගයේ ඉන්දු නොමැත.
- අන්තර්-ඉන්ද්‍රය සූදානම් කිරීම: `MacWake` බෙදාගැනෙන ජාගරණ ප්‍රතිරූපය සහ ලියාපදිංචි කළ `EVFILT_USER` රඳි කරයි; මූල චක්‍රය ක්‍රියාත්මක වන විට ප්‍රතිරූපය පමණක් වෙනස් කරන අතර, මූල ඉන්ද්‍රය නින්ද හෝ නින්දට යන විට පමණක් `NOTE_TRIGGER` මගින් න්‍යෂ්ත්‍රයට ඇතුළු වේ.
- QoS පිහිටුවීම: `MacTopo` `hw.perflevel*` මෙන් උරමාත්‍රික න්‍යෂ්ත්‍ර සහ කාර්යක්ෂමතා න්‍යෂ්ත්‍ර පරිශීලනය කරයි, පිහිටුවන විට `pthread` QoS ධරණය සකසන අතර Mach කැෂ් ගැටපුම් ඉඟි එකතු කරයි.
- විකල්ප දිෂ්ක පුළ: `FsPool` පළමු ග්‍රන්ථල කර්‍මයේදී ආරම්භ වේ, ක්‍රියාකාරී ඛණ්ඩය `QOS_CLASS_USER_INITIATED` සමඟ ක්‍රියාකාරීත්ව නියුකලයේ ආයාත්ත වේ, සංවාදී පුපුරුදු අවස්ථාවල හරස්-කලා භීත ඛණ්ඩනයේ ප්‍රමාදය ප්‍රමුදා කරයි; නියුකලය සහ ක්‍රියාකාරී ඛණ්ඩ ප්‍රවේශ්‍ය 128 බයිට සමපාත තනි-නිෂ්පාදක තනි-භෝජක චක්‍ර දෙකකින් සම්වාදය කරයි, චක්‍ර පෙදෙස තනි කැෂ් රේඛාවකට සීමා වේ (`FsOp` ≤ 48 බයිට, `SubJob` සහ `DoneJob` ≤ 64 බයිට), නිෛම් `OpenPath` සහ `IovSet` මඩු පුළට ප්‍රතිච්ඡේදනය කරන ලදී.
- සංවාදී විනාශ: `MacFile` සහ `MacSock` හි `Drop` පෙළඹ `file_drop` / `sock_drop` මගින් සෘජුවම ක්‍රියාදායී ඛණ්ඩයේ විස්ථාරක සහ සූදානම්කම් ලියාපදිංචිය නිදහස් කරයි, කාර්යයක් ආයතනය නොකරයි, චක්‍රය පැවතීම වෙනුවෙන් යොමු නොවේ.
- සරලකාරී විශේෂ ඡේද: `net`, `tcp`, `udp`, `uds`, `fs` එකින් එක ද්වාර පාලනයට භාග වන අතර, අවශ්‍ය විට සබඳු ප්‍රාථමික සම්පාදනය කරයි.

## විශේෂ ද්වාර පාලනය

| ලක්ෂණ නාමය | අන්තර්ගත සක්‍රීය | නව හැකියා                                                                                           |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| මූලික ශුන්‍ය ලක්ෂණ | නැත | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | නැත       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、සොකට් සූදානම් වගු                                |
| `tcp`      | `net`    | `TcpDriver` අභිවෘත්තිය, `connectx` සම්බන්ධතාවය ආරම්භය, වේක්ටර් සම්ප්‍රේෂණය/ප්‍රවේෂය, `kevent64_s::data` ඉඟියට අනුව සංවත්සරණය කළ පැකට් ප්‍රවේෂය                    |
| `udp`      | `net`    | `UdpDriver` අභිවෘත්තිය, පැකට් 64 දුනු සම්ප්‍රේෂණය/ප්‍රවේෂය, ECN සම්ප්‍රේෂණය/ප්‍රවේෂය, සම්බන්ධිත සොකට් මුලපුරුම ඔප්පු කිරීම                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` හැන්ඩල් කිහිපයක් පරමාණුකව හැඳින්වීම）                                    |
| `fs`       | නැත       | `MacFile`、`FsOp`、`FsPool`、සම්පූර්ණ අසමමිත ගොනු සහ `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | නැත       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/පයිප්ප）සහ `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | නැත       | `ShmDriver` සහ `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | නැත       | `ProcSpawnDriver`（`posix_spawnp` සුදාකරණ ලැයිස්තු උරසාහිතය, `Suspend`/`Resume`/`Kill`）                            |
| `tty`      | නැත       | `TtyDriver` සහ `MacRawGuard`                                                                         |
| `signal`   | නැත       | `SignalDriver` සහ `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` සහ `tcp` එකවර ආරම්භ කළ විට, `MacDriver` අමතරව `SendFileDriver` සිදු කරයි, Darwin `sendfile` මගින් ගොනු පරාසය සොකට් වෙත යවයි.

## ගොනු සැකිලිගත

- `src/lib.rs`: මොඩියුල සංවිධානය, විශේෂ ද්වාර පාලනය සහ crate මූලයේ ප්‍රජාත ප්‍රවේශ.
- `src/error.rs`: `MacError` සහ `io::Error` ට වෙනස් කිරීම.
- `src/topo.rs`: `MacTopo` ආකෘති විශ්ලේෂණය සහ QoS පිහිටුවීම, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: බෙදාගැනෙන ජාගරණ ප්‍රතිරූපය සහ `EVFILT_USER` සූදානම් කිරීම සිදු කරන `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` සහ `kevent64` ප්‍රතිච්ඡා චක්‍රය.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, සොකට් ලිපිනය කේතකරණය සහ සූදානම්තාව ඉන්නතුමි.
- `src/tcp.rs`: `TcpDriver`, `connectx` සම්බන්ධතා, දෛශික හුවමාරුව, පාලනය වන ලබාගැනීම සහ `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` බැඳුම් සිදුවීම සහ දත්තපත්‍රය අනුව ආපසු යෑම.
- `src/uds.rs`: `UdsDriver`, Unix භූමි ලිපිනය කේතකරණය සහ පුරාණ මාර්ග නිදහස් කිරීම.
- `src/fs_pool.rs`: `FsPool`, තනි-ප්‍රයෝජක හරස්-ප්‍රයෝජක වළල්, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` සහ `SendFileDriver`.
- `examples/wake_cancel.rs`: අන්තර්-ඉන්ද්‍රය සූදානම් කිරීම, අධාරක නිවැරදි කිරීම, ස්ථාවර ඉල්ලීම් සහ ස්කන්ධ නිදහස් කිරීම පෙන්වීම.

## භාවිතය සහ අතුරුමුහුණතු

පහත සම්පූර්ණ ක්‍රියාත්මක උදාහරණය `examples/wake_cancel.rs` කු හා සබඳුයි:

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

### මූලික ධාවකය සහ අන්තර්-ඉන්ද්‍රය සූදානම් කිරීම

- `MacPlatform` `Platform` සිදු කරයි, `probe_topo` `MacTopo` ප්‍රතිලාභය ලබා දේ, `new_driver` දෛශික ඉන්ද්‍රයට බන්ධිත `Rc<MacDriver>` සහ අන්තර්-ඉන්ද්‍රය යැවිය හැකි `MacWake` නිර්මාණය කරයි. `MacDriver::new` සමතුලිතව භාවිතා කළ හැක.
- `MacDriver` `IoDriver` සිදු කරයි, `flush_submit`, `submit_wait`, `reclaim_idle` සහ `local_wake` ලබා දේ. `submit_wait(None)` සම්පූර්ණතාවය, සූදානම් කිරීම හෝ සංඥාවක් හැමදිටම ඉන්නතුමි, `Some(d)` ඉන්නතුමි දිග සීමා කරයි; `i32::MAX` තත්පර ඉක්මනා කාලය තුරට කපා හරිනි.
- `MacDriver` හි අමතරව `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` සහ `register_aux_drain` ඇත. `net` ආරම්භ කළ පසු `ready_live_cnt`, `ready_seg_cnt` ලබා දේ; `fs` ආරම්භ කළ පසු `fs_pool_started` සහ `fs_pool` ලබා දේ.
- `AuxDrain::drain` මෙම වටයේ සකස් කළ ඒකක ගණන ප්‍රතිලාභය ලබා දේ. `submit_wait` නින්දට පෙර සහ ප්‍රතිලාභයෙන් පසු ලියාපදිංචි මූලාශ්‍ර එකින් එක නිවැරදි කරයි, එබැවින් මූලික ඉන්ද්‍රයට යවන ඒකක මැරකනකරුවන් නොදුට්ටුවන අතර, අනෙක් ඉන්ද්‍රවලින් යවන ඒකක සූදානම් කිරීමට සමගම පැමිණෙයි.
- `MacWake` `RemoteWake` සිදු කරයි, `wake` ඕනෑම ඉන්ද්‍රයකින් ක්‍රියාත්මක කළ හැක. හැන්ඩ්ල් වැසුණු පසු ක්‍රියාත්මක කිරීම ශුන්‍ය ක්‍රියාවක් වේ; මූල චක්‍රය ක්‍රියාත්මක වන විට බෙදාගැනෙන ප්‍රතිරූපය පමණක් සකසන අතර, මූලය ස්කන්ධ තත්ත්වයේදී පමණක් `EVFILT_USER` ප්‍රේරණය කරයි.

### ආකෘති ගවේෂණය සහ ඔලොපය

- `MacTopo` `Topology` සිදු කරයි, `hw.nperflevels` සහ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` කියවයි, මට්ටම ශුන්‍ය උරමාත්‍රික න්‍යෂ්ත්‍ර ලෙස සහ අනෙක්වා කාර්යක්ෂමතා න්‍යෂ්ත්‍ර ලෙස හඳුන්වයි; මෙම ගස නොමැති විට `hw.logicalcpu`, `hw.ncpu` සහ `hw.physicalcpu` ට ආපසු යයි.
- `pin_current` න්‍යෂ්ත්‍ර වර්ගය අනුව `QOS_CLASS_USER_INTERACTIVE` හෝ `QOS_CLASS_UTILITY` සකසන අතර `thread_affinity_policy` මගින් කැෂ් ගැටපුම් ලාභ සටහන් කරයි; `pin_verify` ගැටපුම් න්‍යාය කියවන අතර, න්‍යෂ්ත්‍රය විමසීමට අවශ්‍ය නොවන විට මෙම ඉන්ද්‍රයේ QoS ඉඟිය භාවිතා කරයි.
- `MacClock` `Clock` සිදු කරයි, `now_ns` සහ `mono_now_ns` දෙකම `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` කියවයි. මෙම ඔලොපය commpage මගින් සපයන අතර, නාමුලිකය පද්ධති කතුවරත්වයකට ඇතුළු නොවන අතර, ක්‍රියාවලියේ ආයු කාලය තුළ ඒකාකාරීව පවතී.
- `platform` මොඩියුලය macOS ගොඩනැගීමවල පමණක් පවතී, `IS_NATIVE` සැමවිට සත්‍යයි.

### ඓතැන් සොකට් සහ පුස්තකාල

`net` විශේෂය ආරම්භ කළ යුතුයි.

- `UnboundSock` ඕනෑම චක්‍රයකට අයත් නොවන විස්තාරකය වර්ණනා කරයි, `AsRawFd` සහ `AsFd` සිදු කරයි, `domain`, `sock_type` මගින් ප්‍රොටෝකෝල පාරිභවය සහ වර්ගය බලාපාසන අතර, මූලික ඉන්ද්‍ර අතර අගයෙන් සංක්‍රමණය කරයි.
- `MacSock` චක්‍රයට ආදෝපනය වූ සොකට් එකකි, `raw_fd`, `domain`, `sock_type` සහ `AsRawFd` ලබා දේ. මෙම වර්ගය අන්තර්-ඉන්ද්‍රය යවිය නොහැක, විනාශනයේදී සූදානම්තාව ස්ථානය ආපසු දෙනුය.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` සහ `mapped_byte_cnt` ලබා දේ; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ලබා දෙන අතර `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` සහ `SetLen` සිදු කරයි.
- `MacDriver` `NetDriver` ක්‍රියාත්මක කරයි, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` සහ පෙළඹ `sock_drop` සපයයි. නව විස්ථාරක සියල්ල අව්‍යුහ, `FD_CLOEXEC` සහ `SO_NOSIGPIPE` ලෙස සමපාලනය කෙරේ, `SockCfg` අනුව ලිපි පුරුද්ද, `TCP_NODELAY`, ප්‍රතිදානය/සම්පාදන මතුවීම සහ `IPV6_V6ONLY` යොදවන ලදී.
- ලිපිනය කේතකරණය `sin_len` හෝ `sin6_len` කතුවරත්වයට ලිවේ; විකේතකරණයේදී මුලින්ම උඩතරය ලිපිනය භූමිය සහ අදාළ අභිවර්තනය ආවරණය කිරීමට ප්‍රමාණවත් දැයි පරීක්ෂා කර, ඉන්පසු ක්ෂේත්‍ර කියවයි.

### TCP හුවමාරුව සහ ගොනු යැවීම

- `tcp` විශේෂය ආරම්භ කළ පසු, `MacDriver` `TcpDriver` සිදු කරයි: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` සහ `tcp_shutdown`.
- `tcp_connect_with` ප්‍රමුඛතාවයෙන් `connectx` ක්‍රියාත්මක කර පළමු දත්තපත්‍රය SYN සමග යවයි; න්‍යෂ්ත්‍රය මෙම කතුවරත්වය ප්‍රතික්ෂේපය කරන විට සාමාන්‍ය `connect` එකට යවීමට ආපසු යයි. ස්වයංක්‍රීය සම්බන්ධතාව සම්පූර්ණ වූ පසු `SO_ERROR` මගින් සාර්ථකත්වය සහ ප්‍රතික්ෂේපය වෙන් කරයි.
- දෛශික හුවමාරුව `readv` සහ `writev` භාවිතා කරයි; `iovec` 16 ක් තුළ ස්ටැකයේ තබන අතර, ඉක්මනා විට ඉන්පසු මතක තලයට යවන අතර `IOV_MAX` සීමාවට භාග වේ. Darwin හි `tcp_send_zc` ශුන්‍ය-පිණිපත් පුරවුවක් නොමැති අතර, `tcp_send` සමානයි.
- `tcp_recv_managed` සූදානම් ප්‍රතිච්ඡා මගින් ගෙන යන බයිට ඉඟි කියවයි, අවශ්‍ය විට `FIONREAD` සහ `MSG_PEEK` එකක් මගින් නැවත පරීක්ෂා කර, ඉඟි අනුව කුඩාම ආකාරයේ ආවරණය ඒකකය භාදිනා කරයි; ඉඟි නොපවතින විට ආවරණය ඒකකය ආපසු දෙනුය සහ නැවත නින්දට යයි.
- `fs` සහ `tcp` එකවර ආරම්භ කළ විට, `MacDriver::send_file_fd` සහ `SendFileDriver::send_file_raw` `sendfile` මගින් ගොනු පරාසය ඉදිරිට ගෙනයයි. න්‍යෂ්ත්‍රය `EAGAIN` හෝ සංඥා බුද්ධායේදී ද මුල්ලෙන් ඉදිරියට ගිය බයිට සංඛ්‍යාව ලියන අතර, චක්‍රය ඊට අනුව විස්තාරය ඉදිරිට ගෙන යයි; ශුන්‍ය දිග ඉල්ලීම් කතුවරත්වයට පෙර ප්‍රජාතව ආපසු දෙනුය.

### UDP බැඳුම් සහ ECN

`udp` විශේෂය ආරම්භ කළ යුතුයි.

- `MacDriver` `UdpDriver` සිදු කරයි, සමකාලීන සැකසුම් (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ස්වයංක්‍රීය තනි දත්තපත්‍රය සහ බැඳුම් හුවමාරුව (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) සහ අහ්ලේප ඉක්මන් පුරවුව (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ඇතුළත්.
- තනි බැඳුම් උපරිමය දත්තපත්‍ර 64. `recvmsg_x` සහ `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` මගින් මුල් භාවිතයේදී විවිච්ඡේදනය කර ක්‍රියාවලිය අනුව කැෂ් කරයි; ලාභ නොමැති හෝ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ප්‍රතිලාභය ලබා දෙන විට දත්තපත්‍රය අනුව `recvmsg` සහ `sendmsg` ට ආපසු යයි. අපරිමාණ ගොඩනැගීමේදී `HIO_MAC_UDP_NO_MSG_X` සකසා ආපසු පුරවුව අගයට පෙළඹවිය හැක.
- `MsghdrX` XNU හි `struct msghdr_x` ආකාරයෙන් දර්ශනා කරයි, සංරචක කාලයේ දර්ශනයන් මූලික `msghdr` හි එක එක ක්ෂේත්‍ර විස්තාරය සහ සම්පූර්ණ ප්‍රමාණය, පෙළපත් මෙම ව්‍යුහයට තහනම් කරයි.
- ලබාගන්නා පැති ට `IP_RECVTOS` හෝ `IPV6_RECVTCLASS` මගින් එක එක දත්තපත්‍රයේ තරල සඟරය කියවයි, පහළ අංක දෙක ECN කේත ලෙස ගනී; `set_tos_ecn` `IP_TOS` සහ `IPV6_TCLASS` වෙන්වෙන් ලිවේ.
- සම්බන්ධ සොකට් සඳහා බැඳුම් යැවීම මුලින්ම `getpeername` මගින් අද්‍රිත පැති කියවා එක එක දත්තපත්‍රය සමඟ සංසන්දනය කරයි, නොසමාන වූ විට `EISCONN` අභ්‍යන්තරය වාර්තා කරයි, `sendmsg_x` සම්බන්ධතා ඉක්මන් පුරවුවේ සරලව ඉලක්ක ලිපිනය නොවට්ටුවන වාසිය බේරයි.
- `set_gro` ඉල්ලීම පිළිගන්නත් එකතු කිරීම සිදු නොකරයි, `gso_max_seg` 1 ප්‍රතිලාභය ලබා දේ; `udp_send_gso` එක එක කොටස ස්වාධීන දත්තපත්‍රයක් ලෙස බැඳුම් කතුවරත්වයට දෙනුය.

### Unix භූමි සොකට්

`uds` විශේෂය ආරම්භ කළ යුතුයි.

- `MacDriver` `UdsDriver` සිදු කරයි, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` සහ `uds_shutdown` ලබා දේ.
- මාර්ගය හිස් නොවන ගොනු පද්ධති මාර්ගයක් විය යුතුයි: මුල් බයිට NUL වන අපූරු නාම ප්‍රතික්ෂේප වන අතර, අභ්‍යන්තර NUL සහ මාර්ගය සහ අවසාන NUL `sun_path` හි දිගේ ආවරණය නොවන විට ද දෝෂයක් වාර්තා වේ; කේතකරණයේදී `sun_len` ලිවන අතර, දිග ලිපිනය භූමිය, මාර්ගය සහ අවසාන NUL ආවරණය කරයි.
- `uds_bind` `EADDRINUSE` අභිමුඛ වූ විට මුලින්ම දත්තපත්‍ර ප්‍රෝෂයකින් මෙම මාර්ගයට සම්බන්ධ වේ: තවමත් සොකට් ගොනුවක් ලෙස පවතින සහ `ECONNREFUSED` ප්‍රතිලාභය ලබා දෙන පුරාණ ආයාදනය ඉවත් කර නැවත උත්සාහ කරන අතර, සක්‍රීය ශ්‍රවකයා, සාමාන්‍ය ගොනුව, අංශකය සහ සංකේත සබඳතාව මුල් තත්ත්වයේ පවතී.

### ගොනු ක්‍රියාදාම සහ ඩිස්ක් ආවරණය

`fs` විශේෂය ආරම්භ කළ යුතුයි.

- `MacFile` `raw_fd`, `AsRawFd` සහ `Debug` ලබා දේ. විස්තාරකය `Rc<OwnedFd>` ලෙස ගබඩා කරන අතර, ප්‍රගතියේ ක්‍රියාදාම තමන්ගේ ඛණ්ඩනය රඳි කරන අතර, future එක අවලංගු කර හැන්ඩ්ල් ඉවත් කළ පසු ද අවසාන ටිකිනු වූ අය විසින් වැසේ.
- `FsPool` `MacDriver::fs_pool` මගින් අවශ්‍ය විට ආරම්භ වේ. `submit` `FsFuture` ප්‍රතිලාභය ලබා දෙන අතර, `submit_batch` ඉන්පුට් අනුපිළිවෙලට රඳින `Vec<FsFuture<R>>` ප්‍රතිලාභය ලබා දේ, ඒවායේ ප්‍රතිලාභය `(FsOutcome, R)` වේ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` සහ `worker_qos` නිරීක්ෂණය සඳහා භාවිතා වේ.
- `FsOp` `nop`, `callback` සහ කතුවරයා විසින් විස්තාරකය සහ පුස්තකාල දිවිමතිය සහතික කළ යුතු අපිළිගැනීම් සංවර්ධක `read_at`, `write_at` ලබා දේ. future එක මුල් ප්‍රගමයේ ඉවත් වූ විට වළල් ස්ථානය අවලංගු කිරීමේ ප්‍රතිරූපය අනුව අකුරු කරන අතර, ඉවත් කරන ලද පූර්ණෝක්තිය ස්ථානයට යන අතර, මූලික ඉන්ද්‍රය සම්පූර්ණතාව ප්‍රතිච්ඡා නිවැරදි කරන විට නිදහස් කරයි.
- මූලික සහ ක්‍රියාකාරී ඉන්ද්‍ර අතර 256 ස්ථාන තනි-ප්‍රයෝජක හරස්-ප්‍රයෝජක වළල් දෙකක් ඇති අතර, දර්ශක දෙක එකින් එක 128 බයිට කැෂ් පේළියක් හෙළයි; ක්‍රියාකාරී ඉන්ද්‍ර නින්දට පෙර සහ මූලික ඉන්ද්‍ර බෙල් කතුවරත්වයට පෙර දෙපැත්තම `SeqCst` පහුරක් ක්‍රියාත්මක කරයි, ARM64 හි ගබඩාව සහ අදිනීම් නැවත සකස් කිරීමෙන් සූදානම් කිරීම නැතිවී යාම වළක්වයි. ක්‍රියාකාරී ඉන්ද්‍රය ක්‍රියාදාම panic එකක් අල්ලා දෝෂ සම්පූර්ණතාවය නිකුත් කරයි, වළල් ස්ථානය සදහටම නැතිවී යාම වළක්වයි.
- `MacDriver` `FsDriver` ක්‍රියාත්මක කරයි: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, පෙළඹ `file_drop`, එසේම `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin හි `O_DIRECT` නොමැති අතර, `direct_supported` සත්‍යය ප්‍රතිලාභය ලබා දේ, විවෘත කිරීමේදී `F_NOCACHE` මගින් එම විස්තාරකයේ ඒකායුක්ත පුස්තකාල කැෂ් වැසේ; මෙම ඉඟිය ප්‍රතික්ෂේප කිරීම විවෘත කිරීම අසාර්ථක කෙරයි; `no_cache` කැෂ් වැසීමට උත්සාහ පමණක් කරයි. සාමාන්‍ය කියවීම සහ ලිවීම `pread` සහ `pwrite` මගින් වෙන වෙනම ක්‍රියාකාරී ඉන්ද්‍රවලට ඉහිනි, තනි දිග `i32::MAX` ඉ
- `file_sync` හි `SyncMode::Data` සහ `SyncMode::Barrier` `F_BARRIERFSYNC` භාවිතා කරන අතර, `SyncMode::Full` `F_FULLFSYNC` භාවිතා කරයි; ප්‍රාසාරණය අදාළ අවධානය අසමත් වන විට `fsync` ට ආපසු යයි. `fs_sync_dir` `O_DIRECTORY` මගින් අංශකය විවෘත කර අනතුරුව `F_FULLFSYNC` ක්‍රියාත්මක කරයි.
- `file_alloc` `F_PREALLOCATE` සහ `F_PEOFPOSMODE` මගින් ඉලක්ක අවසානයට සුදුසු අවකාශය වෙන් කරන අතර, මුලින්ම සැඳෑම්තාවය ඉල්ලන අතර, අසාර්ථක වූ විට සැඳෑම්තාවය ඉවත් කර නැවත උත්සාහ කරයි; `file_advise` `F_RDAHEAD` මගින් අනුපිළිවෙල පූර්ව-කියවීම සක්‍රීය/නිෂ්ක්‍රීය කරන අතර, `Advise::DontNeed` සෘජුව ප්‍රතිලාභය ලබා දේ.

### macOS නොවන හරස්-ගොඩනැගීම

macOS නොවන ඉලක්කවල ද්‍රවියා, ජාල සහ ගොනු මොඩියුල නොසංරචනය වන අතර, `MacError` සහ `From<MacError> for io::Error` පමණක් ප්‍රවේශ කරන අතර, `platform` මොඩියුලය ද නොපවතී. මුල් පෘෂ්ඨයේ වැඩ භූමිය එබැවින් Linux, Windows ආදී පරිසරවල හරස්-පිරිවිත සංරචනය සහ පරීක්ෂණ සම්පූර්ණ කළ හැක.
