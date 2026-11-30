# hio_linux

hio ሪታይም ኦፕሬቲንግ ሲስተም ፋሴ፣ `io_uring` ሙሉ-ክነሚታ ኪደንስ-ሎፕ ከምኡም `epoll` ዝግጁ-ክነሚታ ኪደንስ-ሎፕ ይህብ። ትካፍል ጆፕሎጂ ትንቢት፣ ክሮስ-ፌድ ምንጋዝ፣ ቀዝሞ ፋይል-ስላት፣ TCP፣ ኮሪ TLS፣ UDP ባች-ፕሮሰሲንግ ከምኡም ስጥንት-ስብሰባ፣ Unix ዶሜን-ሶኬት ከምኡም ፋይል ኤሲንክ-ረሊ ተግባራት ንቅሉ ጆሬን ይህብ።

ሓደ ሪለዝ በዚ ውህደት ግዚያዊ ክምጣት ውሳነ ኦፐሬቲንግ ሲስተም ፋሴ ይህብ፦ ሓድስ ኮሪ `io_uring` ይጓዛ፣ ቅድመ ኮሪ ወይ ተጠገዝ ኮንቴይነር ተመላሽ `epoll` ይጓዝ። ክልቲኖም ሎፖች ሓደ ነጻ ግሌስ ዓይነታት ይጋራሉ፤ `LinuxDriver` ከምኡም ኩሎም ሔንድላት ኮምፒል-ግዚያዊ ፋሴ ኢንዉም ይኮኑ፣ ፕሮቶኮል ኬላ ውሁዳት ውዕሎ ምፍላጥ ኣየድገ።

ሙሉ-ክነሚታ ኮሪ ጥዋዕታታት ክምለሳ ክሳብ ማዕበል ከምኡም መግለጺ ኩነታት ይሕዙ፣ ቀላል ሲስተም ፌድ ድሕሪ ሓደ ሳጹን ኣይተኣተመን። `hio_linux` ሳጹን ኢንሳንስ፣ዝሓዘ ስላታት ከምኡም ማዕበል ፖል ብቀዝሞ ሓደ ስራሕ ጆሬን ይጠቕም፣ ክሮስ-ፌድ ክፋል ምንጋዝ ሔንድል `LinuxWake`; ምንጋዝ ቀዳሞት ሓባራዊ ኣቶሚክ ግሉጽ መጠን ይኸውን፣ ተመሳሳሊ ፕሮሰስ ስራሕ ጆሬን ብቐጥታ ብመስክ ሳጹን ሙሉ ክነሚታ ኪደንስ ክልኣክ ይኽእል።

## ዋና መኖያ ክፍሎች

