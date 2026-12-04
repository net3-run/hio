# hio_epoll

hio runtime ၏ Linux readiness-type backend ဖြစ်သည်။ `epoll` descriptor တစ်ခုတည်းဖြင့် single-core event loop ကို carry လုပ်ပြီး cross-thread wakeup၊ topology နှင့် clock၊ socket readiness management၊ TCP၊ UDP၊ Unix domain socket၊ file operations၊ signal listening နှင့် `sendfile` transfer ကို offer လုပ်သည်။

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ကို directly use လုပ်နိုင်ပြီး၊ auto mode ၌ kernel `io_uring` ကို support မလုပ်ပါ (ဥပမာ 5.1 ထက် နိမ့်) သို့မဟုတ် container privileges ကို restricted လုပ်ထားသည့် အခါ crate ဤသို့ fallback လုပ်နိုင်သည်။ နှစ်ခုစလုံးသည် identical public types နှင့် [hio_trait](https://docs.rs/hio_trait) driver contract ကို share လုပ်ပြီး၊ upper-layer protocols သည် actual backend ကို perceive မလုပ်ရပါ။

`epoll` သည် regular files ကို drive မလုပ်နိုင်ပါ။ disk-related calls များကို on-demand start လုပ်ထားသည့် shared disk pool threads သို့ hand off လုပ်ပြီး၊ completion events သည် wakeup ၌ event loop သို့ ပြန်ရောက်လာသည်။

## အဓိက အင်္ဂါရပ်များ

- Single-descriptor event loop: `epoll_create1` ဖြင့် loop ကို create လုပ်၊ `epoll_pwait2` ဖြင့် nanosecond timeout သည် readiness အား reap လုပ် (older kernels အတွက် millisecond round-up `epoll_wait` သို့ fallback)၊ single round တွင် events အများဆုံး 128 ခု၊ idle reclamation ချိန်တွင် slots 32 ခုကို retain လုပ်သည်။
- Edge-triggered: socket adoption ၌ `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest ကို registration တစ်ကြိမ်တည်း လုပ်ပြီး၊ read-side edge သည် actual state transition များသာ report လုပ်သည်။ `HIO_EPOLL_ET=0` သည် loop creation ၌ level-triggered သို့ fallback လုပ်နိုင်သည်။ `EPOLLOUT` သည် level-triggered တည်းဖြင့် retain လုပ်ပြီး writer stall ချိန်တွင်သာ arm လုပ်ကာ writeable state ကို almost always true ဖြစ်စေသည့် အခြေအနေကြောင့် loop ကို sleep မလုပ်နိုင်စေမှုကို avoid လုပ်သည်။ Per-socket kernel-registered interest patterns ကို record လုပ်ပြီး pattern change ချိန်တွင်သာ `EPOLL_CTL_MOD` send လုပ်သည်။ Modification လွဲချော်လျှင် cached readiness bits ကို clear လုပ်ပြီး error ကို next wait သို့ hand off လုပ်ကာ readiness အဖြစ် treat မလုပ်ဘဲ ထားသည်။
- Read-side readiness cache gating: တစ်ကြိမ်သော read က buffer capacity ထက် short ဖြစ်လျှင် socket ကို drained ဖြစ်ကြောင်း prove လုပ်ပြီး at once `RD_READY` / `RD_ASSUMED` ကို clear လုပ်ကာ၊ next receive သည် `epoll_pwait2` တွင် stall လုပ်သည်။ Full window ရှိအောင် read လုပ်လျှင် cache bits ကို retain လုပ်ပြီး၊ edge-triggered kernel သည် identical readable state အတွက် re-report မလုပ်တော့ဘဲ၊ cache bits ကြောင့် next receive သည် kernel သို့ directly enter လုပ်ပြီး permanent stall မဖြစ်စေသည်။ Zero-byte result (peer half-close) သည်လည်း cache bits ကို retain လုပ်ပြီး၊ subsequent reads သည် 0 return လုပ်သည်။ Module documentation တွင် "drain to `EAGAIN` သို့မဟုတ် full window retain" invariant ဤကို ဖော်ပြထားသည်။
- Readiness cache နှင့် generation validation: handle wrapper သည် shared engine ၏ [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` ကို wrap လုပ်ပြီး `Rc<SockReady>` ကို directly hold လုပ်ကာ，hot path တွင် cache bits ကို read လုပ်ပြီး driver borrow သို့မဟုတ် table lookup မလုပ်ပါ။ `SockReadyTable` သည် per-slot `ReadyKey` generation ကို validate လုပ်ပြီး၊ delayed kernel events သည် freed သို့မဟုတ် reused slots များကို hit မလုပ်နိုင်။
- Half-close နှင့် stale error isolation: `EPOLLRDHUP` ကို `RD_EOF` အဖြစ် record လုပ်ပြီး၊ peer write-side close ကိုသာ indicate လုပ်ကာ write waiter များကို wake မလုပ်ပါ။ `WouldBlock` တွေ့လျှင် cache bits နှင့် stale `RD_ERR` ကို clear လုပ်ပြီး၊ still present ဖြစ်သော errors သည် next `EPOLLERR` တွင် report လုပ်သည်။
- Signal-free sending: `send` path များသည် uniformly `MSG_NOSIGNAL` ကို carry လုပ်ပြီး၊ peer reset ကို error အဖြစ် return လုပ်ကာ `SIGPIPE` မဖြစ်စေပါ။
- ဆောကတ် busy polling: `DriverCfg.net_busy_poll_us` သုညမဟုတ်သောအခါ ဆောကတ် လက်ခံရယူခြင်း (ထဲတွင် `sock_from_std_tcp` / `sock_from_std_udp` ပါဝင်သည်) ၏ `SO_BUSY_POLL` ကို တစ်ခါတည်း သတ်မှတ်ပြီး၊ ခေါ်ဆိုသော thread ၏ လက်ရှိ core အလိုက် `SO_INCOMING_CPU` ကို သတ်မှတ်ကာ၊ network stack က ထိုဆောကတ်၏ incoming soft interrupt ကို တူညီသော core တွင် ဆက်ထားရန် လုပ်ဆောင်သည်။ kernel မှ option မည်သည့်တစ်ခုကိုမျှ မပံ့ပိုး သို့မဟုတ် reject လုပ်ပါက default interrupt path ကိုသာ ဆက်ယူပြီး လက်ခံရယူခြင်းသည် အောင်မြင်နေဆဲ ဖြစ်သည်။
- Cross-thread wakeup: `EpollWake` သည် `eventfd` နှင့် shared `AwakeFlag` ဖြင့် compose လုပ်ထားသည်။ Target loop running ချိန်တွင် flag တည်းကို set လုပ်ပြီး၊ target loop sleep-about-to ချိန်တွင်သာ counter သို့ write လုပ်သည်။ Loop closed ဖြစ်ပြီးနောက် wakeup သည် no-op ဖြစ်သည်။
- Clean round zero-borrow: Signal arming state ကို `EpollDriver` တွင် cache လုပ်ထားပြီး၊ listeners မရှိလျှင် full round တွင် signal state borrow ကို skip လုပ်သည်။ Thread-local deferred-release queues ငါးလမ်းသည် first empty-check လုပ်ပြီး၊ empty round တွင် weak-reference degradation သို့မဟုတ် queue borrow မလုပ်ပါ။
- Generation slot table reuse: Directory / process / raw descriptor listeners နှင့် mount listeners ၏ slots များကို [hio_slab](https://docs.rs/hio_slab) ၏ `GenSlab` ဖြင့် maintain လုပ်ထားပြီး，index နှင့် generation ဖြင့် O(1) locate လုပ်ကာ，delayed kernel events သည် freed သို့မဟုတ် reused slots များကို hit မလုပ်နိုင်။
- Shared foundation reuse: [hio_posix](https://docs.rs/hio_posix) ကို file thread pool နှင့် socket helpers ကို provide လုပ်ပြီး，[hio_linux_sys](https://docs.rs/hio_linux_sys) ကို topology၊ clock၊ signal engine，batch directory scanning，process spawning，shared memory，file watching နှင့် raw descriptor polling ကို provide လုပ်သည်။ Linux backends နှစ်ခုစလုံးသည် identical implementation တစ်ခုတည်းကို share လုပ်သည်။
- Kernel-internal zero-copy: `fs` နှင့် `tcp` ကို simultaneously enable လုပ်လျှင် `SendFileDriver` ကို implement လုပ်ပြီး，`libc::sendfile` ဖြင့် file range ကို streaming socket သို့ transfer လုပ်ကာ，single call တွင် 1 MiB အထိ၊ send buffer full ချိန်တွင် writeable readiness တွင် stall လုပ်ပြီး resume လုပ်သည်။
- Synchronous destruction: `EpollSock` ၏ `Drop` သည် calling thread တွင် cancellation-safely interest ကို deregister၊ slot ကို return၊ descriptor ကို close၊ stalled tasks များကို wake လုပ်သည်။ `EpollFile` သည် `Rc<OwnedFd>` ဖြင့် descriptor ကို share လုပ်ပြီး，in-flight operations တစ်ခုစီသည် clone ကို hold လုပ်ကာ last holder သည် close လုပ်သည်။ Upper layer သည် default `sock_drop` / `file_drop` ဖြင့် handles များကို directly drop လုပ်ပြီး，release သည် tasks များကို dispatch မလုပ်ပါ။
- orthogonal feature slice များ: `net`၊ `tcp`၊ `udp`၊ `uds`၊ `fs`၊ `ktls`၊ `signal`၊ `shm`၊ `proc`၊ `tty`၊ `watch` အသီးသီး gate လုပ်ထားပြီး၊ လိုအပ်ချက်အလိုက် သက်ဆိုင်ရာ primitive များကို ထည့်သွင်းသည်၊ Linux မဟုတ်သော target များတွင်လည်း compile လုပ်နိုင်ဆဲဖြစ်သည်။

## Feature gating

| ဖိရှ်စာ အမည် | သွယ်ဝင်သတ်မှတ်ခြင်း | ထပ်မံပေးသော စွမ်းရည်                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| default empty feature | မရှိ | `EpollPlatform`၊ `EpollDriver`၊ `EpollWake`                                                   |
| `net`      | `hio_posix/net`၊ `hio_reactor/net`၊ `hio_buf` | `UnboundSock`၊ `EpollSock`၊ `EpollBufPool`၊ `EpollManagedBuf`၊ socket readiness နှင့် `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`၊ `hio_posix/tcp`၊ `hio_reactor/tcp` | `TcpDriver` implementation၊ vector I/O၊ adaptive size class အလိုက် မှတ်တိုင်အလိုက် ထိန်းချုပ်ရသော managed receive block များ                                  |
| `udp`      | `net`၊ `hio_posix/udp`၊ `hio_reactor/udp` | `UdpDriver` implementation၊ 64 packet batch I/O၊ ECN send/receive နှင့် segmented send                                          |
| `uds`      | `net`၊ `hio_posix/uds`၊ `hio_reactor/uds` | `UdsDriver` implementation၊ path နှင့် abstract namespace socket များ                                                 |
| `fs`       | `hio_posix/fs`၊ `hio_linux_sys/fs`၊ `hio_fsblock` | `EpollFile`၊ `FsDriver`၊ `FsExtDriver`၊ shared [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) engine                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` ကိုလည်း ဖွင့်ထားပါက `EpollSock` သည် `AsKtlsFd` ကို implement လုပ်သည် - `ktls_supported` သည် probe ရလဒ်များကို မှတ်တမ်းတင်ပြီး၊ `install_ktls` သည် `install_ktls_stream` မှတစ်ဆင့် TX/RX key များကို install လုပ်သည် |
| `signal`   | `hio_posix/signal`၊ `hio_linux_sys/signal` | `SignalDriver`၊ signal handle သည် hio_linux_sys ၏ `LinuxSignal` ဖြစ်                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` နှင့် `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`၊ `proc_spawn` နှင့် `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` နှင့် `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`၊ directory ချိတ်ဆက်ကြည့်ရှုခြင်း၊ process exit စောင့်ဆိုင်းခြင်း၊ raw descriptor စောင့်ဆိုင်းခြင်း နှင့် mount table ချိတ်ဆက်ကြည့်ရှုခြင်း `EpollMountWatch`            |

`fs` နှင့် `tcp` ကို simultaneously enable လုပ်လျှင်၊`EpollDriver` သည် `SendFileDriver` ကို additionally implement လုပ်သည်။

## File layout

- `src/lib.rs`：Module organization、feature gating နှင့် crate root public exports။
- `src/epoll/` - `EpollPlatform`၊ `EpollDriver`၊ `epoll` event loop၊ shared readiness state `ReactorInner`၊ auxiliary drain နှင့် `hio_slab::DeferQueue` deferred queue (write interest changes၊ socket/listener release)။
- `src/wake.rs`：`eventfd` နှင့် `AwakeFlag` ဖြင့် compose လုပ်ထားသော `EpollWake`။
- `src/net.rs`：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost` implementation、`NetDriver` / `NetStdDriver` shared engine သို့ forwarding、read-side readiness cache gating (`note_stream_read`)။
- `src/tcp.rs`：`TcpDriver` forwarding နှင့် `StreamVecHost` ၏ `MSG_NOSIGNAL` scatter sending။
- `src/udp.rs`：`UdpDriver` forwarding နှင့် `UdpBatchHost` ၏ per-packet fallback။
- `src/uds.rs`：`UdsDriver` forwarding；path နှင့် abstract namespace ကို shared engine ဖြင့် encode လုပ်သည်။
- `src/fs.rs`：Opaque `EpollFile` handles、`FsBlockHost` binding နှင့် `FsDriver` forwarding；generic operations သည် `hio_fsblock::op` ဖြင့် provide လုပ်သည်။
- `src/fs_ext.rs`：`FsExtDriver`、scatter-gather I/O、range locking、linking နှင့် timestamps။
- `src/fs_bulk.rs`：hio_linux_sys ၏ batch directory scanning နှင့် volume info queries ကို disk pool သို့ hand off လုပ်သည်။
- `src/signal.rs`：`SignalDriver`、hio_linux_sys ၏ process-level signal registry ကို connect လုပ်သည်။
- `src/watch.rs`：`WatchDriver` နှင့် `GenSlab`-based token slot table；directory，process exit နှင့် raw descriptor waiting။
- `src/mount.rs`：Mount table watching `EpollMountWatch` နှင့် `GenSlab`-based waiting slot table။
- `src/proc.rs`：`ProcSpawnDriver`、hio_linux_sys ၏ process spawning implementation ကို bind လုပ်သည်။
- `src/shm.rs`：`ShmDriver` နှင့် `EpollShm`။
- `src/splice.rs`：`SendFileDriver`、`libc::sendfile` ဖြင့် file range ကို move လုပ်သည်။
- `src/net_ext.rs`：`NetExtDriver` ၏ socket tuning နှင့် native handle export။
- `src/uds_pass.rs`：Multi-descriptor passing、`MAX_PASS_FD` နှင့် I/O helpers သည် shared engine ကို ဆက်လက်ရရှိသည်။
- `src/tty.rs`：Terminal raw mode နှင့် size I/O။
- `tests/unit/` - `net.rs`၊ `mount.rs`၊ `watch.rs` နှင့် `epoll.rs` သည် readiness gate၊ slot table နှင့် deferred queue များကို coverage ပေးသည်။ Integration test များမှာ `tests/` root directory တွင် ရှိသည်။
- Topology နှင့် clock သည် hio_linux_sys ဖြင့် provide လုပ်ထားပြီး，crate ဤသည် duplicate export မလုပ်ပါ။

## Usage နှင့် interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // အခြား thread များက EpollWake ကို clone လုပ်ပြီး wake ကို ခေါ်ဆိုနိုင်သည်။
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basic driver နှင့် cross-thread wakeup

- `EpollPlatform` သည် `Platform` ကို implement လုပ်သည်：`probe_topo` သည် hio_linux_sys ၏ `LinuxTopo` ကို return，`new_driver` သည် current thread နှင့် bind လုပ်ထားသော `Rc<EpollDriver>` နှင့် cross-thread cloneable `EpollWake` ကို create လုပ်သည်။ `EpollDriver::new` သည် private ဖြစ်ပြီး，construction သည် unified entry တစ်ခုတည်း ဖြင့် go လုပ်သည်။
- `EpollDriver` သည် `IoDriver` ကို implement လုပ်သည်：`flush_submit`（readiness model တွင် submission queue မရှိ，current round တွင် stashed signal delivery count ကို return）、`submit_wait`、`reclaim_idle`、`has_dirty_reclaim`、`raw_poll_handle`（`epoll` descriptor ကို return）နှင့် `local_wake`။
- `EpollDriver::cfg()` သည် construction-time `DriverCfg` ကို return၊ `register_aux_drain` သည် weak-reference auxiliary drain hooks ကို register လုပ်သည်၊ `fs` enabled ဖြစ်လျှင် `fs_pool_started` နှင့် `fs_pool` သည် respectively current loop ၏ disk pool ကို report နှင့် start လုပ်သည်။
- `EpollWake` သည် `RemoteWake` ကို implement，`wake` ကို arbitrary thread တွင် call လုပ်နိုင်သည်။ Handle သည် `new_driver` ဖြင့် generate လုပ်ပြီး，clones သည် identical `eventfd` ကို share လုပ်သည်။ Loop closed ဖြစ်ပြီးနောက် calls သည် no-op ဖြစ်သွားသည်။
- `hio_posix::aux::AuxDrain::drain` သည် current round တွင် processed entry count ကို return၊ `submit_wait` သည် sleep ပြီးမသွားမီ နှင့် return ပြီးနောက် registered sources များကို respectively drain လုပ်ပြီး，core threads ကို push လုပ်ထားသော entries များသည် timer များအတွက် wait မလုပ်ရ။

### Topology နှင့် clock

- hio_linux_sys ၏ `LinuxTopo` သည် `Topology` ကို implement၊ allowed logical CPUs ကို read၊ `pin_current` နှင့် `pin_verify` ဖြင့် core binding ကို provide လုပ်သည်။
- hio_linux_sys ၏ `LinuxClock` သည် `Clock` ကို implement၊ `now_ns` သည် monotonic clock ကို read၊ `mono_now_ns` သည် identical clock ၏ nanosecond timestamp ကို return လုပ်သည်။
- `platform::IS_NATIVE` သည် current build ကို Linux platform အတွက် ဖြစ်မဖြစ် ကို indicate လုပ်သည်။

### Sockets နှင့် buffers

`net` feature ကို enable လုပ်ရမည်။

- `UnboundSock` သည် loop တစ်ခုခုကို belong မပြတ်သေးသော descriptor များကို wrap၊ `AsRawFd` နှင့် `AsFd` ကို implement၊ `domain` နှင့် `sock_type` ဖြင့် protocol family နှင့် type ကို query လုပ်နိုင်ပြီး，value ကို target core သို့ move လုပ်နိုင်သည်။
- `EpollSock` သည် loop မှ adopted ခဲ့သော socket，`raw_fd`、`domain`、`sock_type` နှင့် `AsRawFd` ကို offer လုပ်သည်။ ဤ type သည် cross-thread မဖြစ်နိုင်，closed ဖြစ်ပြီးနောက် `raw_fd` သည် `-1` ကို return လုပ်သည်။
- `EpollBufPool` နှင့် `EpollManagedBuf` သည် [hio_buf](https://docs.rs/hio_buf) တွင် `ManagedBufPool` နှင့် `ManagedBuf` ၏ type aliases ဖြစ်ပြီး，other backends နှင့် identical implementation ကို share လုပ်သည်။
- `EpollDriver` သည် `NetDriver` ကို implement：`sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` နှင့် default `sock_drop`။ Additionally `NetStdDriver` ကို implement၊ `sock_from_std_tcp` နှင့် `sock_from_std_udp` ကို provide လုပ်သည်။
- Newly created descriptors များသည် uniformly non-blocking နှင့် `FD_CLOEXEC` အဖြစ် set လုပ်ပြီး，`SockCfg` အရ address reuse，I/O buffer နှင့် `IPV6_V6ONLY` စသည့် options များကို apply လုပ်သည်။

### TCP နှင့် file sending

`tcp` feature ကို enable လုပ်ရမည်။

- `EpollDriver` သည် `TcpDriver` ကို implement：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` နှင့် `tcp_shutdown`။
- `tcp_connect_with` သည် first regular connection ဖြစ်ပြီးနောက် first packet ကို send လုပ်၊ async connection သည် writeable readiness ကို signal အဖြစ် use လုပ်ပြီး，`SO_ERROR` ဖြင့် success နှင့် rejection ကို distinguish လုပ်သည်။
- `tcp_recv_managed` သည် kernel-delivered read readiness တည်းကို accept လုပ်၊ per-socket 3-bit adaptive size class (K1/K2/K4/K16/K64，initial K4) ဖြင့် pool block ကို lease လုပ်，block capacity ကို full read လျှင် size up၊ consecutive short reads ချိန်တွင် size down၊ `EAGAIN` ချိန်တွင် current size ကို retain လုပ်သည်。Hot path တွင် `FIONREAD` မည်သို့မျှ call မလုပ်တော့ဘဲ，`MSG_PEEK` ဖြင့် stale edge ကို re-check လုပ်စရာ မလိုတော့，`FIONREAD` သည် `NetExtDriver::sock_fionread` public capability query interface အဖြစ်သာ retain လုပ်ထားသည်။
- Vector receiving သည် `readv` ဖြင့်，vector sending သည် `MSG_NOSIGNAL` ဖြင့် `sendmsg` ဖြင့်，16 ခုအတွင်း `iovec` များကို stack တွင် retain，surplus များကို heap သို့ move လုပ်ကာ `UIO_MAXIOV` ဖြင့် limit လုပ်သည်။ `tcp_send_zc` သည် `epoll` တွင် zero-copy path မရှိ၊`tcp_send` နှင့် identical ဖြစ်သည်။
- `fs` နှင့် `tcp` ကို simultaneously enable လုပ်လျှင်，`SendFileDriver::send_file_raw` သည် `sendfile` ဖြင့် file range ကို transfer၊ offset သည် `i64` representable range ထက် excess ဖြစ်လျှင် error，length သည် remaining representable range အရ truncate၊ zero-length request သည် directly return လုပ်သည်။
- `ktls` ကို ဖွင့်ထားသောအခါ၊ `EpollSock` ၏ `AsKtlsFd` implementation သည် `ktls_supported` မှတစ်ဆင့် `probe_kernel_tls` ၏ cached result ကို မှတ်တမ်းတင်ပြီး၊ `install_ktls` သည် `install_ktls_stream` မှတစ်ဆင့် non-streaming handle များကို ငြိမ့်ရှင်းပြီး TX/RX key များကို install လုပ်သည်။ ဤ feature မဖွင့်ပါက `AsKtlsFd` သည် empty implementation ဖြစ်ပြီး capability bit သည် false ဖြစ်သည်။

### UDP transport

`udp` feature ကို enable လုပ်ရမည်။

- `EpollDriver` သည် `UdpDriver` ကို implement လုပ်သည် - sync config `udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`၊ `set_ttl`၊ `dont_frag_ok`၊ async I/O `udp_recv_from`၊ `udp_send_to`၊ `udp_recv_batch`၊ `udp_send_batch`၊ `udp_send_gso`၊ non-blocking fast path `try_recv_from`၊ `try_send_to`၊ `try_recv_batch`၊ `try_send_batch`၊ `try_send_gso`။
- Single batch limit သည် datagrams 64 ခု။ Batch I/O သည် `recvmmsg`、`sendmmsg` ဖြင့် full batch ကို first attempt，kernel support မလုပ်ပါလျှင် per-packet `recvmsg`、`sendmsg` သို့ fallback လုပ်သည်။
- `set_gro` သည် `UDP_GRO` ကို set၊`gso_max_seg` သည် one probe set ဖြင့် `UDP_SEGMENT` support ကို probe လုပ်၊ address family အရ payload limit ကို return (IPv4 65507、IPv6 65487)，probe failure သို့မဟုတ် reset failure ချိန်တွင် 1 ကို return၊`udp_send_gso` သည် segments 64 ခုအထိ ကို `UDP_SEGMENT` ဖြင့် `sendmsg` တစ်ကြိမ်တည်းတွင် merge လုပ်သည်။
- Connected socket ၏ destination address သည် adoption နှင့် `udp_connect` cache ပြီးသော peer ကို validate လုပ်，batch sending တွင် per-batch `getpeername` call မလုပ်，destination address mismatch ချိန်တွင် `EISCONN` ဖြင့် reject လုပ်သည်။

### Unix domain sockets

`uds` feature ကို enable လုပ်ရမည်။

- `EpollDriver` သည် `UdsDriver` ကို implement：`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` နှင့် `uds_shutdown`，file system path နှင့် first byte NUL ဖြစ်သော abstract names ကို support လုပ်သည်။
- `uds_bind` တွင် `EADDRINUSE` တွေ့လျှင် first path ကို probe၊ still socket file ဖြစ်ပြီး stale entry ဖြစ်သော reject များတွင်သာ delete လုပ်ပြီး retry，active listeners နှင့် regular files သည် unchanged တည်းကို retain လုပ်သည်။

### File operations

`fs` feature ကို enable လုပ်ရမည်။

- `EpollFile` သည် `raw_fd`、`AsRawFd` နှင့် `Debug` ကို offer လုပ်သည်။ Closed ဖြစ်ပြီးနောက် `raw_fd` သည် `-1` ကို return လုပ်သည်။
- `EpollDriver` သည် `FsDriver` ကို implement：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、default `file_drop`，along with `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`။
- `file_open` သည် `O_DIRECT` နှင့် cache disable hint များကို support၊ positioned I/O သည် `pread` နှင့် `pwrite` ကို use၊ shared file cursor များကို move မလုပ်၊`file_sync` ၏ `SyncMode::Data` နှင့် `Barrier` သည် `fdatasync` ဖြင့်，`Full` သည် `fsync` ဖြင့် go လုပ်သည်။
- `EpollDriver` သည် `FsExtDriver` ကို implement：`file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link` နှင့် `fs_set_time`။

### Signals

`signal` feature ကို enable လုပ်ရမည်။

- `EpollDriver` သည် `SignalDriver` ကို implement၊`Cap::signal` သည် `POSIX_SUPPORTED`，and `signal_open`、`signal_next` နှင့် `signal_close` ကို offer လုပ်သည်；signal handles သည် `hio_linux_sys::signal::LinuxSignal` ဖြစ်ပြီး，`io_uring` backend နှင့် identical process-level signal registration နှင့် handler ကို share လုပ်သည်။
- Arming state ကို driver တွင် cache လုပ်ထားပြီး，`signal_open` သည် true၊`signal_close` နှင့် loop closing ချိန်တွင် actual state အရ refresh၊listeners မရှိသော rounds တွင် signal state မborrow လုပ်ပါ။

### ကြားရပ်ပေါ် build လုပ်ခြင်း

Non-Linux targets တွင် crate body သည် empty，driver၊network၊file နှင့် signal types များ မရှိပါ။ Upper layer workspace သည် macOS，Windows စသည့် environments တွင် cross-platform compilation နှင့် checks ကို complete လုပ်နိုင်သည်။
