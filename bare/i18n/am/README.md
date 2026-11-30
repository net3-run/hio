# hio_bare

የhio የባሬ-ሜታል እና የunikernel የኋላ ጫፎች። እሱ ከቦርድ ደረጃ ኮድ የሚቀርብ `BarePlatHook` በመጠቀም የኦፕሬቲንግ ሲስተም ጥሪዎችን ይተካል፦ ሞኖቶኒክ ሰዓት፣ `sevl`/`wfe` አጭር ጥበቃ፣ `wfi` ረጅም እንቅልፍ እና በኮርዎች መካከል የሚደረግ መጠላለፍ፣ እንዲሁም ለብሎክ መሳሪያዎችና ለኔትወርክ ካርድ ሁለት የማጠናቀቂያ ቀለበዎች። የቮልዩም መዘርዘር፣ የመግጠም ክትትል፣ የጋራ ማህደረ ትውስታ፣ የተግባር መለያየት፣ ኮንሶል እና ሲግናል የመሳሰሉት የዶሜይን ችሎታዎች ግን በሚሰኩ የዶሜይን ወንጭፎች በኩል ይገናኛሉ፤ ሁሉንም መሳሪያዎች በአንድ በይነገጽ ውስጥ መጨናነቅ አያስፈልግም።

መሣሪያው (driver) `core` እና `alloc` ብቻ ይጠቀማል፣ በ `target_os = "none"` ላይ በቀጥታ መጻመር ይችላል። ማስገባት ግን ጠባብ ጫማ (loop thread) ይቆጣጠራል፡ በሥሪያ-ጊዜ ከማስገባት ማስጀመሪያ ዘፈርቶችን ይወስዳል እና መሣሪያውን ያስገንዝባል፣ መሣሪያው ሲጨርስ ወደ ጥብቅ ሙረት ወራያ `BareDoneItem` ይመልሳል፤ ጥብቁ ደግሞ ያለ-ማዕድገያ፣ ያለ-ጠብቆ-ምስጠር ኢንተረፕት-ጎን ሥራዎችን ብቻ ያካሂዳል። ዘርፋዊ ጥብቆች በባቸው ነጠል ላይ በአንድ-ጊዜ (synchronous) ይሰራሉ፣ በቅጽል ጊዜ ቦርድ-ደረጃ ጠብቆችን መያዝ ይችላሉ፣ ነገር ግን ለማጠበቅ ወይም ለማረገግ አይችሉም።

## ዋና ባህሪያዎች

