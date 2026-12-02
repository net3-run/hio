# hio_exec

የ hio ማንዩ-ኩሪ መጠመቂያ ኩርነል። የኦፕሬቲንግ ሲስተም ቲጦር አንድን ዳሳኛ ፋኩን በቀላሉ ይበቃል፤ ተግባሮች፣ ዝግጁ ሰንሰለቶች፣ የጊዜ ሳጋ እና የመግደብ ሱጥ ሁሉም በዚያ ቲጦር ወንድ ይሆናሉ፤ የመጠመቂያ ሙሉ ጊዜ መስመር ምንም መጻረጫ አይጨምርም፣ አቶሚክ መመሪያዎችም አይላክም።

ለላይኛው ግንኙነት ሶስት ነገሮችን ይሰጣል፤ ተልእኮ ፍጠራ እና ድሣሽ፣ በሙሉ-ጊዜ መሠረት ተልእኮ ድሣሽ፣ የታገለ ጥላያን ኮር ውጭ ቤት-ጊዜዎች ወደ ጋራ። የተጠናቀቀ ማዕበል ከተጠሪው ማሻጋሪ በመግባት ይመጣል፣ ስለዚህ አንዱ ኬርነል በእውነተኛ መዋቅር ማሻጋሪ ላይ ሆነ ይሰራል፣ በሙሉ-ጠፊታ ገምተኛ ሙከራ ለጋሪ ግንኙነት ላይም።

## ፍጥነት ፍተና

${ ./bench.md }

## ቁልፍ ባህሪያት

