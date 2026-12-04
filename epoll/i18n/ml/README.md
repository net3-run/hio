# hio_epoll

hio റണ്ണൈമിന്റെ ലിനക്സ് റെഡിനസ്-ബേസ്ഡ് ബാക്കെൻഡ്. ഇത് ഏക `epoll` ഡെസ്ക്രിപ്റ്റർ വഴി സിംഗിൾ-കോർ ഇവന്റ് ലൂപ്പ് ധരിച്ച്, ക്രോസ്-ത്റെഡ് വേക്കിംഗ്, ടോപ്പോളജിയും ക്ലോക്കും, സോക്കറ്റ് റെഡിനസ് മാനേജ്മെന്റ്, TCP, UDP, യൂണിക്സ് ഡോമൻ സോക്കറ്റുകൾ, ഫയൽ ഓപ്പറേഷനുകൾ, സിഗ്നൽ ലിസ്റ്റണിംഗും `sendfile` സെൻഡ് എന്നിവ നൽകുന്നു.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ഈ crate നേരിട്ട് ഉപയോഗിക്കാനോ, അല്ലെങ്കിൽ `io_uring` പിന്തുണയുള്ള കേണൽ അല്ല (ഉദാ. 5.1-ൽ താഴെ) അല്ലെങ്കിൽ കണ്ടെയ്നർ പെർമിഷൻ നിയന്ത്രണം മൂലം automatic mode-ൽ ഈ crate-ലേക്ക് fall back ചെയ്യാനോ ചെയ്യാം. രണ്ടും ഒരേ public types ഉം [hio_trait](https://docs.rs/hio_trait) driver contract-ഉം പങ്കിടുന്നു; ഉപരിതല പ്രോട്ടോക്കോളുകൾക്ക് യഥാർത്ഥ ബാക്കെൻഡ് അറിയാൻ ആവശ്യമില്ല.

`epoll` regular files-നെ drive ചെയ്യാൻ കഴിയില്ല; disk-ലേക്കുള്ള calls on-demand start ചെയ്യുന്ന shared disk pool thread-ലേക്കാണ് വിടുന്നത്, completion events wake-up വഴി ഇവന്റ് ലൂപ്പിലേക്ക് തിരികെ വരുന്നു.

## പ്രധാന സവിശേഷതകൾ

- ഏക ഡെസ്ക്രിപ്റ്റർ ഇവന്റ് ലൂപ്പ്: `epoll_create1` loop സൃഷ്ടിക്കുന്നു, `epoll_pwait2` nanosecond timeout വെച്ച് ready states harvest ചെയ്യുന്നു (പഴയ kernels-ൽ ceiling millisecond-ലേക്ക് `epoll_wait`-ലേക്ക് fall back), ഒരു round-ൽ കൂടാതെ 128 events, idle recycling-ന് ശേഷം 32 slots preserve ചെയ്യുന്നു.
- Edge-triggered: സോക്കറ്റ് adopt ചെയ്യുമ്പോൾ `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest ഒരിക്കൽ register ചെയ്യുന്നു; read-side edge-ൽ യഥാർത്ഥ status transition-കൾ മാത്രം report ചെയ്യുന്നു; `HIO_EPOLL_ET=0` loop സൃഷ്ടിക്കുമ്പോൾ level-triggered-ലേക്ക് fall back ചെയ്യാം. `EPOLLOUT` level-triggered-മായി നിൽക്കുന്നു, writers stall ചെയ്യുമ്പോൾ മാത്രം equip ചെയ്യുന്നു, കൃത്യമായി writable state-ൽ loop sleep ചെയ്യാൻ കഴിയാത്ത സാഹചര്യം ഒഴിവാക്കുന്നു. ഓരോ സോക്കറ്റിനും kernel-ൽ register ചെയ്ത interest patterns record ചെയ്യുന്നു, patterns മാറുമ്പോൾ മാത്രം `EPOLL_CTL_MOD` send ചെയ്യുന്നു; modify fail ആകുമ്പോൾ cached ready bits- clear ചെയ്ത് error-ൽ അടുത്ത wait-ലേക്ക് hand over ചെയ്യുന്നു, ready ആയി കണക്കാക്കില്ല.
- Read-side readiness cache gating: ഒരു read-ൽ buffer capacity-ൽ താഴെ വരുമ്പോൾ socket drain ചെയ്തിട്ടുണ്ടെന്ന് സൂചിപ്പിക്കുന്നു, തുടർന്ന് `RD_READY` / `RD_ASSUMED` clear ചെയ്യുന്നു, അടുത്ത recv `epoll_pwait2`-ൽ stop ചെയ്യുന്നു; മുഴുവൻ window-യും read ചെയ്യുമ്പോൾ cache bits preserve ചെയ്യുന്നു, edge-triggered kernel-ൽ ഒരേ readable state-ൽ repeat report ചെയ്യില്ല, cache bits-ൽ അടുത്ത recv kernel-ലേക്ക് നേരിട്ട് എത്തും, permanently stall ചെയ്യില്ല. Zero-byte result (peer half-close) ക്ക് cache bits preserve ചെയ്യുന്നു, അടുത്ത reads- 0 return ചെയ്യുന്നു. Module doc-ൽ ഈ "drain ചെയ്യുക `EAGAIN`-ൽ അല്ലെങ്കിൽ full window preserve ചെയ്യുക" എന്ന invariant-നെ document ചെയ്തിരിക്കുന്നു.
- Readiness cache ും generational verification: handle shared engine-ന്റെ [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`-നെ wrap ചെയ്യുന്നു, directly `Rc<SockReady>` hold ചെയ്യുന്നു, hot path-ൽ cache bits read ചെയ്യുന്നു, driver-ന് borrow ചെയ്യാതെ lookup ചെയ്യാതെ; `SockReadyTable` ഓരോ slot-നും `ReadyKey` generation verify ചെയ്യുന്നു, delayed kernel events released അല്ലെങ്കിൽ reused slots-ൽ hit ചെയ്യില്ല.
- Half-close ും stale error isolation: `EPOLLRDHUP`-നെ `RD_EOF`-മായി record ചെയ്യുന്നു, peer-ന്റെ write-side close-നെ മാത്രം സൂചിപ്പിക്കുന്നു, write wait-കൾ wake ചെയ്യില്ല; `WouldBlock` കണ്ടുപിടിച്ചാൽ cache bits ും stale `RD_ERR` clear ചെയ്യുന്നു, ഇനിയും നിലനിൽക്കുന്ന errors- അടുത്ത `EPOLLERR`-ൽ report ചെയ്യുന്നു.
- Signal-ലെസ്സ് സെൻഡിംഗ്: `send` path-ൽ uniformly `MSG_NOSIGNAL` ഉപയോഗിക്കുന്നു, peer reset-നെ error-മായി return ചെയ്യുന്നു, `SIGPIPE` ഉണ്ടാക്കുന്നില്ല.
- സോക്കറ്റ് busy polling: `DriverCfg.net_busy_poll_us` zero അല്ലാതെയാണെങ്കിൽ, adopt ചെയ്ത സോക്കറ്റുകൾ (ഉൾപ്പെടെ `sock_from_std_tcp` / `sock_from_std_udp`) ഒരിക്കൽ `SO_BUSY_POLL` set ചെയ്യുന്നു, calling thread-ന്റെ current core-ന് `SO_INCOMING_CPU` set ചെയ്യുന്നു, network stack-ൽ ആ socket-ന്റെ incoming soft interrupt-ൽ same core-ൽ maintain ചെയ്യുന്നു. Kernel support-ക്കില്ല അല്ലെങ്കിൽ ഒരു option-ക്കും reject ചെയ്താൽ default interrupt path-ൽ നിൽക്കുന്നു, adopt-ൽ success.
- Cross-thread wake: `EpollWake`-ൽ `eventfd` ും shared `AwakeFlag` ഉൾപ്പെടുന്നു. Target loop running-ൽ flag-ൽ മാത്രം set ചെയ്യുന്നു, target sleep ചെയ്യാൻ പോകുമ്പോൾ മാത്രം counter-ൽ write ചെയ്യുന്നു; loop close-ന് ശേഷം wake-ൽ no-op.
- Clean round zero borrow: signal arm-ING state-ൽ `EpollDriver`-ൽ cache ചെയ്യുന്നു, listeners ഇല്ലെങ്കിൽ whole round signal state borrow skip ചെയ്യുന്നു; നാല് thread-local deferred release queues- empty check-ൽ first, empty round-ൽ weak reference downgrade-ല്ല, queue borrow-ല്ല.
- Generational slot table reuse: directory / process / raw descriptor listeners-ഉം mount listeners-ന്റെ slots [hio_slab](https://docs.rs/hio_slab) `GenSlab`-ൽ maintain ചെയ്യുന്നു, index-ും generation-ലൂടെ O(1) locate ചെയ്യുന്നു, delayed kernel events released അല്ലെങ്കിൽ reused slots-ൽ hit ചെയ്യില്ല.
- Shared base reuse: [hio_posix](https://docs.rs/hio_posix) file thread pool-ും socket auxiliary-ും നൽകുന്നു, [hio_linux_sys](https://docs.rs/hio_linux_sys) topology, clock, signal engine, batch directory scan, process spawning, shared memory, file watching, raw descriptor polling-ും നൽകുന്നു, രണ്ടും Linux backends-ൽ ഒരേ implementation-ൽ share ചെയ്യുന്നു.
- Kernel-ലെ zero-copy: `fs` ും `tcp`-യും ഒരേസമയം enable ചെയ്താൽ `SendFileDriver` implement ചെയ്യുന്നു, `libc::sendfile` വെച്ച് file range-നെ stream socket-ലേക്ക് send ചെയ്യുന്നു, ഒറ്റ round-ൽ കൂടാതെ 1 MiB, send buffer full ആകുമ്പോൾ writable readiness-ൽ stop ചെയ്ത് resume ചെയ്യുന്നു.
- Synchronous destruct: `EpollSock`-ന്റെ `Drop` calling thread-ൽ cancel-safely interest deregister ചെയ്യുന്നു, slot-ൽ return ചെയ്യുന്നു, descriptor close ചെയ്യുന്നു, stalled tasks-ൽ wake ചെയ്യുന്നു; `EpollFile`-ൽ `Rc<OwnedFd>` shared descriptor-ൽ, in-flight operations- each clone hold ചെയ്യുന്നു, last holder-ൽ close. Upper layer-ൽ default `sock_drop` / `file_drop` വെച്ച് handles-ൽ directly drop ചെയ്യുന്നു, release-ൽ tasks dispatch ചെയ്യില്ല.
- ലംബമായ ഫീച്ചർ ഛേദങ്ങൾ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — ഓരോന്നും സ്വതന്ത്രമായി ഗേറ്റു ചെയ്ത്, ആവശ്യമുള്ളപ്പോൾ അനുവർണ പ്രിമിറ്റീവുകൾ മാത്രം ഉൾപ്പെടുത്താം; ലിനക്സ് അല്ലാത്ത ടാർഗറ്റുകളിലും കംപൈൽ ചെയ്യാം.

## ഫീച്ചർ ഗേറ്റിംഗ്

| ഫീച്ചർ നാമം     | സഹ-പ്രേരിപ്പിക്കുന്നു | പുതിയ ഘടകങ്ങൾ                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| ഡെഫോൾട്ട് ശൂന്യ ഫീച്ചർ | ഏതും ഇല്ല | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, സോക്കറ്റ് തയ്യാറായ നിലകളും `NetDriver` / `NetStdDriver`-ഉം |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` നടപ്പാക്കൽ, വെക്ടർ അയയ്ക്കൽ/സ്വീകരണം, ആനുകൂലി അളവ് വർഗ്ഗത്തിലെ ബ്ലോക്ക് വാടകയിലുള്ള മാനേജ് ചെയ്ത സ്വീകരണം |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` നടപ്പാക്കൽ, 64 പാക്കറ്റ് ബാച്ച് അയയ്ക്കൽ/സ്വീകരണം, ECN അയയ്ക്കൽ/സ്വീകരണവും ഛേദിത അയയ്ക്കലും |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` നടപ്പാക്കൽ, പാത്ത് ഉം അബ്‌സ്‌ട്രാക്റ്റ് നാമസംഖ്യാ സോക്കറ്റുകളും |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, പങ്കിട്ട [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) എൻജിൻ |
| `ktls`     | `hio_linux_sys/ktls` | `tcp`-ഉം ഓണായപ്പോൾ `EpollSock` `AsKtlsFd` നടപ്പാക്കുന്നു: `ktls_supported` പ്രോബ ഫലം റിപ്പോർട്ട് ചെയ്യുന്നു, `install_ktls` `install_ktls_stream` വഴി അയയ്ക്കൽ/സ്വീകരണം കീകൾ ഇൻസ്റ്റാൾ ചെയ്യുന്നു |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, സിഗ്നൽ ഹാൻഡിൽ hio_linux_sys-ന്റെ `LinuxSignal` |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` ഉം `EpollShm`-ഉം |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` ഉം `proc_kill`-ഉം |
| `tty`      | `hio_posix/tty` | `TtyDriver` ഉം `EpollRawGuard`-ഉം |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, ഡിറക്ടറി നിരീക്ഷണം, പ്രോസസ് ഔട്ട് വെയ്റ്റിംഗ്, റേവ് ഡിസ്‌ക്രിപ്റ്റർ വെയ്റ്റിംഗ് ഉം മൌണ്ടിംഗ് ടേബിൾ നിരീക്ഷണം `EpollMountWatch` |

`fs` ും `tcp`-യും ഒരേസമയം enable ചെയ്താൽ, `EpollDriver`-ൽ additionally `SendFileDriver` implement ചെയ്യുന്നു.

## ഫയൽ ലേഔട്ട്

- `src/lib.rs`: മോഡ്യൂൾ ഘടന, ഫീച്ചർ ഗേറ്റിംഗ്, crate റൂട്ടിലെ പൊതു എക്സ്പോർട്ടുകൾ。
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` ഇവന്റ് ലൂപ്പ്, പങ്കിട്ട തയ്യാറായ നില `ReactorInner`, സഹായ ഡ്രെയിൻ ഉം `hio_slab::DeferQueue` ഡിലേ ക്യൂ (റൈറ്റ് ഇന്റ്രെസ്റ്റ് മാറ്റങ്ങൾ, സോക്കറ്റ്/ലിസ്റ്റണർ റിലീസ്).
- `src/wake.rs`: `eventfd` & `AwakeFlag`-ൽ നിർമ്മിച്ച `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` shared engine-ലേക്ക് forwarding, read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding & `StreamVecHost`-ന്റെ `MSG_NOSIGNAL` scatter send.
- `src/udp.rs`: `UdpDriver` forwarding & `UdpBatchHost`-ന്റെ per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; path & abstract namespace shared engine-ൽ encode ചെയ്യുന്നു.
- `src/fs.rs`: opaque `EpollFile` handle, `FsBlockHost` binding & `FsDriver` forwarding; generic operations `hio_fsblock::op` വഴി നൽകുന്നു.
- `src/fs_ext.rs`: `FsExtDriver`, സ്കാട്ടർ-ഗാതർ റീഡ്-വൈറ്റ്, റേഞ്ച് ലോക്കുകൾ, ലിങ്കുകളും ടൈംസ്റ്റാമ്പുകളും。
- `src/fs_bulk.rs`: hio_linux_sys-ന്റെ batch directory scan & volume info-നെ disk pool-ലേക്ക് commit ചെയ്യുന്നു.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys-ന്റെ process-level signal registry-ലേക്ക് connect ചെയ്യുന്നു.
- `src/watch.rs`: `WatchDriver` ഉം `GenSlab`-അടിസ്ഥാനമാക്കിയ ടോക്കൺ സ്ലോട്ട് ടേബിളും; ഡയറക്ടറി, പ്രോസസ് ഔട്ട്, റോ ഡിസ്ക്രിപ്റ്റർ വെയ്റ്റുകൾ。
- `src/mount.rs`: മൗണ്ടിംഗ് ടേബിൾ `EpollMountWatch` നിരീക്ഷണം ഉം `GenSlab`-അടിസ്ഥാനമാക്കിയ വെയ്റ്റ് സ്ലോട്ട് ടേബിളും。
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys-ന്റെ process spawning implementation-ൽ bind ചെയ്യുന്നു.
- `src/shm.rs`: `ShmDriver` & `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` വെച്ച് file range-ൽ transfer ചെയ്യുന്നു.
- `src/net_ext.rs`: `NetExtDriver`-ന്റെ socket tuning & native handle export.
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` & send/receive auxiliary shared engine-ൽ നിന്നാണ്.
- `src/tty.rs`: ടെർമിനൽ റോ മോഡ് ഉം സൈസ് റീഡ്-വൈറ്റ്。
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ഉം `epoll.rs` തയ്യാറായ ഗേറ്റിംഗ്, സ്ലോട്ട് പട്ടികകളും ഡിലേ ക്യൂകളും പരിഹരിക്കുന്നു; ഇന്റഗ്രേഷൻ ടെസ്റ്റുകൾ `tests/` റൂട്ട് ഡയറക്ടറിയിലാണ്.
- Topology & clock hio_linux_sys വഴി നൽകുന്നു, ഈ crate-ൽ duplicate export ചെയ്യില്ല.

## ഉപയോഗവും ഇന്റർഫേസും

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // മറ്റ് thread-ൽ `EpollWake` clone ചെയ്ത് `wake` call ചെയ്യാം.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### ബേസিক ഡ്രൈവറും ക്രോസ്-ത്റെഡ് വേക്കിംഗും

- `EpollPlatform` `Platform` implement ചെയ്യുന്നു: `probe_topo` hio_linux_sys-ന്റെ `LinuxTopo` return ചെയ്യുന്നു, `new_driver` current thread-ലേക്ക് bind ചെയ്ത `Rc<EpollDriver>` & cross-thread clone-able `EpollWake` സൃഷ്ടിക്കുന്നു. `EpollDriver::new` private-യാണ്, construction unified-ൽ ഈ entry-ലൂടെയാണ്.
- `EpollDriver` `IoDriver` implement ചെയ്യുന്നു: `flush_submit` (ready model-ൽ commit queue ഇല്ല, ഈ round-ൽ locked signal delivery count-ൽ return), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` descriptor-ൽ return) & `local_wake`.
- `EpollDriver::cfg()` construction-ലെ `DriverCfg` return ചെയ്യുന്നു; `register_aux_drain` weak reference auxiliary drain hook register ചെയ്യുന്നു; `fs` enable ചെയ്താൽ, `fs_pool_started` & `fs_pool` ഈ loop-ന്റെ disk pool-ൽ report-യും start-യും ചെയ്യുന്നു.
- `EpollWake` `RemoteWake` implement ചെയ്യുന്നു, `wake` ഏത് thread-ലും call ചെയ്യാം. Handle-ൽ `new_driver` generate ചെയ്യുന്നു, clones- ഒരേ `eventfd` share ചെയ്യുന്നു; loop close-ന് ശേഷം call-ൽ no-op.
- `hio_posix::aux::AuxDrain::drain` ഈ round-ൽ processed entry count-ൽ return ചെയ്യുന്നു. `submit_wait` sleep-ന് മുമ്പും return-ന് ശേഷും registered sources-ൽ drain ചെയ്യുന്നു, core thread-ൽ push ചെയ്ത entries- timer-ന് await ചെയ്യില്ല.

### ടോപ്പോളജിയും ക്ലോക്കും

- hio_linux_sys-ന്റെ `LinuxTopo` `Topology` implement ചെയ്യുന്നു, available logical CPUs-ൽ read ചെയ്ത് `pin_current`, `pin_verify` core binding-ൽ നൽകുന്നു.
- hio_linux_sys-ന്റെ `LinuxClock` `Clock` implement ചെയ്യുന്നു, `now_ns` monotonic clock-ൽ read ചെയ്യുന്നു; `mono_now_ns` ഒരേ clock-ന്റെ nanosecond timestamp-ൽ return ചെയ്യുന്നു.
- `platform::IS_NATIVE` current build Linux platform-ലേക്ക് target ചെയ്യുന്നു എന്ന് സൂചിപ്പിക്കുന്നു.

### സോക്കറ്റുകളും ബഫറുകളും

`net` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `UnboundSock` ഏതെങ്കിലും loop-ലേക്ക് assign ചെയ്യാത്ത descriptor-നെ wrap ചെയ്യുന്നു, `AsRawFd` & `AsFd` implement ചെയ്യുന്നു, `domain`, `sock_type` വഴി protocol family & type-ൽ view ചെയ്യാം, by value-ൽ target core-ലേക്ക് migrate ചെയ്യാം.
- `EpollSock` loop-ൽ adopt ചെയ്ത socket-ാണ്, `raw_fd`, `domain`, `sock_type` & `AsRawFd` നൽകുന്നു. ഈ type-ൽ cross-thread-ൽ use ചെയ്യാൻ കഴിയില്ല; close-ന് ശേഷം `raw_fd`-ൽ `-1` return ചെയ്യുന്നു.
- `EpollBufPool` & `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) റീൽ `ManagedBufPool` & `ManagedBuf`-ന്റെ type alias-കളാണ്, മറ്റ് backends-ൽ ഒരേ implementation-ൽ share ചെയ്യുന്നു.
- `EpollDriver` `NetDriver` implement ചെയ്യുന്നു: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` & default `sock_drop`; additionally `NetStdDriver` implement ചെയ്യുന്നു, `sock_from_std_tcp` & `sock_from_std_udp` നൽകുന്നു.
- പുതിയ descriptors- uniformly non-blocking & `FD_CLOEXEC`-മായി set ചെയ്യുന്നു, `SockCfg`-ൽ address reuse, send/receive buffer & `IPV6_V6ONLY` എന്നിങ്ങനെ options apply ചെയ്യുന്നു.

### TCP & ഫയൽ സെൻഡ്

`tcp` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `EpollDriver` `TcpDriver` implement ചെയ്യുന്നു: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` & `tcp_shutdown`.
- `tcp_connect_with` first regular connection complete ചെയ്ത് first packet send ചെയ്യുന്നു; async connection-ൽ writable readiness-ൽ signal-മായി, `SO_ERROR` വെച്ച് success & refusal-ൽ distinguish ചെയ്യുന്നു.
- `tcp_recv_managed` kernel-ൽ delivered read readiness-ൽ മാത്രം accept ചെയ്യുന്നു, ഓരോ socket-ന് 3-bit adaptive size class (K1/K2/K4/K16/K64, initial K4) വെച്ച് pool blocks reserve ചെയ്യുന്നു: full block capacity read-ൽ next level-ലേക്ക് upgrade, consecutive short reads-ൽ downgrade, `EAGAIN`-ൽ level maintain. Hot path-ൽ `FIONREAD` call ചെയ്യില്ല, `MSG_PEEK` stale edge verify-ക്കും ആവശ്യമില്ല; `FIONREAD`-ൽ only `NetExtDriver::sock_fionread` public capability query interface-മായി preserve ചെയ്യുന്നു.
- Vector receive-ൽ `readv`, vector send-ൽ `MSG_NOSIGNAL`-ഉളള `sendmsg` ഉപയോഗിക്കുന്നു, 16 `iovec`-ൽ താഴെ-ൽ stack-ൽ, അതുകൂടിയെങ്കിൽ heap-ലേക്ക് move ചെയ്ത് `UIO_MAXIOV`-ൽ limit ചെയ്യുന്നു. `tcp_send_zc` `epoll`-ൽ zero-copy path ഇല്ല, `tcp_send`-നോട് equivalent-യാണ്.
- `fs` ും `tcp`-യും ഒരേസമയം enable ചെയ്താൽ, `SendFileDriver::send_file_raw` `sendfile` വെച്ച് file range-ൽ transfer ചെയ്യുന്നു; offset `i64` representable range-ൽ കടന്നാൽ error, length-ൽ remaining representable range-ൽ truncate, zero-length request-ൽ directly return.
- `ktls` ഓണാക്കുമ്പോൾ, `EpollSock`-ന്റെ `AsKtlsFd` നടപ്പാക്കൽ `ktls_supported` വഴി `probe_kernel_tls`-ന്റെ കഷ്ഠ ഫലം റിപ്പോർട്ട് ചെയ്യുന്നു, `install_ktls` `install_ktls_stream` വഴി നോൺ-സ്ട്രീമിംഗ് ഹാൻഡിളുകൾ റജക്ട് ചെയ്ത ശേഷം അയയ്ക്കൽ/സ്വീകരണം കീകൾ ഇൻസ്റ്റാൾ ചെയ്യുന്നു; ഫീച്ചർ ഓൺ ചെയ്യാതിരിക്കുമ്പോൾ `AsKtlsFd` ഒരു ശൂന്യ നടപ്പാക്കലാണ്, ക്യാപ്പബിലിറ്റി ബിറ്റുകൾ false.

### UDP ട്രാൻസ്മിഷൻ

`udp` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `EpollDriver` `UdpDriver` നടപ്പാക്കുന്നു: സിങ്ക് ക്രമീകരണം `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; ഏസിംക് അയയ്ക്കൽ/സ്വീകരണം `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; നോൺ-ബ്ലോക്കിംഗ് ഫാസ്റ്റ് പാത്ത് `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- ഒരു batch-ൽ maximum 64 datagrams. Batch send/receive-ൽ first priority-ൽ ഒരേ `recvmmsg`, `sendmmsg`-ൽ whole batch complete ചെയ്യുന്നു, kernel-ൽ implement ചെയ്തിട്ടില്ലെങ്കിൽ per-packet `recvmsg`, `sendmsg`-ലേക്ക് fall back.
- `set_gro`-ൽ `UDP_GRO` set ചെയ്യുന്നു; `gso_max_seg` ഒരേ probe set-ൽ `UDP_SEGMENT` support-ൽ probe ചെയ്യുന്നു, address family-ലൂടെ payload limit return ചെയ്യുന്നു (IPv4 65507, IPv6 65487), probe fail അല്ലെങ്കിൽ reset fail ആകുമ്പോൾ 1 return; `udp_send_gso` കൂടാതെ 64 segments- ഒരേ `UDP_SEGMENT`-ഉളള `sendmsg`-ൽ merge ചെയ്യുന്നു.
- Connected socket-ന്റെ destination address adopt-ഉം `udp_connect`-ൽ cache ചെയ്ത peer-ൽ verify ചെയ്യുന്നു, batch send-ൽ per-batch `getpeername` call ചെയ്യില്ല; destination address mismatch-ൽ ഇനിയും `EISCONN`-മായി reject ചെയ്യുന്നു.

### യൂണിക്സ് ഡോമൻ സോക്കറ്റുകൾ

`uds` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `EpollDriver` `UdsDriver` implement ചെയ്യുന്നു: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` & `uds_shutdown`, filesystem path & first byte NUL-ഉളള abstract name-കൾ support ചെയ്യുന്നു.
- `uds_bind`-ൽ `EADDRINUSE` കണ്ടുപിടിച്ചാൽ first path-ൽ probe ചെയ്യുന്നു; socket file-മായി ഇനിയും നിലനിൽക്കുന്ന, connection refusal-മായി stale entries- മാത്രം delete ചെയ്ത് retry ചെയ്യുന്നു, active listeners & regular files- മാറ്റമില്ലാതെ maintain ചെയ്യുന്നു.

### ഫയൽ ഓപ്പറേഷനുകൾ

`fs` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `EpollFile`-ൽ `raw_fd`, `AsRawFd` & `Debug` നൽകുന്നു. Close-ന് ശേഷം `raw_fd`-ൽ `-1` return ചെയ്യുന്നു.
- `EpollDriver` `FsDriver` implement ചെയ്യുന്നു: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, & `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open`-ൽ `O_DIRECT` & cache disable hints support ചെയ്യുന്നു; positional read/write-ൽ `pread` & `pwrite` ഉപയോഗിക്കുന്നു, shared file cursor-ൽ move ചെയ്യില്ല; `file_sync`-ൽ `SyncMode::Data` & `Barrier`-ൽ `fdatasync`, `Full`-ൽ `fsync` വഴിയാണ്.
- `EpollDriver` `FsExtDriver` implement ചെയ്യുന്നു: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` & `fs_set_time`.

### സിഗ്നലുകൾ

`signal` feature enable ചെയ്യാൻ ആവശ്യമാണ്.

- `EpollDriver` `SignalDriver` implement ചെയ്യുന്നു, `Cap::signal`-ൽ `POSIX_SUPPORTED`, & `signal_open`, `signal_next` & `signal_close` നൽകുന്നു; signal handle-ൽ `hio_linux_sys::signal::LinuxSignal`-യാണ്, `io_uring` backend-ൽ ഒരേ process-level signal registration & handler-ൽ share ചെയ്യുന്നു.
- Arm-ING state-ൽ driver-ൽ cache ചെയ്യുന്നു, `signal_open`-ൽ set true, `signal_close` & loop close-ൽ actual state-ലേക്ക് refresh ചെയ്യുന്നു; listeners ഇല്ലെങ്കിൽ rounds-ൽ signal state-ൽ borrow ചെയ്യില്ല.

### ക്രോസ്-പ്ലാറ്റ്ഫോം ബിൽഡ്

Non-Linux targets-ൽ crate body-ൽ empty-യാണ്, driver, network, file & signal types- ഇല്ല. Upper layer workspace-ൽ macOS, Windows മുതലായ environments-ൽ cross-platform compile & check-ൽ ഇനിയും complete ചെയ്യാം.
