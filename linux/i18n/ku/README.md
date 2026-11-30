# hio_linux

بەشەکی پشتى Linux بۆ ڕوونکردنەوەی hio، کە ڕوودانى ڕووداوەکانى تەواوکارى `io_uring` و ڕوودانى ڕووداوەکانى ئامادەکارى `epoll` پێشکەش دەکات، و بۆ لوپاوى جێبەجێکردنى تک-نوک دۆزینەوەى تۆپۆلۆجى، ڕاوەستاندنى نێوان هێلکەکان، شوێنە فیکسکراوەی فایل، TCP، TLSى کەرنێل، پلاتى UDP و کۆکردنەوەى پارچەکان، سیستەمى ئاسۆسى یەکگرتووى Unix و پرۆسەیی نەئاسۆسى فایل دەدات.

هەر بڵاوکراوێک بەپێی ژوورى ڕوونکردنەوە بەشەکی پشتى بە شێوەی خۆکار هەڵدەگرێت: کەرنێلى نوێ `io_uring`، کەرنێلى کۆن یان کۆنتینەرى سنووردار گەڕانەوە بۆ `epoll`. هەردوو لوپا هەمان قەندەرى ڕووقارى کۆمەڵەیی پێشکەش دەکەن، `LinuxDriver` و هەموو کەرەسەکان هەڵبژاردنى کاتى کۆمپایلن، قەندەرى پرۆتۆکۆل پێویستى هەستکردن بە جۆرى ڕاستەقینە نییە.

داواکارییە ناوی کەرنێلنى تەواوکارى تا گەڕانەوە هەمیشە بۆر و دۆخى ناسنامە دەگرێت، هێلکەى سیستەمى ئاسایی سەربوختى هیچ لوپایەک نییە. `hio_linux` لوپاى نموونەیی، شوێنە چالاکەکان و گردى بۆرەکان سەربوخت دەکاتە تاک نوکى کار، تەنیا کەرەسى ڕاوەستاندنى هاوبەشى `LinuxWake` نێوان هێلکەکان دەبەخشێت؛ ڕاوەستاندن سەرەتا ڕێڕەوى نیشانەى خەوى ئاتۆمى هاوبەشى دەگرێت، نوکى کارى هەمان پرۆسەس دەتوانێت ڕاستەوخۆ بە لوپاى پەیام ڕووداوى تەواوکارى بگەیێنێت.

## Taybetmendiyên Sereke