- የተዘዋወረ ወረፋ-ቁጥር፤ 56 ባይት ተልእኮ-ራዕስ በባለ-ሀቅ ቤት-ጊዜ ላይ ስለ-ቁጥር ይጠቀማል፤ ኮር-ለ-ኮር የተቀየረ ድሣሽ ብቻ ርቀት-ቁጥር ይጠቀማል፤ ተፈጥሯዊ ድሣሽ፣ ቅጂ እና ማስወገድ ሁሉም ስለ-ቁጥር ማንበስ-መጻፍር ናቸው።
- የጥቅል ተግባር ቁርጥ፦ 128 እስከ 2048 ባይት ያሉ አምስት ደረጃ ወጥቶች በ16 ባይት ማጠጋጋት ከ16 KiB ጥቅል ይቆራሉ፣ በእያንዳንዱ ኩሪ ነፃ ቁርጦችን የሚያከማች ካሽ አለ፤ ማደሻና ማጠናቂያ ሙሉ ጊዜ መስመር አቶሚክ መመሪያ አይላክም፣ አድራሻው የተግባር ዕድሜ ሁሉም አይቀይርም፤ ሙሉ ጥቅል ቁርጦች ተመልሰው ከዋለ ጥቅሉ በቀጥታ ወደ ጠቅላላ አከማችቻ ይመልሳል፣ አንድ 1 Hz ግፊት ጊዜ ገና አልተጠቀመላቸውም የሆነ ወጥት ካሽ ቁርጦችን ወደ ጥቅል ይመልሳል፣ ባዶ ኩሪዎች ስለዚህ ጤረ ጊዜ ማረኛ አያይዙም። ከ16 ባይት ይበልጥ ማጠጋጋት የሚፈልጉ ፊዩቸሮች ወደ ነፃ ሺፕ አከማቻ ይመለሳሉ።
- ዜሮ-አቶሚክ ሥነ-ጥበብ ማስታራት፦ `block_on` ሥነ-ጥበብ ፊዩቸር ማስታራቻ ማሳሰቢያ ስርዓት ሲቆጣጠሪ እና ማስታራት ቅጂ በባለቤቱ ቲጦር ምቹ ክፍል ውስጥ ይቆያሉ፣ አገልጋይ ማስታራት፣ መብታት፣ ማፍታት አቶሚክ መመሪያ አይላክም፤ ወደ ሌላ ቲጦር የተባታተመ ማስታራቻ ብቻ ወደ ጠንካራ ማሳሰቢያ ይሰፋል እና በአቶሚክ ሜዳ ይጨነቃል። ኩሪ-ዲኩሪ ማስታራት በሌላ መጻረጫ የለሽ ሁቆን-ቁርጥ ይላካል፣ ለእያንዳንዱ ማስታራት መጻረጫ አይጨምርም፤ መጥፋት ሲጠየቅ በመጀመሪያ በጉዞ ያሉ ኩሪ-ዲኩሪ ምልክቶች ይጠብቃል፣ ከዚያ ያሉ አገልጋይ ማሳሰቢያዎች ወደ ጠንካራ ማሳሰቢያ ስርዓት ሲቆጣጠሪ ይቀየራሉ፣ ቀድሞ የደረሰ ማስታራቻ በመጨረሻ ማፍቻ ቲጦር ይሰበሰባል።
- አንድ-ጊዜ መግቢያ ሞገድ፦ መጠመቂያው በእያንዳንዱ ዙር አንድ ጊዜ ሁኔታ-መግቢያ ያደራል፤ ማስታራት ትኬቶች፣ ጊዜ ማፋጫ እና ተግባር መነቃቂያ በተመሳሳይ መግቢያ ሁኔታ ይጋራሉ፤ የሰሞተር የሌለበት ዙር በ64 ዙር ግፊት ርቂት የጊዜ ማሰባሰብ ይሰራል፣ ባዶ ወይም ፈጸማ አገልጋይ ሞገድ በእያንዳንዱ ዙር ሰሞተርን አይሞክርም።
- በርቀት-ማስታራት የሚመራ ይላከት ማደቅፍት፦ ትኬቶች በእውነት ኩሪ-ዲኩሪ ተመልሰው ካሉ ወይም ሥነ-ጥበብ ፊዩቸር በርቀት ማስታራት ከተመለከተ ከኛ፣ ማቆያ-ቅጥያ ገደብ ወደ `SHORT_SPIN_CNT` ይመለሳል፤ እያንዳንዱ ማደቅፍት ሥራ አልገኘም ከሆነ ወደ ግማሽ ይቆራል። ፈጸማ ማንዩ-ኩሪ I/O ሞገድ ስለዚህ ኩሪ-ሞከር በፊት ዜሮ ማደቅፍት ያደራል፣ በርቀት አምራች በጠብታ ጊዜ በቀጥላ ያለውን ቀጣይ ማስታራት ይይዛል።
- ተግባሮች ማሳሰቢያ አያይዙ፦ በኩሪ ሁኔታ የተፈጠሩ ተግባሮች ሁኔታ ቁጥር፣ እንቦክስ አድራሻ እና ወገን ቁጥር ብቻ ያመዘግባሉ፣ ማደሻና ማፍታት እያንዳንዱ ትርፍ ማሳሰቢያ ስርዓት ሲቆጣጠሪ ይቀንሳሉ፤ ኩሪ-ዲኩሪ ትኬቶች በቀጥታ በዚያ እንቦክስ ይደርሳሉ፣ ጠቅላላ መዝገብ ማግለብ አያስፈልግም። እንቦክስ በወገን ይደጋፋል፣ የተጠፉ ትኬቶች ወደ ላኪ ገብተኛ ይመለሳሉ፣ ስለዚህ ቀድሞ የደረሰ ማስታራቻ ወደ አዲስ ሁኔታ ሊጻፍ አይችልም።
- ዜሮ-ማስፈጠር ዝግጁ ሥርጭት፤ 2 KB ቋሚ ማድረብ በመጀመሪያ-ደረጃ ካሽ ውስጥ በቋሚ ይኖራል፣ ከዚያም የቅርብ-ድሣሽ ጫላ አንድ እና ተልእኮ-ራዕስ መስኮችን የሚጠቀም የገባ-አረፋ ሥርጭት አንድ፤ ጠልቅ ባጠፋ ሥርጭቱ ወደ ቋሚ መጠን ይመለሳል።
- ቋሚ-ጊዜ ሰሞተር፦ አራት ደረጃ 64 ቁርጥ ቢት-ማፕ የጊዜ ሳጋ ሁሉ 4 KB ይይዛል፣ ቀጣይ ጊዜ-ግደብ በቢት-ማፕ ማዞር እና የመጨረሻ ዜሮ ቁጥር በአንድ ጊዜ ይገኛል፣ ባዶ ቁርጦች ሁሉ ይጠብሳሉ። `with_tick_ns` ግፊት ወደ 250 µs ወይም 500 µs ሊቀይር ይችላል፣ አራት ደረጃ 64 ቁርጥ ድርጊትና 4 KB መጠን አይቀይርም፣ ሙሉ ሳጋ የሚታወቅ ጊዜ ግፊት ሲቀሬ ይቀሳሳል፤ ከግፊት ያነሰ ጊዜ-ግደብ ትክክለኛ ናኖ ሰከንድ ፈጥንተኛ መንገድ ይሂዳል፣ ላሉ ጊዜ ሲመጣ ሰንሰለቱን አይንቀሳቀስም፣ ደረጃ-አልቀስ ሲያልፋል ሙሉ የደረሰ ሰንሰለት በጥቅል ዳግም ይካፈላል፣ በአንድ ቁርጥ ውስጥ FIFO ይጠጋጋል። በጥቅል መቋረጥ ማህደረ-ጥቅል ከአሁኑ ያነሰ ቁጥር ሲወርድ ብቻ አንድ ጊዜ ዳግም ይሰራል፣ ገና-ገና ማግለብ ይከላከላል።
- ክብደት-ተመሠጥተኛ ጉሮ መጠመቂያ፦ አገልጋይ መጠመቂያ ጉሮዎች በቆራ ስብስብ ቫርቹዋል ምንቅስቃሴ ጊዜ ይምረጣሉ፣ ክፍል ምርጥ የገደበ ቋሚ-ነጥብ ተመጣጣኝ ይጠቀማሉ፣ አንድ ማባዛት-ማዋቅር እና አንድ ቀኝ-ለጥ ማጅግነት ይበካል፣ ሙሉ ቁጥር ማኪያ አያስፈልግም፤ ማጅግነት ሁሉም 8 ተግባሮችን ባህርያዊ ጊዜ-ጠቋሚ ይቆጥራል፣ በጥቅል አማካይ በተግባር ሲቆጠረ ክፍል ምላሽ ይጠብቃል ጊዜ ሞከርንም ይቀንሳል፤ ያልተጠቀመው አገልጋይ ጉሪ ኩሪ በሙሉ ባዶ-መመለስ ይታይታል።
- ባዶ ማረኛ መመልሻ፦ 1 Hz መመልሻ ሁቆን ሞገዱን ይከተላል፣ ቁርጥ ሠሌዳ፣ ቡፋር ሱጥ ወይም አሳልጣ በዚህ ነፃ የሂደት ማረኛ ሊመልሱ ይችላሉ፣ ነፃ የጊዜ-ቁጥጥር ተግባር አያስፈልግም፤ ሁቆን በወገን-ባዶ ዝርዝር ቁርጥ ሠሌዳ ውስጥ ይቆያል፣ መሰረዝና መገኘት ሁለቱም ቋሚ ጊዜ ይታላሉ፣ ግፊት ግማሽ-ምስል ተመሳሳይ ቡፋር ይጠቀማል፣ ጥበቃ ጊዜ አከማቻ አይጨምርም፤ የተግባር ቁርጥ ሠሌዳ ባዶ ወጥቶች እንዲሁ በዚህ ግፊት ይገናኛሉ፣ ካሽ ቁርጦች ብቻ ሲኖሩ ቀጣይ መመልሻ ጊዜ ወደ ማቆያ-ግደብ ይጨምራል።
- ርቂት-ማብቃት የመግደብ ሱጥ፦ የመጀመሪያው የመግደብ ተግባር ከዋለ የሥራ ቲጦር ይፈጥራል፣ ባዶ ጊዜ-ግደብ ከተቆራ በኋላ ቲጦሩ በራሱ ይውጣል፣ የመግደብ አቅም ያልተጠቀሙበት ኩሪዎች ቲጦር አይተርፉም፤ ውጤቶች በሌላ መጻረጫ የለሹ አንድ-እሴት መስክ ይመለሳሉ፣ ጠብቃ በማደቅፍት ጊዜ መጻረጫ አይጨምርም፣ መቋረጥና ሱጥ መዝጋት ግልጽ ስህተት ይሁኑ።
- ቅድመ-ተከታታይ ማቋረጥ፤ ማስፈጽሚያ መጀመሪያ የመሠረት ድሣሽ ይዘጋል፣ ከዚያም ሠርገኛ ተልእኮችን ይሰርዝ፣ ጊዜ-ጀልባን ያቅጥብ፣ የሥራ ቤት-ጊዜዎችን ያገባራል፣ ጨረሱም ማሻጋሪን ይፈቃል፣ ዘፈቀረ ድሣሽ የተዘጋውን ምልክት ብቻ ነው የሚደርሰው።
- `no_std` + `alloc` ሁለት-መስመር፦ በዘፈቃደ `std` ባህሪ ስርዓት ጊዜ-ጠቋሚ፣ የመግደብ ቲጦር ሱጥ እና የመደብር ቤተ-ሙከራ ስህተት ለውጥ ይሰጣል፤ የዘፈቃደ ባህሪዎች ሲጠፋ፣ መጠመቂያ ኩርነል፣ የጊዜ ሳጋ እና ትኬት እንቦክስ በሙሉ ይጽናሉ፣ ቦታዊ ሁኔታ በተገባረ ቁርጥ መገናኛ ይቆጠባል፣ ጥገና-መካከኛ ፕላትፎርሞች `register_bare_tls_hook` በመጠቀም "አሁን ኩሪ ቁጥር + በኩሪ ቁርጥ አድራሻ" ተመለስ-ጊዜ ሊመዘግቡ ይችላሉ፣ ሲመዘገቡ ከሆነ ወደ ኩሪ 0 ባህርያዊ ጥበቃ ቁርጥ ይመለሳሉ።