- ሁለት ማስገባት ወራያዎች እና ሁለት ሙረት ወራያዎች፡ ላብ-ሞዴል እና ኔት ወሰኖች በተገለጸ ማስጀመሪያ ይቀመጣሉ፣ ቦርድ-ደረጃ ኮድ በቅደም-ተከተል ዘፈርቶችን ይወስዳል፣ ኢንተረፕት-ጎን በኦ-ነጠል ቁልፍ (slot key) ሙረቶችን ይመልሳል።
- በፍላጎት ይሻሻላል ኦ-ነጠል ጡባ፡ መሣሪያው ሲጀምር ኦ-ነጠሎችን አይያዝም፤ ችሎታው ከመጀመሪያ ግራት ጀምሮ በገጽ-ገጽ (per page) እስከ `sq_cap` ወሰን ይሻሻላል፣ ኦ-ነጠል አድራሻ በሙሉ ዘፈርቶት ህይወት-ጊዜ ደረጃዊ ይቆያል።
- ኮድ ቁልፍ ዳግም-ጠቀም መከላከያ፡ ኦ-ነጠል ሲለቀቅ ኮድ ቁልፉ ይጨምራል፣ ሥራ በተቀረጸ በኋላ የዘጠበቀ ሙረት ምክንያቱም ኮድ ቁልፍ ስማይዛመድ ዘጠግ ሙረት ይቆጠራል፣ ዳግመ-ጠቀም ኦ-ነጠሉን አይተኛም።
- ዜሮ-ግብዣ-ጥፋት ማስተነባከያ፡ ከመተኛት በፊት በአንድ ቅድ-ሚና (critical section) የማስተነባከያ ኮድ ቁልፍ እና የሙረት ቁጥር ይተረጎማሉ፤ ጥቂት ጠባብ `sevl`/`wfe` ይጠቀማል፣ ረጅም ጠባብ `wfi` ከነጠላ-ነጠላ መክፈቻ ጋር ይጠቀማል።
- ተገለጸ-ተገለጸ (orthogonal) ባህሪያት፡ `fs`፣ `net`፣ `watch`፣ `shm`፣ `proc`፣ `tty`፣ `signal` — እያንዳንዳቸው የራሳቸው ናቸው፤ በሥርዓታዊ ነገር ሁሉ ይዘጋሉ፣ ማንኛውንም ስብስብ ወደ `aarch64-unknown-none` እና `x86_64-unknown-none` መጻመር ይቻላል።
- መጠቅለሊያ ዘርፋዊ ጥብቆች፡ `BareBlkVolumeHook`፣ `BareShmHook`፣ `BareProcHook`፣ `BareConsoleHook`፣ `BareSignalHook` — በ `BareDriver::set_*_hook` (ወይም `with_*_hook`) ይገናኛሉ፤ ጥብቅ ሲጠፋ ተመጣጣኝ አቅም `Unsupported` ይመልሳል፣ `cap()` ይህን አቅም ይዘጋል።
- ህላት (handle) ባለታይ ምርጫ፡ መትከል ጠባብ እና ሳይግናል ጠባብ ህላቶች ባለታይ መለያ ይዘው ይቆያሉ፣ ለሌላ መሣሪያ ሲሰጡ `InvalidInput` ይመልሳሉ፣ ግልባጠ ኦ-ነጠሎችን በተሳሳብ አይንካሉ።
- ከስታንዳርድ ላይብረሪ ጥገኝነት የለም፦ የአሽከርካሪው የውስጥ ስህተት አይነቶች በእጅ የተጻፈ `Display` ትግበራ ይኖራቸዋል እና ወደ `hio_trait::IoError` ይቀየራሉ፤ የመሳሪያው የመጀመሪያ ሁኔታ ኮድ ይጠበቃል፤ የዶሜይን ወንጭፎች በቀጥታ `IoResult` ይመለሳሉ፥ የህዝብ በይነገጹ የውስጥ የስህተት enum አያጋልጥም።

## ፋይል አደራደረ

