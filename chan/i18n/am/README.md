# hio_chan

የhio ቻናል ማዘጋጅ፡ አንድ lock-free ቅርጫት ኒከል በአንድ ጊዜ blocking endpoint ከasync endpoint ጋር ይሰጣል።

ቻናል ሲፈጠር static flavor ይገለጻል፣ endpoint zero-copy በመጠቀም አቅጣጤ መቀየር ይችላል። suspend እና wakeup የሚጠብቁ ነጥብ ነገሮች በfuture ወይም በcaller stack frame ላይ ይጣጠፋሉ፣ የተለመደ send/recv heap memory አያደስጥም።

## የፍጥነት ፈተና

${ ./bench.md }

## ግላባ ገለጽ ውጤቶች

- Stack-fixed ጠብቅ ነጥብ፡ `SingleWait` በቻናል ኒከል ውስጥ inline ነው፣ `WaitNode` በቀጥታ `RecvFut`፣ `SendFut` fields እንደ ፊልድ ይገኛል፣ async suspend ከblocking suspend አንድ status machine ይጋራሉ፣ waiting path ዘወትር box አይጠቀምም።
- Static flavor፡ `spsc`፣ `mpsc`፣ `mpmc` በcompile-time queue implementation፣ producer/consumer cardinality እና wait registryን ይምረጣሉ፤ `Single` ከ`Multi` handle clone ሊደረግ እና cross-thread share ሊቻል እንደሆነ ይገልጻሉ።
- Blocking ከasync endpoints መገጣጠም፡ አራት construction combinations blocking send/recv፣ async send/recv እና hybrid send/recvን ይግፋሉ፤ `into_async`፣ `into_blocking` ኒከል ownershipን በቀጥታ ያቀናናሉ፣ dataን አያቻሉም።
- አንድ ጊዜ atomic read-modify-write ያለው oneshot channel፡ `oneshot` sender ከreceiver የራሳቸው exit flags በመጠቀም ኒከል ownershipን ይወስናሉ፣ ያጠናቀቀ round በreceiver ወገን atomic operation የለም፤ `OneshotPool` ኒከል በመጠቀም duplicate allocationን ይጠፋል።
- Close broadcast፡ `NullQueue` መልዕክት አያደርስም፣ ሁሉም senders ቋሚ መሆናቸውን ብቻ ይፈካል፤ `CloseHandle` clone ሊደረግ ይችላል፣ የመጨረሻ handle ሲፈተ ወይም explicit `close` ሲሆን receiver ይነቀጥቃል።
- Compact wait group፡ `WaitGroup` wait bit፣ guard count እና owner countን በአንድ 64-bit atomic word ውስጥ ይጫንባል፣ `guard` ከguard destructor ሁለቱም ሁን atomic update ያካሂዳሉ፤ `InlineWaitGroup` በቀጥታ embed ሊደረግ ይችላል።
- የመንገድ ምርጫ ፕሪሚቲቮች፡ `Select` እስከ 64 ቻናሎች ድረስ የሚደርሱ ክስተቶችን በቢትማፕ ይመዘግባል፤ ከዚያ በላይ ሲሆኑ እንደ አስፈላጊነቱ ተጨማሪ ቃላትን ያያይዛል፤ የሚያግድና የአሲንክሮነስ መጠባበቅንም ይደግፋል። ንቁ ቦታዎች አንድ አይነት ሲሆኑ፣ የሙሉው ዙር ምርመራ በሞኖሞርፊክ ተግባር ውስጥ ይፈጸማል። `TypedSelect` በፊርማው ውስጥ የተቀባዩን አይነት ይקבዛል፤ ሲሠራ የ`Select`ን ተመሳሳይ የዙር መንገድ ምርጫ ይጠቀማል፤ የአይነት መለኪያዎችን የሚጠቀመው የተለያዩ አይነት ተቀባያዎችን በኮምፓይል ጊዜ ለመከላከል ብቻ ነው፤ `Multiplex` ደግሞ በእያንዳንዱ ቻናል ክብደት መሠረት ተመሳሳይ አይነት ያላቸውን ቻናሎች መልዕክቶቻቸውን እስኪያልቁ ድረስ ያስወግዳል።
- Same-thread channel፡ `*_local_async` `!Send` endpoint ይመልሳል፣ compiler ሁለቱም ጫፎች በተመሳሳይ thread ውስጥ እንዲቆዩ ያረጋግጣል፣ ኒከል ስለዚህ cross-core wakeup fences ሁሉን ያዝጋል።
- በplatform ከcapacity ጋር wakeup protocol መምረጥ፡ async endpoint ሲገነባ `barrier::light_barrier_free()` ከcapacity ጋር protocol ይወሰናል፣ Linux ላይ accelerated `membarrier` ተመዝግቦታል፣ Windows ላይ large-capacity ከunbounded endpoints "hot-path zero hardware fence + park-side አንድ process-level flush" asymmetric protocol ይጠቀማሉ፣ small-capacity (`cap <= 8`) ከሌሎቹ platforms ጋር symmetric SC ይጠብቃሉ፣ `shared::async_sc_bounded` ይመልከቱ።
- Optional runtime integration፡ `rt` ሲጠመድ፣ same-core wakeup በ0-atomic LIFO enqueue ይገባል፣ timeout 4KB timer wheelን ይጠቀማል፣ 1Hz hook በመጠቀም segmented queue idle blocksን ይመልሳል።

