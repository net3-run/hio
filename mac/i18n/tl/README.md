[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Ang macOS backend ng hio runtime, direktong inimplementa gamit ang `kevent64` interface ng `kqueue`, nagbibigay sa single-core execution loop ng topology at quality of service management, cross-thread wake-up, socket readiness cache, TCP, UDP, Unix domain sockets, at on-demand na file pool.

Walang `eventfd` sa macOS, at hindi rin maaaring mag-issue ng asynchronous submission para sa mga socket. Tinatanggap ng `hio_mac` ang loop gamit ang isang `kqueue` descriptor; ang submission, reaping, at wake-up ay nagsasalalay sa iisang path; ang regular files ay hindi ma-a-drive ng `kqueue`, ipinapasa sa on-demand na file pool thread.

## Pangunahing katangian

- Single-descriptor event loop: isang `kqueue` ang ginagamit para sa submission, reaping, at wakeup; ang mga pagbabago ay ipinapadala sa kernel nang batch na 128 bawat isa at binabasa ang `EV_ERROR` na tugon, at ang pinakamataas na event batch ay 128 din.
- Edge-triggered readiness: Sa unang adopt, tinitigilan ang `EVFILT_READ` at `EVFILT_WRITE` (`EV_CLEAR`), isasamah sa susunod na `submit_wait` bilang bulk registration; sa steady-state I/O, walang ibang pagbabago na isusubmit; bawat socket ay direktang nakakonekta sa `Rc<SockReady>` single-core cache, walang lock sa hot path.
- Cross-thread wakeup: hawak ng `MacWake` ang shared awake flag at ang nakarehistrong `EVFILT_USER`; habang tumatakbo ang target loop, binabago lamang ang flag, at kapag natutulog o malapit nang matulog ang target, doon lamang pumapasok sa kernel gamit ang `NOTE_TRIGGER`.
- Quality-of-service placement: mula sa `hw.perflevel*`, pinaparse ng `MacTopo` ang performance cores at efficiency cores; kapag naglalagay, itinatakda ang `pthread` quality-of-service class at nagdadagdag ng Mach cache affinity hint.
- Optional disk pool: Ang `FsPool` ay nagsisimula sa unang file operation; ang worker thread ay naka-reside sa performance core gamit ang `QOS_CLASS_USER_INITIATED`, upang maiwasan na ang synchronous burst na bayaran ang cross-cluster wake-up latency; ang core at worker thread ay nagkikipag-ugnayan sa dalawang 128-byte aligned single-producer single-consumer ring, ang ring slots ay limitado sa isang cache line (`FsOp` ≤ 48 bytes, `SubJob` at `DoneJob` ≤ 64 bytes); ang idle na `OpenPath` at `IovSet` ay binubalik sa pool para sa reuse.
- Synchronous deconstruction: Ang `Drop` ng `MacFile` at `MacSock` ay direktang naglalagay ng descriptor at readiness registration sa calling thread gamit ang default `file_drop` / `sock_drop`, walang task allocation, at hindi nakadepende sa pag-operate ng loop.
- Orthogonal na feature slices: ang `net`, `tcp`, `udp`, `uds`, at `fs` ay may kanya-kanyang gating, at ipinapasok ang kaukulang primitive kapag kailangan.

## Feature gating

| Pangalan ng Katangian | Kasamang Naibubukas | Bagong Kakayahan |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Default na Blangkong Katangian | Wala | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Wala | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, talaan ng kahandaan ng soket |
| `tcp` | `net` | Implementasyon ng `TcpDriver`, pagbuo ng koneksyon gamit ang `connectx`, vector I/O, managed packet reception ayon sa hint ng `kevent64_s::data` |
| `udp` | `net` | Implementasyon ng `UdpDriver`, batch I/O ng 64 na pakete, ECN send/receive, pag-verify ng destinasyon ng konektadong soket |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomikong pagpapasa ng maraming handle gamit ang `SCM_RIGHTS`) |
| `fs` | Wala | `MacFile`, `FsOp`, `FsPool`, buong set ng asinkronong file at `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Wala | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) at `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Wala | `ShmDriver` at `MacShm` (`shm_open` + `mmap`) |
| `proc` | Wala | `ProcSpawnDriver` (whitelist inheritance ng `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Wala | `TtyDriver` at `MacRawGuard` |
| `signal` | Wala | `SignalDriver` at `MacSignal` (`EVFILT_SIGNAL`) |

Kapag sabay na binuksan ang `fs` at `tcp`, karagdagang ipinapatupad ng `MacDriver` ang `SendFileDriver`, at ipinapadala ang file range sa socket sa pamamagitan ng Darwin `sendfile`.

## Layout ng file

- `src/lib.rs`: organisasyon ng module, feature gating, at mga public export sa crate root.
- `src/error.rs`: `MacError` at conversion nito sa `io::Error`.
- `src/topo.rs`: pag-parse ng topology at quality-of-service placement ng `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: shared awake flag at implementasyon ng wakeup gamit ang `EVFILT_USER` na `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain`, at `kevent64` event loop.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket address encoding, at paghihintay ng readiness.
- `src/tcp.rs`: `TcpDriver`, pagbuo ng koneksyon gamit ang `connectx`, vectored send/recv, managed packet receive, at `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, batch processing ng `recvmsg_x`/`sendmsg_x`, at per-packet fallback.
- `src/uds.rs`: `UdsDriver`, Unix domain address encoding, at stale path reclamation.
- `src/fs_pool.rs`: `FsPool`, single-producer single-consumer ring, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver`, at `SendFileDriver`.
- `examples/wake_cancel.rs`: demo ng cross-thread wakeup, auxiliary drain, staged submission, at idle reclamation.

## Paggamit at interface

Ang sumusunod na kumpleto at matatakbo na halimbawa ay tumutugma sa `examples/wake_cancel.rs`:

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

### Base driver at cross-thread wakeup

- Ipinapatupad ng `MacPlatform` ang `Platform`; ang `probe_topo` ay nagbabalik ng `MacTopo`; ang `new_driver` ay gumagawa ng `Rc<MacDriver>` na nakatali sa kasalukuyang thread at ng `MacWake` na maaaring ipasa sa iba't ibang thread. Katumbas ding magagamit ang `MacDriver::new`.
- Ipinapatupad ng `MacDriver` ang `IoDriver`, at nagbibigay ng `flush_submit`, `submit_wait`, `reclaim_idle`, at `local_wake`. Ang `submit_wait(None)` ay naghihintay hanggang matapos, magising, o may signal; ang `Some(d)` ay naglilimita sa tagal ng paghihintay; ang timeout na lumampas sa `i32::MAX` segundo ay pinuputol.
- Mayroon ding `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, at `register_aux_drain` ang `MacDriver`. Kapag binuksan ang `net`, nagbibigay ito ng `ready_live_cnt` at `ready_seg_cnt`; kapag binuksan ang `fs`, nagbibigay ito ng `fs_pool_started` at `fs_pool`.
- Ang `AuxDrain::drain` ay nagbabalik ng bilang ng entry na naproseso sa round na ito. Ang `submit_wait` ay nagda-drain ng mga rehistradong source nang isang beses bago matulog at muli pagkatapos bumalik, kaya ang mga entry na itinulak ng core thread ay hindi kailangang maghintay ng timer, at ang mga entry na itinulak ng ibang thread ay dumarating kasama ng wakeup.
- Ipinapatupad ng `MacWake` ang `RemoteWake`; maaaring tawagin ang `wake` sa anumang thread. Kapag sarado na ang handle, nagiging no-op ang pagtawag; habang tumatakbo ang target loop, itinatakda lamang ang shared flag, at kapag idle ang target, doon lamang ito nagti-trigger ng `EVFILT_USER`.

### Topology probing at clock

- Ipinapatupad ng `MacTopo` ang `Topology`; binabasa nito ang `hw.nperflevels` at `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; minamarkahan ang level zero bilang performance cores at ang iba pa bilang efficiency cores; kapag wala ang tree na ito, bumabalik ito sa `hw.logicalcpu`, `hw.ncpu`, at `hw.physicalcpu`.
- Ang `pin_current` ay nagtatakda ng `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` ayon sa uri ng core, at nagsusulat ng cache affinity tag gamit ang `thread_affinity_policy`; ang `pin_verify` ay binabasa pabalik ang affinity policy, at kapag hindi sinusuportahan ng kernel ang query, ginagamit na lang ang quality-of-service hint ng thread na ito.
- Ipinapatupad ng `MacClock` ang `Clock`; parehong binabasa ng `now_ns` at `mono_now_ns` ang `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ang clock na ito ay ibinibigay ng commpage, hindi pumapasok sa system call ang sampling, at nananatiling monotonic sa buong lifecycle ng process.
- Ang `platform` module ay umiiral lamang sa macOS build, at laging true ang `IS_NATIVE`.

### Pangkalahatang socket at buffer

Kailangang buksan ang `net` feature.

- Ang `UnboundSock` ay nagbabalot ng descriptor na hindi pa kabilang sa isang loop, nagpapatupad ng `AsRawFd` at `AsFd`, maaaring tingnan ang protocol family at type gamit ang `domain` at `sock_type`, at naililipat ito nang by value sa pagitan ng mga core.
- Ang `MacSock` ay socket na inampon na ng loop, at nagbibigay ng `raw_fd`, `domain`, `sock_type`, at `AsRawFd`. Hindi maaaring ipasa sa ibang thread ang type na ito, at ibinabalik ang readiness slot kapag na-drop ito.
- Ang `MacBufPool` ay nagbibigay ng `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, at `mapped_byte_cnt`; ang `MacManagedBuf` ay nagbibigay ng `len`, `cap`, `is_empty`, `class`, `as_slice`, at nagpapatupad ng `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, at `SetLen`.
- Implementado ng `MacDriver` ang `NetDriver`, nagbibigay ng `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, at default na `sock_drop`. Ang bawat bagong descriptor ay ipinatupad na non-blocking, `FD_CLOEXEC`, at `SO_NOSIGPIPE`; ayon sa `SockCfg`, inilapat ang address reuse, `TCP_NODELAY`, I/O buffers, at `IPV6_V6ONLY`.
- Ang address encoding ay nagsusulat sa `sin_len` o `sin6_len`; kapag nagde-decode, sinusuri muna kung sapat ang haba upang masakop ang address family at ang katumbas na variant, bago basahin ang mga field.

### TCP transport at send-file

- Kapag binuksan ang `tcp` feature, ipinapatupad ng `MacDriver` ang `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, at `tcp_shutdown`.
- Inuuna ng `tcp_connect_with` ang pagtawag sa `connectx` at ipinapadala ang unang packet kasama ng SYN; kapag tinanggihan ng kernel ang call na ito, babalik ito sa ordinaryong `connect` at send. Pagkatapos ng asynchronous na pagbuo ng koneksyon, ginagamit ang `SO_ERROR` upang makilala ang tagumpay at pagtanggi.
- Gumagamit ang vectored send/recv ng `readv` at `writev`; hanggang 16 na `iovec` ang inilalagay sa stack, at kapag lumampas ay inililipat sa heap at nililimitahan ng `IOV_MAX`. Walang zero-copy path ang `tcp_send_zc` sa Darwin, kaya kapareho ito ng `tcp_send`.
- Binabasa ng `tcp_recv_managed` ang byte hint na dala ng readiness event, at kung kailangan ay nagbe-verify gamit ang `FIONREAD` at isang `MSG_PEEK`, pagkatapos ay nanghihiram ng pinakamaliit na pool block ayon sa hint; kapag hindi natuloy ang hint, ibinabalik ang pool block at natutulog muli.
- Kapag sabay na binuksan ang `fs` at `tcp`, ginagamit ng `MacDriver::send_file_fd` at `SendFileDriver::send_file_raw` ang `sendfile` upang maglipat ng file range. Nagsusulat din ang kernel ng advanced na byte count kapag `EAGAIN` o naantala ng signal, at iniaadvance ng loop ang offset base rito; ang zero-length na request ay direktang bumabalik bago ang call.

### UDP batch processing at ECN

Kailangang buksan ang `udp` feature.

- Ipinapatupad ng `MacDriver` ang `UdpDriver`, kabilang ang synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronous single-packet at batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), at non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang pinakamataas na limitasyon sa isang batch ay 64 datagram. Ang `recvmsg_x` at `sendmsg_x` ay nire-resolve gamit ang `dlsym(RTLD_DEFAULT, ...)` sa unang paggamit at ini-cache per process; kapag nawawala ang symbol o nagbabalik ng `ENOSYS`, `ENOTSUP gaming`, `EOPNOTSUPP`, bumabalik ito per packet sa `recvmsg` at `sendmsg`. Sa debug build, ang pagtatakda ng `HIO_MAC_UDP_NO_MSG_X` ay pinipilit ang fallback path.
- Ang `MsghdrX` ay idineklara ayon sa `struct msghdr_x` ng XNU; ang compile-time assertions ay nagpi-pin sa offset ng bawat field, size, at alignment ng public `msghdr` sa structure na iyon.
- Binabasa ng receive side ang traffic class ng bawat packet sa pamamagitan ng `IP_RECVTOS` o `IPV6_RECVTCLASS`, at kinukuha ang mababang dalawang bit bilang ECN codepoint; isinusulat ng `set_tos_ecn` ang `IP_TOS` at `IPV6_TCLASS` nang hiwalay.
- Para sa batch na pag-send sa connected socket, binabasa muna ang peer gamit ang `getpeername` at inihahambing bawat packet; kapag hindi tumugma, iniuulat ang `EISCONN`, upang maiwasang tahimik na balewalain ng `sendmsg_x` ang destinasyon sa connected fast path.
- Tinatanggap ng `set_gro` ang request ngunit hindi nagsasagawa ng coalescing; nagbabalik ng 1 ang `gso_max_seg`; ipinapasa ng `udp_send_gso` ang bawat segment bilang hiwalay na datagram sa batch call.

### Unix domain socket

Kailangang buksan ang `uds` feature.

- Ipinapatupad ng `MacDriver` ang `UdsDriver`, at nagbibigay ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, at `uds_shutdown`.
- Ang path ay dapat non-empty na filesystem path: tinatanggihan ang abstract name na ang unang byte ay NUL; nagkakamali rin kapag may internal NUL, o kapag ang path kasama ang trailing NUL ay hindi kasya sa haba ng `sun_path`; kapag nag-encode, isinusulat ang `sun_len`, at ang haba ay sumasaklaw sa address family, path, at trailing NUL.
- Kapag nakatagpo ng `EADDRINUSE` ang `uds_bind`, muna itong kumokonekta sa path gamit ang datagram probe: tanging stale na entry na socket file pa rin at nagbabalik ng `ECONNREFUSED` ang tatanggalin at susubukang muli; ang aktibong listener, ordinaryong file, directory, at symlink ay mananatiling gayon.

### File operations at disk pool

Kailangang buksan ang `fs` feature.

- Ang `MacFile` ay nagbibigay ng `raw_fd`, `AsRawFd`, at `Debug`. Ang descriptor ay iniimbak bilang `Rc<OwnedFd>`; ang mga in-flight operation ay may sariling clone, at kapag kinansela ang future at itinapon ang handle, ang huling may hawak pa rin ang magsasara nito.
- Ang `FsPool` ay sinisimulan ng `MacDriver::fs_pool` kapag kailangan. Ang `submit` ay nagbabalik ng `FsFuture`; ang `submit_batch` ay nagbabalik ng `Vec<FsFuture<R>>` na nakaayos ayon sa input order, at ang mga output nito ay `(FsOutcome, R)`; ginagamit ang `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, at `worker_qos` para sa observability.
- Ang `FsOp` ay nagbibigay ng `nop`, `callback`, at ng mga unsafe constructor na `read_at` at `write_at` na nangangailangan sa caller na panatilihing buhay ang descriptor at buffer. Kapag maagang itinapon ang future, short-circuit ito gamit ang cancel flag ng ring slot; ang inabandunang payload ay pumaparada sa tabi ng slot at pinapalaya ng core thread kapag dinara-drain ang completion events.
- Dalawang 256-slot na single-producer single-consumer ring ang nasa pagitan ng core at worker thread; ang dalawang index ay nakaupo sa tig-isang 128-byte cache line; parehong nagsasagawa ng `SeqCst` fence ang worker thread bago matulog at ang core thread bago kumatok sa bell, upang maiwasang mawala ang wakeup dahil sa pagre-reorder ng store at load sa ARM64. Sinasalo ng worker thread ang panic mula sa operation at naglalathala ng error completion, upang maiwasang permanenteng mawala ang ring slot.
- Implementado ng `MacDriver` ang `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, pati na rin `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Walang `O_DIRECT` ang Darwin; nagbabalik ng true ang `direct_supported`; kapag nagbubukas, ang unified buffer cache ng descriptor na iyon ay pinapatay gamit ang `F_NOCACHE`; ang pagtanggi sa hint na ito ay magpapabigo sa open; ang `no_cache` ay best-effort na pagsasara lamang ng cache. Ang ordinaryong pagbasa at pagsulat ay ipinapasa sa worker thread gamit ang `pread` at `pwrite` ayon sa pagkakabanggit, at ang haba ng bawat isa ay hindi lalampas sa `i32::MAX`; ang handle na may `O_APPEND` ay gumagamit ng `write` sa halip, dahil binabalewala ng XNU ang append semantics sa `pwrite`.
- Ang `SyncMode::Data` at `SyncMode::Barrier` ng `file_sync` ay dumadaan sa `F_BARRIERFSYNC`; ang `SyncMode::Full` ay sa `F_FULLFSYNC`; kapag hindi sinusuportahan ng volume ang kaukulang command, bumabalik ito sa `fsync`. Binubuksan ng `fs_sync_dir` ang directory gamit ang `O_DIRECTORY` at pagkatapos ay nagsasagawa ng `F_FULLFSYNC`.
- Ang `file_alloc` ay nagrereserba hanggang sa target na dulo gamit ang `F_PREALLOCATE` at `F_PEOFPOSMODE`; unang hinihiling ang contiguity, at kapag nabigo ay tinatanggal ito at sinusubukang muli; ang `file_advise` ay nag-o-on/off ng sequential readahead gamit ang `F_RDAHEAD`, at ang `Advise::DontNeed` ay direktang nagbabalik.

### Non-macOS cross build

Sa mga non-macOS target, hindi kino-compile ang driver, network, at file modules; ine-export lamang ang `MacError` at `From<MacError> for io::Error`, at wala rin ang `platform` module. Dahil dito, kayang tapusin ng upper-level workspace ang cross-platform compilation at check sa Linux, Windows, at iba pang environment.