| ፋይል                     | ይዘት                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | ሞዱል ማስፈጸሚያ (exports) እና የሁክ መተግበሪያ።                                                 |
| `src/hook.rs`            | `BarePlatHook`፣ `BareDoneItem` እና ገጣፊ-ነጠላ `BareNullHook`።           |
| `src/driver.rs`          | `BareDriver`፣ `BarePlatform`፣ `BareTopo`፣ `BareWake` እና ኦ-ነጠል ጡባ።        |
| `src/future.rs`          | ሙረትን ጠብቆ የሚጠበቅ ሥራ፡ ሁኔታ፣ ቋሚ-ርዝማይ ውጤት፣ መነቃቂ-ማስታወቂያ እና ግራት-ማስታወቂያ።                 |
| `src/error.rs`           | ውስጣዊ ስህተት ምደባ እና ሙረት ሁኔታ ማስፈጸሚያ (decoding)።                                         |
| `src/event_queue.rs`     | መትከል፣ ገበታ እና ኮንሶል የሚጋሩ የስዕል ማስጀመሪያ።                                   |
| `src/op.rs`              | ዘፈርቶ አሰራር ኮድ፣ ምርጫ ውሽማ እና ሙረት ምልክት-ውሽማ።                                   |
| `src/fs.rs`              | `FsDriver` አሰራር እና `BareFile`።                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` አሰራር፡ ትርፍ-ገበታ እና ቮልዩም መረጃ።                           |
| `src/net.rs`             | `NetDriver` አሰራር፣ `BareSock`፣ `BareUnboundSock` እና `BareBufPool`።    |
| `src/watch.rs`           | `WatchDriver` አሰራር፣ `BareDirWatch` እና የገበታ ስዕል ማስጀመሪያ።                  |
| `src/mount.rs`           | `MountWatchDriver` አሰራር፣ `BareMountWatch` እና ቁል-ሞታታ (hotplug) ስዕል ማስጀመሪያ።         |
| `src/shm.rs`             | `ShmDriver` አሰራር እና `BareShmRegion`።                                 |
| `src/proc.rs`            | `ProcSpawnDriver` አሰራር እና መጨረሻ-ሁኔታ ጥያቄ።                               |
| `src/tty.rs`             | `TtyDriver` አሰራር፣ `BareRawGuard` እና የኮንሶል ስዕል ማስጀመሪያ።                  |
| `src/signal.rs`          | `SignalDriver` አሰራር፣ `BareSignal` እና ኢንተረፕት ብዘ-ማስገባት።                   |
| `tests/bare_sim.rs`      | ውሱጥ ምሳሌ-አሰራር፡ ሙረት ማስገባት፣ ነጠላ-ነጠላ መክፈቻ፣ ጊዜ-መፍጸማ እና ማቋረጥ።                         |
| `tests/bare_ext_sim.rs`  | ዘርፋዊ ጥብቅ ምሳሌ-አሰራር፡ ቮልዩም መጠባበቅ፣ መትከል፣ የተጋራ ገጽ፣ ሥራ፣ ኮንሶል እና ሳይግናል።             |

## ጥቀም እና መተግበሪያ

ቦርድ-ደረጃ ኮድ ጀምሮ ጥብቅ ያሰራል፣ ከዚያ መሣሪያውን ለጠባብ ጫማ ያስገድማል፡

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// ቦርድ-ደረጃ ጥብቅ ቁርጥ፡ እያንዳንዱ ዘዴ ተመጣጣኝ መሣሪያን ያነቃ ወይም ያቀርባል።
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // ቦርድ-ደረጃ ቶምሪን ያነቃ
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // ሳቭ (sev) ያነቃ
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ማስተነባከያ ኮድ ቁልፍን ዳግም ይረግጥ፣ ከዚያ `wfi` ወይም `hlt`
  }

  fn ipi_wake(&self, _core: CoreId) {
    // ነጠላ-ነጠላ መክፈቻ ያነቃ
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ተጠቃሽ ላብ ሙረቶችን ወደ `out_li` ያዛውራል
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ተጠቃሽ ኔት ሙረቶችን ወደ `out_li` ያዛውራል
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ጠባብ ጫማ ጀምሮ ማጓጓዝ ዘፈርቶችን ያፋራል፣ በእነዚህ መሣሪያውን ያስገንዝባል፣ ከዚያ ሙረት ወይም ነጠላ-ነጠላ ማስተነባከያ እስኪመጣ ይጠብቃል።
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // በ `item_li[..n]` ላብ-ሞዴል ያስገንዝባል።
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` ይቀበላል፤ ቦርድ-ደረጃ ኮድ ተመሳሳይ ጥብቅ ህላትን ለኢንተረፕት ማስገባት ለማቆየት ይችላል፣ ጠባብ ጫማው ግን `Rc<BareDriver>` ይቆጣጠራል።

### መሣሪያ