## Feature gates

| Feature | ሁኔታ | ተግባር |
| -------- | ------ | ----------------------------------------------------------------------------------------------------------------- |
| Default build | ባዶ features | Channels፣ blocking ከasync endpoints፣ routing፣ wait group፣ oneshot channel ከclose broadcast |
| `rt` | ያል default | [hio_exec](https://docs.rs/hio_exec) ያስገባል፤ async endpoints ላይ `send_timeout`፣ `recv_timeout` ያክላል፣ እንዲሁም `select_timeout_async`፣ `recv_timeout_async`፣ `bind_ui_wake`፣ `register_reclaim`፣ `TrimSpare` ከUI wake gate |
| `spin-stats` | ያልተመረጠ | `hio_queue/spin-stats` ወደገላ፤ መንገዳዊው ለእያንዳንዱ ቀለጣን የሶት ፍለጋ ቁጥሮችን ይመዘግባል፤ በግዝፈት ሲጠገብ የቁጥር ወጪ ባዶ ነው |

`rt` ሞዲዩሉ በራሱ `pub(crate)` ስለሆነ ከውጭ አይገለጥም፤ ተስማሪ ሲሆን በ crate መሠረት ብቻ `TrimSpare` ይሰጣል፤ UI ጭማሪ በር ግን በ `ui_wake` ሞዲዩል እና `ChanUiGate` ይሰጣል።

Async endpoints `rt` ላይ አይመሰረቱም፡ `send`፣ `recv` zero-boxing future ይፈጥራሉ፣ `send_with_timer`፣ `recv_with_timer` የማንኛውም timer futureን ይቀበላሉ።

## File layout

- `src/lib.rs`፡ module declarations፣ endpoint ከerror type re-exports፣ እንዲሁም `BlockTx`፣ `BlockRx`፣ `AsyncTxOp`፣ `AsyncRxOp` unified traits።
- `src/error.rs`፡ channel operations ከtimeout error types።
- `src/block_tx.rs`፡ blocking send endpoints `Tx`፣ `MTx` ከ`WeakTx`።
- `src/block_rx.rs`፡ blocking receive endpoints `Rx`፣ `MRx`፣ `WeakRx` ከiterator views።
- `src/async_tx.rs`፡ async send endpoints `AsyncTx`፣ `MAsyncTx` ከzero-boxing send future `SendFut`።
- `src/async_rx.rs`፡ async receive endpoints `AsyncRx`፣ `MAsyncRx` ከzero-boxing receive future `RecvFut`።
- `src/local.rs`፡ same-thread endpoints `LocalTx`፣ `LocalRx` ከ`!Send` futures `LocalSendFut`፣ `LocalRecvFut`።
- `src/spsc.rs`፡ single-producer single-consumer constructors፣ እንዲሁም `Ring`፣ `One`፣ `Seg` flavor aliases።
- `src/mpsc.rs`፡ multi-producer single-consumer constructors፣ እንዲሁም `Ring`፣ `One`፣ `Seg`፣ `Null` flavor aliases።
- `src/mpmc.rs`፡ multi-producer multi-consumer constructors፣ እንዲሁም `Ring`፣ `One`፣ `Seg`፣ `Null` flavor aliases።
- `src/flavor.rs`፡ `Flavor`፣ `FlavorMp`፣ `FlavorMc`፣ `FlavorSelect`፣ `Single`፣ `Multi` static flavor definitions።
- `src/shared.rs`፡ `ChanShared` kernel፣ 128-byte cache line queueን ከcold reference countን ያነጻጸራል።
- `src/wait/`፡ የመጠባበቅ ምዝገባ `WaitReg`፣ ማጭቀጫ ዳቦ `BlockNode`፣ በፋየር ውስጥ ሊቀመጥ የሚችል አሲንክሮናዝ ዳቦ `WaitNode` እና ውስጣዊ `SingleWait`።
- `src/wait_multi.rs`፡ multi-waiter registry `MultiWait`።
- `src/select/`፡ `Select`፣ `SelectMode`፣ `SelectToken` እና `SelectRx`፣ አሲንክሮናዝ ግባቢ እና የሶት ትግባር ማካት።
- `src/typed.rs`፡ `TypedSelect` እና `TypedToken` የ`Select` አንድ-አይነት መሸፈኛዎች ናቸው፤ የአይነት መለኪያዎችን በመጠቀም የተቀባያዎቹን አይነት በኮምፓይል ጊዜ ይקבዛሉ።
- `src/sel_state.rs`፡ `Select` ከ`Multiplex` የሚጋሩ lock-free arrival bitmap ከwait state።
- `src/mux.rs`፡ weighted batch drain `Multiplex`፣ `Mux` ከ`DEFAULT_WEIGHT`።
- `src/oneshot.rs`፡ oneshot channel `OneshotTx`፣ `OneshotRx` ከkernel pool `OneshotPool`።
- `src/null.rs`፡ zero-buffer close broadcast queue `NullQueue` ከ`CloseHandle`።
- `src/wg.rs`፡ `WaitGroup`፣ `InlineWaitGroup` ከ`WaitGuard`።
- `src/stream.rs`፡ timer race helpers ከreusable `AsyncStream`፣ `AsyncSink` polling state።
- `src/rt.rs`፡ በ `rt` ባህሪ ዝርገት ውስጥ ሲኖር የውስጥ ሞዲዩል፣ `TrimSpare` እና የባዶ ቦታ ተመላሽ መገጣጥሪያ ይሰጣል፤ በ crate መሠረት ብቻ `TrimSpare` ይሰጣል።
- `src/ui_wake.rs`፡ በ`rt` feature ውስጥ single-edge UI wake gate `ChanUiGate`፣ [hio_queue](https://atomgit.com/net3/hio/blob/main/queue/src/lib.rs) `SleepGate`ን ይጠቀማል።
- `examples/basic.rs`፡ blocking routing ከblocking-to-async ሙሉ demo።
- `examples/typed_select.rs`፡ ለmonomorphic channels `TypedSelect` blocking routing demo።
- `examples/mem_audit.rs`፡ idle channel resident memoryን ይቆጣጠራል፣ በconstruction፣ single send ከdrain በኋላ ሶስት allocation eventsን ይገልጻል።

## Usage ከinterfaces

የሚከተለው ሙሉ example `examples/basic.rs` ይዛመዳል፡

```rust
//! ለhio_chan blocking ከasync mixed፣ Select routing ከrt timeout demo።

#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blocking MPSC ከcross-OS-thread multi-channel Select።
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a);
  let ib = sel.add(&rx_b);
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blocking producer -> async hio_exec receiver፣ 4KB timer wheel timeout።
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Demo ሁለት linesን ይጫፍላል፡ `blocking select received: ["alpha", "beta"]` (order በሁለቱም producer threads ቅደም ተኸተል ይወሰናል) ከ`hybrid async value: 42`። ሁለተኛው section `rt` feature ማብቃት ያስፈልጋል።

### Constructors

`hio_chan::spsc`፣ `mpsc`፣ `mpmc` እያንዳንዱም የሚከተሉትን functions ይጭቱ፡

- `bounded_block(cap)`፡ bounded ring፣ blocking send endpoint ከblocking receive endpoint።
- `bounded_async(cap)`፡ bounded ring፣ async send endpoint ከasync receive endpoint።
- `bounded_block_async(cap)`፡ bounded ring፣ blocking send endpoint ከasync receive endpoint።
- `bounded_async_block(cap)`፡ bounded ring፣ async send endpoint ከblocking receive endpoint።
- `one_block()`፣ `one_async()`፡ capacity 1 handoff queue።
- `unbounded_block()`፣ `unbounded_async()`፡ unbounded segmented queue።
- `unbounded_block_fifo()`፣ `unbounded_async_fifo()`፡ unbounded segmented queue global FIFO variant (`SegFifo`)፣ ticket number በመጠቀም ከሁሉም producers እና handle cross-thread move በኋላ የreceive orderን ያረጋግጣል፤ ዋጋው multi-producer አንድ ticket lineን ይጋራሉ። `mpmc` ከ`mpsc` ሁለቱም ይሰጣሉ።
- `bounded_local_async(cap)`፣ `one_local_async()`፣ `unbounded_local_async()`፡ `spsc` ከ`mpsc` same-thread channels፣ `LocalTx` ከ`LocalRx` ይመልሳሉ።
- `mpsc` ከ`mpmc` እንዲሁ `null_block()`፣ `null_async()` አሏቸው፡ close broadcast channel፣ `CloseHandle` ከreceive endpoint ይመልሳሉ።
- `build(flavor)`፣ `build_sc(flavor, rx_sc, tx_sc)` እና `new::<F, S, R>()`፡ ከተመረጠ `Flavor` ጫፎች መገንባት፤ `build_sc` ሁለቱንም ጫፎች ጭማሪ ስምምነት ይገድባል።

መገንባቾች የጫፍ ጥንዳት ልኬት ይመልሳሉ፡ `BlockPair<F>`፣ `AsyncPair<F>`፣ `BlockAsyncPair<F>` እና `AsyncBlockPair<F>`፤ `spsc` እና `mpsc` ተጨማሪ በራቀጣኝ `LocalPair<F>` አላቸው።

`mpsc::unbounded_block()`፣ `mpsc::unbounded_async()` ከ`mpsc::unbounded_local_async()` `Seg` በproducer thread በመመሰረት lanes ያላቸው unbounded queue ነው፡ በአንድ producer thread ውስጥ send strict FIFO ነው፣ ልዩ producers መካከል order guarantee የለም። Lane division በthread ላይ ይመሰረታል ከsend handle ጋር አይደለም፣ ስለዚህ `MTx`፣ `MAsyncTx` handleን ወደ ሌላ thread ሲጓዙ፣ handleው ከዚያው ያልፉ መልዕክቶች ከአዲሱ thread የተላኩ መልዕክቶች ከጠዋቆ ይቀበላሉ። ከcross-thread move በኋላ single-handle orderን ለመጠበቅ፣ handleውን በአንድ thread ላይ ጣፋጭ ይያዙ ወይም sendን በራስዎ ያስተማሚያ ያድርጉ።

Global order ሲያስፈልግ `mpsc::unbounded_block_fifo()` ወይም `mpsc::unbounded_async_fifo()` (`SegFifo`) ይጠቀሙ፡ single ticket chainን ይጠብቃል፣ receive endpoint ሁሉም producers መልዕክቶችን በsend order ይይማል፣ handle cross-thread move ሲሆንም order አይሰረጭም፤ ዋጋው multi-producer እያንዳንዱን message ሲላክ አንድ ticket cache line ላይ contention ይኖራል፣ throughput ከproducer ቁጥር ጋር ይቀንሳል። Throughput ቀዳሚ ሲሆን እና single-thread ውስጥ order ላይ ብቻ ሲግዙ ግን default `Seg` ይጠቀሙ።

`mpmc::unbounded_block()`፣ `mpmc::unbounded_async()` `Seg` እንዲሁ በproducer thread በመመሰረት lanes አሏቸው፡ 16 independent `MpmcSeg` lanes እያንዳንዱ multiple producers ከmultiple consumersን ያስተዳድራል፣ consumers በlanes መካከል round-robin scan ያካሂዳሉ። በአንድ producer thread ውስጥ FIFO፣ ልዩ producers መካከል order የለም፤ handle cross-thread move ተጽእኖ ከ`mpsc` ጋር ይመሳሳል። Single-handle cross-thread order ወይም global ticket order ሲያስፈልግ `mpmc::unbounded_block_fifo()`፣ `mpmc::unbounded_async_fifo()` (`SegFifo`) ይጠቀሙ፣ single `tail`/`head` chain ይመለሳል፣ ዋጋው ሁሉም threads አንድ ticket line ላይ contention አላቸው።

ሁለቱም default `Seg` 16 lanes በፍላጎት ይጫንባሉ፣ እያንዳንዱ 1 / 2 spare blocks ብቻ ይጠብቃል፣ ኖት channel resident memory ~1.2 KB (MPSC) ከ0.9 KB (MPMC) ነው፣ single-lane `SegFifo` ~2.0 KB ከ1.4 KB (`u64` payload)። Unused lanes message block አያደስጡም፣ እያንዳንዱ producer lane የመጀመሪያ send ጊዜ shell ይጫንባል እና initial block ይደስጣል (`u64` ላይ shell 512 bytes፣ block 2072 / 1024 bytes)፤ consumers `used` bitmap በመጠቀም ይቀይሱ፣ አንድ producer በhigh-numbered lane ሲያልፋል ሁን lane ብቻ ይመርቃል። ብዙ channels፣ ዝቅተኛ send threads ሲኖሩ `Ring` ወይም `SegFifo` ያስረግቡ።

### Blocking endpoints

`Tx`፣ `MTx` `try_send`፣ `send`፣ `send_timeout`፣ `send_batch` እና `send_batch_vec` ይሰጣሉ፤ `Rx`፣ `MRx` `try_recv`፣ `recv`፣ `recv_timeout`፣ `recv_batch`፣ `try_iter`፣ `iter` ይሰጣሉ።

ሁለቱም `len`፣ `cap`፣ `is_empty`፣ `is_full`፣ `is_closed`፣ `tx_cnt`፣ `rx_cnt` query states አሏቸው፣ `into_async` ወደ async endpoint ይቀይራል። `MTx`፣ `MRx` `downgrade` `WeakTx`፣ `WeakRx` ይሰጣል፣ weak handles channel lifetimeን አያሻሽሉም።

### Async endpoints

`AsyncTx`፣ `MAsyncTx`፣ `AsyncRx`፣ `MAsyncRx` `try_send`፣ `send`፣ `try_recv`፣ `recv`፣ `try_send_batch`፣ `try_recv_batch` እና `send_with_timer`፣ `recv_with_timer` ይሰጣሉ። `rt` ሲጠቀም ተጨማሪ `send_timeout`፣ `recv_timeout`፣ `bind_ui_wake` እና `register_reclaim` አሉ። የ `MAsyncTx`፣ `MAsyncRx` `downgrade` `WeakAsyncTx`፣ `WeakAsyncRx` ይሰጣል፤ ደካማ መያዣ የመተሣሰብ ህይወት አይረዝም።

`AsyncStream`፣ `AsyncSink` ከpolling በላይ future stateን ይጠብቃሉ፣ select loop የተደጋገመ polling send/recv ለማድረግ።

### Same-thread channels

ሁለቱም endpoints በተመሳሳይ thread ሲጠቀሙ፣ wakeup protocol fences ዋጋ ብቻ ናቸው። `spsc::bounded_local_async`፣ `mpsc::bounded_local_async` ያሉ constructors `LocalTx`፣ `LocalRx` ይመልሳሉ፣ `PhantomData<Rc<()>>` endpoints ከ`send`፣ `recv` የሚፈጠሩ futures ሁሉም `!Send` እንዲሆኑ ያደርጋል፣ compiler cross-thread moveን ያግባዳል፣ kernel ስለዚህ `sc_fence`፣ `light_barrier` ከpark-side fencesን ይሳጣል።

```rust
use hio_chan::spsc;

let (tx, rx) = spsc::bounded_local_async::<u32>(4);

// በተመሳሳይ thread ውስጥ non-blocking send/recv በቀጥታ ይሰራል፣ በተገላበጭ ጊዜ ዘወትር አይጠበቅም።
tx.try_send(1).expect("በቂ ቦታ አለ");
assert_eq!(rx.try_recv().expect("ወደ queue ተገባ"), 1);

// ring ሲሞል send future wakeup ይመዝገባል፣ በተመሳሳይ thread ከreceiver ጋር እስኪወጣ ድረስ ይጠበቃል።
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` `try_send`፣ `send`፣ `try_send_batch` ከstate queries ይሰጣል፣ `LocalRx` `try_recv`፣ `recv`፣ `try_recv_batch` ከstate queries ይሰጣል። `mpsc` `LocalTx` በተመሳሳይ thread ውስጥ `clone` ሊደረግ ይችላል፣ `spsc` ግን ካፎን አይችልም።

Same-thread endpoints blocking send/recv፣ `into_blocking`፣ weak handles፣ `Select` registration ከ`register_reclaim` አይሰጡም፡ እነዚህ interfaces ኒከልን ወደ ሌላ thread ያስተላልፋሉ ወይም cross-thread boundary ያስገባሉ፣ ይህ fence-free precondition ከመጥፋት ይጋጭዋል።

### Wakeup protocols

Cross-thread endpoints Dekker edgeን ለመዝጋት በሁለት መስመሮች አሉ፣ construction ሲሆን በplatform ከcapacity መመረጥ ( `shared::async_sc` / `shared::async_sc_bounded`፣ blocking endpoints asymmetric እንደጸና ይሄዳሉ)፡

- Asymmetric፡ hot-path ላይ producer `light_barrier` ብቻ ያካሂዳል፣ Linux ላይ `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ወይም Windows) ተመዝግቦ ሲሆን `compiler_fence` ነው፣ ይህም በመልዕክት ጊዜ zero hardware fence ማለት ነው፤ park-side አንድ process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) ይከፍላል።
- Symmetric SC፡ ሁለቱም endpoints publish ከprobe መካከል ሁለቱም አንድ `fence(SeqCst)` ያካሂዳሉ፣ በመልዕክት ጊዜ ~7.5 ns፣ ግን park process-level refresh አያስፈልግም።

