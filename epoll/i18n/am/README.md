# hio_epoll

hio በrun time ላይ Linux-ready backend ነው። ነጠላ `epoll` descriptor በነጠላ-core event loop ላይ ይጠቀማል፤ በክሮች መካከል ማነቃቃት፣ topologyና clock፣ የሶኬት readiness አስተዳደር፣ TCP፣ UDP፣ Unix domain sockets፣ የፋይል ስራዎች፣ signal ማዳመጥና በ`sendfile` መላክን ይሰጣል።

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ይህን crate በቀጥታ መጠቀም ይችላል፤ በautomatic mode ደግሞ kernel `io_uring` ከማይደግፍ (እንደ ከ5.1 በታች መሆን) ወይም የcontainer ፈቃዶች ሲገደቡ ወደዚህ crate ይመለሳል። ሁለቱ ተመሳሳይ የሕዝብ ዓይነቶችንና የ[hio_trait](https://docs.rs/hio_trait) driver ውል ያጋራሉ፤ ስለዚህ ላዕለዎት protocols ትክክለኛውን backend ማወቅ አያስፈልጋቸውም።

`epoll` መደበኛ ፋይሎችን ማሽከርከር አይችልም፤ ዲስክን የሚነኩ ጥሪዎች በፍላጎት ጊዜ ለሚጀመሩ የጋራ disk-pool ክሮች ይላካሉ፤ የማጠናቀቂያ ክስተቶቹም በማነቃቃት አማካኝነት ወደ event loop ይመለሳሉ።

## ዋና ባሕሪያት

- ነጠላ-descriptor event loop፦ `epoll_create1` loop ይፈጥራል፤ `epoll_pwait2` readinessን በnanosecond timeout ይሰበስባል (ቆዩ kernels ላይ ወደላይ በሚዞር millisecond ላይ `epoll_wait` ይመለሳል)፤ በአንድ ዙር እስከ 128 ክስተቶች ይቀበላል፤ ከidle reclaim በኋላ 32 slots ይቆያሉ።
- Edge triggering፦ ሶኬት ሲዋሀድ `EPOLLIN | EPOLLET | EPOLLRDHUP` የread interest አንድ ጊዜ ይመዘገባል፤ የread ጠርዞችም እውነተኛ የሁኔታ ለውጦችን ብቻ ያሳውቃሉ፤ `HIO_EPOLL_ET=0` loop ሲፈጠር ወደlevel triggering መመለስ ይችላል። `EPOLLOUT` level-triggered ሆኖ ይቆያል፤ writer በመጠባበቅ ሲቆም ብቻ ይመዘገባል፤ ይህም ማለትም ሁልጊዜ እውነተኛ የሚመስል writable ሁኔታ loop እንዳያንቀላፋ ይከላከላል። እያንዳንዱ ሶኬት kernel ላይ የተመዘገበውን interest pattern ይከተላል፤ pattern ሲለወጥ ብቻ `EPOLL_CTL_MOD` ይልካል፤ ማሻሻያው ካልተሳካ cached readiness bitsን አጽዳ ስህተቱን ለሚቀጥለው wait ያስረክባል፤ በፍጹምም እንደreadiness አይቆጠረውም።
- የread readiness cache gate፦ አንድ read ከbuffer አቅም ያነሰ ከሆነ ሶኬቱ መዝራቱን ያረጋግጣል፤ `RD_READY` / `RD_ASSUMED` ወዲያውኑ ይጠረጋሉ፤ ቀጣዩ receive በ`epoll_pwait2` ላይ ይጠብቃል። ሙሉ window ሲነበብ ግን cached bit ይቆያል፤ edge-triggered kernel ለተመሳሳይ readable ሁኔታ እንደገና ስለማያሳውቅ cached bit ቀጣዩ receive በቋሚነት ሳይቆም በቀጥታ ወደkernel እንዲገባ ያደርጋል። የዜሮ-byte ውጤት (peer half-close) ደግሞ cached bit ይቆይታል፤ ቀጣዮቹ reads 0 መመለሳቸውን ይቀጥላሉ። የmodule ሰነዱ “እስከ`EAGAIN` ማዝራት ወይም ሙሉ window ማቆየት” የሚለውን invariant ይገልጣል።
- Readiness cacheና generation ማረጋገጫ፦ handle የጋራ engineን [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` ይጠቅላል፤ `Rc<SockReady>` በቀጥታ ይዟል፤ hot path cached bitsን ያነባል፤ driver አይበድርም፣ ሠንጠረዥም አይፈልግም። `SockReadyTable` ለእያንዳንዱ slot የ`ReadyKey` generation ያረጋግጣል፤ ከጊዜው ዘግይቶ የመጣ kernel event ነፃ የተደረገ ወይም እንደገና ጥቅም ላይ የዋለ slot አይመታም።
- Half-closeና አሮጌ ስህተቶች መለየት፦ `EPOLLRDHUP` እንደ`RD_EOF` ይመዘገባል፤ peer የwrite ጎኑን መዝጋቱን ብቻ ያመለክታል፤ write ጠባቂዎችን አያነቃቃም። `WouldBlock` ሲደርስ cached bitsንና አሮጌውን `RD_ERR` ያጸዳል፤ ገና ያለ ስህተት በሚቀጥለው `EPOLLERR` ይላካል።
- የsignal አልባ መላክ፦ ሁሉም የ`send` መንገዶች `MSG_NOSIGNAL` ይይዛሉ፤ peer reset ስህተት ሆኖ ይመለሳል፤ `SIGPIPE` አይፈጥርም።
- የሶኬት busy polling፦ `DriverCfg.net_busy_poll_us` ከዜሮ የሚበልጥ ከሆነ፣ ሶኬት ሲዋሀድ (`sock_from_std_tcp` / `sock_from_std_udp` ጨምሮ) `SO_BUSY_POLL` አንድ ጊዜ ይዘጋጃል፤ `SO_INCOMING_CPU` ደግሞ ጥሪው በሚያደርግበት ክር ባለው ኮር መሠረት ይወሰናል፤ network stack የዚያን ሶኬት የፓኬት-መቀበያ soft interrupt በተመሳሳዩ ኮር እንዲያከናውን ያደርጋል። kernel አማራጮቹን ካልደገፈ ወይም አንዱንም ካለቀበለ ነባሩ የinterrupt መንገድ ብቻ ይቆያል፤ ማዋሀዱ ግን ይሳካል።
- በክሮች መካከል ማነቃቃት፦ `EpollWake` ከ`eventfd`ና ከጋራ `AwakeFlag` ይከተታል። ዒላማው loop ሲሰራ ምልክቱ ብቻ ይቀመጣል፤ ወደsleep መግባት ሲል ብቻ counter ይጻፋል፤ loop ከተዘጋ በኋላ ማነቃቃት ምንም አያደርግም።
- ንጹህ ዙር፣ zero borrow፦ የsignal arming ሁኔታ በ`EpollDriver` ላይ cached ይደረጋል፤ listener ከሌለ ሙሉው ዙር የsignal ሁኔታ borrowን ያለፋል። አራቱ thread-local delayed-release queues መጀመሪያ መባዣቸውን ይፈትሻሉ፤ ባዶ ዙር weak-reference downgrade አያደርግም፣ queueም አይበድርም።
- የgeneration slot table እንደገና ጥቅም፦ የdirectory / process / raw-descriptor watchና የmount watch slots በ[hio_slab](https://docs.rs/hio_slab) `GenSlab` ይተዳደራሉ፤ በindexና generation በO(1) ይፈለጋሉ፤ ከጊዜው ዘግይቶ የመጣ kernel event ነፃ የተደረገ ወይም እንደገና ጥቅም ላይ የዋለ slot አይመታም።
- የጋራ መሠረት እንደገና ጥቅም፦ [hio_posix](https://docs.rs/hio_posix) የፋይል thread poolና የሶኬት ረዳቶችን ይሰጣል፤ [hio_linux_sys](https://docs.rs/hio_linux_sys) ደግሞ topology፣ clock፣ signal engine፣ የጅምላ directory scan፣ process spawning፣ shared memory፣ file watchና raw-descriptor polling ይሰጣል፤ ሁለቱ Linux backends ተመሳሳዩን implementation ያጋራሉ።
- Zero-copy ውስጥ kernel፦ `fs`ና `tcp` በአንድ ላይ ሲከፈቱ `SendFileDriver` ይተገብራል፤ በ`libc::sendfile` የፋይል ክፍል ወደstream socket ይላካል፤ በአንድ ጥሪ እስከ 1 MiB ብቻ፤ send buffer ሲሞላ በwritable readiness ላይ ቆሞ መላኩን ይቀጥላል።
- Sync destruction፦ የ`EpollSock` `Drop` በጥሪው ክር ውስጥ interestን በcancel-safe መንገድ ያስሰርዛል፤ slotን ይመልሳል፤ descriptorን ይዘጋል፤ የተቆሙ tasksንም ያነቃቃል። `EpollFile` descriptorን በ`Rc<OwnedFd>` ያጋራል፤ በመንገድ ላይ ያሉ operations እያንዳንዳቸው clone ይይዛሉ፤ የመጨረሻው ያዥ ይዘጋዋል። ላዕለዎት ንብረቶች በነባሩ `sock_drop` / `file_drop` handleን በቀጥታ ያስወግዳሉ፤ መለቀቁ task አይላክም።
- የተለያዩ feature ክፍሎች፦ `net`、`tcp`、`udp`、`uds`、`fs`、`signal`、`shm`、`proc`、`tty`、`watch` እያንዳንዳቸው በራሳቸው gate ይተዳደራሉ፤ ተገቢዎቹ primitives በፍላጎት ይጨመራሉ፤ Linux ያልሆኑ targetsም መገንባት ይችላሉ።

## Feature gating

| የfeature ስም     | አብሮ የሚከፍት | አዲስ ችሎታ                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| ነባሪ ባዶ feature | ምንም       | `EpollPlatform`、`EpollDriver`、`EpollWake`                                                   |
| `net`      | ምንም       | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`፣ የሶኬት readiness ሁኔታና `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`    | የ`TcpDriver` implementation፣ vector send/receive፣ በadaptive size class የpool block ኪራይ ያለው managed packet reception፤ የ`EpollSock` `AsKtlsFd` implementation                  |
| `udp`      | `net`    | የ`UdpDriver` implementation፣ የ64 ፓኬቶች batch send/receive፣ ECN send/receiveና segmented send                                                        |
| `uds`      | `net`    | የ`UdsDriver` implementation፣ pathና abstract namespace sockets                                                               |
| `fs`       | ምንም       | `EpollFile`、`FsDriver`、`FsExtDriver`፣ የጋራ [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) engine                                          |
| `signal`   | ምንም       | `SignalDriver`፤ የsignal handle የhio_linux_sys `LinuxSignal` ነው                                                |
| `shm`      | ምንም       | `ShmDriver`ና `EpollShm`                                                                                 |
| `proc`     | ምንም       | `ProcSpawnDriver`、`proc_spawn`ና `proc_kill`                                                            |
| `tty`      | ምንም       | `TtyDriver`ና `EpollRawGuard`                                                                            |
| `watch`    | ምንም       | `WatchDriver`፣ directory watch፣ የprocess exit መጠባበቅና raw-descriptor መጠባበቅ                                                     |

`fs`ና `tcp` በአንድ ላይ ሲከፈቱ `EpollDriver` ተጨማሪ `SendFileDriver` ይተገብራል።

## የፋይል አቀማመጥ

- `src/lib.rs`፦ የmodule ድርድር፣ feature gatingና የcrate root public exports።
- `src/epoll.rs`፦ `EpollPlatform`、`EpollDriver`፣ የ`epoll` event loop፣ የጋራ readiness ሁኔታ `ReactorInner`ና auxiliary drain።
- `src/wake.rs`፦ ከ`eventfd`ና `AwakeFlag` የተformed `EpollWake`።
- `src/net.rs`፦ `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`፣ የ`ReactorHost` implementation፣ `NetDriver` / `NetStdDriver` ወደጋራ engine forwarding፣ እንዲሁም የread readiness cache gate (`note_stream_read`)።
- `src/tcp.rs`፦ `TcpDriver` forwardingና የ`StreamVecHost` `MSG_NOSIGNAL` ያለው vector send።
- `src/udp.rs`፦ `UdpDriver` forwardingና የ`UdpBatchHost` ፓኬት-በፓኬት fallback።
- `src/uds.rs`፦ `UdsDriver` forwarding፤ pathና abstract namespace በጋራ engine ይኮዳሉ።
- `src/fs.rs`፦ opaque `EpollFile` handle፣ `FsBlockHost` bindingና `FsDriver` forwarding፤ አጠቃላይ operations በ`hio_fsblock::op` ይሰጣሉ።
- `src/fs_ext.rs`፦ `FsExtDriver`፣ scatter-gather read/write፣ range locks፣ linksና timestamps።
- `src/fs_bulk.rs`፦ የhio_linux_sys batch directory scanና volume-information queries ለdisk pool ይሰጣል።
- `src/signal.rs`፦ `SignalDriver`፤ ከhio_linux_sys process-level signal registry ጋር ያገናኛል።
- `src/watch.rs`፦ `WatchDriver`ና በ`GenSlab` ላይ የተመሠረተ token slot table፤ directory፣ process exitና raw-descriptor waits።
- `src/mount.rs`፦ የmount-table watch `EpollMountWatch`ና በ`GenSlab` ላይ የተመሠረተ wait slot table።
- `src/proc.rs`፦ `ProcSpawnDriver`፤ ከhio_linux_sys process-spawning implementation ጋር ይታሰራል።
- `src/shm.rs`፦ `ShmDriver`ና `EpollShm`።
- `src/splice.rs`፦ `SendFileDriver`፤ በ`libc::sendfile` የፋይል ክፍሎችን ያስተላልፋል።
- `src/net_ext.rs`፦ የ`NetExtDriver` socket tuningና native-handle export።
- `src/uds_pass.rs`፦ multi-descriptor passing፤ `MAX_PASS_FD`ና የsend/receive ረዳቶች ከጋራ engine ይመጣሉ።
- `src/tty.rs`፦ terminal raw modeና መጠን read/write።
- Topologyና clock በhio_linux_sys ይሰጣሉ፤ ይህ crate እንደገና አያወጣቸውም።

## አጠቃቀምና በይነገጾች

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // ሌሎች ክሮች EpollWake ከኮፊ አድርገው wake መጥራት ይችላሉ።
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### መሠረታዊ driverና በክሮች መካከል ማነቃቃት

- `EpollPlatform` `Platform`ን ይተገብራል፦ `probe_topo` የhio_linux_sys `LinuxTopo` ይመልሳል፤ `new_driver` ከአሁኑ ክር ጋር የተታሰረ `Rc<EpollDriver>`ና በክሮች መካከል clone ሊደረግ የሚችል `EpollWake` ይፈጥራል። `EpollDriver::new` private ነው፤ ግንባታ ሁሉ በዚህ በር ያልፋል።
- `EpollDriver` `IoDriver`ን ይተገብራል፦ `flush_submit` (readiness model submission queue የለውም፤ በዚህ ዙር የተlocked የsignal delivery ብዛት ይመልሳል)፣ `submit_wait`፣ `reclaim_idle`፣ `has_dirty_reclaim`፣ `raw_poll_handle` (`epoll` descriptor ይመልሳል)ና `local_wake`።
- `EpollDriver::cfg()` በግንባታ ጊዜ ያለውን `DriverCfg` ይመልሳል፤ `register_aux_drain` weak-reference auxiliary drain hook ይመዘገባል፤ `fs` ከተከፈተ `fs_pool_started`ና `fs_pool` የዚህን loop disk pool በቅደም ተከተል ያሳውቃሉና ያስጀምራሉ።
- `EpollWake` `RemoteWake`ን ይተገብራል፤ `wake` በማንኛውም ክር መጠራት ይችላል። Handle በ`new_driver` ይፈጠራል፤ clones ተመሳሳዩን `eventfd` ያጋራሉ፤ loop ከተዘጋ በኋላ ጥሪው ምንም አያደርግም።
- `hio_posix::aux::AuxDrain::drain` በዚህ ዙር የተprocessed የentries ብዛት ይመልሳል። `submit_wait` ከsleep በፊትና ከተመለሰ በኋላ የተመዘገቡ ምንጮችን አንድ ጊዜ ያዝራል፤ core ክሮች ያስገቧቸው entries timer መጠበቅ አያስፈልጋቸውም።

### Topologyና clock

- የhio_linux_sys `LinuxTopo` `Topology`ን ይተገብራል፤ ጥቅም ላይ ሊውሉ የሚችሉ logical CPUsን ያነባል፤ `pin_current`ና `pin_verify` core binding ይሰጣል።
- የhio_linux_sys `LinuxClock` `Clock`ን ይተገብራል፤ `now_ns` monotonic clock ያነባል፤ `mono_now_ns` የተመሳሳዩን clock nanosecond timestamp ይመልሳል።
- `platform::IS_NATIVE` አሁኑ build Linux platformን ያነጣጠረ መሆኑን ያመለክታል።

### ሶኬቶችና buffers

`net` feature መክፈት ያስፈልጋል።

- `UnboundSock` ገና ለloop ያልተሰጠ descriptorን ይጠቅላል፤ `AsRawFd`ና `AsFd` ይተገብራል፤ በ`domain`ና `sock_type` protocol familyንና typeን ማየት ይቻላል፤ በvalue ደግሞ ወደዒላማ ኮር ይተላለፋል።
- `EpollSock` በloop የተዋሀደ ሶኬት ነው፤ `raw_fd`፣ `domain`፣ `sock_type`ና `AsRawFd` ይሰጣል። ይህ type በክሮች መካከል መንቀሳቀስ አይችልም፤ ከተዘጋ በኋላ `raw_fd` `-1` ይመልሳል።
- `EpollBufPool`ና `EpollManagedBuf` በ[hio_buf](https://docs.rs/hio_buf) ውስጥ የ`ManagedBufPool`ና `ManagedBuf` type aliases ናቸው፤ ከሌሎች backends ጋር ተመሳሳዩን implementation ያጋራሉ።
- `EpollDriver` `NetDriver`ን ይተገብራል፦ `sock_open`፣ `sock_adopt`፣ `buf_pool_new`፣ `sock_close`ና ነባሩ `sock_drop`፤ በተጨማሪም `NetStdDriver`ን ይተገብራል፤ `sock_from_std_tcp`ና `sock_from_std_udp` ይሰጣል።
- አዲስ የተፈጠሩ descriptors ሁሉ nonblockingና `FD_CLOEXEC` ይደረጋሉ፤ በ`SockCfg` መሠረትም address reuse፣ send/receive buffersና `IPV6_V6ONLY` እና ሌሎች አማራጮች ይተገበራሉ።

### TCPና ፋይል መላክ

`tcp` feature መክፈት ያስፈልጋል።

- `EpollDriver` `TcpDriver`ን ይተገብራል፦ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec`ና `tcp_shutdown`።
- `tcp_connect_with` መጀመሪያ መደበኛ ግንኙነት ያደርጋል፤ ከዚያ የመጀመሪያውን ፓኬት ይልካል፤ async connect writable readinessን እንደsignal ይጠቀማል፤ `SO_ERROR` ደግሞ ስኬትንና ውድቀትን ይለያል።
- `tcp_recv_managed` kernel ባደረሰው read readiness ብቻ ይተማመናል፤ በእያንዳንዱ ሶኬት 3-bit adaptive size class (K1/K2/K4/K16/K64፤ መነሻ K4) pool block ይከራያል፦ block አቅሙ ሙሉ ሲነበብ አንደ ደረጃ ያደጋል፤ ተከታታይ አጫጭር reads ከተከሰቱ አንድ ደረጃ ይወርዳል፤ `EAGAIN` ደረጃውን ያቆያል። Hot path ከእንግዲህ `FIONREAD` አይጠራም፤ አሮጌ ጠርዞችን በ`MSG_PEEK` እንደገና ማረጋገጥም አያስፈልግም፤ `FIONREAD` እንደ`NetExtDriver::sock_fionread` public capability-query interface ብቻ ቀርቷል።
- Vector receive `readv`ን ይጠቀማል፤ vector send ደግሞ `MSG_NOSIGNAL` ያለው `sendmsg` ይጠቀማል፤ እስከ 16 `iovec` በstack ላይ ይቀመጣሉ፤ ከዚያ በላይ ወደheap ይዛወራሉና በ`UIO_MAXIOV` ይገደባሉ። `tcp_send_zc` በ`epoll` ላይ zero-copy path የለውም፤ ከ`tcp_send` ጋር ተመሳሳይ ነው።
- `fs`ና `tcp` በአንድ ላይ ሲከፈቱ `SendFileDriver::send_file_raw` በ`sendfile` የፋይል ክፍል ያስተላልፋል፤ offset በ`i64` ሊወከል ከማይችል ከለፈ ስህተት ይሰጣል፤ length በሚቀረው ሊወከል በሚችል ክፍል ይቆረጣል፤ zero-length request በቀጥታ ይመለሳል።

### UDP transport

`udp` feature መክፈት ያስፈልጋል።

- `EpollDriver` `UdpDriver`ን ይተገብራል፦ synchronous configuration `udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፤ asynchronous send/receive `udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`፤ nonblocking fast paths `try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`።
- የአንድ batch ከፍተኛው ገደብ 64 datagrams ነው። Batch send/receive ሙሉ batchን በአንድ `recvmmsg`፣ `sendmmsg` ማጠናቀቅ ይመርጣል፤ kernel ካልተገበራቸው ፓኬት-በፓኬት `recvmsg`፣ `sendmsg` ይመለሳል።
- `set_gro` `UDP_GRO`ን ያዘጋጃል፤ `gso_max_seg` በአንድ የሙከራ setting የ`UDP_SEGMENT` ድጋፍን ይፈትሻል፤ በaddress family የpayload ከፍተኛ ገደብ ይመልሳል (IPv4 65507፣ IPv6 65487)፤ ሙከራው ወይም reset ካልተሳካ 1 ይመልሳል፤ `udp_send_gso` እስከ 64 segments በአንድ `UDP_SEGMENT` ያለው `sendmsg` ያዋህዳል።
- የconnected socket የመድረሻ አድራሻ በadoptionና `udp_connect` cached peer ይረጋገጣል፤ batch send በእያንዳንዱ batch `getpeername` አይጠራም፤ የመድረሻ አድራሻ ካልተመሳሰለ እንደ`EISCONN` ይቀበላል።

### Unix domain sockets

`uds` feature መክፈት ያስፈልጋል።

- `EpollDriver` `UdsDriver`ን ይተገብራል፦ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send`ና `uds_shutdown`፤ filesystem pathsና የመጀመሪያ byte NUL የሆነ abstract namesን ይደግፋል።
- `uds_bind` `EADDRINUSE` ሲያጋጥም መጀመሪያ pathን ይፈትሻል፤ ገና socket file ሆኖ ግንኙነትን የሚከልክል stale entry ብቻ ከተሰረዘ በኋላ እንደገና ይሞከራል፤ active listenersና መደበኛ ፋይሎች እንዳሉ ይቆያሉ።

### የፋይል operations

`fs` feature መክፈት ያስፈልጋል።

- `EpollFile` `raw_fd`፣ `AsRawFd`ና `Debug` ይሰጣል። ከተዘጋ በኋላ `raw_fd` `-1` ይመልሳል።
- `EpollDriver` `FsDriver`ን ይተገብራል፦ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ ነባሩ `file_drop`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir`።
- `file_open` `O_DIRECT`ና cache-drop hintsን ይደግፋል፤ positioned read/write `pread`ና `pwrite` ይጠቀማል፤ የጋራ file cursor አይንቀሳቀስም፤ የ`file_sync` `SyncMode::Data`ና `Barrier` `fdatasync` ይጠቀማሉ፤ `Full` ደግሞ `fsync`።
- `EpollDriver` `FsExtDriver`ን ይተገብራል፦ `file_from_raw`፣ `file_readv_at`፣ `file_writev_at`፣ `file_try_lock_range`፣ `file_unlock_range`፣ `fs_read_link`፣ `fs_symlink`፣ `fs_hard_link`ና `fs_set_time`።

### Signals

`signal` feature መክፈት ያስፈልጋል።

- `EpollDriver` `SignalDriver`ን ይተገብራል፤ `Cap::signal` `POSIX_SUPPORTED` ነው፤ `signal_open`፣ `signal_next`ና `signal_close`ንም ይሰጣል፤ signal handle `hio_linux_sys::signal::LinuxSignal` ነው፤ ከ`io_uring` backend ጋር ተመሳሳዩን process-level signal registrationና handler ያጋራል።
- Arming ሁኔታ በdriver ላይ cached ይደረጋል፤ `signal_open` true ያደርገዋል፤ `signal_close`ና loop መዝጋት በእውነተኛው ሁኔታ ያድሳሉ፤ listener በሌለባቸው ዙሮች signal state አይበደርም።

### Cross-platform build

Linux ያልሆኑ targets ላይ የcrate ዋና አካል ባዶ ነው፤ driver፣ network፣ fileና signal types አይኖሩም። ስለዚህ ላዕለዎት workspace በmacOS፣ Windowsና በሌሎች አካባቢዎች cross-platform compileና check ማከናወን ይችላል።
