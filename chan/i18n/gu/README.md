# hio_chan

hio ની ચેનલ લાઇબ્રેરી : એક જ લોક-ફ્રી ક્વો લાઇન કાર્નેલ એકસાથે બ્લોકિંગ એન્ડપોઇન્ટ્સ અને એસિન્ક્રનસ એન્ડપોઇન્ટ્સ પૂરી પાડે છે.

ચેનલ રચના વખતે સ્થિર પ્રકાર નક્કી થાય છે, એન્ડપોઇન્ટ્સ શૂન્ય-કોપિથી દિશા ફેરફાર કરી શકે છે. સસ્પેન્ડ અને વેક-અપ ના વેઇટિંગ નોડ ભવિષ્ય અથવા કોલર સ્ટેક ફ્રેમ પર નિર્ધારિત છે, સામાન્ય સેન્ડ/રિસિવ માટે હીપ યાદાશ્ચિતિ પર્યાવહન થતી નથી.

## કાર્યપદ્ધતિ મૂલ્યાંકન

${ ./bench.md }

## મુખ્ય લાક્ષણિકતાઓ

- સ્ટેક-ફિક્સ્ડ વેઇટિંગ નોડ : `SingleWait` ચેનલ કાર્નેલમાં ઇનલાઇન છે, `WaitNode` સીધું `RecvFut`, `SendFut` નું ફીલ્ડ છે, એસિન્ક્રનસ સસ્પેન્ડ અને બ્લોકિંગ સસ્પેન્ડ એક જ સ્ટેટ-મશિન શેર કરે છે, વેઇટિંગ પાથ પર બોક્સિંગ થતું નથી.
- સ્થિર પ્રકાર : `spsc`, `mpsc`, `mpmc` કંપાઇલ-ટાઇમ પર ક્વો લાઇન ઇમ્પ્લિમેન્ટેશન, પ્રોડ્યુશન અને કન્સ્યુમ્શન કાર્ડિનાલિટી તથા વેઇટિંગ રેજિસ્ટ્રી વોટ કરે છે; `Single` અને `Multi` માર્ક હેન્ડલ ક્લોન અને ક્રોસ-થ્રેડ શેર કરી શકાય કે નહીં તે નક્કી કરે છે.
- બ્લોકિંગ અને એસિન્ક્રનસ એન્ડપોઇન્ટ્સ પરસ્પર કન્વર્ટિબલ : ચાર રકમનાં સંયોજનો બ્લોકિંગ સેન્ડ/રિસિવ, એસિન્ક્રનસ સેન્ડ/રિસિવ અને મિક્સેડ સેન્ડ/રિસિવ ઓવરકોર કરે છે; `into_async`, `into_blocking` કાર્નેલ માલિકી સીધી ટ્રાન્સફર કરે છે, ડેટા કોપિ થતું નથી.
- એક-પ્રવાહી એટમિક રીડ-રાઇટ-ઓવરના ઓનશોટ ચેનલ : `oneshot` સેન્ડર અને રિસિવરના પોતપોતાના બહાર-નીકળવાના ફ્લાગથી કાર્નેલ સ્વામીત્વ નક્કી કરે છે, પૂર્ણ થયેલા રાઉન્ડ માટે રિસિવર પર કોઈ એટમિક ઓપરેશન નથી; `OneshotPool` કાર્નેલ રીયુઝ કરી ફરી પર્યાવહન ટાળે છે.
- ક્લોઝ બ્રોડકાસ્ટ : `NullQueue` સંદેશો વહન કરતું નથી, ફક્ત બધા સેન્ડર બંધ થયા એટલે બ્રોડકાસ્ટ કરે છે; `CloseHandle` ક્લોન-એબલ છે, છેલ્લો હેન્ડલ રિલીઝ અથવા સ્પષ્ટ `close` વખતે રિસિવરને વેક-અપ કરે છે.
- સંકીર્ણ વેઇટિંગ ગ્રુપ : `WaitGroup` વેઇટિંગ બીટ, ગાર્ડ કાઉન્ટ અને ઓનર કાઉન્ટ એક જ 64-બીટ એટમિક વર્ડમાં પેક કરે છે, `guard` અને ગાર્ડ ડિસ્ટ્રક્ટર દરેક એક વાર એટમિક અપ્ડેટ કરે છે; `InlineWaitGroup` સીધું ઇનબેડ કરી શકાય છે.
- સેલેક્ટિંગ પ્રિમિટિવ : `Select` બીટમેપથી વધુમાં વધુ 64 ચેનલના આગમન ઘટનાં રજિસ્ટર કરે છે, વધુ હોય તો ઓવરફ્લો વર્ડ જોડે છે, બ્લોકિંગ અને એસિન્ક્રનસ વેઇટિંગ સપોર્ટ કરે છે; એક્ટિવ સ્લોટ સેમ-ટાઇપ હોય તો પૂરો સ્કેન એક જ સિંગલ-સ્ટેટ ફંક્શનમાં પૂર્ણ થાય છે. `TypedSelect` સિગ્નેચરમાં રિસિવર ટાઇપ ફિક્સ કરે છે, રન-ટાઇમ `Select` ની એક જ રાઉન્ડ-રોબિન રોટેશન સેલેક્શન ચાલે છે, ફક્ત ટાઇપ પેરેમીટર કંપાઇલ-ટાઇમ પર વિવિધ પ્રકારના રિસિવરને અસ્વીકાર કરે છે; `Multiplex` ચેનલ પ્રતિ વેઇટ વડે હોમોમોર્ફિક ચેનલ ખાલી કરે છે.
- સેમ-થ્રેડ ચેનલ : `*_local_async` `!Send` એન્ડપોઇન્ટ પાછું આપે છે, કંપાઇલર બંને પડખે એક જ થ્રેડમાં રહે તે ખાતરી કરે છે, કાર્નેલ એટલે બધા ક્રોસ-કોર વેક-અપ બેરિયર બંધ કરી દે છે.
- પ્લેટફોર્મ અને ક્ષમતા પ્રમાણે વેક-અપ પ્રોટોકોલ પસંદ કરવું : એસિન્ક્રનસ એન્ડપોઇન્ટ રચના વખતે `barrier::light_barrier_free()` અને ક્ષમતા પ્રમાણે પ્રોટોકોલ નક્કી કરે છે, Linux પર ઝડપી `membarrier` રજિસ્ટર્ડ છે, Windows પર મોટી ક્ષમતા અને અનબાઉન્ડેડ એન્ડપોઇન્ટ "હોટ-પાથ શૂન્ય હાર્ડવેર બેરિયર + પાર્ક-સાઇડ એક વાર પ્રોસેસ-લેવેલ રિફ્રેશ" નું અસમાન પ્રોટોકોલ ચાલે છે, નાની ક્ષમતા (`cap <= 8`) અને બાકીના પ્લેટફોર્મ પર સિમેટ્રિક SC રહે છે, જુઓ `shared::async_sc_bounded`.
- ઓપ્શનલ રન-ટાઇમ ઇન્ટિગ્રેશન : `rt` સક્ષમ કરવાથી, સેમ-કોર વેક-અપ 0 એટમિક LIFO ક્યુમાં પ્રવેશ કરે છે, ટાઇમઆઉટ 4KB ટાઇમર વ્હીલ રીયુઝ કરે છે, અને 1Hz હૂકથી સેગમેન્ટેડ ક્યુની ઇડલ બ્લોક રિક્લેમ કરે છે.