ያልገደፈ ስሪት በእያንዳንዱ መልእክት ላይ ሁለት ፌንስ ያቅነስ፤ ዋጋው በእውነተኛ ማቆም ጊዜ ብቻ ይከሰታል። ማቆም መጠን ዝቅተኛ ሲሆን ፈጣን ነው (የፍሰት ሁኔታ −25% −44%)፣ ነገር ግን ማቆም ጠባብ ሲሆን 1.5–1.6 ጊዜ ያጠፋል (አቅም 1 ፒንግ-ፖንግ ቅርጽ)። ስለዚህ የተገደበ መዳረሻ አጠቃላይ፦ `cap <= ASYNC_SC_MAX_BOUND` (256) SC ይጠቀማል፣ `cap > 256` እና ያልተገደቡ መዳረሻዎች የድራር አጠቃላይ ያልገደፈ ፕሮቶኮል ይጠቀማሉ፤ `Multiplex` እያንዳንዱን ስትሪም በራሱ አቅም ሁከት ይምረጣል። `chan/rt_*_park` ሁኔታዎች `_asym` ማነጻጸር መስመር ያካትታሉ፣ `chan/rt_*_b100` ሁኔታዎች `_sc` ማነጻጸር መስመር ያካትታሉ፣ `./tool/benchGuard.js` የእነዚህን መካከለኛ ሬሾ በመጠቀም ይህን ሕግ በሁለት ጫፎች ይጠብቃል።

