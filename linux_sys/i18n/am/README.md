# hio_linux_sys

የhio ራንታይም ለሊኑክስ ብቻ የሆኑ የስር ሥርዓት ቁጥብ ፊስ፣ በ`io_uring` ፋክሽናል ባክ-ኤንድ እና በ`epoll` ሪዲነስ ባክ-ኤንድ ሁለቱም የሚጠቀሙበት፦ ቶፖሎጂ ማግኘት፣ ሞኖቶኒክ ሰዓት፣ ኬርነል TLS፣ የዶቲሪ ትኩስ ክፍያ፣ ፕሮሰስ ፊላ፣ አናሞንየስ ጋራ መሸጫ፣ ሲግናል ኢንጂን፣ እና በ`inotify` እና `pidfd` መሠረት የፋይል እና የፕሮሰስ ማቆይያ።

ሁለቱ የሊኑክስ ባክ-ኤንዶች ፋክሽን ሜካኒዝም በተለየ መልኩ ነው፣ ግን በታችኛው የስር ሥርዓት ጥሪዎች በጣም ይመሳሰላሉ። እነዚህን ቁጥቦች በአንድ ቦታ ለማጠቃለል፣ ባክ-ኤንዶች የተቀሩት የኢቨንት ሉፕ እና የኮንትራክት መያያዚ ናቸው፤ ኬርነል ልዩነቶች በ`cfg` እና በፊቸር ጌቲንግ ይገለጹ።

## ጠቃሽ ሥርጭቶች

- ቶፖሎጂ በአንድ ጊዜ ሙሉ በሙሉ ይነባል፡ `probe_cpu_li` ኬርነል የሚገልጸውን የአፍቲኒቲ ማስክ እና sysfs ባህሪያት ብቻ ይነባል፤ የኮንቴይነር cpuset እና `taskset` ገደቦች በተፈጥሮ ሥራ ያደርጋሉ፤ ትልቅ/አትክልት ኩርጅ፣ NUMA ኖድ እና SMT ተመሳሳይ ኩርጅ ጥዮ በአንድ ጊዜ ይተርጎማሉ፣ `LinuxTopo` እና `LinuxClock` በቀጥታ `Topology` እና `Clock` ያገናዝባሉ።
- ኩርጅ ማገናኛ እና ሰዓት በተለይ፡ `pin_current` የአፍቲኒቲ ማስክ እና የሜሞሪ ፖሊሲ ያዋጣል፣ `confine_current` ትረድን በአንድ የCPU ጥቅል ላይ ይገድባል እና የሲኩዌሪንግ ተፈጥሯዊነት ያዞራል፣ `pin_verify` ያለው ትረድ በሌላ ነጠላ CPU ላይ ብቻ ተገናኝ ቢሆን ይረጋግጣል፣ `mono_now_ns` `CLOCK_MONOTONIC` ናኖሰከንዶችን ያነባል።
- ኬርነል TLS ኬርነል ABI በሆነበት መልኩ ይመሰላል፡ `TlsCryptoInfo` እና ሶስት የጽሕፈት ኒሱስ መዋቅሮች በ`linux/tls.h` ባት በባት መተዋወቅ፣ መጠን፣ ማስተካከል እና አፊያ በኮምፒል-ታይም አስፈላጊ አሳራሪ ይረጋገጣሉ፤ የኒሱስ ባት በዲስትሮክቴሽን ጊዜ volatile ጽሕፈት ወደ ዜሮ ይቀይራል። `probe_kernel_tls` በፕሮሰስ ውስጥ አንድ ጊዜ ውጤት ያቆቅራል፤ ኒሱስ መጫንት ሲሳክ `TLS_TX_ZEROCOPY_RO` (5.19+) እና `TLS_RX_EXPECT_NO_PAD` (6.0+) ለማብረቅ ይሞካል፣ ንክኪ ኬርነል ሲከሽፍ መጫንት አይቀላቀልም።
- በፕሮሰስ ደረጃ የሲግናል ኢንጂን፡ `sigaction` ፕሮሰሰር ያልተታለመ የዘገይቶ ቁጥር ያገባል እና ተመዝግቧል በባለውን የመገጣጠሚያ ዲስክሪፕቶር ይጻፋል፤ `LinuxSignalState` በዘገይቶ መሠረት ኤሌቭሬሽን ወደ በመጠባቀቅ አዝርዝ ባት ያድሳል፣ `0 -> 1` መጫንት እና `1 -> 0` መመለስ አንድን የፕሮሰስ ሥራ ይጋራሉ።
- በአንድ ዙር የዶቲሪ ምርመራ፡ `read_dir_bulk` በአንድ የዶቲሪ ዲስክሪፕቶር ላይ `getdents64` ያሳድራል፣ እያንዳንዱ አስፈላጊ በተጣመረው ዲስክሪፕቶር ላይ `statx` በመጠቀም ሜታዳታ ያጠናከራል፣ ንክኪ ኬርነል `fstatat` ወደ ተመለሰ፤ `volume_info` በ`statfs` እና `FS_IOC_GETFLAGS` የቦታ እና ኬፕ-ፌደንግ ይወስናል።
- ያልተፋለመ የፕሮሰስ ፊላ፡ የመንገድ ፍለጋ፣ የአካባቢ ማጣመር፣ የፓራሜተር ኮዲንግ፣ የተረከበ ዲስክሪፕቶር ማረጋገጠ እና የመደባባዒ ፍሰት ማገናኘት በ`fork` ከመጀመሪያው ሁሉ ያጠናቀቃሉ፤ ቤተሙታ ፕሮሰስ ዓፋዝ ሲግናል ትስፋፃ ሥር ሥርዓት ጥሪዎች ብቻ ይጓዛል፣ `execve` ሲከራከር በclose-on-exec ጌጣ-ሐጣ ወደ ቤተሙታ ይመለሳል እና ቤተሙታ ፕሮሰስ ይቆጣጠራል።
- የተከፋ ኢም-ጀት ጋራ መሸጫ፡ `shm_create` በ`memfd_create` ያዘጋጅሻል እና በ`F_SEAL_SHRINK` ይዘጋ፣ የ`/dev/shm` ስም ውድፊት እና ከመጥፋት ቅሪት ይከላከላል፤ `shm_from_raw` ባለቤትነት ሲሸጋ ዲስክሪፕቶር ትስፋፃ ማለት ከመጀመሪያው ይፈትሻል።
- የአንድ ዲስክሪፕቶር ማቆይያ፡ `LinuxDirWatch` አንድ ነን-ብሎኪንግ `inotify` ዲስክሪፕቶር እና አንድ የኬርነል ዋች ምልክት ብቻ ይይዛል፤ የኢቨንት ስም በዋና ባት ይተርጎማል፤ `open_pidfd` እና `reap_pidfd` በ`pidfd` ቤተሙታ ፕሮሰስ እንዲቀር በመጠባበቅ፣ ንክኪ ኬርነል `waitpid` ወደ ተመለሰ።