## ફીચર ગેટિંગ

| ફીચર     | સ્ટેટ   | કાર્ય                                                                                                              |
| -------- | ------ | ----------------------------------------------------------------------------------------------------------------- |
| ડીફોલ્ટ બિલ્ડ | ખાલી ફીચર | ચેનલ, બ્લોકિંગ અને એસિન્ક્રનસ એન્ડપોઇન્ટ, સેલેક્શન, વેઇટિંગ ગ્રુપ, ઓનશોટ ચેનલ અને ક્લોઝ બ્રોડકાસ્ટ                                                          |
| `rt`     | ડીફોલ્ટ નથી | [hio_exec](https://docs.rs/hio_exec) નો પ્રવેશ; એસિન્ક્રનસ એન્ડપોઇન્ટ માટે `send_timeout`, `recv_timeout`, તથા `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` અને UI વેક-અપ ગેટ ઉમેરે છે |
| `spin-stats` | મૂળભૂત નહીં | `hio_queue/spin-stats` અગ્રિમ કરે છે, રાઉટર થ્રેડ પ્રમાણે સ્લોટ પ્રોબિંગ ગણતરી નોંધે છે; મૂળભૂત રીતે બંધ હોવા પર ગણતરીનું સ્ટ્રન શૂન્ય છે |

`rt` મોડ્યૂલ પોતે `pub(crate)` છે, બાહ્ય રીતે પ્રદર્શિત નથી; સક્રિય કર્યા પછી ફક્ત crate મૂળ દ્વારા `TrimSpare` નિકાસ થાય છે, UI જાગૃતિ દ્વાર `ui_wake` મોડ્યૂલ અને `ChanUiGate` દ્વારા નિકાસ થાય છે.

એસિન્ક્રનસ એન્ડપોઇન્ટ `rt` પર આધારિત નથી : `send`, `recv` શૂન્ય-બોક્સિંગ ફ્યુચર પેન્દ કરે છે, `send_with_timer`, `recv_with_timer` કોઈ પણ ટાઇમર ફ્યુચર સ્વીકારે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs` : મોડ્યુલ ઘોષણા, એન્ડપોઇન્ટ અને એરર ટાઇપ રિ-એક્સપોર્ટ, તથા `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` યુનિફાઇડ ટ્રેઇટ.
- `src/error.rs` : ચેનલ ઓપરેશન અને ટાઇમઆઉટ એરર ટાઇપ.
- `src/block_tx.rs` : બ્લોકિંગ સેન્ડર `Tx`, `MTx` અને `WeakTx`.
- `src/block_rx.rs` : બ્લોકિંગ રિસિવર `Rx`, `MRx`, `WeakRx` અને ઇટેરેટર વ્યૂ.
- `src/async_tx.rs` : એસિન્ક્રનસ સેન્ડર `AsyncTx`, `MAsyncTx` અને શૂન્ય-બોક્સિંગ સેન્ડ ફ્યુચર `SendFut`.
- `src/async_rx.rs` : એસિન્ક્રનસ રિસિવર `AsyncRx`, `MAsyncRx` અને શૂન્ય-બોક્સિંગ રિસિવ ફ્યુચર `RecvFut`.
- `src/local.rs` : સેમ-થ્રેડ એન્ડપોઇન્ટ `LocalTx`, `LocalRx` અને `!Send` ફ્યુચર `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs` : સિંગલ-પ્રોડ્યુસર-સિંગલ-કન્સ્યુમર કન્સ્ટ્રક્ટર, તથા `Ring`, `One`, `Seg` પ્રકારના આલિયાસ.
- `src/mpsc.rs` : મલ્ટિ-પ્રોડ્યુસર-સિંગલ-કન્સ્યુમર કન્સ્ટ્રક્ટર, તથા `Ring`, `One`, `Seg`, `Null` પ્રકારના આલિયાસ.
- `src/mpmc.rs` : મલ્ટિ-પ્રોડ્યુસર-મલ્ટિ-કન્સ્યુમર કન્સ્ટ્રક્ટર, તથા `Ring`, `One`, `Seg`, `Null` પ્રકારના આલિયાસ.
- `src/flavor.rs` : `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` સ્થિર પ્રકારની વ્યાખ્યા.
- `src/shared.rs` : `ChanShared` કાર્નેલ, 128-બાઇટ કેશ લાઇનથી ક્યુ અને કોલ્ડ રિફરન્સ કાઉન્ટ અલગ કરે છે.
- `src/wait/`**: રાહ નોંધપુસ્તક `WaitReg`, અવરોધક નોડ `BlockNode`, ભવિષ્યમાં પિન કરી શકાય તેવું async નોડ `WaitNode` અને ઇનલાઇન `SingleWait`.
- `src/wait_multi.rs` : મલ્ટિ-વેઇટર રેજિસ્ટ્રી `MultiWait`.
- `src/select/`**: `Select`, `SelectMode`, `SelectToken` અને `SelectRx`, async એન્ટ્રી પોઇન્ટ અને સ્લોટ અમલીકરણ સહિત.
- `src/typed.rs` : `Select` નું સેમ-ટાઇપ ટાઇપ શેલ `TypedSelect` અને `TypedToken`, ટાઇપ પેરેમીટરથી કંપાઇલ-ટાઇમ પર રિસિવર ફિક્સ.
- `src/sel_state.rs` : `Select` અને `Multiplex` માટે સહીભૂત લોક-ફ્રી આગમન બીટમેપ અને વેઇટિંગ સ્ટેટ.
- `src/mux.rs` : વેઇટેડ બેચ ડ્રેઇનનું `Multiplex`, `Mux` અને `DEFAULT_WEIGHT`.
- `src/oneshot.rs` : ઓન-ટાઇમ ચેનલ `OneshotTx`, `OneshotRx` અને કાર્નેલ પૂલ `OneshotPool`.
- `src/null.rs` : શૂન્ય-બફર ક્લોઝ બ્રોડકાસ્ટ ક્યુ `NullQueue` અને `CloseHandle`.
- `src/wg.rs` : `WaitGroup`, `InlineWaitGroup` અને `WaitGuard`.
- `src/stream.rs` : ટાઇમર રેસ ઓગેસિસ્ટેન્સ અને રીયુઝ-એબલ `AsyncStream`, `AsyncSink` પોલિંગ સ્ટેટ.
- `src/rt.rs`**: `rt` લક્ષણ હેઠળનું ખાનગી મોડ્યૂલ, `TrimSpare` અને ખાલી બ્લોક પુનઃપ્રાપ્તિ હૂક પ્રદાન કરે છે, ફક્ત crate મૂળ દ્વારા `TrimSpare` નિકાસ થાય છે.
- `src/ui_wake.rs` : `rt` ફીચર હેઠળ સિંગલ-એજ UI વેક-અપ ગેટ `ChanUiGate`, [hio_queue](https://atomgit.com/net3/hio/blob/main/queue/src/lib.rs) નું `SleepGate` રીયુઝ કરે છે.
- `examples/basic.rs` : બ્લોકિંગ સેલેક્શન અને બ્લોકિંગ-થી-એસિન્ક્રનસનું પૂર્ણ ડેમો.
- `examples/typed_select.rs` : સેમ-ટાઇપ ચેનલ `TypedSelect` નું બ્લોકિંગ સેલેક્શન ડેમો.
- `examples/mem_audit.rs` : ઇડલ ચેનલની રિઝિડેન્ટ મેમરી ગણતરી કરે છે, રચના, એક સેન્ડ અને ડ્રેઇન પછી ત્રણ વાંચાઓમાં એલોકેશન ઘટનાં રિપોર્ટ કરે છે.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું પૂર્ણ ઉદાહરણ `examples/basic.rs` સાથે સંબંધિત છે :

```rust
//! બ્લોકિંગ અને એસિન્ક્રનસ મિક્સેડ hio_chan, Select સેલેક્શન તથા rt ટાઇમઆઉટનું ડેમો.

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
  // 1. બ્લોકિંગ MPSC અને ક્રોસ-OS થ્રેડના મલ્ટિ-ચેનલ Select.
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

  // 2. બ્લોકિંગ પ્રોડ્યુસર -> એસિન્ક્રનસ hio_exec રિસિવર, 4KB ટાઇમર વ્હીલ ટાઇમઆઉટ સાથે.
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

ડેમો આઉટપુટ બે લાઈનો : `blocking select received: ["alpha", "beta"]` (ક્રમ બે પ્રોડ્યુસર થ્રેડની ક્રમાંકન પર આધારિત) અને `hybrid async value: 42`. બીજો ભાગ માટે `rt` ફીચર સક્ષમ કરવું પડે.

### કન્સ્ટ્રક્ટર

`hio_chan::spsc`, `mpsc`, `mpmc` વચ્ચે નીચેના ફંક્શન એક્સપોર્ટ કરે છે :

- `bounded_block(cap)` : બાઉન્ડેડ રિંગ, બ્લોકિંગ સેન્ડર અને બ્લોકિંગ રિસિવર.
- `bounded_async(cap)` : બાઉન્ડેડ રિંગ, એસિન્ક્રનસ સેન્ડર અને એસિન્ક્રનસ રિસિવર.
- `bounded_block_async(cap)` : બાઉન્ડેડ રિંગ, બ્લોકિંગ સેન્ડર અને એસિન્ક્રનસ રિસિવર.
- `bounded_async_block(cap)` : બાઉન્ડેડ રિંગ, એસિન્ક્રનસ સેન્ડર અને બ્લોકિંગ રિસિવર.
- `one_block()`, `one_async()` : ક્ષમતા 1 નું હેન્ડઓવર ક્યુ.
- `unbounded_block()`, `unbounded_async()` : અનબાઉન્ડેડ સેગમેન્ટેડ ક્યુ.
- `unbounded_block_fifo()`, `unbounded_async_fifo()` : અનબાઉન્ડેડ સેગમેન્ટેડ ક્યુનું ગ્લોબલ-એફએફઓ વેરિયન્ટ (`SegFifo`), ટિક્ટ નંબરથી બધા પ્રોડ્યુસર અને હેન્ડલ ક્રોસ-થ્રેડ ખસેડ્યા પછી પણ રિસિવ ક્રમ યથાવત રહે તે ખાતરી કરે છે, કિંમત બધા પ્રોડ્યુસર એક જ ટિક્ટ રો શેર કરે છે. `mpmc` અને `mpsc` બંનેમાં ઉપલબ્ધ.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()` : `spsc` અને `mpsc` નું સેમ-થ્રેડ ચેનલ, `LocalTx` અને `LocalRx` પાછા આપે છે.
- `mpsc` અને `mpmc` માં વધારે `null_block()`, `null_async()` : ક્લોઝ બ્રોડકાસ્ટ ચેનલ, `CloseHandle` અને રિસિવર પાછા આપે છે.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` અને `new::<F, S, R>()`: કસ્ટમ `Flavor` થી એન્ડપોઇન્ટ રચના; `build_sc` બંને છેડાનાં જાગૃતિ પ્રોટોકોલને ફરજિયાત કરે છે.

ડિફોલ્ટર એન્ડપોઇન્ટ જોડીના ઓળખ પ્રદાન કરે છે: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` અને `AsyncBlockPair<F>`; `spsc` અને `mpsc` માં સમાન-થ્રેડ `LocalPair<F>` પણ છે.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` અને `mpsc::unbounded_local_async()` નું `Seg` પ્રોડ્યુસર થ્રેડ પ્રમાણે વિભાજિત અનબાઉન્ડેડ ક્યુ છે : એક જ પ્રોડ્યુસર થ્રેડની અંદર સેન્ડ સખત FIFO છે, બીના પ્રોડ્યુસર વચ્ચે ક્રમની ગવરાણી નથી. વિભાજન થ્રેડ પર આધારિત છે સેન્ડ હેન્ડલ પર નહીં, એટલે એક `MTx`, `MAsyncTx` હેન્ડલ બીજા થ્રેડમાં ખસેડ્યા પછી, એ હેન્ડલ પહેલાંના સંદેશો નવા થ્રેડના સંદેશો પછી પહોંચી શકે છે. ક્રોસ-થ્રેડ ખસેડ્યા પછી પણ એક-હેન્ડલ ક્રમ જાળવવો હોય તો એ હેન્ડલ એક જ થ્રેડમાં ફિક્સ કરી સેન્ડ કરો, અથવા સ્વ-સિંક્રનાઇઝેશન કરો.

ગ્લોબલ ક્રમ જોઈએ હોય તો `mpsc::unbounded_block_fifo()` અથવા `mpsc::unbounded_async_fifo()` (`SegFifo`) વાપરો : તે એક-ટિક્ટ ચેઇન જાળવે છે, રિસિવર બધા પ્રોડ્યુસરના સંદેશો સેન્ડ ક્રમમાં જુએ છે, હેન્ડલ ક્રોસ-થ્રેડ ખસેડા છતાં ક્રમ તૂટે નથી; કિંમત બધા પ્રોડ્યુસર દરેક સંદેશો માટે એક જ ટિક્ટ કેશ લાઇન પર કંટેસ્ટ કરે છે, થ્રુપુટ પ્રોડ્યુસર સંખ્યા સાથે ઘટે છે. થ્રુપુટ પ્રાથમિકતા અને એક-થ્રેડ ક્રમ પર આધાર હોય તો ડીફોલ્ટ `Seg` વાપરો.

`mpmc::unbounded_block()`、`mpmc::unbounded_async()` ના `Seg` પણ પ્રોડ્યુસર થ્રેડ પ્રમાણે વિભાજિત છે: 16 સ્વતંત્ર `MpmcSeg` લેન, દરેક પોતાના મેળ ઘણા પ્રોડ્યુસર અને ઘણા કન્ઝ્યુમર હાંધે છે, કન્ઝ્યુમર લેન વચ્ચે રાઉન્ડ-રોબિન સ્કૉન કરે છે. એક જ પ્રોડ્યુસર થ્રેડમાં ફર્સ્ટ-ઇન-ફર્સ્ટ-આઉટ, વિવિધ પ્રોડ્યુસર વચ્ચે કોઈ ક્રમ નથી; હાન્ડલ ક્રોસ-થ્રેડ ખસેડવાની અસર `mpsc` જેવી જ છે. એક જ હાન્ડલની ક્રોસ-થ્રેડ ક્રમિકતા અથવા ગ્રોબલ ટિકેટ ક્રમ જોઈતો હોય ત્યારે `mpmc::unbounded_block_fifo()`、`mpmc::unbounded_async_fifo()` (`SegFifo`) વાપરો, તે એક જ `tail`/`head` ચેઈન પર પાછું જાય છે, કિંમત એ છે કે બધા થ્રેડ એક જ ટિકેટ લાઈન પર સ્પર્ધા કરે છે.

બે ડીફોલ્ટ `Seg` ની 16 લેન જરૂર પ્રમાણે સ્થાપિત થાય છે, દરેક લેન ફક્ત 1 / 2 સ્પાર બ્લોક કેશ કરે છે, ખાલી ચેનલનું રિઝિડેન્ટ અંદાજે 1.2 KB (MPSC) અને 0.9 KB (MPMC), એક-લેન `SegFifo` અંદાજે 2.0 KB અને 1.4 KB (`u64` પેલોડ). વપરાય નથી તેવી લેન મેસેજ બ્લોક પર્યાવહન નથી કરતી, દરેક પ્રોડ્યુસર લેન પ્રથમ સેન્ડ વખતે જ શેલ સ્થાપિત કરે છે અને પ્રથમ બ્લોક પર્યાવહન કરે છે (`u64` માં શેલ 512 બાઇટ, બ્લોક 2072 / 1024 બાઇટ); કન્સ્યુમર `used` બીટમેપ પ્રમાણે સ્કેન કરે છે, એકમાત્ર પ્રોડ્યુસર ઊંચા નંબરની લેનમાં પડે તો પણ ફક્ત એક જ તપાસ કરે છે. ચેનલ વધુ અને સેન્ડ થ્રેડ ઓછા હોય તો `Ring` અથવા `SegFifo` પ્રાધાન્યે વાપરો.

### બ્લોકિંગ એન્ડપોઇન્ટ

`Tx`, `MTx` `try_send`, `send`, `send_timeout`, `send_batch` અને `send_batch_vec` પ્રદાન કરે છે; `Rx`, `MRx` `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` પ્રદાન કરે છે.

બંને પડખે `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` સ્ટેટ ક્વેરી ઉપલબ્ધ છે, `into_async` દ્વારા એસિન્ક્રનસ એન્ડપોઇન્ટમાં રૂપાંતરિત થાય છે. `MTx`, `MRx` નું `downgrade` કરવાથી `WeakTx`, `WeakRx` મળે છે, ક્ષિપ્રિ હેન્ડલ ચેનલની આયુ વધારતું નથી.

### એસિન્ક્રનસ એન્ડપોઇન્ટ

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, સાથે `send_with_timer`, `recv_with_timer` પ્રદાન કરે છે. `rt` સક્રિય કર્યા પછી વધારામાં `send_timeout`, `recv_timeout`, `bind_ui_wake` અને `register_reclaim` ઉપલબ્ધ. `MAsyncTx`, `MAsyncRx` ના `downgrade` થી `WeakAsyncTx`, `WeakAsyncRx` મળે છે, વિક્ષેભ હૅન્ડલ ચેનલની આયુષ્યને વધારતા નથી.

`AsyncStream`, `AsyncSink` ક્રોસ-પોલ ફ્યુચર સ્ટેટ સચવાય છે, select લૂપ દ્વારા ફરી-ફરી પોલિંગથી સેન્ડ/રિસિવ માટે વપરાય.

### સેમ-થ્રેડ ચેનલ

બંને પડખે એક જ થ્રેડમાં વપરાતા હોય તો, વેક-અપ પ્રોટોકોલના બેરિયર ફક્ત ખર્ચ છે. `spsc::bounded_local_async`, `mpsc::bounded_local_async` વગેરે કન્સ્ટ્રક્ટર `LocalTx`, `LocalRx` પાછા આપે છે, જેમનું `PhantomData<Rc<()>>` એન્ડપોઇન્ટ અને `send`, `recv` દ્વારા ઉત્પન્ન ફ્યુચર બંને `!Send` બનાવે છે, કંપાઇલર ક્રોસ-થ્રેડ ખસેડવાનું અસ્વીકાર કરે છે, કાર્નેલ આથી `sc_fence`, `light_barrier` અને પાર્ક-એજ બેરિયર વીંટાટ મૂકે છે.

```rust
use hio_chan::spsc;

let (tx, rx) = spsc::bounded_local_async::<u32>(4);

// એક જ થ્રેડમાં સીધું નોન-બ્લોકિંગ સેન્ડ/રિસિવ કરી શકાય છે, વારંવાર ચલાવતાં ક્યારેય સસ્પેન્ડ નથી થતું.
tx.try_send(1).expect("ખાલી જગ્યા છે");
assert_eq!(rx.try_recv().expect("પહેલેથી ક્યૂમાં છે"), 1);

// રિંગ ભર્યા હોય તો send ફ્યુચર વેક-અપ રેજિસ્ટર કરે છે, સેમ-થ્રેડ પરનાં સામ્રે દિન ક્યૂમાંથી બહાર આવે ત્યાં સુધી રાહ જોય છે.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` માં `try_send`, `send`, `try_send_batch` અને સ્ટેટ ક્વેરી ઉપલબ્ધ છે, `LocalRx` માં `try_recv`, `recv`, `try_recv_batch` અને સ્ટેટ ક્વેરી ઉપલબ્ધ છે. `mpsc` નું `LocalTx` એક જ થ્રેડમાં `clone` કરી શકાય, `spsc` નું ક્લોન કરી શકાતું નથી.

સેમ-થ્રેડ એન્ડપોઇન્ટ બ્લોકિંગ સેન્ડ/રિસિવ, `into_blocking`, નબળાં હેન્ડલ, `Select` નોંધણી અને `register_reclaim` પૂરાં પાડતાં નથી: આ ઇન્ટરફેસ કર્નલ બીજા થ્રેડને સોંપે છે અથવા ક્રોસ-થ્રેડ સીમા લાવે છે, જે બેરિયર-મુક્ત પૂર્વશરત સાથે વિરોધાભાસી છે.

### વેક-અપ પ્રોટોકોલ

ક્રોસ-થ્રેડ એન્ડપોઇન્ટ માટે Dekker એજ બંધ કરવાની બે રસ્તા છે, રચના વખતે પ્લેટફોર્મ અને ક્ષમતા પ્રમાણે એક પસંદ કરવું પડે છે (`shared::async_sc` / `shared::async_sc_bounded`, બ્લોકિંગ એન્ડપોઇન્ટ હંમેશા અસમાન તરફ જાય છે):

- અસમાન: હોટ-પાથ પર પ્રોડ્યુસર ફક્ત `light_barrier` કરે છે, Linux પર `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (અથવા Windows) રજિસ્ટર હોય તો તે `compiler_fence` હોય છે, એટલે દરેક મેસેજ પર શૂન્ય હાર્ડવેર બેરિયર; પાર્ક-સાઇડ એક વાર પ્રોસેસ-લેવેલ `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) ભરે છે.
- સિમેટ્રિક SC: બંને પડખે પબ્લિશ અને પ્રોબ વચ્ચે એક-એક `fence(SeqCst)` ચલાવે છે, દરેક મેસેજ પર અંદાજે 7.5 ns, પણ પાર્ક માટે પ્રોસેસ-લેવેલ રિફ્રેશ જોઈતી નથી.

