# hio

በየኮሩ ነጠላ-ክር የሆነ የአሲንክሮነስ ራንታይም ፋሳድ። መተግበሪያው የሚመረኮዘው በዚህ አንድ crate ላይ ብቻ ነው፤ የመድረክ ባክኤንዶች በማጠራቀሚያ ጊዜ በስታቲክ ይመረጣሉ፦ Linux io_uring ወይም epoll ይጠቀማል፣ macOS kqueue ይጠቀማል፣ Windows IOCP ይጠቀማል፣ ባሬ ሜታል ደግሞ በቦርዱ የሚቀርበውን የማጠናቀቂያ ቀለበት ይጠቀማል።

የፓኬጅ ስም እና የቤተ-መጻሕፍት ስም ሁለቱም `hio` ናቸው። የመርሐግብር ቡድን፣ የቻናል ዓይነት መለያዎች እና እንደ kTLS መቀየር ያሉ የሽቦ ማገናኛ ምልክቶች `#[doc(hidden)]` ተብለው ምልክት ይደረግባቸዋል፤ እንደ `DriverCfg`፣ `PollMode` ያሉ የባክኤንድ ውልዎች በ`hio::r#trait` ይጋለጣሉ፣ ይፋዊው ገጽታ በሚከተሉት ሞጁሎች ይወሰናል።

እያንዳንዱ ንብርብር በፍላጎት ይገልጃል፦ ኔትወርክ (TCP/UDP/UDS)፣ ፋይል፣ DNS፣ TLS፣ HTTP ክሊንተንት፣ ሲግናሎች፣ ታይመሮች፣ በኮሮች መካከል ስቹዲሊንግ እና ቻናሎች። የግሉባላ ድርህት መወሰድ የለም፣ በኮሮች መካከል የተጋራ ሁኔታም የለም፤ እያንዳንዱ ኮር ገዢውን ዶላይቨር፣ ባፈር ፖል እና ትያስ ኳ ያገዛል፤ በኮሮች መካከል በመልዂት እና በግንዛኤ ብቻ ይሳሰራል።

## ልዩ ባህሪያት

- አንድ አመጣጥ፦ መገንባታዎች `use hio::...` ብቻ ይጻፋሉ፤ ኋላ እና የስፍራ ጥቅሶች በልዴት ሁኔታ በልዴታዊ ልምድ ይዋቀራሉ፤ የመፈጸሚያ ምረጣ እያንዳንዱን ጥገና ወደፊት አይወድቅም።
- ሌኮር ውልብ፦ አንድ `Runtime` አንድ ኮር ይነቃለው፣ ትያሶች `Send` አያስጠቢዋል፣ ዶላይቨር፣ ባፈር ፖል እና ኳ በጥረቶች መካከል አይተሻላቸውም።
- ስታቲክ የመድረክ ተለዋጭ ስሞች፦ `PlatPlatform`፣ `PlatDriver` እና `PlatTopo` በማጠራቀሚያ ጊዜ ከዒላማ ስርዓቱ ጋር ይያያዛሉ፤ የቢዝነስ ኮድ በዚህ መሰረት ሞኖሞርፋይዝ ይደረጋል፤ `PlatWake` በ`local_wake` የሚመለስ የማንቃት መያዣ ነው።
- ሃዌርድ ደረጃ፦ `RuntimeBuilder` በፕሪ-ሰቶ እና ሃዌርድ ፕሮብ መሠረት ሪንግ ዴፕዝ፣ የመጠባበቅ መንገድ እና ብሎኪንግ ፖል ላፍ ይሰላል፣ `Runtime::profile` የእውነተኛ ዋጋ ይጥብቃል።
- ሁለት-ሞድ መግቢያ፦ `Runtime::block_on` በእጅ ይንቀሳቀሳል፤ `#[hio::main]` እና `#[hio::test]` በጥገና ጊዜ የአንድ-ማዕጫ ወይም ሲሜትሪክ ባለ-ብዙ-ማዕጫ መግቢያ ያዋቅራሉ።
- ኦርጎናል ባህሪያት፦ ኔትወርክ፣ ፋይል፣ DNS፣ TLS፣ HTTP፣ ሲግናል፣ ቻናል፣ በኮሮች መካከል ግሪድ እያንዳንዱ በራሱ ይገደባል፣ ያልተገለጹ ንብርብሮች ወደ ዲፔንዲንሲ ግራፍ አይገቡም።
- ብዘር-ማሽን ፍሬፊድ፦ በ `target_os = "none"` ስር በ `#![no_std]` + `alloc` ይቀነባከባል፣ ዳሜይን ጣይፕስ ይጠበቃሉ፣ ሆስት-ኦኒ `Runtime` ይወገዳል።