## የፋይል አወቃቀር

| ፋይል                     | ይዘት                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | የፓኬጅ ማጠቃለል እና ቀጥሎ-ገብቻ ኢንተርፊስ ማውጣት።                           |
| `src/task/`             | የተግባር ርዕሶች፣ ቅኝ ማጣቀቂያ ሌሎ፣ የሁኔታ ማሻሻያ እና ግዕዝ የተግባር መያዣ።       |
| `src/slab.rs`           | በኩሪ ወጥት ተግባር ቁርጥ ካሽ፣ 16 KiB የጥቅል ቅራት እና ጥቅል-ደረጃ መመልሻ።  |
| `src/tls.rs`            | የኩሪ ቦታዊ ሁኔታ ተገባረ ቁርጥ፣ አቤታይ ቲጦር-ቦታዊ እና ጥገና-መካከኛ ቁርጥ ተመለስ-ጊዜ።   |
| `src/cold_mutex.rs`     | ሥርዓት-ጊዜ መጻረጫ፦ አቤታይ `Mutex` ወይም ጥገና-መካከኛ አንድ-ባይት ማደቅፍት መጻረጫ።      |
| `src/portable.rs`       | ፓኒክ ማጠቃለያ፣ ማሳሰቢያ ስርዓት ሲቆጣጠሪ ከፍተኛ መጠን መጥፋት-ሳሽ እና ማስወጣ ማረጋገጫ።             |
| `src/waker.rs`          | ሁለት-መንገድ ድሣሽ ሠንጥብ፣ የተሾመ ድሣሽ እና ኮር-ለ-ኮር ትኬት መጽረፊያ።            |
| `src/queue/`            | የጥገት ሉህ፣ ማልመሪያ የተጣመረ ሰንሰለት፣ የጋራ ቀጣይ እና የማክሮ ንብረት።             |
| `src/timer/`            | የጊዜ ሉህ፣ የመረጅት እና ማለፊያ መሳሪያዎች፣ የድግግምት ፈጥነት እና የማገናዘብ ሆክ።       |
| `src/blocking.rs`       | በአያድ የሚፈጠር፣ ባዶ ጊዜ ሲቆጥር ውጭ የሚሸፈነ የመግደብ ቲጦር ሱጥ (`std` ብቻ)።       |
| `src/exec/`             | የሰሪ ክብ ኢኩዌሽን፣ የገዢ ጊዜ ሜከኒክ እና የመደብር ሰርግ።                   |
| `src/join.rs`           | ተልእኮ-እረፍት እጅ እና ውጤት ማሰጋገጫ።                                   |
| `src/comb.rs`           | ነፃ-አከማቻ `join`፣ `try_join`፣ `select` እና `Either`። |
| `src/error.rs`          | የተልእኮ ጥፋት ምክንያቶች።                                            |
| `examples/exec_loop.rs` | ሙሉ ማሳያ፤ ተልእኮ ፍጠር፣ ማስገባዝ፣ ጊዜ፣ ማግገጥ እና ሲጣረበረፈ መንሸራhhtት።        |