- `new` / `new_on`፡ በ `DriverCfg` መሣሪያ እና ማስተነባከያ ህላት ይፈጥራል፣ ሎጂካል ነጠላ በሥርዓታዊ ዜሮ ነው።
- `with_shared_hook`፡ የተጋራ ጥብቅ በመጠቀም መሣሪያ ይፈጥራል፣ በቦርድ-ጎን ኢንተረፕት መእተዊን ለማቆየት ማረጋገጫ።
- `now_ns`፡ ቦርድ-ደረጃ ጥብቅ ሰዓትን ያነቃ፣ በአግዛዊነት `Clock` ይፈጽማል።
- `flush_submit`፡ ማጓጓዝ ዘፈርቶችን ወደ ግሁላ-ሚያዝ ማስገባት ማስጀመሪያ ያዛውራል፤ `submit_all` ሀሳት ሲሆን በእያንዳንዱ ውስጥ ከ 32 በታች ያዛውራል።
- `drain_blk_submit_li` / `drain_net_submit_li`፡ በመሣሪያ ምደባ ዘፈርቶችን ይወስዳል፣ የተጻጠረ ቁጥር ይመልሳል።
- `submit_wait`፡ ጀምሮ ያስገባል፣ ከዚያ ሁለቱንም ሙረት ወራያዎች ያፈሳል፤ ሙረት ሳይኖር በጊዜ-መፍጸማ ጥቂት ጠባብ ወይም `wfi` ይግባል፣ ከነጠላ-ነጠላ መክፈቻ ሲታጠፋ ዜሮ ይመልሳል።
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`፡ በጉዞ ላይ ያሉ ኦ-ነጠሎች፣ ዘጠግ ሙረቶች፣ ተሰብሳቢ ሙረቶች፣ ማጓጓዝ ዘፈርቶች እና ግሁላ-ሚያዝ ዘፈርቶች ቁጥር።
- `local_wake`፡ ወደ ይህ ጠባብ የሚያመልክት `BareWake` ይመልሳል።

### መዋቅር እና ቶፖሎጂ

- `BarePlatform<H>` `Platform` ያሰራል፡ `probe_topo` ነጠላ-ነጠላ `BareTopo` ይመልሳል፣ `new_driver` `H::default()` በመጠቀም ጥብቅ ይገነባል፤ በሥሪያ-ጊዜ ፓራሜትሮች የሚፈልጉ ቦርዶች ቀጥታ `BareDriver::new_on` ይጠቀማሉ።
- `BareTopo::with_core_cnt` ግልጽ-ስሜትሪክ ንጉስ-ነጠሎች ይገነባል፣ `with_cpu_li` ቦርዱ ባለብ ሥሪያ-ነጠላ ሰገድን ይቀበላል፤ `pin_current` ገና-ላሉ ነጠል ይመዘግባል፣ `pin_verify` ይረግጣል።
- `BareWake` `RemoteWake` ያሰራል፡ `wake` ማስተነባከያ ኮድ ቁልፍን ይጨምራል እና ነጠላ-ነጠላ መክፈቻ ያነቃል፣ `wake_from_core` ምንጩ ነጠል ባለታይ ነጠል ሲሆን `sev` ይጠቀማል።

### ፋይል ሲስተም

`fs` ሲነቃ `FsDriver` ያሰራል፣ ህላት ዘይቤ `BareFile` ነው፣ `Cap::direct_io` ሀሳት ነው።

- ማጭበጀት፣ መነቃብት፣ ግራት፣ ማመጣጠን (sync)፣ ርዝመት ማስተዋወቅ፣ ቅድመ-ዝግመት (prealloc)፣ መጠቀሚያ-ምክረክስ እና ማዝገብ — ሁሉም በላብ-ማስገባት ማስጀመሪያ ይሄዳሉ፣ ማስታወቂያዎች እና መንገዶች በሙረት እስኪመጣ ይስራው ይቆያሉ።
- `file_stat` እና `fs_stat` መሣሪያው ወዲያው ሊከፍት `FileStat` ከኦ-ነጠል ውጤት ማስታወቂያ ይቅዳል፤ ውጤት ማስታወቂያ ቋሚ 128 ባይት ነው።
- `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename` እና `fs_sync_dir` — ሁኔታ ቁልፍን ብቻ ይመልሳሉ።
- `fs_read_dir` `Unsupported` ይመልሳል፡ የገበታ መዝገቦች ተለዋጭ-ርዝማይ ፋይል ስያሜ ያላቸው ናቸው፣ ቋሚ-ርዝማይ ዘፈርቶ ABI ማገልጽ አይችልም፣ ቦርዱ የራሱ መዝገብ ዴሌ-ፎርማት ያስፈልገዋል።

### ኔት

`net` ሲነቃ `NetDriver` ያሰራል።

- `sock_open` ሶክ-ሴት ቁጥሮችን ይመድባል እና ከኔት-ማስገባት ማስጀመሪያ ቁጥፊያ ዘፈርቶ ያስገባል፣ ምርጫ ውሽማዎች በ `op` ሞዱል ውስጥ፤ `sock_adopt` ያልተዋሃደ ህላትን ወደ ጠባብ-ባለታይ `BareSock` ይቀይራል።
- `buf_pool_new` `BareBufPool` ይመልሳል፣ የጥቅል ቁጥርን እና በእያንዳንዱ ጥቅል ባይቶችን ይመዘግባል፤ የጥቅል ቁጥር ወይም በእያንዳንዱ ጥቅል ባይቶች ዜሮ ሲሆን ይገልጣል። `ManagedBuf` `Vec<u8>` ነው።
- `sock_close` በኔት-ሙረት ወራያ ይሄዳል፣ ከጨረሰ ህላቱ ይመለሳል።

### ጠባብ (Watch)

`watch` ሲነቃ `WatchDriver` ያሰራል።

- `dir_watch_open` መንገድ እና ማጣሪያ ውሽማዎችን ይቆጥራል፣ ባዶ ማጣሪያ ይገልጣል፤ ቦርዱ በጠባብ ጫማ ገበታ ቅይጣት ሲያገኝ `inject_dir_event` ይደውላል፣ መሣሪያው ስዕልን ይቆጥራል እና ተመጣጣኝ ሥራ ያነቃል።
- ጠባብ ህላት ሲጠፋ የራሱን ስዕሎችን እና ጠባቂዎችን ያጽዳል፣ በግልጽ `dir_watch_close` ሳይጠራም ቆሻሽ አይቀርም።
- `dir_watch_next` ከዚህ ጠባብ ሁሉንም ስዕሎች በአንድ ጊዜ ይወስዳል፤ ሥራ ሲቀረጽ ጠባቂዎችን ብቻ ያጽዳል፣ ስዕሎችን አይቀራውም።
- `dir_watch_close` ኢድ-ፖቴንት (idempotent) ነው፣ ከተዘጋ በኋላ ስዕሎች ይቆራጻሉ፣ ያለፈው ጠባብ `Closed` ይመልሳል።
- `proc_wait_exit` እና `raw_fd_wait` በኔት-ሙረት ወራያ ይሄዳሉ፣ በቅድም-ክፍል መጨረሻ-ሁኔታን እና ዝግጁ ምልክትን ያስፈታሉ፤ ሲሆን `proc` በጭሽ የተነቃ እና ጥብቅ ተገናኝቷል፣ `proc_wait_exit` ጀምሮ `BareProcHook::wait_exit` ይጠይቃል፣ ጥብቁ `Unsupported` ሲመልስ ወደ ሙረት ወራያ ይመለሳል።

### ዘርፋዊ ጥብቆች

ዘርፋዊ ጥብቆች ሁሉም `&'static dyn` ቅጽል በመሣሪያ ውስጥ ይቆያሉ፣ በ `set_*_hook` ይገናኛሉ፣ በ `with_*_hook` በሰንሰለት-ገቢ (chained) መሣሪያውን ይመልሳሉ። ያልተገናኘ ጥብቅ ተመጣጣኝ ጥያቄ `Unsupported` እንዲመልስ ያደርጋል፣ `IoDriver::cap()` ተመጣጣኝ ውሽማ ያጽዳል፤ `CAP` ቋሚ ቁጥር ግን ከመጻመር-ጊዜ ባህሪያትን ይገልጻል።