- ክልተ-ፋሴ ኦቶማቲክ መጥቀም፦ `LinuxBackend` ኦቶ፣ ትጽቢት `io_uring` ከምኡም ትጽቢት `epoll`; ኦቶማቲክ ሞድ ትንቢት ውግባት ናብ ፕሮሰስ-ኣንፈት ሳድ-ሲክ ካሽ (ዘይፍለጥ፣ ዝተፈቕደ፣ ዘይተፈቕደ) ይኣትዉ። ዘይፍለጥ ግዜ ቀዳሞት `io_uring_disabled` ይኸትት፣ ካልኣይ ግዜ ሳጹን ይፈጥር፣ ተሳኢሉ ዝተፈቕደ፣ ተቐቢሉ ዘይተፈቕደ ይምዝግ; ዝተፈቕደ ግዜ ቀጥታ ሳጹን ይፈጥር፣ ኣብ ሪታይም ዝተወገደ ግዜ ዘይተፈቕደ ናብ ዝሓለፈ ይቕይር; ዘይተፈቕደ ግዜ ቀጥታ `epoll` ይጓዝ። ቅጠ ዝኾነ ሪሶርስ ክፍሊ ተመላሽ ጥራይ፣ ካሽ ኣይቕይርን።
- ጌፋ ማህፀን፦ `io_uring_setup` `ENOSYS`፣ `EPERM`፣ `EACCES` ወይ `EINVAL` ምስ ይመልስ ቅዳሓይድ ዘይተፈቕደ ተጠቒሱ ናብ `epoll` ይቕየር፤ `io_uring_disabled=2` ዘለዎ ሲስተም ትንቢት ኣየካይድን። ቅጠ ክፍሊ ወጻኢ ካልኣይ ጌፋታት ብዘይ ቀሊልታት ንላዕሊ ይኸዱ፣ ካሽ ኣየደልን።
- ሔንድል ክሮስ-ፋሴ ማህፀን፦ `epoll` ሎፕ ሶኬት ወይ ፋይል ናብ `io_uring` ገይደር ምምሓድ `InvalidInput` ይህብ፣ ናብቲ ሎፕ ዘይተኣለ መግለጺ ኣይገፍትን።
- ያለ መጨቀለያ ከርኔል መዋቅር፡ የቅረጽ ዝርዝር ክፍሎች፣ የተጠናቀቁ ዝርዝር ክፍሎችና የተጋራ ሉጅ ጫፎች በከርኔል አቢ-አይ-አይ በቫይት-ቫይት የተስማሙ፣ በኮምፒል-ታይም መጠንና አግድ ውጥረት የሚፈተሹ፣ በማናፈሻ መጨቀለያ ልብ አይደሉም።
- ተደጋጋም ስልጠና ውይይት፡ የሉጅ መነሻ በከርኔል ውግዛት ደረጃ መሠረት `EINVAL` ቅጣት ይመለሳል፤ ኦፐሬሽን ኮድ ፍለጋና የሉጅ መግለጫ መገልገል ሁሉም ይሞከራሉ እና ሲጠፉ ወደ ሁሉም-ሰው መንገድ ይመለሳሉ።
- ሙላቅ ኮር-ማሻገሪ አውጪ፡ `LinuxWake` የግንባታ ቅጣት፣ `eventfd` እና የግብይት ሉጅ መግለጫ ይይዛል፤ ግብይት ኮር ጫፍ ላይ ሲሆን የሲስተም ጠቋሚ አይነካም፣ ኮር-ማሻገሪ የሥራ ኮሮች በ`IORING_OP_MSG_RING` ያለ ሚሽን ማስገባት ይፈላጊ ይሸማላሉ፣ የመደበኛ ንጽሆች ወደ `eventfd` ይመለሳሉ።
- አሲንክሮነስ ማቋረጥና አትኩር መመለስ፡ `OpFuture` በእንቅብ ውጥረት ሲተባበስ የማከማቻ ባህሪን ወደ ክፍል አገልጋይ ያስገራ እና አሲንክሮነስ ማቋረጥ ይቀርጻል፣ ከርኔል ግድፍ መመልሱ ከተፈጸመ በኋላ የማከማቻ፣ የማከማቻ ሉጅ ማስተዋወቅ ወይም አዲስ የመቀበያ መግለጫ ይፈታግባል።
- የአንድ ጊዜ ማስገባት መጠበቅ፡ የማስታወቂያ ማጭማጭ እና የተዘጋጀ ማስገባት በአንድ `submit_and_wait(1, ...)` ውስጥ ወደ ኩርነል ይገባሉ፣ የመጠበቅ ዙር ለማስገባት ተጨማሪ የስርዓት ጥያቄ አይከፍልም።
- የጊዜያዊ መጋጠሚያ እንደገና ጠቀም፡ የታራራ መንገድ ክፍት እና ንክኪ የተሳሰረ-ተጠቃለለ በአኪተሩ ውስጥ `ScratchPool` ይካፈላሉ፣ የመንገድ መጋጠሚያ እና `iovec` ሰንጠባ ለአብዛኛዎቹ ዙሮች እንደገና ይጠቀማሉ፣ ሲቆዩም በመጠቀም ገደብ መከፋፋሊያ መመልሰ ይከናወናል።
- አንድ ሴት ፍለጋ፡ የተጠናቀቀ ውጤት በአንድ `get_checked_mut` ጊዜ በአንድ ጊዜ ትውድርን ይረዳል እና ሴቱን ይገኛል፣ ቀድሞ ተቆጥሮ ወይም ያልፈ ውጤቶች በቀጥታ ይገድላሉ፣ እንደገና ፍለጋ አይደለም።
- ተዛማጅ ፈራሽ፡ `LinuxFile` እና `LinuxSock` አንድ-አምሳሊ `Rc<OwnedFd>` ይካፈላሉ፣ በጊዜ ውስጥ ያሉ ተግባራት እያንዳንዳቸው ክሊኦን ይይዛሉ፤ `Drop` በጠቀሜታ ጊዜ በማሳሰቢያ ንጥረ ነገር ላይ የማሰቀሚያ ደህንነት ያለው ክፈት በ `file_drop` / `sock_drop` ይከናወናል፣ ማስጀመሪያ ሥርዓት አይጨምርም።
- ሁኔታ-ዝምድና የፈራሽ መመልሰ፡ `has_dirty_reclaim` `slab` ውስጥ መመለስ ይቻላሉ ገጻት ሲኖሩ፣ የመመለሻ መስጠት ክፍት ሲሆን ወይም የተዘጋጀ መጋጠሚያ በመጠቀም ገደብ ሲገፋ እንጂ ብቻ እውነት ይሆናል፣ ባዶ ዙር ስለዚህ ያለመዞር ገድ ሊጠብቅ ይችላል።
- ቅኑዕ ባህሪ ክፋላት፦ `uring`፣ `poll` ከምኡም `net`፣ `tcp`፣ `udp`፣ `uds`፣ `fs`፣ `ktls`፣ `signal`፣ `shm`፣ `proc`፣ `tty`፣ `watch` ብኣጋጣሚ ገዛእ-ራ ክፉት ኮምፒል ይኸውን፤ ዘይ-Linux ተቓራኒ ኮምፒል ንኹሉ ሲክ ጂክ ይገብር፣ ኣብ ላዕሊ ዳርጋ ስራሕ-ሓዘ ማህፀን ክሊ-ፕላቶም ትንቢት ከምዝግብር ይኽእል።
- ሃርድዌር ከምኡም ዋጋ ትንቢት፦ `tune` ሞዱል `topology/core_type` ከምኡም `cpu_capacity` ትንቀስ ናብ Perf/Eff ኮሪ ምፍላይ (ፋይል ዘይሃልዩ ወይ ዋጋ ዘይፍለጥ ግዜ ኩሉ Perf ተቓሊዑ)፣ ባዕሉ ፕሮሰስ cgroup v2 `cpu.max` (ወይ v1 `cpu,cpuacct` ማውንት ንኡስ `cpu.cfs_quota_us`) ኣንከስትን ሰመር-ቼን ብምጥቃም CPU ኳቶታ ይፍለ፣ ካብ ACPI ፕላቶም ጥያቐ ወይ ባትሪ ኩነታት ዝተሓተ-ፓወር ሞድ ይፍለ፤ `profile_env` ውግባት ናብ `ProfileEnv` ይገብር። `probe_eff_cpu_li` ብሓደ ትንቢት ኣብ ጉዕዞ ዓፊን-ፋይ-ሂት ኮሪ ስርዓት ይህብ፣ `confine_eff_cpu` ብሎኪንግ ዋርከር ኣብቲ ስብሰባ ይጠግን፣ `bind_local_numa` ንመጀመርታ ዝተፈቕደ ኮሪ NUMA ኖድ `MPOL_PREFERRED` ይገብር፣ ጆፕሎጂ ዘለዎ ጥዋዕታ ናብ `bind_local_numa_node` ቀጥታ ኖድ ብምግላጽ ይቀይር፤ ኮሪ ዘይፍቅድ፣ ፈቃደ ዘይሃልዩ ወይ ኖድ ወጻኢ ሲት ግዜ `false` ይመልስ፣ ክትን ዘይብሉ።
- ሓባራዊ Linux ፕሪሚቲቭ፦ ጆፕሎጂ፣ ሰዓት፣ ሲግናል ኢንጂን፣ ባች ዲረክቶሪ ስካን፣ ፕሮሰስ ምፍጣር፣ ሓባራዊ ማዕበል፣ ፋይል ምክትታል ከምኡም ኮሪ TLS ብ [hio_linux_sys](https://docs.rs/hio_linux_sys) ብሓደ ገጾ ተግባራት ይግበር፣ እዚ ክሬት ቀዋሚት ምትእስሳር ከምኡም ምሕዋስ ጥራይ ይገብር።

## የክፍል መቆጣጠሪያ

| ባህሪ ስም   | ተዓዘብ ቕርፅ              | ሓድስ ተግባራት                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| ቀርፅታ ባህሪ | `uring`፣ `poll`       | ክልተ-ፋሴ ከምዝመርጽ                                                                                   |
| `uring`  | ኣዋርኪ                | `io_uring` ሙሉ-ክነሚታ ሎፕ፣ ግዙእ ሳጹን ኦፕሬሽን-ኮድ `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` ዝግጁ-ክነሚታ ሎፕ                                                                             |
| `net`    | ኣዋርኪ                | ክልተ-ፋሴ ዝጋራ `UnboundSock`፣ `LinuxSock`፣ `LinuxBufPool`፣ `LinuxManagedBuf`፤ `io_uring` ቀዝሞ ፋይል-ስላት ሰንጠረፍ |
| `tcp`    | `net`                 | `TcpDriver`፤ `io_uring` ማዕበል-ሳጹን ማሕፀን ውዕሎ (ኣብ ልዕሊ `ENOBUFS` ተመላሽ) ከምኡም `SEND_ZC`፣ `epoll` ዝግጁ ገይደር ምሕሻብ ከምኡም ምልኣኽ   |
| `ktls`   | ኣዋርኪ                | `SOL_TLS` / `TCP_ULP` ኪ ቲ ኢ ሲ ክብርት፤ `tcp` ብሓደ ብሎ ግዜ `LinuxSock` `AsKtlsFd` ይገብር                      |
| `udp`    | `net`                 | `UdpDriver`፣ 64 ፓኬት ባች ምሕሻብ ከምኡም ምልኣኽ ከምኡም ዘይ-ብሎኪ ታ ውዕል ሓያል መንገዲ፤ `io_uring` ተወሳኺ GSO/GRO ስጥንት-ስብሰባ                   |
| `uds`    | `net`                 | `UdsDriver` ምግባር፣ `AF_UNIX` መንገዲ ከምኡም ምሁራዊ ሶኬት ኤሲንክ ምትእስሳር ከምኡም ምሕሻብ-ምልኣኽ                                       |
| `fs`     | ኣዋርኪ                | `LinuxFile`፣ `FsDriver` ጽንሰ-ቦይ ምንቃብ-ምጽሓፍ፣ `O_DIRECT`፣ `fsync`/`fdatasync`፣ ቅድመ-ምቅራር ከምኡም ዲረክቶሪ ጽብታ            |
| `signal` | ኣዋርኪ                | `SignalDriver`፣ `LinuxSignal`፤ ክልተ-ፋሴ ዝጋራ `sigaction` ማሕፀን ከምኡም ምንጋዝ መግለጺ ስላት                   |
| `shm`    | ኣዋርኪ                | `ShmDriver` ከምኡም `LinuxShm`                                                                      |
| `proc`   | ኣዋርኪ                | `ProcSpawnDriver`፣ `proc_spawn` ከምኡም `proc_kill`                                                  |
| `tty`    | ኣዋርኪ                | `TtyDriver` ከምኡም `LinuxRawGuard`                                                                 |
| `watch`  | ኣዋርኪ                | `WatchDriver`፣ ዲረክቶሪ ምክትታል፣ ፕሮሰስ ምውዳእ ምጽባይ ከምኡም ግዙእ መግለጺ ምጽባይ                                           |

ባህሪ ኣይኮንን `uring` ወይ `poll` ካብኡ ሓደ ኣድሊ፣ እንተዘይኮይኑ Linux ተቓራኒ ኮምፒል ክትን ይገብር። `fs` ከምኡም `tcp` ብሓደ ብሎ ግዜ፣ `LinuxDriver` ተወሳኺ `SendFileDriver` ይገብር፦ `io_uring` ፒፕ ፖል `splice` ይጓዛ፣ `epoll` `sendfile` ይጓዝ።

## የፋይል ስርጭት

እዚ ክሬት ኣይኮንን ፋሴ ምምረጽ ከምኡም ትሕዋስ ሔንድል ኬላ ይዓብይ፣ ክልቲኖም ኪደንስ-ሎፕ ተግባራት ኣብ ዝሓባሩ ፋሴ ክሬት ኣለዉ።

- `src/lib.rs`፡ የሞዱል ድርጅት፣ የክፍል መቆጣጠሪያና ክሬት ጫፍ መጋረጃ ኃሪጋ።
- `src/tune.rs`፦ P/E ኮሪ ዓይነት ከምኡም ዓፊን-ፋይ-ሂት ኮሪ ስርዓት፣ cgroup CPU ኳቶታ፣ ዝተሓተ-ፓወር ኩነታት ከምኡም NUMA ህንጡዕ ባንዲንግ ትንቢት።
- `src/select/mod.rs`፦ `LinuxBackend` ምምረጽ፣ ሓደ-ጊዜ ትንቢት፣ `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ከምኡም ኩሎም ሔንድል ኢንዉም ቀዋሚት ምሕላፍ።
- `src/select/net.rs`፦ ክልተ-ፋሴ ዝጋራ `UnboundSock`፣ `LinuxSock`፣ `LinuxBufPool`፣ `LinuxManagedBuf`፣ ከምኡም `LinuxSock` `AsKtlsFd` ቁልፊ ምቕራብ።
- `src/select/tcp.rs`፣ `udp.rs`፣ `uds.rs`፣ `fs.rs`፣ `ext.rs`፣ `mount.rs`፦ ኩሎም ገይደር ቀዋሚታት ብሕጂ ፋሴ ናብ `io_uring` ወይ `epoll` ይገልግሉ።
- ጆፕሎጂ፣ሰዓት፣ሲግናል ኢንጂን፣ባች ዲረክቶሪ ስካን፣ፕሮሰስ ምፍጣር፣ሓባራዊ ማዕበል፣ፋይል ምክትታል ከምኡም ኮሪ TLS ብ hio_linux_sys ይግበር፣ ክሬት ሱር ጥራይ `LinuxTopo`፣`LinuxClock`፣`mono_now_ns`፣`LinuxSignal`፣`LinuxShm`፣`LinuxDirWatch` ከምኡም kTLS ኢንተርፌስ ይሕልፍ።
- `io_uring` ሙሉ-ክነሚታ ተግባር (ኮሪ ABI፣ ሳጹን፣ ምሕላፍ፣ ምንጋዝ፣ ሶኬት፣ ማዕበል-ሳጹን ከምኡም ፋይል ፕሪሚቲቭ) ኣብ [hio_uring](https://docs.rs/hio_uring) ኣሎ።
- `epoll` ዝግጁ-ክነሚታ ተግባር ኣብ [hio_epoll](https://docs.rs/hio_epoll) ኣሎ።
- `examples/wake_cancel.rs`፡ ኮር-ማሻገሪ አውጪ፣ አሲንክሮነስ ነፍስተ-ጥበቃ እና የጊዜ ማቆየት የማከማቻ መመለሻ መርሐፍጻ።

## መጠቀምና መዋቅር

ከታች ባለው ሙሉ ተግባራዊ ምሳሌ `examples/wake_cancel.rs` ይመሳሰላል፦

```rust
//! ኣብ ሓደ Linux ኪደንስ-ሎፕ ማህፀን ምንጋዝ፣ ኤሲንክ ኖፕ ከምኡም ግዜ-ትኹር ማዕበል ምምላስ።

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// ሪታይም ኣርእስቲ።
  pub fn run() -> io::Result<()> {
    // ግዙእ ኖፕ ከምኡም ግዜ-ትኹር ስላት ኣብ ሙሉ-ክነሚታ ፋሴ ጥራይ ይርከብ።
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ቀላል ሲስተም ፌድ ሳጹን ኣይህብን፣ ስለዚ ኪደንስ ሕብሪ ክሃብ ጥራይ ይኽእል።
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ኤሲንክ ኖፕ ብቲ ሓደ ሎፕ ይምላእ።
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ግዜ-ትኹር ማዕበል ቅሳቐይ ይጠቕም፣ ግዜ ይኹን ምስ ዝበጽሕ ብቀሊል ይመላስ።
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

### ፋሴ ምምረጽ

- `LinuxBackend::Auto` ቅርፅ ማህፀን ትንቢት፦ ኤንቫይሮንመንት ቍጽፊ `HIO_LINUX_BACKEND` ቀዳሞት፣ ቀጺሉ `/proc/sys/kernel/io_uring_disabled` ይንቀስ፣ ኣብ መወዳእታ ብሓደ ቅኑዕ `io_uring_setup` ይረጋግጽ፤ ተሳኢሉ ዝተፈጥረ ሳጹን ቀጥታ ኣብ ስራሕ ይእተው፣ ተወሳኺ ትንቢት-ሳጹን ኣይፈጥርን።
- `HIO_LINUX_BACKEND` `auto`፣ `uring`፣ `io_uring`፣ `epoll` ከምኡም `poll` ይቕበል፣ ካልኣይ ዋጋታት `InvalidInput` ይመልሱ።
- `LinuxDriver::with_backend` ግልጺ ትጽቢት ፋሴ ክገብር ይኽእል፤ ዘይተኮምፒልዋ ፋሴ ምስ ይጠልብ `Unsupported` ይመልስ።
- `LinuxDriver::backend` ዝተጠቐመ ሓቂ `IoUring` ወይ `Epoll` ይመልስ።
- `LinuxPlatform::new_driver` ማዕረ `LinuxDriver::new`፣ ኦቶማቲክ ሞድ ይጠቀም።

### መሠረታዊ ጌጋ እና ኮር-ማሻገሪ አውጪ

- `LinuxPlatform` `Platform` ያረጋግጣል፣ በ`new_driver` ምስጢርን በአሁኑ ንጽህ ጋር የተያያዘ `Rc<LinuxDriver>` እና ኮር-ማሻገሪ `LinuxWake` ይፈጥራል።
- `LinuxDriver` `IoDriver` ይገብር (`submit_wait`፣ `flush_submit`፣ `reclaim_idle`፣ `has_dirty_reclaim`፣ `local_wake`)፣ ከምኡም `nop`፣ `timeout_with_buf`፣ `submit_nop`፣ `submit_poll_in`፣ `take_slot_res` ከምኡም ኩነታት ምርኣይ ሜቶዳት (`setup_flag`፣ `feat_flag`፣ `supports_op`፣ `ring_registered`፣ `no_iowait`፣ `live_slot_cnt`፣ `live_page_cnt`፣ `msg_wake_cnt`፣ `event_wake_cnt`) ይህብ። `epoll` ፋሴ ግዙእ ሳጹን-ስላት የብሉን፣ እዞም ምርኣይ ሜቶዳት ዜሮ ወይ `false` ይመልሱ፣ ምሓላፍ ሜቶዳት `Unsupported` ይመልሱ።
- `LinuxWake` `RemoteWake` ይገብር፣ `wake` ንቀላል ፌድ ይጠቕም፣ `wake_from_core` ጥዋዕታ ፌድ ገይደር ምስ ይሕዝ ከምኡም ክልቲኡ ጫፍ `io_uring` ምስ ይኸውን ቀዳሞት መስክ-ሳጹን ቀጥታ ምሓላፍ ይገብር፣ እንተዘይኮይኑ ተመላሽ `eventfd` ይገብር።
- `op_code` ውስጣዊ ፍለጋ የሚጠቀሙትን `io_uring` ኦፐሬሽን ኮድ ቋሚዎች ያብራራል።

### ቶፖሎጂ ፍለጋና ሰዓት

- `LinuxTopo` `Topology` ያረጋግጣል፣ የሲስተም CPU፣ NUMA ኖድፁ፣ ሐጃ-ትሬድ ጥቅሎችንና cpuset/cgroup ገደቦችን ያነባው እና ኮር-ጣልቅ ማያያዝ ይሰጣል።
- `LinuxClock` `Clock` ያረጋግጣል፣ `mono_now_ns` ተከታታይ ናኖ-ሰከንድ ጊዜ ትዕዛዝ ይመልሳል።
- `platform::IS_NATIVE` አሁን ግንባታ ወደ Linux ፕላትፎርም እንደሆነ ያሳያል።

### ሁሉም-ሰው ሶክትፕ እና ቋሚ የፋይል ገበገባ

`net` ክፍል መክፈት ያስፈልጋል።

- `UnboundSock` ሓደ ኪደንስ-ሎፕ ናብ ዘይተኣለ ኣቐንፋዊ ሶኬት መግለጺ ይጽዋር ( `AsRawFd` ከምኡም `AsFd` ይገብር፣ `domain` / `sock_type` ፕሮቶኮል-ክብርትን ዓይነትን ይርኢ)፣ ብ `sock_adopt` ናብ ናይ-ዕላማ ኮሪ ክተንቀሳቐስ ይኽእል።
- `LinuxSock` ብ `io_uring` ወይ `epoll` ቫያንት ይገደስ፣ `raw_fd`፣ `domain`፣ `sock_type` ከምኡም `detach_fd` ይህብ፤ `io_uring` ቫያንት ተወሳኺ ቀዝሞ ፋይል-ስላት ኢንዴክስ `fixed_idx` ኣለዎ፣ ምስ ወለዳ ደረዝ ኦቶማቲካዊ ስላት ምውሳኽ ከምኡም መግለጺ ምውዳእ ይገብር።
- `LinuxBufPool` ከምኡም `LinuxManagedBuf` ብፔጂ-ኣሬና ተጠቒሙ ውዕሎ-ማዕበል ይህቡ፣ `buf_cap`፣`buf_len`፣`live_buf_cnt`፣`live_arena_cnt`፣`mapped_byte_cnt` ይርእዩ; `io_uring` ቫያንት ተወሳኺ `pbuf_active`፣`enobuf_cnt` ከምኡም ቀጥታዊ `alloc`፣ `epoll` ቫያንት ብኮሪ ባይት ሕቶ ምስ ዝጠልብ ይዕዘብ።
- ክልቲኡ ፋሴታት `LinuxDriver` `NetDriver` ይገብሩ (`sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new`፣ `sock_close`፣ ቅርፅታዊ `sock_drop`)፤ ቀዝሞ ፋይል-ሰንጠረፍ ምርኣይ (`fixed_fd_cap`፣ `fixed_fd_live_cnt`፣ `fixed_fd_active`) ኣብ `epoll` ንኡስ ይመልስ።

### TCP ግብነትና የከርኔል ማጥበብ

- `tcp` ክፍል ሲከፈት፣ `LinuxDriver` `TcpDriver` ያረጋግጣል፣ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with` (TFO ግንኝት ይደግፋል)፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown` ያካትታል።
- `tcp` እና `ktls` በአንድ ጊዜ ሲከፈቱ፣ `install_ktls_key`፣ `SOL_TLS`፣ `TCP_ULP`፣ `TLS_TX`/`TLS_RX`፣ `TLS_1_2_VERSION`/`TLS_1_3_VERSION`፣ `TLS_CIPHER_*` ቋሚዎች እና `TlsCryptoInfo` ቅብል-ጥቅሎች ይረጋላሉ፣ `LinuxSock` ተገቢ `AsKtlsFd` ባህሪ በከርኔል ውስጥ የላክ-መቀበያ ኪ ቁልፎች ማስገባት ያብራራል።

### UDP ጥቅልት ክፍፍልና ክፍፍል ማጥላት

`udp` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdpDriver` ያረጋግጣል፣ የሲንክሮኒስ ማስተኛ (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`)፣ አሲንክሮነስ ራራ-ጠባብና ጥቅልት ክፍፍል (`udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እና የልተጠበቀ ፈጣር መንገድ (`try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`) ያካትታል።
- ጥቅልት ግደ-ገዢ 64 ድገፎች ናቸው፣ GSO ራራ-ጠባብ ይግዜ-ገዢ በፕሮቶኮል ቤተ-ሰብ ተከፍፍሎ IPv4 65507 ባይት / አፈፃ፝-IPv6 65487 ባይት ይሆናል (`gso_max_seg` ፍለጋ ሲያፋል ወይም ሲወላ ግድፍ 1 ይመልሳል)፤ ከርኔል `UDP_SEGMENT` ሲያገዛ ወይም ግደ-ገዢ ግጭት ሲፈጠር በቀስታቀስ ማካፈል ወይም `sendmmsg` መንገድ ወደ ቀሪ ማስገባት ይቆጥራል።

### Unix ጋብታ ሶክትፕ

`uds` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdsDriver` ያረጋግጣል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown` ይሰጣል፣ የመንገድና አብስትራክት ንጥረ-ግዕዝ ሶክትፕ ይደግፋል።

### የፋይል ግብርና ዜሮ-ኮፒ ማስገባት

- `fs` ባህሪ ምስ ይጸዓድ `LinuxFile` (`raw_fd` ከምኡም `AsRawFd`) ይሕልፍ፣ `LinuxDriver` `FsDriver` ይገብር፣ `Cap::direct_io` ቅኑዕ፣`file_open`፣`file_read_at`፣`file_write_at`፣`file_sync` (`io_uring` ጸወት `SyncMode::Data` ከምኡም `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ይጓዙ፣ `epoll` ጸወት ተመሳሳሊ `fdatasync`፣ `SyncMode::Full` `fsync` ይጓዝ)፣`file_set_len`፣`file_alloc`፣`file_advise`፣`file_stat`፣`file_close`፣ ቅርፅታዊ `file_drop`፣ ከምኡም `fs_stat`፣`fs_mkdir`፣`fs_mkdir_all`፣`fs_unlink`፣`fs_rmdir`፣`fs_rename`፣`fs_sync_dir`፣`fs_read_dir`።
- `fs` ከምኡም `tcp` ብሓደ ምስ ይጸዓዱ፣ `LinuxDriver` `SendFileDriver::send_file_raw` ይገብር፦ `io_uring` ኣብ ኮሪ-ጐዊ ፒፕ ፖል ብካሽ ዘተኻኣኻይ ፒፕ ምስ ይገብር ብ `splice` ኤሲንክ ፋይል-ኣቀማምጣ ናብ ስትሪሚንግ ሶኬት ይጓዝ፣ `epoll` ተመላሽ `sendfile(2)` ተጠቒሙ ተመሳሳሊ ዜሮ-ኮፒ ምልኣኽ ይገብር።
- `io_uring` ቀዝሞ ማዕበል ይፍቅድ፦ `register_buf_li` ብ `IoSliceRaw` ስርዓት `IORING_REGISTER_BUFFERS` ይገልጽ፣ `file_read_fixed_at` ከምኡም `file_write_fixed_at` ብስላት ኢንዴክስ `READ_FIXED` / `WRITE_FIXED` ይጓዙ፣ ንነፍሲ-ወኻፍ ኣቀማምጣ ሎክ-ፔጂ ወጊኽ፣ `unregister_buf_li` ይሓድስ፣ ገይደር ደረዝ ምስ ይኸውን ቅድሚ ሳጹን ምውዳእ ኦቶማቲካዊ ምሕላፍ ይገብር።
- `register_buf_li` `unsafe` ሜቶድ እዩ፦ ብምግላጽ ግዜ ማዕበል ኣድረስ ከምኡም ርሕቀት ቅኑዕ ክኸውን ኣድሊ፣ ክዓርፍ ወይ ሓደሻ ተመላሽ ኣይከኣላን። `epoll` ፋሴ ቀዝሞ ማዕበል-ሰንጠረፍ የብሉን፣ ምግላጽ `Unsupported` ይመልስ፣ ምሕላፍ ነጻ-ተግባር እዩ።

### ከ-Linux ውጭ ቀል-ግኒት ግንባታ

ዘይ-Linux ተቓራኒ ጸወት ገይደር፣ ኔትወርክ ከምኡም ፋይል ዓይነታት ኣይሓልፉን፣ ክሬት ርእስ ጽርጋም እዩ፣ ኣብ ላዕሊ ዳርጋ ስራሕ-ሓዘ ኣብ macOS፣ Windows ወደተፍኣል ዋጋታት ክሊ-ፕላቶም ኮምፒል ከምኡም ትንቢት ክገብር ይኽእል።