## መጠቀም እና ኢንተርፊስ

```rust
//! በረጋ-ግድ ሞክ ድሆ-አኳን ዙሪያ አንድ `Executor` መግፋት፦ ተግባር ማደሻ፣
//! ተግባር-ጋራ ማስወጣ፣ sleep፣ interval እና timeout መጠበቅ፣ አንድ
//! የመግደብ ጅምላ ማስገባት፣ 1 Hz መመልሻ ሁቆን ማገጣጠም፣ እና አክሲጄተር ሲፈሰስ
//! ኋላ-ተግባር መቋረጥ ማሳየት።

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// ደረሱት የመመልሻ ግፊቶችን ያቆጥር።
struct TickHook {
  /// ደረሱት የግፊት ቁጥር።
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// አባቂውን ፊዩቸር ሲጥፋ አንድ ምልክት ይጭፍ።
struct DropProbe {
  /// ከዋና ቲጦር የሚጋራ ምልክት።
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ማሳያ ለመሸፋፊያ ዋጋ።
struct Summary {
  /// የተጠለመ ተግባር ውጤት፣ በ `JoinResultExt` ይነባል።
  joined: u32,
  /// በነፃ መግቢያ የተጠለመ ተግባር ውጤት።
  nested: u32,
  /// የተገኘ የመግደብ ጅምላ ውጤት።
  offloaded: u32,
  /// ሥነ-ጥበብ ፊዩቸር ወቅር ጊዜ ውስጥ ደረሱት የመመልሻ ግፊቶች ቁጥር።
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // የተጠለመ ተግባር ዋጋውን ከመፍጠር በፊት ሦስት ጊዜ ይጨፍጋል።
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // ነፃ መግቢያ ወደ ይህ ቲጦር ውስጥ የገባውን ሁኔታ ያመላጭ።
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // የመግደብ ጅምላ ከፋኩ ውጭ ይሠራል፣ እና በሞገድ ውጤቱን ይመልሳል።
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // በእያንዳንዱ ዙር አንድ ግፊት፣ በተመሳሪው 4 KB የጊዜ ሳጋ ይሰጣል።
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // ውስጣዊ sleep ጊዜ-ግደብን ስለሚቀጥር፣ በፍጥነት ምዛኝ በመጀመሪያ ይቆራል።
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // ተቋረጮቹ ተግባሮች ዋጋውን ዘንብ አድርጎ መቋረጥ ይፈልጋሉ።
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // ሞክ ሰሞተር አንድ ክፍተትን ሲያልፋል፣ 1 Hz ሁቆን ይነቃል።
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // ኋላ-ተግባር እዚህ ይቆማል፤ አክሲጄተር ሲጥፋ ይቋረጣል።
    // ጥቁል በፊዩቸር ተይዟል፣ ስለዚህ አልተሸፈነም ተግባር ግን ይጥፋዋል።
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

ሙሉ ማሳያውን በ`examples/exec_loop.rs` ይመልከቱ፣ በገምተኛ ሙከራ ለጋሪ ግንኙነት ላይ ይሠራል።

## ኢንተርፊስ

### ማስፈጽሚያ

`Executor<D, C = SystemClock>` `ExecutorWithClock<D, C>` በ `std` ውስጥ ትርጓሜ ሲሆን፣ አንድ ኩሪ ሁኔታን እና አንድ አሳልጣን በአንድ ላይ ይደጋግራል፤ ጥገና-መካከኛ ስርዓት ጊዜ-ጠቋሚ ስላልቆቀበ ስለዚህ `Executor<D, C>` ጊዜ-ጠቋሚ ዓይነትን በግልጽ ማሳየት አለበት። አንድ ሴነ-ጠባይ መዋቅር በአንድ ላይ ሁለቱን ህንጻዎች ይደግፋል፣ ሞገድ እና መዝጊያ ደረጃ በአንድ ጊዜ ብቻ ይጻፋሉ።

- `new`፣ `with_driver_clock`፣ `with_clock`፦ በቅድመ-ቅድም በስርዓት ጊዜ-ጠቋሚ፣ በአሳልጣው ራሱ ጊዜ-ጠቋሚ ወይም በማንኛውም ጊዜ-ጠቋሚ ህንጻ፤ `new` በ `std` ብቻ ይገኛል።
- `driver`፣ `ctx`፣ `local_wake`፣ `enter`፤ ማሻጋሪ፣ ኮር አውድ፣ ዙር ድሣሽ እጅ ይመልሳል ወይም ወደ አውድ ይግባ።
- `spawn`፣ `spawn_blocking`፣ `set_blocking_cfg`፦ ተግባር ማደሻ፣ የመግደብ ጅምላ ማስገባት፣ በሱጥ ህንጻ ሲቆድ ምንቀታውን ማስጀመር፤ የመጨረሻዎቹ ሁለት በ `std` ብቻ አሉ።
- `set_poll_budget`፣ `poll_budget`፦ ማሰላ-ቅጥያ ገደብ መግጠፍ ወይም መነባት፤ `PollBudget` ተግባር-ጋራ ማሰላ-ቅጥያ ገደብ እና ተጠቃሚ-ምድር በፍጥነት ማደቅፍት ገደብ ይካፈላል፣ `from_mode` `PollMode::BusyPoll` ወደ 50 µs ወይም ከዚህ ያነሰ ማደቅፍት ሰሌዳ ይቀይረዋል፣ ክልጠፉ ተጠቃሚ ድርጅት መጠበቂያ ገደብ ይጠብቃል።
- `register_reclaim`፣ `unregister_reclaim`፤ 1 Hz መልሶ-ምላት ማገገሚያ ጨምር ወይም አስወግድ።
- `block_on`፦ ሥነ-ጥበብ ፊዩቸርን ይመራል። በእያንዳንዱ ዙር በመጀመሪያ ኩሪ-ዲኩሪ ትኬቶች ያጽዳል፣ የጊዜ ሳጋ እና መመልሻ ግፊት ያሳፍላል፣ አንድ ዙር ተግባር-ጋራ ቅጥያ ያሰራል፤ ማንዩ-ኩሪ ፈጥንተኛ መንገድ በአገልጋይ ሰንሰለት፣ ጸግ-ለስ ትኬቶች ወይም ሥነ-ጥበብ ማስታራት ሥራ ሲኖር በቀጥላ ቀጣይ ዙር ይገባል፣ ሶስቱም ባዶ ሲሆን ብቻ ይጠብቃል። ሰሞተር የለም እና አሳልጣው `has_dirty_reclaim()` ገበታ ሲሆን `None` ማድመስ ይደረጋል፣ ከዚህ በፊት ጠቅላ-ክፍተት ያለው በግዢ መጠበቂያ ይሰራል። አገልጋይ ባዶ ሰንሰለት ማረጋገጫ ርግብ-ቁጥርን ብቻ ያነባል፣ ዝግጁ ሜዳን አይሸፍንም። የጊዜ ሳጋ ጊዜ-ግደብ የሌለው፣ መመልሻ ሁቆን የሌለው እና አሳልጣው ዝቅ ሲሆን አንድ ዙር ሰሞተርን አይነበም፣ ርግቡ በመጨረሻው ማሳፈሪያ ላይ ይቆማል፤ ከዚያ በኋላ በተገጣጠሙ ንጽ-ራዕይ ጊዜ-ግደቶች እና ዙር ግፊቶች በመጀመሪያ ሰሞተርን በራዕይ ይሻረዱታሉ፣ ከዚያ ወደ ሙሉ ጊዜ ይቀይራሉ። በራሱ አሳልጣ ፊዩቸር ውስጥ እንደገና መግባት በቀጥታ ስህተት ይረዳል።
- `Clock` እና `LocalSpawn` ይተግበራል፤ ማፈስ በቋሚ ቅድሚያ-ተከታታይ ምልክት ይዘጋል፣ ተልእኮ ይሰርዝ፣ የሥራ ቤት-ጊዜዎችን ያገባራል እና ማሻጋሪን ይፈቃል።

`SystemClock` `Instant`ን ሥነ-ጠባይ ያድራል፣ ርግብ ባህርያዊ ናኖ ሰከንድ ነው፣ የስርዓት ምድር-ቆይታ ጊዜን ያገድ፣ በ `std` ብቻ ይሰጣል። ጥገና-መካከኛ ላይ ጠቃቢው በ `with_clock` ራሱን `Clock` ያስገባል።

### ኮር አውድ እና ተልእኮ

`CoreContext` ዝግጁ ሥርጭት፣ ሠርገኛ ተልእኮ ሠንጥብ፣ ጊዜ-ጀልባ፣ ኮር-ለ-ኮር ትኬት መጽረፊያ እና የታገለ ጊዜ ጊሮ ይይዛል።

- `new`፣ `with_now_ns`፤ ከዜሮ ወይም ከተሰጠ ውጤት ጋር ይፈጥራል።
- `enter`፤ ወደ አውድ ይግባ ጠባቂ ሲፈላ እስከዚያ፤ `spawn` ተልእኮ ይፈጥራል።
- `drive_budget`፣ `drive_until_idle`፣ `drain_remote`፤ አንድ ዙር አባባሊ-ቅንኝት ይሠራል፣ ባዶ እስኪደርስ ድረስ ይሠራል፣ ወይም ርቀት ትኬቶች ብቻ ይቆጣጠራል።
- `advance_time`፣ `now_ns`፣ `next_deadline_ns`፣ `next_wakeup_ns`፣ `set_clock_anchor`፦ ጊዜ-መስመርን ማሳፈል እና ማጥያቄ፤ `next_deadline_ns` በእያንዳንዱ መገጣጠም፣ መቋረጥ እና ማሳፈር ጊዜ ይጠራል ባህርያዊ ማሰሪያ፣ ጠያቂው ራሱ የጊዜ ሳጋን አይቆጣጠርም።
- `next_slab_reclaim_ns`፦ ተግባር ቁርጥ ባዶ መመልሻ ቀጣይ 1 Hz ግፊት፣ ካሽ ቁርጦች ሲኖሩ ብቻ ይመልሳል።
- `register_reclaim`፣ `unregister_reclaim`፣ `set_remote_wake`፣ `has_active`፣ `ready`፣ `wake_sink`፣ `shutdown_active`፤ `set_clock_anchor`፣ `set_blocking_cfg`፣ `spawn_blocking`፣ `blocking_worker_cnt`፣ `has_blocking_pool` በ `std` ብቻ አሉ።

`ReadyQueue` ነፃ-አከማቻ ዝግጁ ሰንሰለት ሲሆን፣ በ `CoreContext::ready` ይገኛል፣ ውስጣዊ በ `push_fifo`፣ `push_lifo`፣ `pop_fifo`፣ `pop`፣ `clear` እና ርግብ-ጥያቄ ከተገበረ አይነት ይሠራል፤ `drive_budget` `DriveStat { polled, has_more }` ይመልሳል። ገና-ጊዜ ድርጊት በ `L1_RING_CAP`፣ `LIFO_STREAK_MAX` እና `COOP_BUDGET` ቋሚዎች ይገለጻል።

`spawn_local` እና `try_spawn_local` ወደ አሁን ውስጥ የገባው ሁኔታ ተግባር ያደላሉ፣ `yield_now` አንድ ጊዜ ይጨፍጋል እና ዳግም-ማስቀመጥን FIFO ንገት ይሰጣል። `RawTask` ተግባር-ደረጃ መጠመቅ፣ መቋረጥ፣ ማስታራት እና መገናኛ ይሰጣል፤ `TaskSched` ተግባሩ ያጫወተው መጠመቂያ ሕብረት ሲሆን፣ `TaskHdr` ገና-ጊዜ 56 ባይት ተግባር-ራዕይ ነው፣ `current_owner_id` አሁን ቲጦሩን ባለቤት ቁጥር ይመልሳል።

`JoinHandle<T>`ን የሚጠብቅ ምርጥ ተግባር በጸወት-ፍጸመ ትኩረት ወደ FIFO ንገት ይሰላል ወይም ማደቅፍት ቁርጥ ይሰላል፦ ወደፊት ተገብ ተግባሮች ተመሳሳይ ዙር ሲያበቃ ከዋለ፣ ምርጥ-ተጠቃሚውን መጀመሪያ ማስጀመር ለሁለተኛ ጊዜ መጠበቅ ብቻ ያደርገዋል። `JoinHandle<T>` `Future<Output = ExecResult<T>>` ያሳደጋል፣ `std` ስር ዚህ ትርጓሜ `io::Result<T>` ሲሆን፣ ጥገና-መካከኛ ላይ ነፃ-አከማቻ-ጠባቂ `hio_trait::IoResult<T>` ነው፤ `is_finished`፣ `cancel`፣ `detach` እና `abort` ይሰጣል። `JoinResultExt` በውጤት ላይ `exec_error`፣ `is_cancelled`፣ `is_panicked` እና `unwrap_or_cancel` ይሰጣል፣ መቋረጥን እና ፓኒክን ማጋልጠት እንዲችሉ ያደርጋል።

### ጊዜ

`TimerWheel` አራት ደረጃ ቢት-ማፕ የጊዜ ሳጋ ሲሆን፣ `new`፣ `with_tick_ns`፣ `arm`፣ `disarm`፣ `advance_into`፣ `clear`፣ `next_deadline_ns` መገጣጠም፣ መቋረጥ፣ ማሳፈር እና ጠያቄን ይሸፍናሉ፤ `SLOT_CNT`፣ `WHEEL_SPAN` እና `NS_PER_TICK` ገና-ጊዜ ቁርጥ እና ቅድመ-ቅድመ ግፊትን ይገልጻሉ፣ `tick_ns` እና `span_ns` ሥራ ጊዜ ግፊት እና ገደብ ሲባረቅ ያለውን ረጅም ጊዜን ይገልጻሉ። `WHEEL_SPAN` ሁልጊዜ በግፊት ይቆጠራል (2²⁴ ግፊቶች)፣ ስለዚህ `span_ns = WHEEL_SPAN × tick_ns`፦ ቅድመ-ቅድም 1 ms ከ4.7 ሰዓት በገላ፣ 250 µs ከ70 ደቂቃ በገላ፣ 125 µs ከ35 ደቂቃ በገላ።

`sleep` እና `sleep_until` ውስጣዊ `TimerNode` ያለውን `Sleep` ይመልሳሉ፣ ምንም አከማቻ አይጨምሩም፤ ቁርጥ በመጀመሪያው ማሰላ ጊዜ በራሱ ይጀመራል፣ ስለዚህ ውስጣዊ ፊዩቸር ዝግጁ ሲሆን፣ ምንም ጊዜ አልተሰላም `Timeout` ጊዜ-ግደብ መግለጫ ብቻ ይጻፋል፣ ቁርጥ አይገነባም፣ `node` በመጀመሪያው ማሰላ ሲቆድ `None` ይመልሳል። `timeout` እና `timeout_at` `Timeout<F>` ይመልሳሉ፣ ግፊት-ግደብ ይረዳል `Elapsed`፤ `interval` `Interval` ይመልሳል፣ `tick` በዙር ይሳፍላል እና የተራ ተደጋፋ ግፊቶችን ይሳላል። `Deadline` `Instant`ን (በ `std` ብቻ) ወይም ናኖ ሰከንድ ርግብ ይቀበላል።

`register_reclaim`፣ `try_register_reclaim` እና `unregister_reclaim` የገባ አውድ 1 Hz መልሶ-ምላት ማገገሚያዎችን ይቆጣጠራሉ፣ ዙሬይያ `RECLAIM_INTERVAL_NS` ነው፤ `TimerStat { fired, reclaimed }` አንድ ማሳደግ ውስጥ የተነጠሩ ነጥቦችን እና የተሠሩ ማገገሚያዎችን ይገልጻል።

### የታገለ ጊዜ ጊሮ

የመግደብ ሱጥ ሙሉ በ `std` ባህሪ ውስጥ ይገኛል። `BlockingPool` በመጀመሪያው `spawn` ጊዜ የመጀመሪያውን የሥራ ቲጦር ይፈጥራል፣ ከ `idle_timeout` የሚቆጥር ባዶ-ጊዜ ከጥበቀ በኋላ ቲጦሩ በራሱ ይውጣል።

- `new`፣ `with_wake`፤ ዙር ድሣሽ ምንጭ ያለ ወይም ከነበረ ጋር ይፈጥራል።
- `spawn`፤ ማረጋገጫ ይላካል እና `BlockingHandle<R>` ይመልሳል።
- `worker_cnt`፣ `idle_cnt`፣ `pending_cnt`፣ `shutdown`፤ ቁጥሮችን ይመልከት ወይም ጊሮን ይዘጋ።
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`፦ ቅድመ-ቅድመ ገደብ `DEFAULT_MAX_THREAD`፣ ቅድመ-ቅድመ ባዶ-ጊዜ `DEFAULT_IDLE_TIMEOUT`፤ `worker_init` እያንዳንዱ የሥራ ቲጦር በመጀመሪያው ሥራ ሲቆድ አንድ ጊዜ የሚሠራ መጀመሪያ-መገናኛ ነው፣ ቅድመ-ቅድም ምንም አይሠራ፣ ፕላትፎርም በዚህ የመብረቅ-ፋኩ ግጥም ወይም ኋላ-ቅርን ማቅረጫ ማስጀመር ይችላል።
- `BlockingHandle` `Future<Output = io::Result<R>>` ይተግበራል፣ `is_finished`፣ `cancel` እና `abort` ይሰጣል፣ እጅን ማጭላት ተልእኮን ይሰርዝ።
- `spawn_blocking` እና `try_spawn_blocking`፤ በአሁን ተገባ አውድ ውስጥ ማረጋገጫ ይላካል።