અસમાન પદ્ધતિ દર પ્રતિસંદેશે બે ફેન્સ બચાવે છે; ખર્ચ ફક્ત ખરેખર પાર્ક થાય ત્યારે જ. પાર્કિંગ-દર ઓછો હોય ત્યારે તે વધુ ઝડપી છે (થ્રુપુટ સંદર્ભો −25% થી −44%), પરંતુ પાર્કિંગ ઘનતાવાળું હોય ત્યારે 1.5–1.6 ગણું પછાઈ જાય છે (કેપેસિટી 1 નું પિંગ-પોંગ રૂપ). તેથી સીમિત અંત્યબિંદુઓનો વિકલ્પ: `cap <= ASYNC_SC_MAX_BOUND` (256) → SC, `cap > 256` અને અસીમિત અંત્યબિંદુઓ → પ્લેટફોર્મ-વિકલ્પ અસમાન પ્રોટોકોલ; `Multiplex` દર પ્રવાહ પોતાના કેપેસિટી પ્રમાણે પાસું પસંદ કરે. `chan/rt_*_park` સંદર્ભોમાં `_asym` સરખામણી-લાઇન, `chan/rt_*_b100` સંદર્ભોમાં `_sc` સરખામણી-લાઇન; `./tool/benchGuard.js` તેમના મધ્યમ-રેશિયોથી આ નિયમના બંને છેડાઓ રક્ષિત રાખે છે.