- `BareBlkVolumeHook` (`fs`/`watch`)፡ `read_dir_bulk` እና `volume_info` `FsBulkDirDriver` ያድሉ። `mount_list` ለመትከል ጠባብ መጀመሪያ-ምስል (initial snapshot) ይሰጣል። የገበታ መዝገቦች በቦርድ-ደረጃ ማንኛው-መነቃቂ ቮልዩም ደረጃ ቀጥታ ይፈጠራሉ፣ በላብ ዘፈርቶ አይሄዱም።
- `MountWatchDriver` (`watch`)፡ `mount_watch_open` ጀምሮ ሲከፈተ ጥብቅ ከምስል ይሞላል፤ ቦርዱ በ `inject_mount_event` ቁል-ሞታታ ይገልጣል፣ መሣሪያው ምስልን ያዘጋጃል እና ጠባቂ ሥራ ያነቃል። ከአንድ ጠባብ 8 ስዕሎች በቆሻሽ ባለው ጊዜ ወደ አንድ `Overflow` ይጠቀሳሉ፣ ጠቀሚያው `mount_list` ዳግም መነበብ ይጠቃል። ህላት ባለታይ መለያ ይቆጥራል፣ ለሌላ መሣሪያ ሲሰጥ `InvalidInput` ይመልሳል።
- `BareShmHook` (`shm`)፡ `shm_alloc` ከተከፋፈላ ፊዚካል ገጽ-ቁጥር ወደ ውጫዊ-ግልጽ-አድራሻ እና ፊዚካል ህላት ይመልሳል፤ መሣሪያው ማስገጃ እና ርዝመት ይረግጣል፣ `BareShmRegion` ሲጠፋ በ `shm_free` ክፍያን ይመልሳል። ሥርዓታዊ ማስገጃ 4 KiB፣ `shm_create_aligned` እስከ 16 KiB ይደግፋል፤ `shm_from_raw` በ `shm_adopt` ታቀሳቀሰ ቅርንጫፍን ይወሰዳል፣ በሥርዓታዊ `Unsupported` ይመልሳል።
- `BareProcHook` (`proc`)፡ `spawn` pid እና ግሁላ-ፍሰት ፓይፕ-ህላቶችን ይመልሳል፣ `signal` `ProcSignal` ያስገባል፣ `wait_exit` `ProcExitStatus` ይገልጣል፤ `proc_wait_status` መጨረሻ-ሁኔታ ጥያቄ ያቀርባል።
- `BareConsoleHook` (`tty`)፡ `info` `TtyInfo` ይመልሳል፣ `set_raw` ቅድመ-ሥሪያ-ሁኔታ ይመልሳል፤ `BareRawGuard` ሲጠፋ በትክክል ይህን ሁኔታ ይመልሳል፣ በአግጣሚ-ግጥም (nesting) ይቻላል። ቦርዱ በ `inject_tty_event` ቁልፍ-ግፊያ፣ ማቋረጫ-ቁልፍ ወይም ወገን-መጠን ቅይጣት ይገልጣል፣ `tty_next_event` ጠባቂ ሥራ ያነቃል።
- `BareSignalHook` (`signal`)፡ ኢንተረፕት-አሰራር (handler) አቶሚክ ብዘ-ማስገባትን ብቻ ያጭዋል፣ `take_pending` በጠባብ ነጠል ያፈሳል፤ መሣሪያው እያንዳንዱን ሳይግናል ወደ ጠየቀው ጠባብ ይቆጥራል እና ሥራ ያነቃል፣ ተደጋጋሚ ሳይግናሎች ይጣመራሉ። `inject_signal`/`inject_signal_set` ለጠባብ ጫማ ቀጥታ ማስገባት ይሰጣሉ። ጠባብ ህላት ተመሳሳይ ባለታይ ምርጫ ያደርጋል፣ ውጫዊ ህላት `InvalidInput` ይመልሳል።