### ኮር-ለ-ኮር ድሣሽ እና ስህተት

`WakeDrainQueue` የባለ-ሀቅ ቤት-ጊዜ ወገን ትኬት መጽረፊያ ነው፣ `set_remote_wake` ዙር ድሣሽ ምንጭ ያስገባል፤ `WakeReturn` ለርቀት ቤት-ጊዜ የሚሰጥ ማመንጫ እጅ ነው፤ `WakerRef` ቁጥር አያሳድግም የተሾመ ድሣሽ ነው።

እያንዳንዱ ኮር አውድ መጽረፊያ በባለ-ሀቅ ቤት-ጊዜ እና አውድ ቁጥር በሽፋን ማዘጋጀት ይመዝገባል፣ ተልእኮ ትኬት ወደ ኋላ ሲመለስ በቁጥር ማመንጫ እጅ ይገኛል። መጽረፊያ ሲዘጋ ብቻ ነው የሚሰረዘው፣ ዘፈቀረ ትኬት በላኪው ግዞ ይፈቃል።

`ExecError` ተግባር መቋረጥ፣ ተግባር ፓኒክ፣ አክሲጄተር አጥፋል እና አክሲጄተር ዝግመተኛልን ይለያል፤ `std` ስር ወደ `std::io::Error` ይቀየራል፣ ጥገና-መካከኛ ስር ወደ `hio_trait::IoError` ይቀየራል፣ ዝርዝር ምክንያት በነፃ ስርዓት ኮድ ሜዳ ውስጥ ይሳቅል፣ `JoinResultExt` ስለዚህ መቋረጥን እና ፓኒክን ማጋልጠት ይችላል። `TaskWakeRef` 8 ባይት ዜሮ-አቶሚክ አጸፋሪ ይቆያል፣ `TaskHdr` 56 ባይት ይቆያል፣ ሁለቱም በድርጊት-ጊዜ `assert_size!` ተቆርጭተው ይቆያሉ።

## ፍጥነት ፍተና ዝርዝር

${ ./bench/detail.md }