### સેલેક્શન

`Select::new(mode)` સિલેક્ટર બનાવે છે, `add` સ્લોટ નંબર પાછો આપે છે, `remove` નોંધણી વસૂલ કરે છે, `active_cnt` નોંધેલી ચેનલ ગણે છે.

બ્લોકિંગ વેઇટિંગ માટે `try_select`, `select`, `select_timeout`; એસિન્ક્રનસ વેઇટિંગ માટે `select_async`, `select_with_timer`, `select_timeout_async` `rt` હેઠળ ટાઇમર વ્હીલ રીયુઝ કરે છે. `SelectMode` નું `Rr`, `Rand`, `Bias` વધુ એકથી ચેનલ એકસાથે રેડી હોય ત્યારે સ્કેન ક્રમ નક્કી કરે છે.

`SelectToken::slot_idx` સ્લોટ નંબર વાંચે છે, `recv` સંબંધિત રિસિવરમાંથી મેસેજ ખેંચે છે; ટોકન વપરાયા વગર ડિસ્ટ્રક્ટ થાય તો પૂર્વ-આરક્ષિત સ્લોટ મુક્ત થાય છે.

વધુ એકથી રિસિવરનું ટાઇપ સમાન હોય તો `TypedSelect` વાપરી શકાય: તે સિગ્નેચરમાં રિસિવર ટાઇપ ફિક્સ કરે છે, રન-ટાઇમ `SelectMode::Rr` ચાલતું `Select` જ છે, સ્લોટ, બીટમેપ, સેમ-ટાઇપ સ્કેન અને વેક-અપ પ્રોટોકોલ એકદર સમાન છે; ટાઇપ પેરેમીટર ફક્ત કંપાઇલ-ટાઇમ પર વિવિધ-ટાઇપ રિસિવર અસ્વીકાર કરે છે. ઇન્ટરફેસ `Select` જેવું જ છે: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `rt` હેઠળ વધારે `select_timeout_async`. `TypedToken::slot_idx` સ્લોટ આપે છે, `recv(&R)` મેસેજ ખેંચે છે.