## ዘፈርቶ ABI

`BareSubmitItem` `#[repr(C)]` 12-መስኮች ዘፈርቶ ነው (ከ `_pad` አጭር-ማላት መስክ ጋር)፣ `slot_key` ዜሮ መሆኑ ቁጥፊያ ብቻ ሆነ ሙረት አይመለስም ማለት ነው። `op` ሞዱል ደረጃዊ አሰራር ኮዶችን ይሰጣል፡

- ፋይል አሰራር 1 እስከ 16፣ ኔት አሰራር 32 እና 33፣ ጠባብ አሰራር 48 እና 49።
- `flag` መክፈቻ ምርጫዎችን፣ ማመጣጠን ደረጃ፣ መጠቀሚያ-ምክረክስ ወይም ዝግጁ አቅጣጫ ይቆጥራል፤ `handle` ፋይል፣ ሶክ፣ ጠባብ ወይም ሥራ ህላት ነው፤ `off` እና `arg0`፣ `arg1` ኦፍ-ሴት እና ተጨማሪ ስኬላርን ይቆጥራሉ፤ `addr` እና `len` መግቢያን ይገልጻሉ፣ `out_addr` እና `out_len` ቋሚ-ርዝማይ ውጤታትን ይገልጻሉ።

`BareDoneItem` `#[repr(C)]` 16-ባይት መዝገብ ነው፡ `slot_key` ኦ-ነጠሉን ይመለሳል፣ `res` ባይቶች፣ ህላት ወይም አሉታዊ ሁኔታ ነው፣ `flag` ዝግጁ ወይም መጨረሻ ምልክት ነው። አሉታዊ ሁኔታ ወደ `IoError` ይገልጣል፣ ጥንታዊ ኮድ ይጠበቃል።

## ግጥም እና ሁኔታ

የሚመረኮዘው በ[hio_trait](https://crates.io/crates/hio_trait) እና [hio_slab](https://crates.io/crates/hio_slab) ላይ ብቻ ነው፤ ሁለቱም ነባሪ ባህሪያትን አሰናንተዋል።

የማጠናቀቂያ ቀዳዳ ሰንጠረዥ `hio_slab::PagedSlab` እና `InFlightSlot` ን እንደገና ይጠቀማል፤ የሲግናል ቀዳዳዎች `SignalTable` ን እንደገና ይጠቀማሉ፤ የመግጠም፣ የኮንሶል እና የዳይሬክቶሪ ክስተት ወረፋዎች `GenSlab` ከ`VecDeque` ጋር እንደገና ይጠቀማሉ። ስለዚህ የትውልድ ማረጋገጫ እና የመቀስቀስ መተካት በጋራ ንብርብር ውስጥ አንድ ጊዜ ብቻ ይተገበራሉ፤ የ`no_std` እና `alloc` ገደቦች አይለወጡም።