### Routing

`Select::new(mode)` selector ይፈጥራል፣ `add` slot indexን ይመልሳል፣ `remove` registrationን ይሰረዝ፣ `active_cnt` ከተመዘገቡ channelsን ይቆጥራል።

Blocking wait `try_select`፣ `select`፣ `select_timeout` ይጠቀማል፤ async wait `select_async`፣ `select_with_timer` ይጠቀማል፣ `select_timeout_async` በ`rt` ላይ timer wheelን ይጠቀማል። `SelectMode` `Rr`፣ `Rand`፣ `Bias` ሲባዙ channels በአንድ ጊዜ ready ሲሆኑ scan orderን ይወስናሉ።

`SelectToken::slot_idx` slot indexን ያቀርባል፣ `recv` ከተቃጠረ receive endpoint messageን ያውጣል፤ token ያልተጠቀመ ከሆነ ሲጠፋ pre-occupied slotን ይተርፋል።

ብዙ ተቀባያዎች አንድ አይነት ሲኖራቸው `TypedSelect` መጠቀም ይቻላል፡ እሱ በፊርማው ውስጥ የተቀባዩን አይነት ይקבዛል፤ ሲሠራ ደግሞ `SelectMode::Rr` የሚጠቀም `Select` ነው፤ ቦታዎቹ፣ ቢትማፑ፣ አንድ-አይነት ምርመራው እና የዌክአፕ ፕሮቶኮሉ ሙሉ በሙሉ ተመሳሳይ ናቸው፤ የአይነት መለኪያዎቹ የተለያዩ አይነት ተቀባያዎችን በኮምፓይል ጊዜ ከመከላከል በቀር ሌላ ሚና የላቸውም። በይነገጹ ከ`Select` ጋር ተመሳሳይ ነው፡ `add`፣ `remove`፣ `active_cnt`፣ `try_select`፣ `select`፣ `select_timeout`፣ `select_async`፤ `rt` ሲነቃ ደግሞ `select_timeout_async` አለ። `TypedToken::slot_idx` የቦታውን ጠቋሚ ይሰጣል፣ `recv(&R)` ደግሞ መልዕክቱን ያመጣል።

