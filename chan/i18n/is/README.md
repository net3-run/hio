# hio_chan

Rásaleið hio: sá sami lóslausi raðakjarni veitir bæði spjaldandi og asynkróna endapunkta.

Staðbundnar tegundir eru ákvarðaðar við rásasköpun; endapunktir geta verið umbreyttir án afritunar. Bíðhnútar fyrir gáfnun og vakning eru festir í framtíðum eða stackramma köllumanns; venjuleg sendi- og tekuaðgerð skapar enga hýpminni.

## Kúðamát

${ ./bench.md }

## Lykineigir

- Stackfestir bíðhnútar: `SingleWait` er innskráð í rásakjarnanum; `WaitNode` beint sem reitur í `RecvFut` og `SendFut`; asynkron gáfnun og spjaldandi gáfnun deila sömu stórvél; bíðleið pakkar ekki.
- Staðbundnar tegundir: `spsc`, `mpsc`, `mpmc` velja raðaviðgerð, framleiðslu- og neytendutölur og bíðskrá við túlkun; `Single` og `Multi` merkja hvort handfærslur séu afritanlegar og deilanlegar milla þræða.
- Spjaldandi og asynkrónir endapunktir virka saman: fjórar smíðaskemmdir taka um spjaldandi sendi/toku, asynkróna sendi/toku og blönduð sendi/toku; `into_async` og `into_blocking` flytja beint eiginleika kjarnans án afritunar.
- Einn atómísk les-breyta-skrifa eittskotará: `oneshot` notar útgönguflag sendara og tekara til að ákvarða kjarnaeiginleika; lokið skipti hefur enga atómísku aðgerðir á tekara síðunni; `OneshotPool` endurnýtar kjarna til að forðast endurtekna sköpun.
- Lokaútvarp: `NullQueue` ber engar skilaboð, aðeins útvarpar að allir sendarar hafi lokað; `CloseHandle` er afritanlegur, og síðasta handfærsla eða skýrt `close` vekur tekara.
- Þéttur bíðhópur: `WaitGroup` pakkast bíðbítar, vörðutal og eigendatal í einn 64-bita atómískan orka; `guard` og vörðaðfelling framkvæma hvor um sig eina atómísku uppfærslu; `InlineWaitGroup` getur verið beint innfelld.
- Valkprómytt: `Select` skráir viðburði um að komið sé í að mestu 64 rennur með bitamynd, tengir yfirflæðistafi eftir þörf þegar mörkum er yfirfarið, styður blókkvæna og ósamræmisvæntingu; þegar virkir slóðir eru sömu tegund er heildarskenja lokið innan monómórafalls. `TypedSelect` festir tegund móttakanda í undirritun, keyrir sömu skiptiringsvalkveikju og `Select` á keyrslutíma, notar aðeins tegundargögn til að hafna ósamtengdum móttakendum á smíðatíma; `Multiplex` tæmir sömu rennur samkvæmt þyngd hverrar.
- Sömu þræðar rás: `*_local_async` skilar `!Send` endapunktum; túlkari tryggir að báðum endum blifji á sama þráð; kjarninn lokar þess vegna öllum milla kjarna vakningsgærðum.
- Veldu vakningarréttarstafli samkvæmt burðarsteflu og keppni: asynkrónir endapunktir velja réttarstafli með `barrier::light_barrier_free()` og keppni; Linux hefur skráð hraða `membarrier`, Windows stórkeppni og ótakmarkaðir endapunktir nota ósamhverfa „heit leiðin engar vafnagærðir + bíðhliðin einn ferlisstigi uppfærsla" ósamhverfa réttarstafli; lágkeppni (`cap <= 8`) og aðrir burðarsteflur halda samsvarandi SC, sjá `shared::async_sc_bounded`.
- Valfrjálsg reiðskiljanleg samfesting: þegar `rt` er virkjað, sömu kjarnavakning raðað í 0-atómísk LIFO röð, tímauppheldur endurnýtar 4KB tímatjörn, og 1Hz krókur endurheimtir frjáls blokk í segmanta röð.

