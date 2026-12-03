# hio_mac

Ang macOS backend ng hio runtime, na direktong inimplementa batay sa `kevent64` interface ng `kqueue`, na nag-aalok ng topology at quality-of-service management, cross-thread na pagbangon, cache ng socket readiness, TCP, UDP, Unix domain sockets, at file pool na inilalaro nang on-demand sa single-core na execution loop.

Walang `eventfd` ang macOS, at hindi rin maaaring magpatupad ng asynchronous submit sa mga socket. Ginagamit ng `hio_mac` isang `kqueue` descriptor bilang carrier ng loop; ang submit, harvest, at wake lahat ay naka-converge sa iisang path; ang ordinaryong files ay hindi madribyo ng `kqueue`, kaya inihahandog ito sa file pool thread na inilalaro nang on-demand.

## Pangunahing katangian

- Single-descriptor event loop: isang `kqueue` ang ginagamit para sa submission, reaping, at wakeup; ang mga pagbabago ay ipinapadala sa kernel nang batch na 128 bawat isa at binabasa ang `EV_ERROR` na tugon, at ang pinakamataas na event batch ay 128 din.
- Edge-triggered readiness: sa unang pag-adopt, inii-stash ang `EVFILT_READ` at `EVFILT_WRITE` (`EV_CLEAR`), kasama ang susunod na `submit_wait` na batch-submitted ang registration, at sa steady-state na send/receive ay hindi na ipinapadala ang mga pagbabago; ang handle wrapper ay kinakalingan ng shared engine na `hio_reactor::Sock`, direkta sa `Rc<SockReady>` single-core cache, lock-free ang hot path. Matagumpay ang submit, direktang isinusulat ang `set_registered(true)` batay sa consumed prefix, hindi na ide-decode ang `udata` ni i-lookup ang table, at ang marking overhead ng paired filter ay independent sa haba ng pagbabago; ang consumed prefix ay inaadvance ng `change_head` cursor, hindi na inaayos ang tail. Kapag tinutukoy ang prefix sa gitna ng pair, nananatiling pending ang pair at iniiwanan lamang ang consumed count; ang pag-release ng socket ay nagpapatag ng tombstone sa kanyang mga pagbabago lamang at inaaalala ang kausap na pending items, at ang tail ay isang beses na i-compress sa susunod na submit, hindi na na-a-reorder ang ibang indices bawat socket.
- Partitioned na delayed release: kapag inasara ang loop na kinukuhang descriptor, ang mga release items ay ginagroup at inilalagay sa queue ayon sa kanyang loop; bawat round ay tinatanggap lamang ang group ng sarili nitong loop, hindi kasali ang mga pending release items ng ibang loop sa pag-scan, at ang mga group ng nawala nang loop ay isang beses na ire-release ng kasalukuyang thread bago ang kernel completion.
- Adaptive na base page at alignment: ang batch buffer ng `getattrlistbulk` ay rounded up batay sa `hio_buf::page_byte()`, at ang volume info ay bumabalik sa base page kapag hindi inuulat ng `statfs` ang block size; ang `F_PREALLOCATE` interval ay rounded up batay sa `hio_buf::io_align()` (base page na hindi mas mababa sa 4 KiB), at hindi na tinitingnan ang 4 KiB bilang page size ng Apple Silicon.
- Cross-thread wakeup: hawak ng `MacWake` ang shared awake flag at ang nakarehistrong `EVFILT_USER`; habang tumatakbo ang target loop, binabago lamang ang flag, at kapag natutulog o malapit nang matulog ang target, doon lamang pumapasok sa kernel gamit ang `NOTE_TRIGGER`.
- QoS placement: pinapalitan ng `MacTopo` ang perf at efficiency cores mula sa `hw.perflevel*`, sa pag-place ay inu-set ang `pthread` QoS class, at idinadagdag ang Mach cache affinity hint; ang event loop ay kumuha ng `QOS_CLASS_USER_INTERACTIVE`, ang blocking worker threads ay maaaring kumuha ng `QOS_CLASS_UTILITY` sa pamamagitan ng `background_worker_init`, at kapag tinanggihan ng kernel ay inaangkin lamang ang inherited class; ang worker class ng disk pool ay sariling tinutukoy ng `hio_fsblock`.
- Optional disk pool: ang `hio_fsblock::FsPool` ay nagsisimula sa unang file operation, ang worker threads ay nakatira sa performance cores na may `QOS_CLASS_USER_INITIATED`, upang maiwasan ang synchronous burst na magbayad ng cross-cluster na wake latency; ang core at worker threads ay nakikipag-ugnayan sa dalawang 128-byte aligned na single-producer single-consumer rings, ang ring slots ay limitado sa isang cache line (`FsOp` ≤ 48 bytes, `SubJob` at `DoneJob` ≤ 64 bytes), at ang mga idle na `OpenPath` at `IovSet` boxes ay ibinabalik sa pool para sa pag-reuse.
- Synchronous deconstruction: Ang `Drop` ng `MacFile` at `MacSock` ay direktang naglalagay ng descriptor at readiness registration sa calling thread gamit ang default `file_drop` / `sock_drop`, walang task allocation, at hindi nakadepende sa pag-operate ng loop.
- Orthogonal na feature slices: ang `net`, `tcp`, `udp`, `uds`, at `fs` ay may kanya-kanyang gating, at ipinapasok ang kaukulang primitive kapag kailangan.