የሚከተለው demo `examples/typed_select.rs` ይዛመዳል፡

```rust
use hio_chan::{TypedSelect, mpsc};

let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
// Monomorphic receivers በአንድ ላይ፣ lifetime selectorን ይሸፍናል
let rx_li = [rx0, rx1];

let mut sel = TypedSelect::new();
for rx in &rx_li {
  sel.add(rx);
}

tx0.send(1).expect("ወደ የመጀመሪያው ring ላክ");
tx1.send(2).expect("ወደ ሁለተኛው ring ላክ");

let mut sum = 0;
for _ in 0..2 {
  let tok = sel.select().expect("እያንዳንዱ ring አንድ message አለው");
  let idx = tok.slot_idx();
  sum += tok.recv(&rx_li[idx]);
}
assert_eq!(sum, 3);
```

`Multiplex::new()` homogeneous multi-stream multiplexer ይፈጥራል፣ `bounded_tx`፣ `bounded_tx_with_weight` send endpointsን ያገናወጣል እና `MTx` ይመልሳል። Blocking drain `try_recv`፣ `recv`፣ `recv_timeout` ይጠቀማል፣ async drain `recv_async`፣ `recv_with_timer` ይጠቀማል፣ `recv_timeout_async` በ`rt` ላይ timer wheelን ይጠቀማል። እያንዳንዱ channel በround ውስጥ ከweight ያልቀለ message ብቻ ይቀረጻል፣ `DEFAULT_WEIGHT` 128 ነው።