## ፊቸር ጌቲንግ

| የፊቸር ስም    | በጋራ መገጣጠም         | አዲስ አቅም                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| በቀላዊነት ነጻ ፊቸር | የለም              | `LinuxSysError`፣ `topo` ሞዱል (ቶፖሎጂ፣ ኩርጅ ማገናኛ፣ ሞኖቶኒክ ሰዓት)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`፣ `volume_info`                                                                  |
| `ktls`    | የለም               | ነጻ ፊቸር፤ `SOL_TLS`፣ `TCP_ULP`፣ `TLS_*` ቋሚዎች፣ የጽሕፈት ኒሱስ መዋቅር እና `install_ktls_key` በሊኑክስ ላይ ሁልጊዜ ይቋቋማል |
| `proc`    | የለም               | `proc_spawn`፣ `proc_kill`                                                                       |
| `shm`     | የለም               | `LinuxShm`፣ `shm_create`፣ `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`፣ `LinuxSignalState` እና ዳግም የሚላክ `POSIX_SUPPORTED`                                |
| `watch`   | የለም               | `LinuxDirWatch`፣ `open_pidfd`፣ `reap_pidfd`፣ `try_reap_pid`፣ `raw_poll_mask`፣ `decode_poll_ready` |

ያልሆነ-ሊኑክስ ግቦች የሚቋቋሙት የጌጣ-ሐጣ ሞዱል እና `LinuxSysError` ብቻ ናቸው፣ ደመናው ሁሉ በ`cfg` ይቀራረባል፣ ክሬት ግን በተለመደ መልኩ ይቋቋማል፣ ሙሉ የአዋርክስፕሬስ ስላይስ ምርመራ ለማብቃት።

## የፋይል አደረጃጀት

- `src/lib.rs`፡ የሞዱል አደረጃጀት እና ፊቸር ጌቲንግ።
- `src/error.rs`፡ `LinuxSysError` እና ወደ `IoError` ማቀራረብ።
- `src/topo.rs`፡ የአፍቲኒቲ ማስክ፣ sysfs ትልቅ/አትክልት ኩርጅ እና NUMA ማቋቋሚያ፣ ኩርጅ ማገናኛ፣ `parse_cpu_list`፣ ያለው CPU፣ `LinuxTopo`፣ `LinuxClock` እና `mono_now_ns`።
- `src/eventfd.rs`፡ ሁለቱ የሊኑክስ ባክ-ኤንዶች የሚጋሯት የመገጣጠሚያ ሐስብ ተፈጥሮ እና መቅረፍ።
- `src/volume.rs`፡ የቮልዩም ብሎክ ጂኦሜትሪ እና ኬፕ-ፌደንግ ማግኘት፣ የትኩስ ዶቲሪ ምርመራ እና የማጠብሳት ስነት ለጋራ ጥቅም።
- `src/ktls.rs`፡ የኬርነል TLS ቋሚዎች፣ የጽሕፈት ኒሱስ መዋቅሮች፣ `probe_kernel_tls` እና `install_ktls_key` (በሊኑክስ ላይ ሁልጊዜ ይቋቋማል፣ `ktls` ፊቸር ከፍተኛ ለመጠበቅ ለአካባቢ ግርጌጽ ትክክለኛነት ይጠበቃል)።
- `src/signal.rs`፡ `sigaction` ፕሮሰሰር፣ የመገጣጠሚያ ዲስክሪፕቶር ጫጉ፣ በፕሮሰስ ደረጃ ሪጀስትሪ እና የሲግናል ጊክ (የ`signal` ፊቸር)።
- `src/fs_bulk.rs`፡ `getdents64` ትኩስ ምርመራ እና `statx` ሜታዳታ (የ`fs` ፊቸር)።
- `src/proc.rs`፡ ያልተፋለመ `fork`/`execve` ፊላ፣ የዲስክሪፕቶር ገርማ-ዝርዝር እና የሲግናል ማስገብያ (የ`proc` ፊቸር)።
- `src/shm.rs`፡ የ`memfd` የተከፋ ጋራ መሸጫ ንግግር፣ ግባ እና ማስተካከል (የ`shm` ፊቸር)።
- `src/watch.rs`፡ `inotify` ማውጫ ክትትል፣ `pidfd` የሂደት መውጣት ጥበቃ እና የጥሬ መግለጫ ፖሊንግ ማስክ (`watch` ባህሪ)፤ `drive_dir_watch`፣ `wait_proc_exit` እና `wait_raw_fd` በሁለቱ የሊኑክስ ጀርባዎች መካከል የቀሩትን የመጠበቅ ሂደት ልዩነቶች ብቻ ያሰባስባሉ።
- `src/mount.rs`፡ `/proc/self/mountinfo` ስነት፣ ምዝነት ልዩነት እና የማጠብሳት ማቆይያ (የ`watch` ፊቸር)።

## ጥቅም እና መረጃ

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // ኬርነል የአፍቲኒቲ ማስክ የሚቻላቸው ሎጂካል ኩርጅዎች ብቻ ያመልሳል፤ የኮንቴይነር cpuset እና taskset በተፈጥሮ ሥራ ያደርጋሉ።
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // ያለውን ትረድ ያገናኛል፣ እና በመለሱ ማረጋገጠ ያደርጋል።
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ሞኖቶኒክ ናኖሰከንድ ሰዓት፣ ጅረት ያለው፣ ከተመሳሳይ ሰዓት አንበባዎች ብቻ ይነጻጸራል።
  let _now = mono_now_ns();
  Ok(())
}
```