## መጠቀም እና ኢንተርፌስ

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ሳል-ኮር ራንታይም ይገንባሉ፣ ኢቨንት ሎፕ በአሁን ያለው ጥረት ይሳሰራል።
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ትያሶች Send አያስጠቢዋል፣ Rc እና RefCell ወዘተ ጥረት-አንድ ሁኔታ ማግኘት ይቻላል።
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### ሳል-ኮር ራንታይም

`Runtime::new` በዶፍት ኮንፊግ ይገንባላል፤ ባክ-ኤንድ፣ ደረጃ ወይም ኮር ምሳሰሪያ መግለጽ ሲፈልግ `RuntimeBuilder` ይጠቀማሉ።

- `RuntimeBuilder::new`፦ ዶፍት `Backend::Auto`፣ `ProfilePreset::Balanced`፣ ኮር አይሳሰርም።
- `backend`፦ `Auto`፣ `IoUring`፣ `Epoll`፣ `Kqueue` እና `Iocp`፤ አሁን ያለው ፕላትፎርም ያላቀበለው ሎፕ ሲመረጥ `build` ይመልሳል `Unsupported`።
- `preset` / `profile`፦ ደረጃ መምረጥ፣ ወይም የተሰላ `HardwareProfile`ን በቀጥታ ማቀመጥ።
- `pin_cpu` / `pin_li` / `numa_local`፦ አንድ ሎጂካል ኮር፣ ኮሮችን ቡድን ወይም በቅርብ NUMA ኖድ መሳሰር።
- `tick_ns`፣ `sq_cap`፣ `cq_mult`፣ `fixed_fd_cap`፣ `submit_all`፦ ጊዜ-ሪንግ ስኬል እና ሪንግ ጂኦሜትሪ።
- `build`፦ `Runtime` ይፈጥራል፤ ኬርነል የሚደብቀው ፖሊንግ ወይም ሪጂስትሬሽን ይመለሳል እና በ `profile` ግራፅ ይገልጸዋል።

`Runtime` ይሰጣል፦

- `block_on`፦ በአሁን ያለው ጥረት አንድ future ይነቃል፣ ሲገባ አግባቢ ዶላይቨር ኮንቴክስት ይቀመጣል።
- `spawn` / `spawn_in`፦ `!Send` ተግባሮችን ወደ አሁኑ ኮር የመርሐግብር ቡድን ያስገባል፣ ሊጠበቅ የሚችል `JoinHandle` ይመልሳል፤ የመርሐግብር ቡድኑ እና የኮታ ማስተካከያ እቃዎች ከ`hio::rt::tuning` ይወሰዳሉ።
- `spawn_blocking`፦ ብሎኪንግ ክሎዝርን ወደ ገዢ ኮር ላዝፒ-ስታርት ወርክ-ጥረት ፖል ይስጥ።
- `set_group_share` / `group_share`፦ ስቹዲሊንግ ጉጅ ደግነት ማጣቀሻ ይጣጥማል።
- `driver`፣ `cap`፣ `profile`፣ `backend`፣ `pinned_cpu`፣ `local_wake`፣ `core_state`፦ ገዢ ኮር ዶላይቨር፣ አቅም፣ ደረጃ እና ግንዛኤ ሄንድል መነበብ።
- `current_driver` / `try_current_driver`፦ በራንታይም ውስጥ ገዢ ኮር ዶላይቨር መቀበል።

### ምልክቶች እና Ctrl+C