### Oneshot channels

`oneshot::channel()` `(OneshotTx, OneshotRx)` ይመልሳል። Send endpoint `send(self, val)` ሁን ብቻ ሊጠራ ይችላል፤ receive endpoint `try_recv`፣ `recv`፣ `recv_timeout` በመጠቀም ይክበትዋል።

`OneshotPool::new(cap)` እስከ `cap` kernels ይጠብቃል፣ `channel()` ከpool ይውሰዳል እና ሲጠናቀቅ ይመልሳል፣ ቀጣይ requests cached kernelsን በቅድም ይጠቀማሉ።

### Close broadcast

`mpsc::null_block()`፣ `mpsc::null_async()`፣ `mpmc::null_block()`፣ `mpmc::null_async()` `CloseHandle` ከreceive endpoint ይመልሳሉ።

`CloseHandle` ካፎን ሊደረግ ይችላል፣ `tx_cnt` የቀሩ handles ቁጥርን ይመልሳል፣ `is_rx_dropped` ሁሉም receive endpoints ያለፉ እንደሆነ ይመርም፣ `close` አሁን handle በግልጽ ይጠቀማል። የመጨረሻ handle ሲፈተ፣ receive endpoint `recv` closed error በመጠቀም ይመልሳል።

### Wait groups

`WaitGroup::new`፣ `with_data`፣ `with_threshold` wait groupን ይፈጥራሉ፤ `guard` `WaitGuard` ይፈጥራል፣ guard destructor ሲሆን count ይቀንሳል፤ `set_threshold` wakeup thresholdን በdynamic ይስተካል፤ `cnt`፣ `is_ready`፣ `data`፣ `wait`፣ `wait_timeout` query ከwait።