- گونجاندنى خۆکارى دوو بەشەکی پشتى: `LinuxBackend` جیاوازى جۆرى خۆکار، زۆرکردنى `io_uring` و زۆرکردنى `epoll`؛ جۆرى خۆکار ئەنجامى دۆزینەوەیەکە لە کاشى سێ-دۆخى ئاستى پرۆسى (نەناسراو، بەکارهێنان، نابەکار) دەپارێزێت. کاتى نەناسراو سەرەتا `io_uring_disabled` پشکێنێت و دواتر لوپاى ڕاستەقینە دروست بکات، سەرکەوتوو بەکارهێنان تۆمار دەکات، نەهێشتنى توانا نابەکار تۆمار دەکات؛ کاتى بەکارهێنان ڕاستەوخۆ لوپا دروست دەکات، ئەگەر لە کاتى کارکردندا خۆپەرەزین بکاتەوە دەبێتە نابەکار؛ کاتى نابەکار ڕاستەوخۆ `epoll` دەگرێت. قەرەبووى لێوانى سەرچاوە تەنیا گەڕانەوەیە، کاش نەگۆڕێت.
- شکست گەڕانەوەیە: ئەگەر `io_uring_setup` `ENOSYS`، `EPERM`، `EACCES` یان `EINVAL` گەڕێنێت، هەتاهەتا نابەکار تۆمار دەکرێت و گەڕانەوە بۆ `epoll`؛ سیستەمى `io_uring_disabled=2` پشکینین ناکات. هەڵەکانى ترى جگە لە قەرەبووى لێوانى بەدوایەوە دەنێردرێن و لە کاشدا پارێزراو نەبن.
- کەرەسەکان نێوان دوو بەشەکی پشتى خێرا هەڵە ڕاپۆرت دەکەن: ئەگەر سیستەمى ئاسۆسى یان فایل لە لوپاى `epoll` بۆ دراڤەرى `io_uring` بدەیت `InvalidInput` وەردەگریت، ناسنامەى نەسەربوختى ئەو لوپایە ناگەڕێتەوە.
- Rêza navîn a bêgirêdan: xalanên rêza pêşkêşkirinê, xalanên rêza qedandinê û sernavê zivirra hevpar li gorî ABI-ya navîn bi awayekî byte-bi-byte tê xêzkirin, û bi nasyarên pîvan û cîhguherîna dema komîlê tên ekrankirin, bêyî bikaranîna libkirina aliyê sêyem.
- Peymanên pêşketî yên taybetmendiyan: destpêkirina zivir li gorî pîvana piştgiriya versiyonê navîn bi ala `EINVAL` paşve dikişe, teşxîsa kodên kar û qeydkirina dîskrîptorên zivir hemî hewl didin ku werin vekirin û dema nebûnê vedigerin rêya giştî.
- Xîmkirina tevlihev a navbera qövman: `LinuxWake` ala hişyarbûnê, `eventfd` û dîskrîptorê zivirra armancgirtî digire; dema qövma armancgirtî xewîn nine, banga sîstemê nayê kirin, xîmkirina navbera qövmên karkirinê pêşî bi rêya radestkirina destûrabûna sifir a `IORING_OP_MSG_RING` tê kirin, zivirên adî vedigerin `eventfd`.
- Betalkirin û wergirtina sêwî ya asincron: dema rewşa rêwît ya `OpFuture` tê terkkirin, xwediyê barêjerê bo konteksta qutiyê tê veguheztin û betalkirina asincron tê dirêjkirin, piştî vegera paşxîn a navîn, barêjer, qutiyên havîna barêjerê yên dewletkirî an dîskrîptorên nûwergirtî tê berdan.
- Radestkirin-çavê yekser: Polîngkirina vekirinê û radestkirina demî bi heman `submit_and_wait(1, ...)` ve navbera kernelê de diçe; xala çavê ji bo radestkirinê careke din serkeftîna sîstêmê nade.
- Bufirên demkî yên dubare: Vekirina rêyê kurt û scatter-gatherê biçûk li nav driverê bi hev re tevlî `ScratchPool` dibin; bufira rêyê û tabloya `iovec` li gorî xalên dubare tên bikaranîn, dema valahiyê bi sînorê mayînê ve bi rêkûpêk tên berdan.
- Jihevqirtîna yekser a cihê: Bûyerê temamkirinê bi yek `get_checked_mut` ve hem temenê kontrol dike û hem cihê distîne; bûyerê temamkirinê ku berdaye an derbasî temenê bûye rast tê defokirin, tablo careke din nayê lêgerîn.
- Vexwarina heman-dem: `LinuxFile` û `LinuxSock` li ser yek `Rc<OwnedFd>` tevlî hev dikin; operasyonên li rêyê her yek klonê hildigire. `Drop` bi `file_drop` / `sock_drop` yên ji hêlê ve li ser xeta bixwestinê bi ewlehiya bêvekirinê tên berdan, karê di nav rêzê de danîn nake.
- Berdana valahiyê bi şertê: `has_dirty_reclaim` tenê dema ku slab de pelgeyên berdanbar derdikevin, hooka berdanê qeydkirî ye, an bufira demî derbasî sînorê mayînê bibe, rast dibe; girtoya valakirinê ji ber vê yekê dikare bêdawî gihewê bêyî valakirinê.
- پارچەى تایبەتمەندیى ڕاستەوخۆ: `uring`، `poll` و `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` هەر یەک بە شێوەی سەربوخت کۆمپاڵ دەکرێن؛ ئامانجى نە-Linux وەک کراتى بەتاڵ کۆمپاڵ دەکرێت، دڵنیابوون لە کارگەى سەرەوەی بۆ پشکینینى بەر-بە-پلاتفۆرم.
- دۆزینەوەى هاریدوور و ژوور: مۆدوولى `tune` لە `topology/core_type` و `cpu_capacity` ناساندنى نوکى پەرفۆرمانس/کارایی (کاتى نەبوونى فایل یان نەناسراوى قیما هەموو بە پەرفۆرمانس دەسڕێنرێن)، بە زنجیرەى دایک/باوكى cgroup v2 یە `cpu.max` (یان `cpu.cfs_quota_us` لە ژێر دامەزراندنى v1 `cpu,cpuacct`) بۆنى CPU دۆزێتەوە، و لە ئاستى ACPI ی پلاتفۆرم یان دۆخى باترێ دۆخى توانای کەم دۆزێتەوە؛ `profile_env` ئەنجامەکانى پێکدەهێنێتە `ProfileEnv`. `probe_eff_cpu_li` لە هەمان دۆزینەوەدا لیستى نوکە کاراییەکان دەدات، `confine_eff_cpu` هێلکەى وەرەمەستەکانى لەو کۆمەڵەیەدا دەپارێزێت، `bind_local_numa` بۆ یەکەم گڵى NUMA ی ڕازى کراو `MPOL_PREFERRED` دەتەرخێنێت، داواکەرانى خاوەنى تۆپۆلۆجى ڕاستەوخۆ `bind_local_numa_node` بەکاردەهێنن بۆ دیاریکردنى گڵ؛ کاتى نەهیایی کەرنێل، کەمى ماف یان گڵى دەرەنجام `false` گەڕاندنەوە دەکات نەک شکست.
- پرۆسەیی هاوبەشى Linux: تۆپۆلۆجى، کاتژمێر، ئامرازى سیگنال، وەسڵانى پلاتى دایرەکتۆرى، دروستکردنى پرۆسەس، بیرگەى هاوبەش، چاودێرى فایل و TLSى کەرنێل لە [hio_linux_sys](https://docs.rs/hio_linux_sys) دا جێبەجێ کراون، ئەم کرایە تەنیا پەیوەستکردنى ڕێککەوتن و ڕەوتکردنەوەیە.

## Girtina Taybetmendiyan

| ناوى تایبەتمەندیى | خستن بەکارى گەڵ | توانانى نوێ |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| تایبەتمەندیى بنەڕەت | `uring`، `poll` | دوو بەشەکی پشتى بەهەڵبژاردن |
| `uring` | نییە | لوپاى تەواوکارى `io_uring`، کۆدى کارکردنى لوپاى ڕەسەن `op_code` |
| `poll` | `hio_epoll` | لوپاى ئامادەکارى `epoll` |
| `net` | نییە | `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf` هەردوو بەشەکی پشتى هاوبەش؛ خشتەى شوێنە فیکسکراوەی فایلى `io_uring` |
| `tcp` | `net` | `TcpDriver`؛ `io_uring` وەرگرتنى پاکێتى بە لوپاى بۆر (ئەگەرى `ENOBUFS` ڕەوتکردنەوە) و `SEND_ZC`، `epoll` وەرگرتن و ناردنى بە لوپاى ئامادەکارى |
| `ktls` | نییە | دامەزراندنى کلیلى `SOL_TLS` / `TCP_ULP`؛ کاتى هەردووی `tcp` خستن بەکار `LinuxSock` جێبەجێکردنى `AsKtlsFd` دەکات |
| `udp` | `net` | `UdpDriver`، ۶۴ پاکێتى پلاتى وەرگرتن/ناردن و ڕێڕەوى خێرای توندى نە-وەستانەوە؛ `io_uring` هەروەها کۆکردنەوەى پارچەى GSO/GRO |
| `uds` | `net` | جێبەجێکردنى `UdsDriver`، ڕێڕەوى `AF_UNIX` و سیستەمى ئاسۆسى ئابستراکتى نەئاسۆسى |
| `fs` | نییە | `LinuxFile`، `FsDriver` خوێندنەوە و نووسینی جێگیر، `O_DIRECT`، `fsync`/`fdatasync`، پێش-دابەشکردن و بەڕێوەبردنى دایرەکتۆرى |
| `signal` | نییە | `SignalDriver`، `LinuxSignal`؛ هەردوو بەشەکی پشتى کارسازى `sigaction` و شوێنى ناسنامەی ڕاوەستاندن هاوبەشن |
| `shm` | نییە | `ShmDriver` و `LinuxShm` |
| `proc` | نییە | `ProcSpawnDriver`، `proc_spawn` و `proc_kill` |
| `tty` | نییە | `TtyDriver` و `LinuxRawGuard` |
| `watch` | نییە | `WatchDriver`، چاودێرى دایرەکتۆرى، چاوەڕوانى دەرکردنى پرۆسەس و چاوەڕوانى ناسنامەى ڕەسەن |

کەمترین پێویست `uring` یان `poll` هەیە، ئەگینا ئامانجى Linux کۆمپاڵ تەنیا دەکات. کاتى هەردووی `fs` و `tcp` خستن بەکار، `LinuxDriver` هەروەها `SendFileDriver` جێبەجێ دەکات: `io_uring` ڕێڕەوى گردى ڕەچەڵ `splice` دەگرێت، `epoll` ڕێڕەوى `sendfile` بۆ ناردنى هەمان بێ-کۆپى.

## Rêxistinbûna Pelê

ئەم کرایە تەنیا هەڵبژاردنى بەشەکی پشتى و قەندەرى کەرەسەى گواستنەوەی دەپارێزێت، جێبەجێکردنى هەردوو لوپاى ڕووداوەکان لە کراتى بەشەکی پشتى هەر یەکدایە.

- `src/lib.rs`: Rêxistinbûna modulan, girtina taybetmendiyan û derxistina giştî ya root-a crate.
- `src/tune.rs`: جۆرى نوکی P/E و لیستى نوکە کاراییەکان، بۆنى CPU ی cgroup، دۆخى توانای کەم و دۆزینەوەى پەیوەستکردنى NUMA ی ناوخۆیی.
- `src/select/mod.rs`: هەڵبژاردنى `LinuxBackend`، دۆزینەوەى یەکجار، ڕەوتکردنى ڕێککەوتنى `LinuxDriver` / `LinuxWake` / `LinuxPlatform` و هەڵبژاردنى کەرەسەکان.
- `src/select/net.rs`: `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf` هەردوو بەشەکی پشتى هاوبەش، و دامەزراندنى کلیلى `AsKtlsFd` ی `LinuxSock`.
- `src/select/tcp.rs`، `udp.rs`، `uds.rs`، `fs.rs`، `ext.rs`، `mount.rs`: ڕێککەوتنەکانى کارسازان بەپێی بەشەکی پشتى ئێستا بۆ `io_uring` یان `epoll` ڕەوت دەکرێن.
- تۆپۆلۆجى، کاتژمێر، ئامرازى سیگنال، وەسڵانى پلاتى دایرەکتۆرى، دروستکردنى پرۆسەس، بیرگەى هاوبەش، چاودێرى فایل و TLSى کەرنێل لە hio_linux_sys جێبەجێ کراون، ڕیشەى کرات تەنیا ڕەوتکردنەوەى `LinuxTopo`، `LinuxClock`، `mono_now_ns`، `LinuxSignal`، `LinuxShm`، `LinuxDirWatch` و ڕووقارى kTLS دەکات.
- جێبەجێکردنى تەواوکارى `io_uring` (ڕووبەرى کەرنێل، لوپا، هەڵوەشاندنەوە، ڕاوەستاندن، سیستەمى ئاسۆسى، لوپاى بۆر و پرۆسەیی فایل) لە [hio_uring](https://docs.rs/hio_uring) دایە.
- جێبەجێکردنى ئامادەکارى `epoll` لە [hio_epoll](https://docs.rs/hio_epoll) دایە.
- `examples/wake_cancel.rs`: Nîşandayîna xîmkirina navbera zivir, çalakiyên asincron ên vala û vegerê barêjera derbasbûna demê.

## Bikaranîn û Destûr

Nimûneya bêkêmasî û pêkan ya jêr li gel `examples/wake_cancel.rs` ye:

```rust
//! ڕاوەستاندنى تێکەڵاو، کارکردنى بەتاڵى نەئاسۆسى و گەڕاندنەوەى بۆرى کاتى-ڕابردوو لەسەر لوپاى ڕووداوەکانى Linux ی تاک.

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

  /// ڕوونکردنەوەى کارکردن.
  pub fn run() -> io::Result<()> {
    // کارکردنى بەتاڵى ڕەسەن و شوێنى کاتى-ڕابردوو تەنیا لە بەشەکی پشتى تەواوکارى دایە.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // هێلکەى سیستەمى ئاسایی لوپا نییە، بۆیە تەنیا ژمارەى ڕووداوەکان زیاد دەکات.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // کارکردنى بەتاڵى نەئاسۆسى بە هەمان لوپا تەواو دەکرێت.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // کاتى-ڕابردوو بۆرى ڕاکێش دەبەخشێت، لە گەیشتن بە کات وەک خۆی گەڕاندنەوە دەکات.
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

### هەڵبژاردنى بەشەکی پشتى

- `LinuxBackend::Auto` بە بنەڕەت خۆکار دۆزینەوە: متغیرى ژوورى `HIO_LINUX_BACKEND` سەرەتا، دواتر خوێندنەوەى `/proc/sys/kernel/io_uring_disabled`، کۆتایى پشتڕاستکردنەوەى `io_uring_setup` ی ڕاستەقینە؛ لوپاى سەرکەوتوو ڕاستەوخۆ بەکار دەهێنرێت، لوپاى دۆزینەوەى زیادە دروست ناکات.
- `HIO_LINUX_BACKEND` `auto`، `uring`، `io_uring`، `epoll` و `poll` وەردەگرێت، قیماى تر `InvalidInput` گەڕاندنەوە دەکات.
- `LinuxDriver::with_backend` دەتوانێت بە شێوەی ڕوون زۆربکات؛ داواکردنى بەشەکی پشتى نەکۆمپایلکراو `Unsupported` گەڕاندنەوە دەکات.
- `LinuxDriver::backend` `IoUring` یان `Epoll` ی ڕاستەقینە بەکارهێنراو گەڕاندنەوە دەکات.
- `LinuxPlatform::new_driver` هەمانى `LinuxDriver::new`، جۆرى خۆکار بەکاردەهێنێت.

### Kerên Sereke û Xîmkirina navbera Qövman

- `LinuxPlatform` pêkanîna `Platform` vedigire, bi rêya `new_driver` `Rc<LinuxDriver>` ya girêdayî zivirra niha û `LinuxWake` ya gengaz ji bo veguheztinê navbera zivirên çêdike.
- `LinuxDriver` `IoDriver` جێبەجێ دەکات (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، و `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` و ڕێگایە دۆخى چاودێرى (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) پێشکەش دەکات. بەشەکی پشتى `epoll` شوێنە ڕەسەنەکانى لوپا نییە، ئەم ڕێگایان سifr یان `false` گەڕاندنەوە دەکات، ڕێگایە پەشاندنەوە `Unsupported` گەڕاندنەوە دەکات.
- `LinuxWake` `RemoteWake` جێبەجێ دەکات، `wake` بۆ هێلکەى ئاسایی بەکاردەهێنرێت، `wake_from_core` ئەگەر هێلکەى داواکەر دراڤەر هەبێت و هەردوو لایەن `io_uring` بێت، سەرەتا ڕێڕەوى گەیاندنى ڕاستەوخۆی لوپاى پەیام دەگرێت، ئەگینا گەڕانەوە بۆ `eventfd`.
- `op_code` konstantên kodên kar ên `io_uring` ya bikaranîn ji bo teşxîsa navxweyî vedigire.

### Teşxîsa Topolîjî û Saet

- `LinuxTopo` pêkanîna `Topology` vedigire, CPU-ya sîstemê, nodên NUMA, komên super-thread û sînorkirina cpuset/cgroup dixwîne û girêdana xwezayî ya qövmê pêşkêş dike.
- `LinuxClock` pêkanîna `Clock` vedigire, `mono_now_ns` nîşaneya demê ya nanosantiyê ya monoton vedigere.
- `platform::IS_NATIVE` nîşan dide ka komîla niha li ser platforma Linuxê ye an na.

### Qutikên Giştî û Tabloya Pelê Dewletkirî

Pêdivî ye taybetmendiya `net` vekirî bibe.

- `UnboundSock` ناسنامەى سیستەمى ئاسۆسى خۆڵى هێشتا سەربوخت نەکراو لە لوپاى ڕووداوەکانى دیاریکراو پیوچاندووە (جێبەجێکردنى `AsRawFd` و `AsFd`، `domain` / `sock_type` جۆر و شێوازى پرۆتۆکۆل دەنگێنێن)، دەتوانێت بە `sock_adopt` بۆ نوکى ئامانج بگوازردرێتەوە.
- `LinuxSock` لە جۆرى `io_uring` یان `epoll` پێکهاتووە، `raw_fd`، `domain`، `sock_type` و `detach_fd` دەدات؛ جۆرى `io_uring` هەروەها ناسنامەى شوێنى فیکسکراوى فایل `fixed_idx` هەیە، لەگەڵ تێکشوونى مۆلکییەت شوێن ڕەت دەکرێتەوە و ناسنامە دابخترێت.
- `LinuxBufPool` و `LinuxManagedBuf` بۆرى وەرگرتنى بەڕێوەبردنى بەپێی یاریگا بەپەی دەدات، چاودێرى `buf_cap`، `buf_len`، `live_buf_cnt`، `live_arena_cnt`، `mapped_byte_cnt`؛ جۆرى `io_uring` هەروەها `pbuf_active`، `enobuf_cnt` و ڕاستەوخۆ `alloc` هەیە، جۆرى `epoll` بە ڕاوێجى بايتى کەرنێل بەپێی پێویست دەبەخشێت.
- هەردوو بەشەکی پشتى `LinuxDriver` `NetDriver` جێبەجێ دەکەن (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، بنەڕەتى `sock_drop`)؛ چاودێرى خشتەى فایلە فیکسکراوە (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`) لە ژێر `epoll` سifr گەڕاندنەوە دەکات.

### Guheztina TCP û Vegozhdana Navîn

- Piştî vekirina taybetmendiya `tcp`, `LinuxDriver` pêkanîna `TcpDriver` vedigire, û bi awayekî zêde `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (bi piştgiriya girêdana TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown` tê de tê kirin.
- Dema ku `tcp` û `ktls` bi hev re vekirî ne, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, konstantên `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` û pakêta agahiya `TlsCryptoInfo` tê derxistin, `LinuxSock` pêkanîna `AsKtlsFd` ya gengaz pêşkêş dike ji bo standardkirina gewrdeyên wergirtin û danînê bo navîn.

### Birêvebirina Komî û Komkirina Beşî ya UDP

Pêdivî ye taybetmendiya `udp` vekirî bibe.

- `LinuxDriver` pêkanîna `UdpDriver` vedigire, û bi awayekî zêde danasîna senkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), danîn û wergirtina asincron a pelê yek û komî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêya bilez a bêrawestan (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) tê de tê kirin.
- Sînorê koma yek 64 datgrame, sînorê barêjera pelê yek ê GSO li gorî malbata protokolê ber bi IPv4 65507 byte / IPv6-ya xwerû 65487 byte ve tê berçavkirin (piştî nepêkanîn an paşveçûna teşxîsa `gso_max_seg` vedigere 1); dema navîn `UDP_SEGMENT` piştgirî nake an sînor derbaskirin tê xeletkirin, bi awayekî xwe-xwe tê qutkirin an veguheztina rêya `sendmmsg` ji bo danînê.

### Qutikên Doméya Unix

Pêdivî ye taybetmendiya `uds` vekirî bibe.

- `LinuxDriver` pêkanîna `UdsDriver` vedigire, û bi awayekî zêde `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` pêşkêş dike, bi piştgiriya qutikên rê û navborî.

### Çalakiyên Pelê û Danîna Copy-ya Sifir

- دوای خستن بەکارى تایبەتمەندیى `fs`، `LinuxFile` بەرگەی دەکرێت (`raw_fd` و `AsRawFd`)، `LinuxDriver` `FsDriver` جێبەجێ دەکات، `Cap::direct_io` ڕاستە، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (لە ژێر `io_uring` `SyncMode::Data` و `SyncMode::Barrier` ڕێڕەوى `IORING_FSYNC_DATASYNC` دەگرن، لە ژێر `epoll` هاوتا `fdatasync`، `SyncMode::Full` ڕێڕەوى `fsync` دەگرێت)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، بنەڕەتى `file_drop`، و `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- کاتى هەردووی `fs` و `tcp` خستن بەکار، `LinuxDriver` `SendFileDriver::send_file_raw` جێبەجێ دەکات: `io_uring` ڕەچەڵە جۆرى ناو-نوک کاش دەکات و بە `splice` بە شێوەی نەئاسۆسى بێناوچەى فایل بۆ سیستەمى ئاسۆسى جەریان گواشتەوە دەکات، `epoll` `sendfile(2)` بۆ ناردنى هەمان بێ-کۆپى بەکاردەهێنێت.
- `io_uring` بۆرى فیکسکراو پشتگیرى دەکات: `register_buf_li` لیستى `IoSliceRaw` بۆ تۆمارکردنى `IORING_REGISTER_BUFFERS`، `file_read_fixed_at` و `file_write_fixed_at` بەپێی ناسنامەى شوێن ڕێڕەوى `READ_FIXED` / `WRITE_FIXED` دەگرن، تێچووى قوفڵى بەرگى هەر بارى ڕەت دەکرێتەوە؛ `unregister_buf_li` ڕەتکردنەوە، لە تێکشوونى دراڤەر پێش داخستنى لوپا خۆکار ڕەت دەکرێتەوە.
- `register_buf_li` ڕێگایە `unsafe`ە: لە ماوەى تۆمارکردندا ناونیشان و درێجى بۆر دەبێت سەلامەت بمێننەوە، نەتوانرێت ئازاد بکرێن یان دوبارە دابەش بکرێن. بەشەکی پشتى `epoll` خشتەى بۆرى فیکسکراو نییە، تۆمارکردن `Unsupported` گەڕاندنەوە دەکات، ڕەتکردنەوە کارى بەتاڵە.

### Komîla Krîs a ne-Linux

لە ئامانجى نە-Linux دا دراڤەر، ژێرژینگ و جۆرەکانى فایل بەرگەى ناکرێن، ناوى کرات بەتاڵە، دڵنیابوون لە کارگەى سەرەوەی لە macOS، Windows و بارودۆخەکانى تر بۆ کۆمپاڵ و پشکینینى بەر-بە-پلاتفۆرم.