## Eiginleikagripir

| Eiginleiki     | Staða   | Verkfall                                                                                                              |
| -------- | ------ | ----------------------------------------------------------------------------------------------------------------- |
| Sjálfgefin smíð | Tomur eiginleiki | Rásir, spjaldandi og asynkrónir endapunktir, leiðbeining, bíðhópar, eittskotarásir og lokaútvarp                                                          |
| `rt`     | Ekki sjálfgefið | Innleiða [hio_exec](https://docs.rs/hio_exec); bæta asynkrónum endapunktum `send_timeout`, `recv_timeout`, og `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` og UI vakningsgátt |
| `spin-stats` | Ekki sjálfgefin | Endurrafsendar `hio_queue/spin-stats`, leiðskiptið skráir fjölda slóðgátta í hreining; þegar lokað sem sjálfgefið er talningarútgjald núll |

`rt` eining er sjálf `pub(crate)`, ekki sýnileg ytra; virkjað ber eingöngu `TrimSpare` út með crate-róti, UI-vökunarhlið berin út með `ui_wake` eining og `ChanUiGate`.

Asynkrónir endapunktir reiðst ekki á `rt`: `send` og `recv` búa til framtíðir án þega, `send_with_timer` og `recv_with_timer` gilda um hvaða tímuframtíð sem er.

## Skráðanmörkun

- `src/lib.rs`: einingasögn, endapunkta- og villutegunda endurflutningur, og sameiginlegir eigur `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: rása- og tímauppheldu villutegundir.
- `src/block_tx.rs`: spjaldandi sendi-endar `Tx`, `MTx` og `WeakTx`.
- `src/block_rx.rs`: spjaldandi tekum-endar `Rx`, `MRx`, `WeakRx` og endurtekningarsýn.
- `src/async_tx.rs`: asynkrónir sendi-endar `AsyncTx`, `MAsyncTx` og framtíð senda án þega `SendFut`.
- `src/async_rx.rs`: asynkrónir tekum-endar `AsyncRx`, `MAsyncRx` og framtíð tekua án þega `RecvFut`.
- `src/local.rs`: sömu þræðar endapunktir `LocalTx`, `LocalRx` og `!Send` framtíðir `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: einn framleiðandi einn neytandi smíðunarfall, og `Ring`, `One`, `Seg` tegundaheiti.
- `src/mpsc.rs`: margir framleiðendur einn neytandi smíðunarfall, og `Ring`, `One`, `Seg`, `Null` tegundaheiti.
- `src/mpmc.rs`: margir framleiðendur margir neytendur smíðunarfall, og `Ring`, `One`, `Seg`, `Null` tegundaheiti.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` staðbundnar tegundaheiti.
- `src/shared.rs`: `ChanShared` kjarni, með 128-bæta minnislínu að aðskilja röð og kall viðvísbrotatal.
- `src/wait/`: biðskrá `WaitReg`, stöðvarnóð `BlockNode`, samkvæmur nóð sem hægt er að festa í framtíð `WaitNode` og innfelldur `SingleWait`.
- `src/wait_multi.rs`: margir bíðendur skrá `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` og `SelectRx`, með samkvæmum inngangi og slóðhöfnun.
- `src/typed.rs`: Samegundahúf `TypedSelect` og `TypedToken` af `Select`, festir tegund móttakanda á smíðatíma með tegundargögnum.
- `src/sel_state.rs`: lóslaus koma bitamynd og bíðstaða sem `Select` og `Multiplex` deila.
- `src/mux.rs`: þyngdarmerktur fimm tæming `Multiplex`, `Mux` og `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: eittskotarás `OneshotTx`, `OneshotRx` og kjarnaþing `OneshotPool`.
- `src/null.rs`: núllhlaða lokaútvarpsröð `NullQueue` og `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` og `WaitGuard`.
- `src/stream.rs`: tímatjörn keppni hjálparliðir og endurnýtanlegur `AsyncStream`, `AsyncSink` hringur staða.
- `src/rt.rs`: hin lokaða eining undir `rt` eiginleika, veitir `TrimSpare` og frjálseininga endurvinningsháka, ber aðeins út `TrimSpare` með crate-róti.
- `src/ui_wake.rs`: `rt` eiginleika einra hliðar UI vakningsgátt `ChanUiGate`, endurnýtir `SleepGate` úr [hio_queue](https://atomgit.com/net3/hio/blob/main/queue/src/lib.rs).
- `examples/basic.rs`: fullkomið sýnilykl fyrir spjaldandi leiðbeiningu og spjaldandi-í-asynkróna umbreytingu.
- `examples/typed_select.rs`: spjaldandi leiðbeining sýnilykl fyrir samsagla rás `TypedSelect`.
- `examples/mem_audit.rs`: telur frjálss rás staðbundna minni, skýrir skapunarburðir í þremur stikum: smíðun, eina sendi og eftir tæmingu.

## Notkun og viðmót

Eftirfarandi fullkomið dæmi samsvarar `examples/basic.rs`:

```rust
//! Sýnir blandað spjaldandi og asynkrón hio_chan, Select leiðbeiningu og rt tímauppheldu.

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
  // 1. Spjaldandi MPSC og milla stýrikerfisþræða margar rás Select.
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

  // 2. Spjaldandi framleiðandi -> asynkrón hio_exec tekum-endi, með 4KB tímatjörn tímauppheldu.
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

Sýnilykl skilar tveimur línum: `blocking select received: ["alpha", "beta"]` (reiðan ráðist eftir tveimur framleiðaraþráðum) og `hybrid async value: 42`. Seinni hlutinn krefst `rt` eiginleika.

### Smíðunarfall

`hio_chan::spsc`, `mpsc`, `mpmc` hvert um sig fluttlitir eftirfarandi fall:

- `bounded_block(cap)`: takmarkaður hringur, spjaldandi sendi- og tekum-endar.
- `bounded_async(cap)`: takmarkaður hringur, asynkrónir sendi- og tekum-endar.
- `bounded_block_async(cap)`: takmarkaður hringur, spjaldandi sendi-endi og asynkrón tekum-endi.
- `bounded_async_block(cap)`: takmarkaður hringur, asynkrón sendi-endi og spjaldandi tekum-endi.
- `one_block()`, `one_async()`: skipti röð með keppni 1.
- `unbounded_block()`, `unbounded_async()`: ótakmarkað segmanta röð.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: algjör fyrsti inn fyrsti út breyting (`SegFifo`) á ótakmarkaðri segmanta röð; við bilettatalu tryggir tekuröð yfir alla framleiðendur og eftir handfærslu milla þræða; kostnaður er að margir framleiðendur deili einni bilettatalu línunni. `mpmc` og `mpsc` aðrar báðar veita.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: sömu þræðar rásir fyrir `spsc` og `mpsc`, skilar `LocalTx` og `LocalRx`.
- `mpsc` og `mpmc` hafa auk þess `null_block()`, `null_async()`: lokaútvarpsrása, skilar `CloseHandle` og tekum-endi.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` og `new::<F, S, R>()`: mynda endapunkta úr sérsniðnum `Flavor`; `build_sc` skyldar vökunarreglu á báðum endskorum.

Myndanir snúa endapunktapara alias: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` og `AsyncBlockPair<F>`; `spsc` og `mpsc` hafa einnig `LocalPair<F>` í sömu hreining.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` og `mpsc::unbounded_local_async()` `Seg` er ótakmarkað röð skipt með þræðum: senda innan sama framleiðaraþráðs er stranga fyrsti inn fyrsti út, en milla mismunandi framleiðendur er engin röð tryggð. Skipting byggist á þræði frekar en sendi-handfærslu, þannig að ef `MTx`, `MAsyncTx` handfærsla er flýtt í annan þráð, getur handfærslan sjálf sent skilaboð sem eru tekn á eftir skilaboðum frá nýjum þræðinum. Þegar þarf að halda einn handfærslu röð eftir þræðaflyttingu, sendi handfærsluna á staðbundnum þráði eða samstillingi sjálfstæð.

Þegar algjör röð er nauðsynleg, skipti um `mpsc::unbounded_block_fifo()` eða `mpsc::unbounded_async_fifo()` (`SegFifo`): það heldur einni bilettakjöð, tekum-endi sér allra framleiðendur skilaboð í senda röð, handfærsla flytting milla þræða skiptir ekki röð; kostnaður er að hver framleiðandi sem sendir skilaboð verður að keppa um sömu bilettatalu minnislínu, og jafnaði minnkar með framleiðanda fjölda. Notaðu sjálfgefinn `Seg` þegar jafnaður er frumkvæmi og einungis er reið á röð innan eina þráðs.

`mpmc::unbounded_block()` og `mpmc::unbounded_async()` `Seg` skiptir einnig með framleiðaraþræðum: 16 sjálfstæðar `MpmcSeg` farleiðir meðhöndla hver um sig marga framleiðendur og marga neytendur, neytendur skanna umferðum milla farleiða. Fyrsti inn fyrsti út innan sama framleiðaraþráðs, en engin röð milla mismunandi framleiðendur; áhrif handfærslu þræðaflyttingar eins og í `mpsc`. Þegar þarf einn handfærslu röð milla þræða eða algjör bilettaröð, skipti um `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), það snýr aftur í einn `tail`/`head` kjöð, kostnaður er að allir þræðir keppa um sömu bilettatalu línuna.

Tvær sjálfgefnar `Seg` 16 farleiðir eru innréttaðar eftir þörf, hver geymir aðeins 1/2 vartblokk, tómar rás staðbundin um 1.2 KB (MPSC) og 0.9 KB (MPMC), ein farleið `SegFifo` um 2.0 KB og 1.4 KB (`u64` hleðsla). Ónotaðar farleiðir skapka enga skilaboðablokk, hver framleiðara farleið innréttað hús og skapar fyrstu blokkina við fyrsta sendingu (`u64` hús 512 bæti, blokk 2072/1024 bæti); neytandur skanna eftir `used` bitamyndi, einn framleiðandi á háttari farleið skoðar aðeins eina. Þegar margar rásir og fáir sendiþræðir, frumkvæm `Ring` eða `SegFifo`.

### Spjaldandi endapunktir

`Tx`, `MTx` veita `try_send`, `send`, `send_timeout`, `send_batch` og `send_batch_vec`; `Rx`, `MRx` veita `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Báðum endum eru `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` staðarfrágreiðingar, `into_async` breytir í asynkrón endapunkta. `downgrade` á `MTx` og `MRx` gefur `WeakTx`, `WeakRx`, veiku handfærslur lengja ekki líftíma rásar.

### Asynkrónir endapunktir

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` veita `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` og `send_with_timer`, `recv_with_timer`. Þegar `rt` er virkjað eru einnig `send_timeout`, `recv_timeout`, `bind_ui_wake` og `register_reclaim`. `downgrade` í `MAsyncTx` og `MAsyncRx` gefur `WeakAsyncTx` og `WeakAsyncRx`; veikur handfangi eykur ekki líftíma kanals.

`AsyncStream` og `AsyncSink` geyma framtíðastaða milla hringa, til endurtekinna sendi/toku hringa.

### Sömu þræðar rásir

Þegar báðir endar eru notaðir á sama þráð, vakningsgærðir eru aðeins kostnaður. Smíðunarfall eins og `spsc::bounded_local_async`, `mpsc::bounded_local_async` skila `LocalTx`, `LocalRx`, þar sem `PhantomData<Rc<()>>` gerir endapunkta og `send`, `recv` framtíðir `!Send`, túlkari hafnar milla þræða flyttingu, kjarninn sleppur `sc_fence`, `light_barrier` og gáfnunarkanti gærðum.

```rust
use hio_chan::spsc;

let (tx, rx) = spsc::bounded_local_async::<u32>(4);

// Á sama þráð er hægt að senda og taka beint án spjaldunar, skipta ferðum án gáfnunar.
tx.try_send(1).expect("Tómur staður");
assert_eq!(rx.try_recv().expect("Í röð"), 1);

// Þegar hringurinn er fullur, sendi framtíð skráir vakningu, bíður eftir mótherlinum á sama þráð.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` veitir `try_send`, `send`, `try_send_batch` og staðarfrágreiðingar, `LocalRx` veitir `try_recv`, `recv`, `try_recv_batch` og staðarfrágreiðingar. `mpsc` `LocalTx` er hægt að `clone` á sama þráð, `spsc` er ekki afritanleg.

Sömu þræðar endapunktir veita ekki spjaldandi sendi/toku, `into_blocking`, veiku handfærslur, `Select` skráningu né `register_reclaim`: þessi viðmót gefa kjarnanum í annan þráð eða krefjast milla þræða takmörk, sem stríður við forsendu án gærða.

### Vakningarréttarstafll

Milla þræða endapunktir hafa tvær leiðir að loka Dekker kanti, við smíðun er valin ein af tveimur samkvæmt burðarsteflu og keppni (`shared::async_sc` / `shared::async_sc_bounded`, spjaldandi endapunktur gangur fast á ósamhverfu):

- Ósamhverfur: á heitu leiðinni framleiðandi gerir aðeins `light_barrier`, á Linux þegar `MEMBARRIER_CMD_PRIVATE_EXPEDITED` er skráð (eða Windows) er það `compiler_fence`, þ.e. engin vafnagærð á hverju skilaboð; gáfnunarsíðan greiðir eina ferlisstigi `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Samhverfur SC: báðum endum framkvæma einu sinni `fence(SeqCst)` milli útgáfu og skoðunar, um 7.5 ns á hverju skilaboð, en gáfnun krefst ekki ferlisstigi uppfærslu.

Ósamhverfa lausin spara tvö görl í hverju skilaboð; kostnaðurinn er aðeins við raunverulega parkun. Þegar parkunarhlutfall er lágt er hún hraðari (gegnumrennusvið −25% −44%), en þegar parkun er þétt er hún 1,5–1,6 sinnum hægri (ping-pong-myndun við burðargetu 1). Þess vegna er sjálfgefið gildi fyrir takmarkaða endapunkta: `cap <= ASYNC_SC_MAX_BOUND` (256) notar SC, `cap > 256` og ótakmarkaðir endapunktar nota ósamhverfa sjálfgefnu sáttmála birgjans; `Multiplex` velur hlið fyrir hvern straum eftir burðargetu sinni. `chan/rt_*_park`-sviðin með `_asym` samanburðarlinum, `chan/rt_*_b100`-sviðin með `_sc` samanburðarlinum, og `./tool/benchGuard.js` heldur eftir báðum endum þessarar reglu með miðgildishlutförum þeirra.

### Leiðbeining

`Select::new(mode)` skapar vælil, `add` skilar slófánúmeri, `remove` afturkallar skráningu, `active_cnt` telur skráðar rásir.

Spjaldandi bíð notar `try_select`, `select`, `select_timeout`; asynkron bíð notar `select_async`, `select_with_timer`, `select_timeout_async` endurnýtir tímatjörn í `rt`. `SelectMode` `Rr`, `Rand`, `Bias` ákvarða skannaröð þegar margar rásir eru tækar samtímis.

`SelectToken::slot_idx` les slófánúmer, `recv` tekur skilaboð frá samsvarandi tekum-endi; token sem er ónotuð við aðfellingu frjálsar forþegið slófi.

Þegar tegundir fleirra móttakenda eru sömu má nota `TypedSelect`: hún festir tegund móttakanda í undirritun, keyrir `Select` með `SelectMode::Rr` á keyrslutíma, slóðir, bitamynd, skenja sömu tegund og vaknaáætlin er eins og fyrr; tegundargögn hafa aðeins hlutverkið að hafna ósamtengdum móttakendum á smíðatíma. Viðmót er sama og hjá `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, undir `rt` er að auki `select_timeout_async`. `TypedToken::slot_idx` gefur slóð, `recv(&R)` tekur málbær út.

Eftirfarandi sýnilykl samsvarar `examples/typed_select.rs`:

```rust
use hio_chan::{TypedSelect, mpsc};

let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
// Samsagla tekum-endar settir saman, lífstími teygist yfir vælil
let rx_li = [rx0, rx1];

let mut sel = TypedSelect::new();
for rx in &rx_li {
  sel.add(rx);
}

tx0.send(1).expect("Senda í fyrsta hring");
tx1.send(2).expect("Senda í annað hring");

let mut sum = 0;
for _ in 0..2 {
  let tok = sel.select().expect("Ein skilaboð á hverjum hring");
  let idx = tok.slot_idx();
  sum += tok.recv(&rx_li[idx]);
}
assert_eq!(sum, 3);
```

`Multiplex::new()` skapar samstæðan margstraumsfjölnotkun, `bounded_tx`, `bounded_tx_with_weight` tengja sendi-enda og skila `MTx`. Spjaldandi tæming notar `try_recv`, `recv`, `recv_timeout`; asynkron tæming notar `recv_async`, `recv_with_timer`; `recv_timeout_async` endurnýtir tímatjörn í `rt`. Hver rás getur tæmt að hámarki þyngdarskjali skilaboð á hverri umferð, `DEFAULT_WEIGHT` er 128.

### Eittskotarásir

`oneshot::channel()` skilar `(OneshotTx, OneshotRx)`. Sendi-endi `send(self, val)` er aðeins hægt að kalla einu sinni; tekum-endi notar `try_recv`, `recv`, `recv_timeout` til að lesa.

`OneshotPool::new(cap)` geymir að hámarki `cap` kjarna, `channel()` tekur og skilar þegar lokið er, síðari beiðnir forðast endurnýta geymslukjarna.

### Lokaútvarp

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` skila `CloseHandle` og tekum-endi.

`CloseHandle` er afritanlegur, `tx_cnt` skilar uppleguðum handfærslutali, `is_rx_dropped` athugar hvort allir tekum-endar hafi hættað, `close` eyðir núverandi handfærslu. Þegar síðasta handfærsla er sleppt, tekum-enda `recv` skilar loka villu.

### Bíðhópar

`WaitGroup::new`, `with_data`, `with_threshold` skapar bíðhópa; `guard` veitir `WaitGuard`, vörður aðfellingur minnkar tal einu; `set_threshold` stillir vakningarmörk stöðuglegra; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` frágreiðingar og bíð.

`InlineWaitGroup` gefur mörk með fasti almenna gerð, veitir `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, og getur verið innfelld í gerðum.

### Minnimælingar

`examples/mem_audit.rs` setur upp talara skapara, prentar þrír nákvæmar hýpminni atvik fyrir hverja rás: eftir smíðun, eftir eina skilaboðsendingu, og vartblokkar sem haldast eftir tæmingu.

```sh
cargo run -p hio_chan --example mem_audit
```

Innskráður hluti prentaður fyrir sig með `size_of`. Takmarkaðir hringir og skilaboðablokkir eru aðalinn á hýpminni, handfærslur og farleiðaröð í innskráðum hluta.

### Sameiginlegar aðgerðir og villur

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` gera almenna kóða hægt að meðhöndla sama gerð endapunkta sameiginlega.

Villur skiptast eftir aðgerð: `TrySendErr` hefur `Full`, `Closed`; `SendErr` táknar að allir tekum-endar lokuðu; `SendTimeoutErr` hefur `Timeout`, `Closed`; `TryRecvErr` hefur `Empty`, `Closed`; `RecvErr` táknar að allir sendi-endar lokuðu; `RecvTimeoutErr` hefur `Timeout`, `Closed`. Skilaboð getur tekið út frá sendi villa með `into_inner`.

## Smáatriði í framgengiskönnun

${ ./bench/detail.md }