નીચેનું ડેમો `examples/typed_select.rs` સાથે સંબંધિત છે:

```rust
use hio_chan::{TypedSelect, mpsc};

let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
// સેમ-ટાઇપ રિસિવર એકસાથે, લાઈફસપન સિલેક્ટરને કવર કરે
let rx_li = [rx0, rx1];

let mut sel = TypedSelect::new();
for rx in &rx_li {
  sel.add(rx);
}

tx0.send(1).expect("પ્રથમ રિંગમાં સેન્ડ");
tx1.send(2).expect("બીજા રિંગમાં સેન્ડ");

let mut sum = 0;
for _ in 0..2 {
  let tok = sel.select().expect("દરેક રિંગમાં એક મેસેજ છે");
  let idx = tok.slot_idx();
  sum += tok.recv(&rx_li[idx]);
}
assert_eq!(sum, 3);
```

`Multiplex::new()` હોમોમોર્ફિક મલ્ટિ-સ્ટ્રીમ મલ્ટિપ્લેક્સર બનાવે છે, `bounded_tx`, `bounded_tx_with_weight` સેન્ડર જોડીને `MTx` પાછું આપે છે. બ્લોકિંગ ડ્રેઇન માટે `try_recv`, `recv`, `recv_timeout`; એસિન્ક્રનસ ડ્રેઇન માટે `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` હેઠળ ટાઇમર વ્હીલ રીયુઝ કરે છે. દરેક ચેનલ દરેક રાઉન્ડમાં વધુમાં વધુ વેઇટ મેસેજ ડ્રેઇન થાય, `DEFAULT_WEIGHT` 128 છે.