`hio::signal` የምልክት ፍሰቶችን፣ አንድ-ጊዜ ጠብቃ-መታን፣ ሪላድ እና የመዝጊያ ላኮችን፣ እንዲሁም ከአሁኑ የሥራ ጊዜ ጋር በተዘዋዋሪ የታሰረ የCtrl+C ገቢን ያጋልጣል። `ShutdownFlag` Ctrl+Cን (`watch_ctrl_c_shutdown` የUnix `SIGTERM`ንም ያካትታል) በኮሮች መካከል ሊካፈል የሚችል ላክ ውስጥ ይመዘግባል፤ መጠበቅ የማይችሉ የፍሬም ዑደቶች በየፍሬሙ መካከል `hit`ን መፈተሽ ብቻ ይበቃቸዋል።

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ከሥራ ጊዜ ውጭ ሲጠራ ስህተት ይመልሳል፤ ከእንግዲህ ወደ false አይቀነሰም።
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ቴርሚናሉን ይመልስ፣ ማጠቃለያውን ያተላልፍ፣ ከዚያም ይወጣል።
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`፦ ላክን መፍጠር፣ መፈተሽ፣ የምልክት ዓይነትን ማንባት፣ በእጅ ማስገባት እና መመለስ።
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`፦ በአሁኑ የሥራ ጊዜ ላይ በቅደም ተከተል Ctrl+C እና የመዝጊያ ምልክቶችን ይከታተላሉ፤ የተላለፈውን መዝገብ በቀደመው ላክ ውስጥ ያስገባሉ፣ ከዚያም የኋላ-ገጽ `SignalWatch`ን ይመልሳሉ፤ ከሥራ ጊዜ ውጭ ሲጠሩ ስህተት ይመልሳሉ።
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`፦ በመጀመሪያው ምልክት ሲቀርብ አንድ ጊዜ ካልባክንን ያስፈጽማሉ፤ ተግባሩ ግን አሁንም ለአሁኑ የሥራ ጊዜ ይመለከታል።

`SignalWatch` ሲወገድ ሃንድልን ብቻ ያስወግዳል፤ የመከታተያ ተግባሩ ግን ከሥራ ጊዜው ጋር ይቀራል፤ ለመሰረዝ `abort`ን ይጠሩ።

### ቋሚ ቋት

`hio::fs` በባክኤንድ አስቀድሞ የተተገበሩትን የተመዘገበ ቋት ንባብ/ጽሑፍ ያጋልጣል፤ ተጠሪዎች የ`io_uring` ዓይነቶችን ስም መጥራት አያስፈልጋቸውም፦

- `fixed_buf`፦ የአሁኑ አሽከርካሪ ቋሚ የተመዘገቡ ቋቶች እንዳሉት ያሳያል፤ `epoll`፣ `kqueue` እና IOCP `false` ይመልሳሉ፣ ባሬ ሜታል ይህን የፋሳድ ቡድን አያቀርብም።
- `register_buf_li` / `unregister_buf_li`፦ አንድ ተከታታይ የማህደረ ትውስታ ክፍል እንደ ቋሚ ቋት ይመዘገባል፤ በምዝገባ ወቅት ይህ ማህደረ ትውስታ መለቀቅ ወይም እንደገና መመደብ የለበትም።

ከምዝገባ በኋላ፣ መደበኛው `read_at` / `write_at` ቋቱ ሙሉው በሆነ የተመዘገበ ማስገቢያ ውስጥ ሲወድቅ በራስ-ሰር ወደ `READ_FIXED` / `WRITE_FIXED` ይቀየራል፣ ውጭ የሚወድቁ ቋቶች ግን መደበኛውን መንገድ ይቀጥላሉ። ቋሚ ማስተላለፍ አሁንም የቋቱን ባለቤትነት ይይዛል፤ future ሲሰረዝ አሽከርካሪው ቋቱን እስከሚጠናቀቅ ድረስ ያቆየዋል፣ ስለዚህ ተጨማሪ የጥሬ ጠቋሚ በይነገጽ አያስፈልግም። የምዝገባ ውድቀት የተለመደው ምክንያት የከርነሉ locked-memory ገደብ ነው፤ በዚህ ጊዜ `fixed_buf` አሁንም `true` ነው፣ ተጠሪዎች ምዝገባውን መቀጠል ወይም አለመቀጠል በ`register_buf_li` መመለሻ እሴት መሰረት በማድረግ መወሰን አለባቸው። `unregister_buf_li` `unsafe` ነው፦ ሁሉም ቋሚ ማስተላለፎች ከተጠናቀቁ በኋላ ብቻ ምዝገባ መሰረዝ ይቻላል።

### ማልቲ-ኮር እና ማሮ አስገባት

`run_each` ሌእያንዳንዱ ኮር ማሰሪያ `Runtime` ይገንባላል፣ በአንድ ክሎዝር ላይ ሲሜትሪክ ይሰራል፣ በመጨረሻም በኮር ቅደም-ተከተል ውጤቶችን ይሰብስባል።

```rust
use hio_trait::Placement;

