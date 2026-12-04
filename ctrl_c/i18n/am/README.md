# hio_ctrl_c

ተርሚናል መተግበሪያ፣ ግሪም ሉፕ ወይም ሪንደሪንግ ፕሮግራም በተለመደው በፍሬም መካከል `.await` ማካሄድ አይችሉም፤ ፕሮሰስ `Ctrl+C` ሲቀበል በአውታረ ሂደት በቅጥ ይቀጥላል፣ ተርሚናል ሁኔታ ማስተላለፊያ ወደ ግብ አይሆንም።

`hio_ctrl_c` ለ [hio](https://crates.io/crates/hio) ራንታይም ግዢዊ ሲግናል ማቀባከቢ ያስገኛል፣ `Ctrl+C` (እና ሪሕስ `SIGTERM`) በኒዩክሊያስ መካከል ሊተገበር የሚችል ያለ-ግደብ ላች ውስጥ ይመዘግባል፤ የአገልግሎት ኮድ ከእያንዳንዱ ፍሬም መጨረሻ በቅርጫት ማጥናት ይችላል።

ሲግናል መቆጣጠር ፍጸማ ጊዜን የሚያሸቃለት ብቻ ነው፤ ውጤት ጉዳይን አይሸልቅም፦ ሲግናል ሲገኝ ማድረስ ያደረገው ክፍል ተርሚናል ማስተላለፊያ፣ ተፈጽሞ ማስቀመጥ ወይም ቀጥተኛ ውጤት መረጥ ይችላል።

## ጠቀም

ማሳያ ኮድ በ[`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) ውስጥ ይታያል。

አስኪያጅ ትዕዛዝ፡ `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C ጠብቆ ውጤቱን ገልጽ
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` በ hio ራንታይም ውስጥ መስራት አለበት፤ `false` መመለስ የአሁን ራንታይም የለም ማለት ነው፣ በዚህ ጊዜ የኦፕሬቲንግ ሲስተም መታወቂያ ሥሪት ያለማለወጥ ይቀጥላል።

### በፍሬም ሉፕ ውስጥ ማጥናት

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // ፍሬም አንድ አቅጣጥ ግብጽ፣ ከዚያ መቆጣጠሪያ ገብቶታል ብሎ ምርምር
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` አንድ ጊዜ acquire ማንታት ብቻ ያደርጋል፣ አይከፋፍልም፣ አይገፋፍልም፣ በሙብት መንገድ (hot path) በእያንዳንዱ ፍሬም ጥፈት መሳሪያ ሊደረግ ይችላል።

### በኒዩክሊያስ መካከል ማሳወቅ

`flag()` መሠረታዊ `hio::signal::ShutdownFlag` ይመልሳል፣ ቅጠት ምርጫ ወጪ ግዢ አንድ ምንጭ ቁጥር (reference count) ብቻ ነው፣ ሌሎች ኦፍ-ኒዩክሊያስ ወይም የቆጠቡ ጥገል (blocking thread) ለማጥናት ሊሰጥ ይችላል።

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag ወደ ውጤት ምስክር ይፈልጋሉ ካለባሉ ሌሎች ኒዩክሊያስ ያስደርስ
  while !flag.hit() {
    // ...
  }
}
```

### ከውጤት በፊት አንድ ጊዜ ማጽሓፊያ

`watch_with` ሲግናል የመጀመሪያ ጊዜ ሲቀበል ቅጠትን (closure) ይጥሳል፣ ተርሚናል ማስተላለፊያ፣ ገጽ (flush) ወይም ስታቲስቲክስ ማተት ለመጠቀም ተስማሚ ነው፤ ደጋ ያለው ሲግናል ወደፊት አይበራም።

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // ተርሚናል ማስተላለፊያ፣ ተፈጽሞ ማስቀመጥ
  }));
  // ዋና ሉፕ
}
```

ከ Unix `SIGTERM` ጋር በአንድ ጊዜ ማክበር ካስፈለገ `watch_shutdown` ወይም `watch_shutdown_with` ይጠቀሙ。

## መገባደፈ

### CtrlC

የሚቅጠት (cloneable) ላች እና ማቀባከቢ ግቢ。

- `CtrlC::new()`፡ ፍቃደኛ (idle) ላች ይፍጠራል፣ ሲግናል መተንተኝ (handler) አያስገኝም。
- `watch()`፡ በአሁን hio ራንታይም ውስጥ `Ctrl+C` ማቀባከቢ ያስገኛል፣ መስገን ዘላለበት ወይም አለመስገን መልስ ይመልሳል。
- `watch_shutdown()`፡ ተጨማሪ ለ Unix `SIGTERM` ያኪበራል፣ በ Windows ላይ `Ctrl+C` ብቻ ያኪበራል。
- `hit()`፡ ላች በሲግናል ወይም በእጅ ይፈልጋል ተይ ተይዋል ነው ወይንተ ያሳያል。
- `set()`፡ በእጅ መቀመጥ፣ ለሙከራ፣ ለተጣመረ ቁልቆ (custom key) ወይም ሌሎች ውጤት ምንጭ ማስተላለፊያ መጠቀም ይቻላል。
- `flag()`፡ መሠረታዊ `ShutdownFlag` ቅጠት (clone) ይወስዳል፣ ለሌሎች ኒዩክሊያስ ማጥናት ያቀርባል。

`watch` / `watch_shutdown` ሲጠራ በሁኔታ ለይቶ (independent) ማቀባከቢ ሥራ ይገኛል፤ ሥራው ለአሁን ራንታይም ይገኛል እና ራንታይም ቅጠት (lifecycle) ውስጥ ይቆያል。

### watch_with እና watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

በአሁን ራንታይም ማቀባከቢ ያስገኛል፣ ሲግናል የመጀመሪያ ጊዜ ሲቀበል `on_signal` አንድ ጊዜ ያሳርጣል。ቅጠቱ (closure) በሲግናል ሥራ ውስጥ ይስራል፣ ማቆመት (blocking) አይችልም፤ አሲንክሮነስ ማጽሓፊያ ካስፈለገ በቻናል (channel) በማስጀመር የአገልግሎት ሥራ መነቅ ማድረግ ያስፈልጋል。

`false` መመለስ የአሁን hio ራንታይም የለም ማለት ነው፣ ማቀባከቢ አይገኝም。

## ከ hio::signal ጋር ያለው ግንኙነት

ላች በቀጥታ `hio::signal::ShutdownFlag` ያደርጋል፣ ሁለተኛ ቻናል ወይም ግደብ (lock) የለም：

- `CtrlC` `ShutdownFlag` ላይ ዝር ማጣመር (thin wrapper) ብቻ ነው፣ በ `watch` ጊዜ አሁን ራንታይም መንግድ (driver) ማግኘትን ይቆጣጠራል。
- ሲግናል መጀመሪያ (backend)፣ ሙሉ (deduplication) እና በኒዩክሊያስ መካከል መነቅ ብሎ `hio::signal` ይቀርባል፤ ይህ crate ምንም አጠቃላይ (global) ሁኔታ አይመዘግብም。
- Unix እና Windows ይደግፋል፤ ሌሎች ኪያሳት (target) በኮምፓይሎ (compile) ጊዜ ስህተት ያቀርባሉ。