### ઓનશોટ ચેનલ

`oneshot::channel()` `(OneshotTx, OneshotRx)` પાછું આપે છે. સેન્ડર `send(self, val)` ફક્ત એક વાર જો વપરાઈ શકે; રિસિવર `try_recv`, `recv`, `recv_timeout` દ્વારા વાંચે છે.

`OneshotPool::new(cap)` વધુમાં વધુ `cap` કાર્નેલ કેશ કરે છે, `channel()` એ લઈ વપરાય છે અને પૂર્ણ થાય એમ પાછું આપે છે, પછીની ગોઠવણીએ પહેલું કેશ કરેલાં કાર્નેલ રીયુઝ કરે છે.

### ક્લોઝ બ્રોડકાસ્ટ

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` અને રિસિવર પાછા આપે છે.

`CloseHandle` ક્લોન-એબલ છે, `tx_cnt` બાકીનાં હેન્ડલની સંખ્યા પાછી આપે છે, `is_rx_dropped` ચકાસે છે કે બધા રિસિવર બહાર નીકળી ગયા છે કે નહીં, `close` હાલનું હેન્ડલ સ્પષ્ટપણે વાપરે છે. છેલ્લું હેન્ડલ મુક્ત થાય ત્યારે રિસિવરનું `recv` ક્લોઝ એરર સાથે પાછું આવે છે.

### વેઇટિંગ ગ્રુપ

`WaitGroup::new`, `with_data`, `with_threshold` વેઇટિંગ ગ્રુપ બનાવે છે; `guard` `WaitGuard` ડેરિવ કરે છે, ગાર્ડ ડિસ્ટ્રક્ટ થાય ત્યારે કાઉન્ટ એક ઘટે છે; `set_threshold` વેક-અપ થ્રેશોલ્ડ ડાયનેમિકલી સમાધાન કરે છે; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` ક્વેરી અને વેઇટિંગ.

