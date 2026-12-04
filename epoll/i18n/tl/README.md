# hio_epoll

Backend ng hio runtime na Linux readiness-based. Ginagamit nito ang isang `epoll` descriptor upang magpataas ng single-core event loop, na naglalaman ng cross-thread wake-up, topology at clock, socket readiness management, TCP, UDP, Unix domain socket, file operations, signal listening, at `sendfile`.

Ang [hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ay maaaring direktang gumamit ng crate na ito, o sa automatic mode, mababa sa crate na ito kapag hindi suportado ng kernel ang `io_uring` (hal. mas mababa sa 5.1) o nakakakulong ang permissions ng container. Pareho silang nagbabahagi ng parehong set ng public types at [hio_trait](https://docs.rs/hio_trait) driver contract; ang upper-layer protocol ay hindi kailangang malaman ang actual na backend.

Hindi maaaring idrinip ng `epoll` ang mga ordinaryong file; ang mga disk-related na tumatawag ay ipinapasa sa on-demand na shared disk pool threads, at ang mga completion events ay bumabalik sa event loop sa pag-wake-up.

## Mga Pangunahing Katangian

- Isang descriptor na event loop: Ang `epoll_create1` ay lumilikha ng loop, ang `epoll_pwait2` ay nag-aamang ng readiness na may nanosecond timeout (sa mas lumang kernel, fall back sa rounded-up millisecond na `epoll_wait`), hanggang 128 events sa bawat round, 32 slots ay pinapanatili pagkatapos ng idle reclamation.
- Edge-triggered: Sa pag-adopt ng socket, isang beses lamang na pinarehistro ang `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest; ang read-side edge ay nag-uulat lamang ng tunay na state transition; ang `HIO_EPOLL_ET=0` ay maaaring mag-fall back sa level-triggered sa paglikha ng loop. Ang `EPOLLOUT` ay nananatiling level-triggered at pinang-e-arm lamang kapag ang writer ay nakapark, upang maiwasan ang halos laging tunay na writable state na pigilan ang pag-sleep ng loop. Bawat socket ay nagrerehistro ng kernel-registered na interest pattern; ang `EPOLL_CTL_MOD` ay isinumite lamang kapag nagbago ang pattern; ang pagkagagulo sa modification ay nagpapalipat ng cached readiness bits at iniiwasan ang error sa susunod na wait, hindi tinuturing na ready.
- Read-side readiness cache gating: Kapag isang pagbasa ay mas maikli kaysa sa buffer capacity, patunayan nito na inuwi na ng socket ang data, agad na inu-clear ang `RD_READY` / `RD_ASSUMED`; ang susunod na pagtanggap ay humihinto sa `epoll_pwait2`; kapag ang pagbasa ay puno ang buong window, ang cache bit ay pinanatili, at ang edge-triggered kernel ay hindi na mag-uulat ulit ng parehong readable state, kaya ang cache bit ay nagpapahagis na ang susunod na pagtanggap ay pumapasok diretso sa kernel nang hindi nag-a-park. Ang zero-byte result (peer half-close) ay pinanatili rin ang cache bit, at ang mga susunod na pagbasa ay patuloy na zero na ibinalik. Natatag na isinulat ng module document ang invariant na ito ng "drain hanggang sa `EAGAIN` o panatilihin ang punong window".
- Readiness cache at generation verification: Ang mga handle wrapper ay nagbabahagi ng [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` ng shared engine, direkta nang naghawak ng `Rc<SockReady>`, ang hot-path ay nagbabasa ng cache bits nang walang pag-borrow ng driver o pag-lookup ng table; ang `SockReadyTable` ay nagpapatunay ng `ReadyKey` generation bawat slot, ang mga hinalat na kernel events ay hindi mapipigil ang mga freed o reused na slot.
- Half-close at stale error isolation: Ang `EPOLLRDHUP` ay nakasaad bilang `RD_EOF`, nangangahulugan lamang na inakop ng peer ang write side, hindi nag-activate ng write waiters; sa paghaharap ng `WouldBlock`, inu-clear ang cached bits at stale `RD_ERR`; ang mga nanatiling error ay ipinalalahat ng susunod na `EPOLLERR`.
- Walang signal na ipinapadala: Ang `send` path ay naka-include ng `MSG_NOSIGNAL`; ang peer reset ay ibinalik bilang error, walang `SIGPIPE` na ginagawa.
- Socket busy-polling: Kapag ang `DriverCfg.net_busy_poll_us` ay hindi zero, ang mga adopted na socket (kabilang ang `sock_from_std_tcp` / `sock_from_std_udp`) ay isang beses na itinatag na may `SO_BUSY_POLL`, at itinatag ang `SO_INCOMING_CPU` ayon sa core kung saan nasa calling thread, upang panatilihin ng network stack ang receive softirq ng socket sa parehong core. Kapag hindi suportado ng kernel o tinanggihan ang alinmang option, ang default interrupt path ay pinanatili, at ang adoption ay matagumpay pa rin.
- Cross-thread wake-up: Ang `EpollWake` ay binubuo ng `eventfd` at shared `AwakeFlag`. Kapag ang target loop ay gumagana, tinatatak lamang ang flag; ang counter ay isinumite lamang kapag ang target ay magpapakaila na matulog; ang wake-up pagkatapos ma-close ang loop ay no-op.
- Malinis na round na walang borrow: Ang signal arming state ay naka-cache sa `EpollDriver`; kapag walang listeners, ang buong round ay nalalayo ang signal state borrowing; ang apat na thread-local deferred release queues ay unang sinusuri kung empty; ang empty round ay hindi gumagawa ng weak reference downgrade o tumatanggap ng queue borrow.
- Generation slot table reuse: Ang mga directory / process / raw descriptor listeners at mount listener slots ay pinamamahalaan ng `GenSlab` ng [hio_slab](https://docs.rs/hio_slab), nakalokasyon gamit ang index at generation sa O(1); ang mga hinalat na kernel events ay hindi mapipigil ang mga freed o reused na slot.
- Paggamit ng shared na pundasyon: Ang [hio_posix](https://docs.rs/hio_posix) ay nagbibigay ng file thread pool at socket helpers; ang [hio_linux_sys](https://docs.rs/hio_linux_sys) ay nagbibigay ng topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file watching, at raw descriptor polling; parehong Linux backend ang nagbabahagi ng parehong implementation.
- In-kernel zero-copy: Kapag parehong naka-enable ang `fs` at `tcp`, inimplementahan ang `SendFileDriver`, gumagamit ng `libc::sendfile` upang ilipat ang file range papunta sa streaming socket, hanggang 1 MiB bawat call, nakapark sa writable readiness kapag puno ang send buffer para sa pagpapatuloy.
- Synchronous destruction: Ang `Drop` ng `EpollSock` ay sa calling thread ay ligtas na nag-cancel ng interest registration, ibinalik ang slot, inakop ang descriptor, at nag-activate ng mga parked na tasks; ang `EpollFile` ay nagbabahagi ng descriptor gamit ang `Rc<OwnedFd>`, ang mga in-flight na operasyon ay may sariling clone bawat isa, ang huling holder ang nagsasara. Ang upper layer ay direktang nagpapawalang-kaya ng handle gamit ang default na `sock_drop` / `file_drop`; ang release ay hindi nag-dispatch ng tasks.
- Mga orthogonal na feature slice: bawat isa sa `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ay may sariling gate; inaakma ang mga sumangayong primitive ayon sa pangangailangan. Maaari pa ring i-compile ang mga non-Linux target.

## Feature Gating

| Pangalan ng Feature | Magkakasamang Buksan | Bagong Kakayahan                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default na walang feature | Wala | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, mga kalagayan ng pag-andam ng socket at `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | implementation ng `TcpDriver`, vector I/O, managed receive allocation ayon sa adaptive na size class                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | implementation ng `UdpDriver`, 64-packet na batch I/O, ECN I/O at segmented send                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | implementation ng `UdsDriver`, path at abstract namespace na mga socket                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, shared na [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) engine                              |
| `ktls`     | `hio_linux_sys/ktls` | Kapag aktibo rin ang `tcp`, ginagawa ng `EpollSock` ang `AsKtlsFd`: ang `ktls_supported` ay nag-uulat ng resulta ng probe, at ang `install_ktls` ay nag-install ng mga transmit/receive key gamit ang `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`; ang signal handle ay `LinuxSignal` mula sa hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` at `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` at `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` at `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, directory monitoring, process exit waiting, raw descriptor waiting at mount table na monitoring `EpollMountWatch`            |

Kapag parehong naka-enable ang `fs` at `tcp`, ang `EpollDriver` ay dagdag na nag-i-implementa ng `SendFileDriver`.

## Pagkakabuo ng mga File

- `src/lib.rs`: Module organization, feature gating at crate root public exports.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` event loop, shared readiness state na `ReactorInner`, helper drain at `hio_slab::DeferQueue` delayed queue (write interest change, socket/listener release).
- `src/wake.rs`: `EpollWake` na binubuo ng `eventfd` at `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` forwarding sa shared engine, at read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding at `MSG_NOSIGNAL` scatter send ng `StreamVecHost`.
- `src/udp.rs`: `UdpDriver` forwarding at per-packet fallback ng `UdpBatchHost`.
- `src/uds.rs`: `UdsDriver` forwarding; ang path at abstract namespace ay in-encode ng shared engine.
- `src/fs.rs`: Opaque `EpollFile` handle, `FsBlockHost` binding at `FsDriver` forwarding; ang generic operations ay ipinagkaloob ng `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scattered/gathered read/write, range locking, linking at timestamps.
- `src/fs_bulk.rs`: Pagpapasa ng batch directory scanning at volume info query ng hio_linux_sys sa disk pool execution.
- `src/signal.rs`: `SignalDriver`, pinagsasama ang process-level signal registry ng hio_linux_sys.
- `src/watch.rs`: `WatchDriver` at `GenSlab`-based token slot table; directory, process exit at raw descriptor waiting.
- `src/mount.rs`: Mount table watching `EpollMountWatch` at `GenSlab`-based wait slot table.
- `src/proc.rs`: `ProcSpawnDriver`, pinagkonekta sa process spawning implementation ng hio_linux_sys.
- `src/shm.rs`: `ShmDriver` at `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, gumagamit ng `libc::sendfile` upang ilipat ang file range.
- `src/net_ext.rs`: Socket tuning at native handle export ng `NetExtDriver`.
- `src/uds_pass.rs`: Multi-descriptor passing, ang `MAX_PASS_FD` at send/recv helpers ay galing sa shared engine.
- `src/tty.rs`: Terminal raw mode at size read/write.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` at `epoll.rs` na naglalarawan ng readiness gating, slot table at delayed queue; ang mga integration test ay nasa root directory ng `tests/`.
- Ang topology at clock ay ipinagkaloob ng hio_linux_sys; ang crate na ito ay hindi paulit na export.

## Paggamit at Interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Maaaring mag-clone ng EpollWake ang ibang thread bago tumawag ng wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basic Driver at Cross-thread Wake-up

- Ang `EpollPlatform` ay nag-i-implementa ng `Platform`: ang `probe_topo` ay nagbabalik ng `LinuxTopo` ng hio_linux_sys, ang `new_driver` ay lumilikha ng `Rc<EpollDriver>` na nakabuhat sa current thread at cross-thread cloneable na `EpollWake`. Ang `EpollDriver::new` ay private, ang construction ay pinag-isang lumalpas sa entry point na ito.
- Ang `EpollDriver` ay nag-i-implementa ng `IoDriver`: `flush_submit` (walang submit queue sa readiness model, ibinalik ang locked-in na signal delivery count ng round), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (nagbabalik ng `epoll` descriptor) at `local_wake`.
- Ang `EpollDriver::cfg()` ay nagbabalik ng `DriverCfg` sa construction time; ang `register_aux_drain` ay nagrerehistro ng weak reference auxiliary drain hook; pagkatapos i-enable ang `fs`, ang `fs_pool_started` at `fs_pool` ay nagrereport at nagpapaandar ng disk pool ng loop na ito.
- Ang `EpollWake` ay nag-i-implementa ng `RemoteWake`, ang `wake` ay maaaring tumawag sa alinmang thread. Ang handle ay ginawa ng `new_driver`, ang clone ay nagbabahagi ng parehong `eventfd`; pagkatapos ma-close ang loop, ang pagtawag ay no-op.
- Ang `hio_posix::aux::AuxDrain::drain` ay nagbabalik ng bilang ng mga na-process na item ng round na ito. Ang `submit_wait` ay nag-drain sa bawat registered source bago ang sleep at pagkatapos ng return; ang mga entries na ipinagtalim ng core thread ay hindi kailangang maghintay ng timer.

### Topology at Clock

- Ang `LinuxTopo` ng hio_linux_sys ay nag-i-implementa ng `Topology`, nagbabasa ng mga available na logical CPU at naglalaman ng `pin_current`, `pin_verify` core binding.
- Ang `LinuxClock` ng hio_linux_sys ay nag-i-implementa ng `Clock`, ang `now_ns` ay nagbabasa ng monotonic clock; ang `mono_now_ns` ay nagbabalik ng nanosecond timestamp ng parehong clock.
- Ang `platform::IS_NATIVE` ay nagpapakita kung ang current na build ay nakatuon sa Linux platform.

### Sockets at Buffers

Kailangang i-enable ang `net` feature.

- Ang `UnboundSock` ay naka-encapsulate ng mga descriptor na wala pa na assigned sa loop, nag-i-implementa ng `AsRawFd` at `AsFd`, maaaring tingnan ang protocol family at type gamit ang `domain`, `sock_type`, at inililipat sa target core.
- Ang `EpollSock` ay socket na na-adopt na ng loop, naglalaman ng `raw_fd`, `domain`, `sock_type` at `AsRawFd`. Ang type na ito ay hindi cross-thread; pagkatapos ma-close, ang `raw_fd` ay `-1` ang ibinalik.
- Ang `EpollBufPool` at `EpollManagedBuf` ay mga type alias ng `ManagedBufPool` at `ManagedBuf` sa [hio_buf](https://docs.rs/hio_buf), parehong implementation ng ibang backends.
- Ang `EpollDriver` ay nag-i-implementa ng `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` at default na `sock_drop`; dagdag na nag-i-implementa ng `NetStdDriver`, naglalaman ng `sock_from_std_tcp` at `sock_from_std_udp`.
- Ang mga bagong descriptor ay ipinapatupad na non-blocking at `FD_CLOEXEC`, at ayon sa `SockCfg` ay inilalapat ang address reuse, send/recv buffer at mga option tulad ng `IPV6_V6ONLY`.

### TCP at Send File

Kailangang i-enable ang `tcp` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` at `tcp_shutdown`.
- Ang `tcp_connect_with` ay unang nag-completa ng ordinaryong connection bago ang first packet send; ang asynchronous connection ay may writable readiness bilang signal, at ginagamit ang `SO_ERROR` upang magbigay ng distinction sa pagtagumpay at pagtatalima.
- Ang `tcp_recv_managed` ay tumatanggap lamang ng kernel-delivered na read readiness, gumagamit ng per-socket 3-bit adaptive size class (K1/K2/K4/K16/K64, initial K4) upang mag-lease ng pool block: kapag puno ang block capacity, aangat nang isang level; pagkatapos ng consecutive na short reads, babaan nang isang level; ang `EAGAIN` ay mananatili ang level. Ang hot-path ay hindi na nagta-call ng `FIONREAD`, at walang kailangan na `MSG_PEEK` recheck ng stale edges; ang `FIONREAD` ay pinanatili lamang bilang public capability query interface ng `NetExtDriver::sock_fionread`.
- Ang vector receive ay gumagamit ng `readv`, ang vector send ay gumagamit ng `sendmsg` na may `MSG_NOSIGNAL`, hanggang 16 `iovec` ay nakalagay sa stack, kapag lumampas ay inililipat sa heap at naka-limit ng `UIO_MAXIOV`. Ang `tcp_send_zc` ay walang zero-copy path sa `epoll`, pareho sa `tcp_send`.
- Kapag parehong naka-enable ang `fs` at `tcp`, ang `SendFileDriver::send_file_raw` ay gumagamit ng `sendfile` upang ilipat ang file range; kapag lumampas ang offset sa `i64` na representable range, magre-report ng error; ang length ay inu-truncate ayon sa remaining na representable range; ang zero-length request ay diretso na ibinalik.
- Kapag aktibo ang `ktls`, ang `AsKtlsFd` implementation ng `EpollSock` ay gumagamit ng `ktls_supported` upang i-report ang cached na resulta ng `probe_kernel_tls`, at ang `install_ktls` ay tumatanggap lamang ng non-stream handles bago mag-install ng mga transmit/receive key gamit ang `install_ktls_stream`; kapag hindi aktibo ang feature na ito, ang `AsKtlsFd` ay walang implementation at ang capability flag ay false.

### UDP Transmission

Kailangang i-enable ang `udp` feature.

- Ginagawa ng `EpollDriver` ang `UdpDriver`: synchronous setup ng `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchronous I/O ng `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; non-blocking fast path ng `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Ang maximum ng single batch ay 64 datagram. Ang batch send/recv ay unaang gumagamit ng isang `recvmmsg`, `sendmmsg` upang mapagkumpleto ang buong batch; kapag hindi naka-implementa ng kernel, fall back sa per-packet `recvmsg`, `sendmsg`.
- Ang `set_gro` ay nagtatag ng `UDP_GRO`; ang `gso_max_seg` ay gumagamit ng isang probe set upang suriin ang `UDP_SEGMENT` support, ayon sa address family ay ibinalik ang payload limit (IPv4 65507, IPv6 65487); kapag nabigo ang probe o reset, 1 ang ibinalik; ang `udp_send_gso` ay nag-uuwi ng hanggang 64 segments sa isang `sendmsg` na may `UDP_SEGMENT`.
- Ang destination address ng connected socket ay sinuri ng peer na naka-cache sa adoption at `udp_connect`; ang batch send ay hindi per-batch tumatawag ng `getpeername`; kapag hindi nag-co-match ang destination address, pa rin ay `EISCONN` ang pagtatalima.

### Unix Domain Sockets

Kailangang i-enable ang `uds` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` at `uds_shutdown`, sumusuporta sa filesystem path at abstract names na may unang byte na NUL.
- Ang `uds_bind` kapag nag-encounter ng `EADDRINUSE` ay unaang sinusuri ang path; lamang ang mga stale entries na pa rin socket file at nagtatalima ng connection ay inu-delete bago ang retry; ang mga active listeners at ordinaryong files ay nanatili sa orihinal.

### File Operations

Kailangang i-enable ang `fs` feature.

- Ang `EpollFile` ay naglalaman ng `raw_fd`, `AsRawFd` at `Debug`. Pagkatapos ma-close, ang `raw_fd` ay `-1` ang ibinalik.
- Ang `EpollDriver` ay nag-i-implementa ng `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ang `file_open` ay sumusuporta sa `O_DIRECT` at cache-bypass hints; ang positional read/write ay gumagamit ng `pread` at `pwrite`, hindi gumagawak ng shared file cursor; ang `SyncMode::Data` at `Barrier` ng `file_sync` ay lumalpas sa `fdatasync`, ang `Full` ay lumalpas sa `fsync`.
- Ang `EpollDriver` ay nag-i-implementa ng `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` at `fs_set_time`.

### Signals

Kailangang i-enable ang `signal` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `SignalDriver`, ang `Cap::signal` ay `POSIX_SUPPORTED`, at naglalaman ng `signal_open`, `signal_next` at `signal_close`; ang signal handle ay `hio_linux_sys::signal::LinuxSignal`, parehong process-level signal registration at handler ng `io_uring` backend.
- Ang arming state ay naka-cache sa driver, ang `signal_open` ay nag-set sa true, ang `signal_close` at pag-close ng loop ay ayon sa actual na state ay inu-update; ang mga round na walang listener ay hindi nag-borrow ng signal state.

### Cross-platform Build

Sa mga non-Linux na target, ang crate body ay walang laman; ang driver, network, file at signal types ay wala. Kaya ang upper-layer workspace ay maaaring mag-completa ng cross-platform compilation at check sa macOS, Windows at iba pang environment.