// 4 ኮሮች እያንዳንዱ የራሱን ኢንዴክስ ይመልሳሉ።
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` እና `#[hio::test]` በ [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ከ `macro` ልዴት በኩል እንደገና ይሰጣሉ። በደገፍ `mode = "master"`፤ `mode = "each"` ሲሆን እያንዳንዱ ማዕጫ አንድ ጥቅስ ያሰራል፤ የ0 ቁጥር ማዕጫ ዋጋ ይመልሳል።

```rust
use std::io;

// በኮምፒል ጊዜ ሳል-ኮር አስገባት ይገናኛል።
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### የHTTP ሰርቨር

`srv` ባህሪ ሲቀረጽ፣ `hio::srv` `hio_srv`ን ለአሁኑ የፕላትፎርም ድራይቨር ያስገጥማል፤ እንዲሁም አሁኑን የሥራ ጊዜ በተዘዋዋሪ የሚወስዱ `Server::bind` እና `with_ctrl_c` ያቀርባል፦

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // የመስማት አድራሻው በሥራ ጊዜው ዋና ኮር ላይ ይታሰራል፤ የCtrl+C ላኩም ከእሱ ጋር ይጫናል።
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`፦ በአሁኑ የሥራ ጊዜ ዋና ኮር፣ በግልጽ የተሰጠ የኔትወርክ ኮር ወይም በቀደም ሲል በተመለከተ ሶኬት ላይ ይታሰራሉ።
- `with_ctrl_c`፦ `serve` አንድ ጊዜ ብቻ የሚያቀርበውን የCtrl+C / `SIGTERM` ክትትል ይጫናል፤ ይህም `ShutdownFlag::new()`ን ማስገባት ሲሆን ለዚያ ሲሳወሰው ነው።
- `as_inner` / `into_inner`፦ የድራይቨር መለኪያዎቹን በግልጽ የሚይዘውን `hio_srv::Server` ይመልሳሉ።
- `with_tls` እና `serve_h3` በቅደም ተከተል በ`srv-tls` እና `srv-h3` ባህሪያት ይዋሰናሉ።

### ሃዌርድ ደረጃ

`ProfilePreset` `Balanced`፣ `Latency`፣ `Throughput` እና `LowMemory` አሉት። `Runtime::profile` ዶላይቨር በእውነት ያቀበለው ሪንግ ዴፕዝ፣ `poll_mode`፣ `napi`፣ `page_byte` ወዘተ ይመልሳል፤ በኬርነል የተደቀቀ ጥያቄ በፋልቦክ ዋጋ ይታያል፣ የጥያቄውን ዋጋ እውነት አይደለም።

### ሞዱል ተጨማሪ ግላጭ