## Feature gating

| Pangalan ng Katangian | Kasamang Naibubukas | Bagong Kakayahan |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Default na walang feature | Wala       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Wala       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, shared readiness table ng `hio_reactor`                    |
| `tcp` | `net` | Implementasyon ng `TcpDriver`, pagbuo ng koneksyon gamit ang `connectx`, vector I/O, managed packet reception ayon sa hint ng `kevent64_s::data` |
| `udp` | `net` | Implementasyon ng `UdpDriver`, batch I/O ng 64 na pakete, ECN send/receive, pag-verify ng destinasyon ng konektadong soket |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomikong pagpapasa ng maraming handle gamit ang `SCM_RIGHTS`) |
| `fs`       | Wala       | `MacFile`, `FsOp`/`FsPool` ng `hio_fsblock`, buong asynchronous file at `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Wala | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) at `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Wala | `ShmDriver` at `MacShm` (`shm_open` + `mmap`) |
| `proc` | Wala | `ProcSpawnDriver` (whitelist inheritance ng `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Wala | `TtyDriver` at `MacRawGuard` |
| `signal` | Wala | `SignalDriver` at `MacSignal` (`EVFILT_SIGNAL`) |

Kapag sabay na binuksan ang `fs` at `tcp`, karagdagang ipinapatupad ng `MacDriver` ang `SendFileDriver`, at ipinapadala ang file range sa socket sa pamamagitan ng Darwin `sendfile`.

## Layout ng file

- `src/lib.rs`: organisasyon ng module, feature gating, at mga public export sa crate root.
- `src/tune.rs`: platform-agnostic na pure derivation: QoS class mapping, wait timeout rounding base sa tick, `io_align` interval rounding at probe fallback, maaaring i-unit-test sa non-Darwin host.
- `src/topo.rs`: `MacTopo` topology parsing at QoS placement, base page at low-power probing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: shared awake flag at implementasyon ng wakeup gamit ang `EVFILT_USER` na `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` at `kevent64` event loop, shared readiness state na `ReactorInner`; ang staging list ay gumagamit ng `change_head` cursor at tombstone marking upang maiwasan ang per-socket na pag-aayos, ang auxiliary drain registration ay nagre-reuse ng `hio_posix::aux`.
- `src/watch.rs`: implementasyon ng `WatchDriver` para sa directory, process exit at bare descriptor monitoring; ang slot table ay nagre-reuse ng `hio_slab::GenSlab`, ang watch token ay panatilihin ang high-bit na watch marker.
- `src/net.rs`: implementasyon ng `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, at forwarding ng `NetDriver` / `NetStdDriver` papuntang shared engine.
- `src/tcp.rs`: `TcpDriver` forwarding, `connectx` na pagkakonekta, `sendfile` at `writev` scatter send ng `StreamVecHost`.
- `src/udp.rs`: `UdpDriver` forwarding at `recvmsg_x`/`sendmsg_x` batch processing ng `UdpBatchHost` kasama ang per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; ang Unix domain addresses, binding at stale path reclamation ay nagbibigay ang shared engine at `hio_posix::uds`.
- `src/fs.rs`: opaque na `MacFile` handle, `FsBlockHost` binding, `FsDriver` at `SendFileDriver` forwarding; ang `file_alloc` ay ina-align ang interval base sa `io_align` bago ipasa sa disk pool, ang disk pool at generic file operations ay galing sa `hio_fsblock`, ang POSIX file utilities ay galing sa `hio_posix`.
- `src/fs_bulk.rs`: `getattrlistbulk` batch scan at volume info read ng `FsBulkDirDriver`; ang batch buffer ay rounded up base sa base page.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mount table snapshot at diff merge (nagre-reuse ng `hio_trait::diff_mount_li`, ang remaining at total capacity changes ay hindi binibilang bilang remount); ang handle slots ay nagre-reuse ng `hio_slab::GenSlab`, kapag walang volume block size ay bumabalik sa `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demo ng cross-thread wakeup, auxiliary drain, staged submission, at idle reclamation.

## Paggamit at interface

Ang sumusunod na kumpleto at matatakbo na halimbawa ay tumutugma sa `examples/wake_cancel.rs`:

```rust
//! Cross-thread na pagbangon, auxiliary drain, at staged submission sa iisang macOS event loop.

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

  /// Oras na pinapayagan ang sender na gumana.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval sa pagitan ng dalawang wake ng sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Maikling wait ceiling upang tapusin ang demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Bili ng mga entry na i-push ng producer bawat wake.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source na ini-drain ng loop bago at pagkatapos ng bawat wait.
  struct DrainHook {
    /// Bili ng mga entry na inilabas na ng producer pero hindi pa pinagkaloob ng loop.
    pending: Arc<AtomicUsize>,
    /// Bili ng mga entry na pinagkaloob ng hook na ito sa loob ng lifetime ng loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Pagtakbo ng demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Hindi ma-pin ng macOS ang thread id, kaya sa placement ay inaangkin lamang ang QoS class ng napiling core,
    // at idinadagdag ang Mach cache affinity hint sa tabi nito.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Kinukuha lamang ng loop ang weak reference, ang source ang sariling tagapangasiwa ng sariling lifecycle.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ang ordinaryong OS thread ay hindi humahawak ng loop, kaya tinataas lamang ang wake count,
    // at inipush ang gawain para sa auxiliary drain.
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
    // Ang mga wake na dumating bago ang loop ay muling naka-reset sa idle, ay magpapa-trigger lamang ng susunod na round na walang kernel events,
    // isang non-blocking scan, kaya ang sender ay patuloy na nag-wake hangga't tunay na na-harvest ang isang wake event.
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

    // Ang base build ay walang inii-stash na kernel changes, kaya ang flush ay walang ipinasa.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ang bounded wait ay babalik pa rin pagkatapos mag-expire ang timer kahit hindi pa nakompleto.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Ang idle reclamation ay nagpapalaya ng mga buffer na natira mula sa naka-drain na burst.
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

### Base driver at cross-thread wakeup

- Ginagawa ng `MacPlatform` ang `Platform`, ang `probe_topo` ay nagaalik ng `MacTopo`, ang `new_driver` ay lumilikha ng `Rc<MacDriver>` na nakabound sa kasalukuyang thread at cross-thread na `MacWake`, at pinagbabasag na ito ang kasalukuyang thread bilang `QOS_CLASS_USER_INTERACTIVE`. Ang `MacDriver::new` ay ekwibalenteng gamit; ang `new_with_tick` ay tumatanggap direktang wait tick.
- Ginagawa ng `MacDriver` ang `IoDriver`, nag-aalok ng `flush_submit`, `submit_wait`, `reclaim_idle`, at `local_wake`. Ang `submit_wait(None)` ay naghihintay ng completion, wake, o signal; ang `Some(d)` ay nag-limit ng duration ng wait; pagkatapos mag-install ng tick, ang non-zero wait ay rounded up sa tick na iyan, ang walang tick o zero wait ay nananatili sa orihinal na duration, at ang timeouts na lumampas sa `i32::MAX` seconds ay ma-truncate.
- May `cfg` pa rin ang `MacDriver`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, at `register_aux_drain`. Kapag na-enable ang `net`, nag-aalok ng `ready_live_cnt` at `ready_seg_cnt`; kapag na-enable ang `fs`, nag-aalok ng `fs_pool_started` at `fs_pool`.
- Ang `AuxDrain::drain` ay nagbabalik ng bilang ng entry na naproseso sa round na ito. Ang `submit_wait` ay nagda-drain ng mga rehistradong source nang isang beses bago matulog at muli pagkatapos bumalik, kaya ang mga entry na itinulak ng core thread ay hindi kailangang maghintay ng timer, at ang mga entry na itinulak ng ibang thread ay dumarating kasama ng wakeup.
- Ipinapatupad ng `MacWake` ang `RemoteWake`; maaaring tawagin ang `wake` sa anumang thread. Kapag sarado na ang handle, nagiging no-op ang pagtawag; habang tumatakbo ang target loop, itinatakda lamang ang shared flag, at kapag idle ang target, doon lamang ito nagti-trigger ng `EVFILT_USER`.

### Topology probing at clock

- Ipinapatupad ng `MacTopo` ang `Topology`; binabasa nito ang `hw.nperflevels` at `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; minamarkahan ang level zero bilang performance cores at ang iba pa bilang efficiency cores; kapag wala ang tree na ito, bumabalik ito sa `hw.logicalcpu`, `hw.ncpu`, at `hw.physicalcpu`.
- Ang `pin_current` ay nagtatakda ng `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` ayon sa uri ng core, at nagsusulat ng cache affinity tag gamit ang `thread_affinity_policy`; ang `pin_verify` ay binabasa pabalik ang affinity policy, at kapag hindi sinusuportahan ng kernel ang query, ginagamit na lang ang quality-of-service hint ng thread na ito.
- Ang `probe_page_byte` ay unahing mabasa ang `hw.pagesize`, kung nabigo ay bumabalik sa `hio_buf::page_byte()`, tapos sa 4 KiB; ang `probe_low_power` ay binabasa lamang ang `HIO_LOW_POWER`, kapag wala o `0` ay `false`, at hindi na-accidentally ma-enable ang busy-polling dahil sa probe failure.
- Pinagsasama ng `profile_env` ang base page, low-power, at preset bilang `ProfileEnv`; walang NUMA at cgroup ang macOS, ang dalawa ay naka-off.
- Ang `background_worker_init` ay maaaring direktang ipasa sa `hio_exec::BlockingCfg::with_worker_init`; sa paglikha ng `MacDriver`, ang iisang primitive na ito ay ginagamit upang i-set ang kasalukuyang thread sa interactive class. Pagsama ay gumagamit ng `pthread_set_qos_class_np` upang i-set ang kasalukuyang thread, kapag nabigo ay inaangkin lamang ang inherited class.
- Ipinapatupad ng `MacClock` ang `Clock`; parehong binabasa ng `now_ns` at `mono_now_ns` ang `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ang clock na ito ay ibinibigay ng commpage, hindi pumapasok sa system call ang sampling, at nananatiling monotonic sa buong lifecycle ng process.
- Ang `platform` module ay umiiral lamang sa macOS build, at laging true ang `IS_NATIVE`.

### Mga hardware-adaptive na tier

- Ang page size ay batay sa `hw.pagesize`, ang `io_align` ay `max(4 KiB, page_byte)`; ang 16 KiB pages ng Apple Silicon ay nanghihiganti nang sabay sa direct I/O buffers at preallocation intervals.
- Ang event loop ay default na panatilihin ang exact wait ng caller; kapag may non-zero tick na inipapasang `new_with_tick`, ang bounded timeout ay rounded up sa tick na iyan, ang zero timeout ay isang beses lamang na non-blocking scan.
- Ang P/E cores ay tinutukoy ng `hw.perflevel*`, kapag wala ay lahat ay bumabalik sa performance cores; ang event loop ay kumuha ng interactive class, ang blocking threads ay maaaring i-install ang utility class, ang setting ay maaaring mag-fail nang ligtas sa runtime, at ang mga thread na may existing na core binding ay panatilihin ang kanilang core class.
- Ang low-power ay inideklara ng launcher sa pamamagitan ng `HIO_LOW_POWER` (non-empty at hindi `0` ay na-enable); pagkatapos i-set, ang runtime ay pinipilit ang `Interrupt` at pinapatay ang NAPI, hindi nag-gu-guess ang macOS backend ng battery state.

### Pangkalahatang socket at buffer

Kailangang buksan ang `net` feature.

- Ang `UnboundSock` ay nagbabalot ng descriptor na hindi pa kabilang sa isang loop, nagpapatupad ng `AsRawFd` at `AsFd`, maaaring tingnan ang protocol family at type gamit ang `domain` at `sock_type`, at naililipat ito nang by value sa pagitan ng mga core.
- Ang `MacSock` ay socket na inampon na ng loop, at nagbibigay ng `raw_fd`, `domain`, `sock_type`, at `AsRawFd`. Hindi maaaring ipasa sa ibang thread ang type na ito, at ibinabalik ang readiness slot kapag na-drop ito.
- Ang `MacBufPool` at `MacManagedBuf` ay type aliases para sa `hio_buf::ManagedBufPool` at `ManagedBuf` na may parehong implementasyon sa iba pang backend. Ang pool ay nag-aalok ng `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, at `mapped_byte_cnt`; ang buffer ay nag-aalok ng `len`, `cap`, `is_empty`, `class`, `as_slice`, at ginagawa ang `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, at `SetLen`.
- Implementado ng `MacDriver` ang `NetDriver`, nagbibigay ng `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, at default na `sock_drop`. Ang bawat bagong descriptor ay ipinatupad na non-blocking, `FD_CLOEXEC`, at `SO_NOSIGPIPE`; ayon sa `SockCfg`, inilapat ang address reuse, `TCP_NODELAY`, I/O buffers, at `IPV6_V6ONLY`.
- Ang address encoding ay nagsusulat sa `sin_len` o `sin6_len`; kapag nagde-decode, sinusuri muna kung sapat ang haba upang masakop ang address family at ang katumbas na variant, bago basahin ang mga field.

### TCP transport at send-file

- Kapag binuksan ang `tcp` feature, ipinapatupad ng `MacDriver` ang `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, at `tcp_shutdown`.
- Inuuna ng `tcp_connect_with` ang pagtawag sa `connectx` at ipinapadala ang unang packet kasama ng SYN; kapag tinanggihan ng kernel ang call na ito, babalik ito sa ordinaryong `connect` at send. Pagkatapos ng asynchronous na pagbuo ng koneksyon, ginagamit ang `SO_ERROR` upang makilala ang tagumpay at pagtanggi.
- Gumagamit ang vectored send/recv ng `readv` at `writev`; hanggang 16 na `iovec` ang inilalagay sa stack, at kapag lumampas ay inililipat sa heap at nililimitahan ng `IOV_MAX`. Walang zero-copy path ang `tcp_send_zc` sa Darwin, kaya kapareho ito ng `tcp_send`.
- Binabasa ng `tcp_recv_managed` ang byte hint na dala ng readiness event, at kung kailangan ay nagbe-verify gamit ang `FIONREAD` at isang `MSG_PEEK`, pagkatapos ay nanghihiram ng pinakamaliit na pool block ayon sa hint; kapag hindi natuloy ang hint, ibinabalik ang pool block at natutulog muli.
- Kapag parehong `fs` at `tcp` ay na-enable, ang `MacDriver::send_file_fd` at `SendFileDriver::send_file_raw` ay gumagamit ng `sendfile` upang ilipat ang file intervals. Ang kernel ay nakakapag-write rin ng advanced byte count sa `EAGAIN` o signal interruption, at base nito ang loop na i-advance ang offset; ang zero-length requests ay diret na nagaalik bago ang call, at ang non-streaming sockets ay nagpapag-notice ng `InvalidInput`.

### UDP batch processing at ECN

Kailangang buksan ang `udp` feature.

- Ipinapatupad ng `MacDriver` ang `UdpDriver`, kabilang ang synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronous single-packet at batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), at non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang upper limit ng iisang batch ay 64 datagrams. Ang `recvmsg_x` at `sendmsg_x` ay na-resolve sa pamamagitan ng `dlsym(RTLD_DEFAULT, ...)` sa unang paggamit at in-cache per process; kapag walang symbol o nagaalik ng `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, per-packet fallback sa `recvmsg` at `sendmsg`. Sa debug builds, ang pag-set ng `HIO_MAC_UDP_NO_MSG_X` ay pumipilit ng fallback path, ang variable ay basahin ng isang beses per process.
- Ang `udp_send_connected` at `try_send_connected` ay naglalarawan ng destination address sa connected sockets, upang maiwasan ang XNU na tumanggi sa explicit address gamit ang `EISCONN`.
- Ang `MsghdrX` ay idineklara ayon sa `struct msghdr_x` ng XNU; ang compile-time assertions ay nagpi-pin sa offset ng bawat field, size, at alignment ng public `msghdr` sa structure na iyon.
- Binabasa ng receive side ang traffic class ng bawat packet sa pamamagitan ng `IP_RECVTOS` o `IPV6_RECVTCLASS`, at kinukuha ang mababang dalawang bit bilang ECN codepoint; isinusulat ng `set_tos_ecn` ang `IP_TOS` at `IPV6_TCLASS` nang hiwalay.
- Para sa batch na pag-send sa connected socket, binabasa muna ang peer gamit ang `getpeername` at inihahambing bawat packet; kapag hindi tumugma, iniuulat ang `EISCONN`, upang maiwasang tahimik na balewalain ng `sendmsg_x` ang destinasyon sa connected fast path.
- Tinatanggap ng `set_gro` ang request ngunit hindi nagsasagawa ng coalescing; nagbabalik ng 1 ang `gso_max_seg`; ipinapasa ng `udp_send_gso` ang bawat segment bilang hiwalay na datagram sa batch call.

### Unix domain socket

Kailangang buksan ang `uds` feature.

- Ipinapatupad ng `MacDriver` ang `UdsDriver`, at nagbibigay ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, at `uds_shutdown`.
- Ang path ay dapat non-empty na filesystem path: tinatanggihan ang abstract name na ang unang byte ay NUL; nagkakamali rin kapag may internal NUL, o kapag ang path kasama ang trailing NUL ay hindi kasya sa haba ng `sun_path`; kapag nag-encode, isinusulat ang `sun_len`, at ang haba ay sumasaklaw sa address family, path, at trailing NUL.
- Kapag nakatagpo ng `EADDRINUSE` ang `uds_bind`, muna itong kumokonekta sa path gamit ang datagram probe: tanging stale na entry na socket file pa rin at nagbabalik ng `ECONNREFUSED` ang tatanggalin at susubukang muli; ang aktibong listener, ordinaryong file, directory, at symlink ay mananatiling gayon.

### Delayed release ng mga listening handles

- Ang mga handles ng directory at mount monitoring na naga-destruct kapag kinuha ang loop state, ay ipinapasa ang slots at descriptors sa thread-local na delayed queue, at pinapatay sa susunod na `submit_wait`; ang descriptor ay panatiling bukas hanggang sa mag-completion ang `EV_DELETE`, upang maiwasan ang pag-delete na gumagamit ng bagong monitor na may iisang descriptor number.
- Kapag walang laman ang socket release queue, tinatawas ang weak-reference demote at owner comparison, at hindi na nagbabayad ang idle rounds ng overhead na ito.

### File operations at disk pool

Kailangang buksan ang `fs` feature.

- Ang `MacFile` ay nagbibigay ng `raw_fd`, `AsRawFd`, at `Debug`. Ang descriptor ay iniimbak bilang `Rc<OwnedFd>`; ang mga in-flight operation ay may sariling clone, at kapag kinansela ang future at itinapon ang handle, ang huling may hawak pa rin ang magsasara nito.
- Ang `hio_fsblock::FsPool` ay inilalaro nang on-demand ng `MacDriver::fs_pool`. Ang `submit` ay nagaalik ng `FsFuture`, ang `submit_batch` ay nagaalik ng `Vec<FsFuture<R>>` na ayon sa input order, at ang outputs nito ay lahat ay `(FsOutcome, R)`; ang `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, at `worker_qos` ay para sa observation.
- Ang `FsOp` ay nagbibigay ng `nop`, `callback`, at ng mga unsafe constructor na `read_at` at `write_at` na nangangailangan sa caller na panatilihing buhay ang descriptor at buffer. Kapag maagang itinapon ang future, short-circuit ito gamit ang cancel flag ng ring slot; ang inabandunang payload ay pumaparada sa tabi ng slot at pinapalaya ng core thread kapag dinara-drain ang completion events.
- Dalawang 256-slot na single-producer single-consumer ring ang nasa pagitan ng core at worker thread; ang dalawang index ay nakaupo sa tig-isang 128-byte cache line; parehong nagsasagawa ng `SeqCst` fence ang worker thread bago matulog at ang core thread bago kumatok sa bell, upang maiwasang mawala ang wakeup dahil sa pagre-reorder ng store at load sa ARM64. Sinasalo ng worker thread ang panic mula sa operation at naglalathala ng error completion, upang maiwasang permanenteng mawala ang ring slot.
- Ginagawa ng `MacDriver` ang `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Walang `O_DIRECT` ang Darwin, ang `Cap::direct_io` ay to, sa pagbuka ay ginagamit ang `F_NOCACHE` upang patayin ang unified buffer cache ng descriptor na iyan, kapag tinanggihan ang hint ay gagaguha ang open; ang `no_cache` ay best-effort lamang na patayin ang cache. Ang ordinaryong reads at writes ay ginagamit ang `pread` at `pwrite` na ipinagkatiwala sa worker threads, ang single length ay hindi lumalampas sa `i32::MAX`; ang mga handle na may `O_APPEND` ay lumalipat sa `write`, dahil tinatapon ng XNU ang append semantics sa `pwrite`.
- Ang `SyncMode::Data` at `SyncMode::Barrier` ng `file_sync` ay dumadaan sa `F_BARRIERFSYNC`; ang `SyncMode::Full` ay sa `F_FULLFSYNC`; kapag hindi sinusuportahan ng volume ang kaukulang command, bumabalik ito sa `fsync`. Binubuksan ng `fs_sync_dir` ang directory gamit ang `O_DIRECTORY` at pagkatapos ay nagsasagawa ng `F_FULLFSYNC`.
- Ang `file_alloc` ay unahing rounded up ang `[off, off + len)` base sa `io_align`, tapos ginagamit ang `F_PREALLOCATE` at `F_PEOFPOSMODE` upang i-reserve hanggang sa dulo ng target, una ay nangangailangan ng contiguity, pagkabigo ay tinatanggal ang contiguity at inulit; kapag lumalampas ang rounding sa `i64::MAX` ay panatilihin ang orihinal na interval para sa range check na hatahanin, ang requests na orihing out-of-bounds ay nagaalik ng invalid input, walang wraparound.
- Ang mga descriptors na binuksan gamit ang `F_NOCACHE` ay hindi lumalawak sa unified cache, ang read/write buffers at file intervals ay dapat nasa `io_align` boundaries; ang buffer side ay ginagawa ng `hio_buf::AlignedBuf`, ang `file_advise` ay gumagamit ng `F_RDAHEAD` upang i-toggle ang sequential pre-read, ang `Advise::DontNeed` ay diret na nagaalik.

### Non-macOS cross build

Sa non-macOS targets, hindi na-iincompile ang driver, network, at file modules, at walang `platform` module, ang crate ay panatilihin lamang ang empty root module. Ang upper workspace ay maaaring mag-completo ng cross-platform compilation at checking sa mga environment na Linux, Windows, atbp.
