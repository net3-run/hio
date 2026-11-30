# hio

ሌጥረት በቮር የአስንክሮናስ ራንታይም ፍሬፊድ። አፕሊኬሽኑ በቻ በዚህ crate ጥበት ይቀርባል፤ ፕላትፎርም ባክ-ኤንድ በኮምፒል ጊዜ ስታቲክ ይመረጣል፦ Linux io_uring ወይም epoll ይጠቀማል፣ macOS kqueue ይጠቀማል፣ Windows IOCP ይጠቀማል፣ ብዘር-ማሽን ጂዝ የሚያቀርበውን completion ring ይጠቀማል።

እያንዳንዱ ንብርብር በፍላጎት ይገልጃል፦ ኔትወርክ (TCP/UDP/UDS)፣ ፋይል፣ DNS፣ TLS፣ HTTP ክሊንተንት፣ ሲግናሎች፣ ታይመሮች፣ በኮሮች መካከል ስቹዲሊንግ እና ቻናሎች። የግሉባላ ድርህት መወሰድ የለም፣ በኮሮች መካከል የተጋራ ሁኔታም የለም፤ እያንዳንዱ ኮር ገዢውን ዶላይቨር፣ ባፈር ፖል እና ትያስ ኳ ያገዛል፤ በኮሮች መካከል በመልዂት እና በግንዛኤ ብቻ ይሳሰራል።

## ልዩ ባህሪያት

- ጥቅል ጥበት፦ አፕሊኬሽኑ `use hio::...` ብቻ ይጻፋል፣ ባክ-ኤንድ እና ዳሜይን ፓክ በባህሪ ስታቲክ ይገናኛሉ፣ የፕላትፎርም ምርጫ ለእያንዳንዱ ኮል አይወድቅም።
- ሌኮር ውልብ፦ አንድ `Runtime` አንድ ኮር ይነቃለው፣ ትያሶች `Send` አያስጠቢዋል፣ ዶላይቨር፣ ባፈር ፖል እና ኳ በጥረቶች መካከል አይተሻላቸውም።
- ስታቲክ ፕላትፎርም አልያስ፦ `PlatPlatform`፣ `PlatDriver`፣ `PlatTopo`፣ `PlatWake` በኮምፒል ጊዜ ሌግብ ሲስተም ይሳሰራሉ፣ ቢዝነስ ኮድ በዚህ መሠረት ያጠቃልለሻል (monomorphize)።
- ሃዌርድ ደረጃ፦ `RuntimeBuilder` በፕሪ-ሰቶ እና ሃዌርድ ፕሮብ መሠረት ሪንግ ዴፕዝ፣ የመጠባበቅ መንገድ እና ብሎኪንግ ፖል ላፍ ይሰላል፣ `Runtime::profile` የእውነተኛ ዋጋ ይጥብቃል።
- ሁለት-ሞድ አስገባት፦ `Runtime::block_on` በእጅ ይነቃል፣ `#[hio::main]` እና `#[hio::test]` በኮምፒል ጊዜ ሳል-ኮር ወይም ሲሜትሪክ ማልቲ-ኮር አስገባት ይገናኛሉ።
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
- `spawn` / `spawn_in`፦ `!Send` ትያስን ወደ ገዢ ኮር ስቹዲሊንግ ጉጅ ይገባል፣ የሚመጫ `JoinHandle` ይመልሳል።
- `spawn_blocking`፦ ብሎኪንግ ክሎዝርን ወደ ገዢ ኮር ላዝፒ-ስታርት ወርክ-ጥረት ፖል ይስጥ።
- `set_group_share` / `group_share`፦ ስቹዲሊንግ ጉጅ ደግነት ማጣቀሻ ይጣጥማል።
- `driver`፣ `cap`፣ `profile`፣ `backend`፣ `pinned_cpu`፣ `local_wake`፣ `core_state`፦ ገዢ ኮር ዶላይቨር፣ አቅም፣ ደረጃ እና ግንዛኤ ሄንድል መነበብ።
- `current_driver` / `try_current_driver`፦ በራንታይም ውስጥ ገዢ ኮር ዶላይቨር መቀበል።

### ማልቲ-ኮር እና ማሮ አስገባት

`run_each` ሌእያንዳንዱ ኮር ማሰሪያ `Runtime` ይገንባላል፣ በአንድ ክሎዝር ላይ ሲሜትሪክ ይሰራል፣ በመጨረሻም በኮር ቅደም-ተከተል ውጤቶችን ይሰብስባል።

```rust
use hio_trait::Placement;

// 4 ኮሮች እያንዳንዱ የራሱን ኢንዴክስ ይመልሳሉ።
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` እና `#[hio::test]` በ [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) በ `macro` ባህሪ ስር ይገለጻሉ። ዶፍት `mode = "master"`፤ `mode = "each"` ሲሆን እያንዳንዱ ኮር የራሱን ጥቅል ያሳል፣ ኮር 0 ዋጋ ይመልሳል።