`hio::buf`፣ `hio::sync`፣ `hio::mesh`፣ `hio::chan`፣ `hio::signal`፣ `hio::net`፣ `hio::tcp`፣ `hio::idle`፣ `hio::udp`፣ `hio::uds`፣ `hio::fs`፣ `hio::dns`፣ `hio::tls`፣ `hio::cert`፣ `hio::req`፣ `hio::srv`፣ `hio::time`፣ `hio::topo`፣ `hio::watch`፣ `hio::shm`፣ `hio::proc` እና `hio::tty` በባህሪያቸው መሠረት ተዛማጅ የ crate ዓይነቶችን ያጋልጣሉ። `hio::rt` `Runtime`፣ `CoreCtx`፣ `run_each` እና የስታቲክ መድረክ ማለቻዎችን (በውስጡ `PlatWake`ን) ይሰጣል፤ የ`tuning` ንዑስ ሞዱል ደግሞ የማስተላለፊያ ቡድኖችን፣ ቅድመ-መታገስን እና የኮር ሁኔታ ማሻሻያን ያጋልጣል፤ `hio::r#trait` ደግሞ `DriverCfg`፣ `PollMode` እና `SetupTier` ያካተቱ የኋላ-ገጽ ውሎችን ይሰጣል። `hio::time` `sleep`፣ `timeout`፣ `interval`፣ `TimerSlot` እና የወንበዴ ሰዓትን የማንበብ አገልግሎት ይሰጣል፤ `hio::slab` ደግሞ እንደገና የሚያጋልጣቸውን ጠባብ የተሳሰረ ዝርዝር፣ `WakerSlot`፣ `WeakHookList` እና የተዘገየ ዝርዝር ያካትታል፤ `hio::buf` ደግሞ `ManagedBuf`ን እና የፑል ኮፒ ፕሪሚቲቮችን እንደገና ያጋልጣል፤ `hio::sync` ውስጥ `watch` የማስተዋወቂያ ቻናል አለ፤ `hio::topo` ደግሞ የቶፖሎጂ ማዳሰሻን፣ የሚገኙ ኮሮች ዝርዝር እና ኮርን ማስተሳሰርን ይሰጣል። `hio::tcp` እንዲሁም `listen`፣ `listen_reused`፣ `connect` እና `connect_host` ይሰጣል፤ `hio::idle` በ`idle` ባህሪ ሥር `IdleTcpSet`፣ `IdleEvent`፣ `IdleKey`፣ `idle_set`፣ `idle_set_with` እና `idle_set_on` ይሰጣል፤ `hio::dns` በ`tcp` ባህሪ ሥር `connect_happy` እና `connect_happy_with`ን እንደገና ያጋልጣል፤ `hio::tls` `TlsSplit`፣ `TlsReadHalf`፣ `TlsReadIo`፣ `TlsWriteHalf` እና `ktls_compiled`ን እንደገና ያጋልጣል፤ `hio::cert` በ`cert` ባህሪ ሥር `hio_cert` እና `hio_cert_trait`ን በአንድነት እንደገና ያጋልጣል፤ `hio::signal` እንዲሁም `ShutdownFlag`፣ `ReloadFlag`፣ `PlatSignal`፣ `PlatControl`፣ `open_signal`፣ `open_control`፣ `watch_reload` እና `watch_ctrl_c*` ይሰጣል። የቀስተኛ አውድ አክሰሶሮች እና ከመነቃቂያ በኋላ የሚጠመዱ ሆኮች በሙሉ ከ crate ሥር መነሻ ይገኛሉ፦ `current_driver`፣ `current_net_core`፣ `current_resolver` (እና የ`try_` ቅርጾቹ) እንዲሁም `register_wake_hook` / `unregister_wake_hook`።

## ባህሪ ገጽታ