`InlineWaitGroup` કોન્સ્ટ ડ્રેનિકથી થ્રેશોલ્ડ આપે છે, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` ઉપલબ્ધ છે, પોતે સ્ટ્રકચરમાં ઇનબેડ થઈ શકે છે.

### મેમરી માપ

`examples/mem_audit.rs` કાઉન્ટિંગ અલોકેટર સ્થાપિત કરે છે, દરેક ચેનલ માટે ત્રણ ચોક્કસ હીપ અલોકેશન ઘટનાં પ્રિન્ટ કરે છે: રચના પછી, એક મેસેજ સેન્ડ પછી, અને ડ્રેઇન પછી પણ રાખેલાં સ્પાર બ્લોક.

```sh
cargo run -p hio_chan --example mem_audit
```

ઇનલાઈન ભાગ વધારામાં `size_of` વડે અલગ પ્રિન્ટ થાય છે. બાઉન્ડેડ રિંગ અને મેસેજ બ્લોક મુખ્યત્વે હીપ ભાગ છે, હેન્ડલ અને લેન-શાર્ડ એરે મુખ્યત્વે ઇનલાઈન ભાગ છે.

### એકરૂપ ઓપરેશન અને એરર

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ડ્રેનિક કોડને સમાન-પ્રકારનાં એન્ડપોઇન્ટ એકસાથે હેન્ડલ કરવા દે છે.

એરર ઓપરેશન પ્રમાણે અલગ પડે છે: `TrySendErr` માં `Full`, `Closed` છે, `SendErr` એટલે બધા રિસિવર બંધ, `SendTimeoutErr` માં `Timeout`, `Closed` છે, `TryRecvErr` માં `Empty`, `Closed` છે, `RecvErr` એટલે બધા સેન્ડર બંધ, `RecvTimeoutErr` માં `Timeout`, `Closed` છે. સેન્ડ નિષ્ફળતાના એરર બધા `into_inner` દ્વારા મેસેજ પાછો મેળવી શકાય.

## પ્રકારોપયોગિતા મૂલ્યાંકન વિગત

${ ./bench/detail.md }