### ቶፖሎጂ እና ሰዓት

`probe_cpu_li` የቻሉትን ሎጂካል ኩርጅዎች ያመልሳል፤ `LinuxTopo` እና `LinuxClock` በቀጥታ `Topology` እና `Clock` ያገናዝባሉ። `pin_current` ትረድ ያገናኛል፣ `confine_current` ትረድን በአንድ ጥቅል ኩርጅዎች ላይ ይገድባል እና የሲኩዌሪንግ ተፈጥሯዊነት ያዞራል፣ `pin_verify` በመለሱ ማረጋገጠ ያደርጋል።

### ኬርነል TLS

`TlsCryptoInfo` እና የማስተካከያ/የማስተላለፊያ ኒሱስ መዋቅሮች በ`linux/tls.h` መተዋወቅ፣ `probe_kernel_tls` አንድ ጊዜ ውጤት ያቆቅራል፣ `install_ktls_key` ኒሱስ በሶኬት ላይ ይገጥባል።

### ዶቲሪ እና ፕሮሰስ ማቆይያ

`LinuxDirWatch::open` `inotify` ማቆይያ ይፈጥራል፣ `drain_event_li` ኢቨንቶችን በዋና ባት ይተርጎማል፤ `open_pidfd` እና `reap_pidfd` ቤተሙታ ፕሮሰስ እንዲቀር ይጠብቃሉ፣ ንክኪ ኬርነል `waitpid` ወደ ተመለሰ።

### ጋራ መሸጫ

`shm_create` በ`memfd_create` ያዘጋጅሻል እና በ`F_SEAL_SHRINK` ይዘጋ፣ `shm_from_raw` ዲስክሪፕቶር ሲሸጋ ከመጀመሪያው ትስፋፃ ማለት ያረጋግጣል።