```rust
use std::io;

// በኮምፒል ጊዜ ሳል-ኮር አስገባት ይገናኛል።
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ሃዌርድ ደረጃ

`ProfilePreset` `Balanced`፣ `Latency`፣ `Throughput` እና `LowMemory` አሉት። `Runtime::profile` ዶላይቨር በእውነት ያቀበለው ሪንግ ዴፕዝ፣ `poll_mode`፣ `napi`፣ `page_byte` ወዘተ ይመልሳል፤ በኬርነል የተደቀቀ ጥያቄ በፋልቦክ ዋጋ ይታያል፣ የጥያቄውን ዋጋ እውነት አይደለም።

### ሞዱል ተጨማሪ ግላጭ

`hio::buf`፣ `hio::slab`፣ `hio::sync`፣ `hio::mesh`፣ `hio::chan`፣ `hio::signal`፣ `hio::net`፣ `hio::tcp`፣ `hio::udp`፣ `hio::uds`፣ `hio::fs`፣ `hio::dns`፣ `hio::tls`፣ `hio::req`፣ `hio::time`፣ `hio::topo`፣ `hio::watch`፣ `hio::shm`፣ `hio::proc` እና `hio::tty` በባህሪ መሠረት የተገላጸ crate ጣይፕስ ያሳያሉ። `hio::time` `sleep`፣ `timeout` እና `interval` ይሰጣል፤ `hio::topo` ጆፕሎጂ ፕሮብ፣ የሚሰሩ ኮሮች ዝርዝር እና ኮር ምሳሰሪያ ይሰጣል።

## ባህሪ ገጽታ

| ባህሪ       | በአንድ ላይ ይታታል                | ግራት አቅም                                           |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ዶፍት       | `macro`                         | `Runtime`፣ ፕላትፎርም አልያስ እና ማሮ አስገባት       |
| `macro`    | የለም                            | `#[hio::main]`፣ `#[hio::test]`                     |
| `mock`     | `hio_mock`                      | `MockRuntime`፣ `MockRuntimeBuilder`፣ `run_each_mock` |
| `sync`     | የለም                            | `hio::sync` ሳል-ኮር ሲንክሮናስ ፕሪሚቲቭ              |
| `mesh`     | የለም                            | `hio::mesh` በኮሮች መካከል ስቹዲሊንግ                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ብሎኪንግ እና አስንክሮናስ ቻናል           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`፣ `ByteBufMut`                              |
| `net`      | ባክ-ኤንድ `net`                 | `hio::net` ሶኬት መሠረት                             |
| `tcp`      | `net`                           | `hio::tcp` TCP ፍሰት እና ሊስተን                    |
| `udp`      | `net`                           | `hio::udp` ዳታግራም እና ቤች መላኪያ/መቀበያ       |
| `uds`      | `net`                           | `hio::uds` Unix ዶመይን ሶኬት                        |
| `dns`      | `net`፣ `udp`፣ `sync`           | `hio::dns` ሪዞልቨር                                 |
| `fs`       | ባክ-ኤንድ `fs`                   | `hio::fs` አስንክሮናስ ፋይል                           |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS ፍሰት                                |
| `req`      | `tcp`፣ `dns`፣ `tls`፣ `fs`     | `hio::req` HTTP ክሊንተንት                           |
| `req-json` | `req`                           | JSON ሪኩዘስት ቢዲ                                   |
| `signal`   | `hio_signal`                    | `hio::signal` ሲግናል ፍሰት                         |
| `shm`      | `chan`                          | `hio::shm` ሽያር ዴፓ                               |
| `watch`    | ባክ-ኤንድ `watch`               | `hio::watch` ዲረክቶሪ እና ሞንታይ ምክታብ         |
| `proc`     | ባክ-ኤንድ `proc`                 | `hio::proc` ዝቅተኛ ፕሮሰስ                          |
| `tty`      | ባክ-ኤንድ `tty`                   | `hio::tty` ተርሚናል መረጃ                           |
| `ext`      | `fs`፣ `net` ፋሽን              | የተስፋ ፋይል እና ሶኬት አገዳጎቶች               |
| `pass`     | `uds`                           | Unix ዶመይን ዴስክሪፐተር ማስተላለፍ                 |
| `bare`     | `hio_bare`                      | ብዘር-ማሽን ባክ-ኤንድ                                 |
| `full`     | ሁሉም                          | ሙሉ ግንባታ                                        |

`target_os = "none"` `bare`፣ `net`፣ `fs` እና `watch` ስሊስ ብቻ ይፈቀዳል፦ ሆስት-ኦኒ `Runtime`፣ `chan`፣ `dns`፣ `mesh`፣ `signal`፣ `tls` እና `mock` በብዘር-ማሽን ላይ አይሰሩም፣ ሲገለጡ በ `compile_error!` ንጹሕ ዲያግኖስ ይሰጣል።