| ባህሪ       | በአንድ ላይ ይታታል                | ግራት አቅም                                           |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| መደበኛ       | `macro`፣ `epoll`፣ `uring`       | `Runtime`፣ የፕላትፎርም ተኳሃኝ ስሞች፣ የማክሮ መግቢያዎች እና መደበኛ የክስተት ዑደት            |
| `macro`    | ልክ                              | `#[hio::main]`፣ `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`፣ `MockRuntimeBuilder`፣ `run_each_mock` |
| `sync`     | ልክ                              | `hio::sync` የአንድ-ማዕጫ ሚና-ብቃት መሠረታዊ            |
| `mesh`     | ልክ                              | `hio::mesh` በማዕጫ-ሚያ ሚና-ብቃት                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` የሚጠበቅ እና አስንክ መስመር                     |
| `net`      | የኋላ `net`                      | `hio::net` የቦታ መሠረት                                |
| `tcp`      | `net`                           | `hio::tcp` TCP ማዕዳት እና ማዳሮ                     |
| `idle`    | `tcp`፣ `hio_tcp/idle`           | `hio::idle` ከፍተኛ ጥግ የግድፍ TCP ማዳመጫ (በመደበኛ ሙቅ መንገድ ላይ ዜሮ ከባድነት) |
| `udp`      | `net`                           | `hio::udp` ዳታግራም እና የብዛት ማስገኛ/ማቅበሻ          |
| `uds`      | `net`                           | `hio::uds` የ Unix ሙከራ ቦታ                           |
| `dns`      | `net`፣ `udp`፣ `sync`           | `hio::dns` ማብራሪ                                    |
| `fs`       | የኋላ `fs`                      | `hio::fs` አስንክ ፋይሎች                               |
| `tls`      | `hio_tls`፣ `hio_req?/tls`       | `hio::tls` በተጠቃሚ ደረጃ የሚሠራ TLS ፍሰት                             |
| `cert`     | `tls`፣ `hio_cert`፣ `hio_cert_trait` | `hio::cert` የአንድ ኮር ዳይናሚክ የምስክር ወረቀት ማከማቻ እና የመጫን ውል               |
| `ktls`     | `tls`፣ `hio_tls/ktls`፣ `hio_linux/ktls` | ከእገላ ሂደት በኋላ ሊመረጥ የሚችል የከርነል TLS ማሽከርከር                            |
| `req`      | `tcp`፣ `dns`፣ `tls`፣ `fs`     | `hio::req` HTTP ክሊየንት                              |
| `req-json` | `req`                           | JSON ሪኩዘስት ቢዲ                                   |
| `srv`      | `hio_srv`፣ `tcp`፣ `signal` | `hio::srv` የHTTP ሰርቨር                              |
| `srv-mw`   | `srv`                          | `hio::srv` የአጠቃላይ HTTP መካከለኛ ሶፍትዌር                          |
| `srv-tls`  | `srv`、`tls`                   | የአገልጋይ TLS ማግበር                                      |
| `srv-h2`   | `srv`                           | የHTTP/2 አገልጋይ                                        |
| `srv-h3`   | `srv-tls`、`udp`                | የHTTP/3 አገልጋይ                                        |
| `srv-cert` | `srv-tls`፣ `cert`              | በSNI መሠረት የምስክር ወረቀትን በዳይናሚክ የሚያስተላልፍ የTLS ሰርቨር                      |
| `signal`   | `hio_signal`、የባክኤንድ `signal`     | `hio::signal` የሲግናል ፍሰት                                 |
| `shm`      | `hio_queue`                     | `hio::shm` የጋራ ሜሞሪ                                  |
| `watch`    | የኋላ `watch`                   | `hio::watch` የዶቃ እና የመጫኛ ምክብክብ                 |
| `proc`     | የኋላ `proc`                    | `hio::proc` ማንጭ-ሂደት                                |
| `tty`      | የኋላ `tty`                     | `hio::tty` የማገናኛ መረጃ                               |
| `ext`      | `hio_fs`                       | `hio_fs::ext` የፋይል ሥርዓት ማስፋፊያ ምቹ ፈንክሽኖች                    |
| `bare`     | `hio_bare`                      | ግቤ-ብረት ኋላ                                          |
| `full`     | `macro`፣ `sync`፣ `mesh`፣ `chan`፣ `idle`፣ `tcp`፣ `udp`፣ `uds`፣ `shm`፣ `watch`፣ `ext`፣ `proc`፣ `tty`፣ `signal`፣ `dns`፣ `fs`፣ `tls`፣ `cert`፣ `req-json`፣ `srv-mw`፣ `srv-h2`፣ `srv-h3`፣ `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert`ን ያካትታል፣ `mock` እና `bare`ን ግን አያካትትም |

`target_os = "none"` ላይ `bare`፣ `net`፣ `fs`፣ `watch`፣ `proc`፣ `tty` እና `shm` ስሊሶችን ማፍጠር ይቻላል፤ ለአስተናጋጃ የተለየ `Runtime` እንዲሁም `sync`፣ `chan`፣ `dns`፣ `mesh`፣ `signal`፣ `tls`፣ `mock` ወዘተ ያሉ የአስተናጋጃ ደረጃ አካላት አይገኙም፤ ከተቆጠበ በኋላ ማፍጠር አይቻልም (`unresolved import` ወይም `std` ማጣት)።