`InlineWaitGroup` constant generic threshold በመጠቀም ይገልጻል፣ `add`፣ `done`፣ `done_many`፣ `cnt`፣ `is_ready`፣ `wait`፣ `wait_timeout` ይሰጣል፣ ራሱ በstruct ውስጥ embed ሊደረግ ይችላል።

### Memory audit

`examples/mem_audit.rs` counting allocator ያጫናል፣ ከእያንዳንዱ channel ለሶስት accurate heap allocation events ይለቀቃል፡ ከconstruction በኋላ፣ single message send በኋላ፣ እና drain በኋላ የተጠበቁ spare blocks።

```sh
cargo run -p hio_chan --example mem_audit
```

Inline portions በ`size_of` በራሱ ይለቀቃሉ። Bounded rings ከmessage blocks በባህሪያዊ ሁኔት heap portion ይቆጠራሉ፣ handles ከlane arrays በባህሪያዊ ሁኔት inline portion ይቆጠራሉ።

### Unified operations ከerrors

`BlockTx`፣ `BlockRx`፣ `AsyncTxOp`፣ `AsyncRxOp` generic code ለሆሎም endpoint types ተመሳሳይ handling ይፍቀዳሉ።

Errors በoperation ይለያያሉ፡ `TrySendErr` `Full`፣ `Closed` አላቸው፣ `SendErr` ሁሉም receive endpoints ቋሚ መሆናቸውን ይገልጻል፣ `SendTimeoutErr` `Timeout`፣ `Closed` አላቸው፣ `TryRecvErr` `Empty`፣ `Closed` አላቸው፣ `RecvErr` ሁሉም send endpoints ቋሚ መሆናቸውን ይገልጻል፣ `RecvTimeoutErr` `Timeout`፣ `Closed` አላቸው። Send failures ሁሉም `into_inner` በመጠቀም messageን ይመልሳሉ።

## የፍጥነት ግምገማ ዝርዝር

${ ./bench/detail.md }
