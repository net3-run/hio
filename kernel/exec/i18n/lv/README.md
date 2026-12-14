# hio_exec

hio vienkodola laukšanas kodols. Viena operētājsistēmas pavediena ekskluzīvi izmanto vienu izpildes kodolu; uzdevumi, gatavības rindiņas, laika riteņi un bloķējošais baseins visi pieder šim pavedienam. Laukšanas karais ceļš nelieto slēgas un neizdod atomāras komandas.

Augšslāņiem tas sniedz trīs lietas: izveidot un pamodīt uzdevumu, pamodīt uzdevumu atbilstoši galvenajam laikam un pārsniegt bloķējošos izsaukumus pavedieniem ārpus kodola. Pabeigšanas notikumi tiek piegādāti no izsauceša vadītāja, tāpēc tas pats kodols strādā gan reālos platformas vadītājos, gan tīri atmiņā balstītos deterministiskos testu backendos.

## Veiktspējas izvērtēšana

${ ./bench.md }

## Galvenās īpašības

- Nobīdīta atsauces skaitīšana: 56 baitu uzdevuma galva īpašnieka pavedienā izmanto parasto skaitītāju; tikai starpkodolu klonētie pamodinātāji izmanto attālās skaitīšanas ceļu; lokālā pamodināšana, klonēšana un atbrīvošana ir parastas lasīšanas-rakstīšanas operācijas.
- Lapu sadalīta uzdevumu spragā: piecas izmēra klases no 128 līdz 2048 baitiem, līdzinātas pēc 16 baitu, izgrieztas blokos no 16 KiB lapām. Katrs kodols kešatmiņā glabā brīvos blokus; atvasināšanas un pabeigšanas karais ceļš nelieto atomāras komandas, un adreses uzdevuma dzīves laikā nemainās. Kad visi lapas bloki tiek atgriezti, lapa tieši nodod globālajam sadalītājam; izmēra klase, kura viens 1 Hz takts periods nav izmantota, izskalo kešatmiņas blokus atpakaļ lapā, tāpēc brīvi kodoli ilgu laiku neuzglabā atmiņu. Līdzināšanas prasības, kas pārsniedz 16 baitus, `future` atpakaļizvērš uz neatkarīgu kaudzes sadalīšanu.
- Nulle atomāru saknes modināšana: `block_on` saknes `future` modinātājs ievieto atsauces skaitītāju un modināšanas biti īpašnieka pavediena parastos šūnās; vietējā modināšana, klonēšana un atbrīvošana nelieto atomāras komandas. Tikai klonēts citam pavedienam modinātājs tiek paaugstināts līdz spēcīgai atsaucei un paziņo cīku caur atomāriem laukiem. Starpkodolu modināšana tiek izsuta caur vienu slēgu brīvu ābola spragā; katrai modināšanai vairs netiek lietota slēga. Saņemot izslēgšanas signālu, vispirms gaida, kamēr ceļā esošie starpkodolu signāli iziet, tad atlikušās vietējās atsauces pārvērš par spēcīgo atsauces skaitītāju; vēlu modinātājus atgriež pēdējais pavediens, kas tos atbrīvo.
- Viena ienākšana ciklā: izpildītājs katrā ritā veic tikai vienu konteksta ienākšanu; modināšanas čekas, laika virzīšana un uzdevumu piedziņš lieto kopīgi to pašu ienākas stāvokli. Rits bez saskaitītājiem katrā 64 ritu takts lēni paraugus atgriež pulksteni; brīvs vai tīri vietējs cikls vairs katrā ritā nelaso pulksteni.
- Tālu galu modināšanas virzīts adaptīvais spins: tikai tad, kad tiešām starpkodolu atpakaļplūsmas čekas, vai saknes `future` konstatē tālu galu modināšanu, palīg budžets tiek iestats uz `SHORT_SPIN_CNT`; katrā spinā, ja darbs netiek sagaidīts, tas samazina par pusi. Tīrs vienkodola I/O cikls tāpēc pirms kodola gaidīšanas veic nulle spinu, un tālu galu ražotāja sprādzienā spēj saukt nākamo modināšanu tieši pēc tam.
- Uzdevumi nesatur atsauces: uzdevumi, kas atvasināti caur kodola kontekstu, reģistrē tikai konteksta numuru, ienākošās kastes rādītāju un paaudzi; izveidē un atbrīvošanā katrā reizi viena atsauce mazāk. Starpkodolu čekas tieši nonāk šajā ienākošajā kastē; vairs neskenē globālo reģistru. Ienākošā kaste tiek atjaunota pēc paaudzes; beidzoties derīguma termiņā čekas atgriežas sūtajam, tāpēc vēlu modinātāji neraksta jaunā kontekstā.
- Nulles allokācijas gatavības rinda: 2 KB fiksēts gredzens pastāvīgi atrodas L1 kešatmiņā; papildus viena pēdējā pamodināta slotu un ieplūstošs pārpilnības saistītais saraksts, kas atkārtoti izmanto uzdevuma galvas laukus; pēc krītes rinda atgriežas pie fiksēta aizņemtuma.
- Konstanta laika plānošana: četru līmeņu 64 slotu bitu kartes laika rats kopā aizņem 4 KB; nākamais termiņš tiek aprēķināts vienā solī, rotējot bitu karti un skaitot pēdējos nullīšus, visi tukšie sloti tiek izlaisti; pieejams arī neatkarīgs `TimerSlot`, ko var pārlādēt un atcelt uz vietas. `with_tick_ns` ļauj mainīt soļus uz 250 µs vai
- Maigā sienu pulkstenis un atmodināšanas ķēsi: `now_ns` / `now_ms` nolasā monotonā pulksteņa vērtības no izpildītāja kešatmiņas katrā ciklā, savukārt `wall_clock_us` / `wall_clock_ms` izmanto maigu kalibrēšanu, lai izvairītos no biežiem `clock_gettime` sistēmas izsaukumiem; `register_wake_hook` ļauj savienojumu baseinam vai stāvokļu automātam reģistrēt zemas izmaksas atgriešanās funkcijas pēc kodola atmodināšanas, sadalot tos paaudzēs.
- Svērtu grupu plānošana: palīglīmeņa plānošanas grupas izvēlas optimālo pēc minimālā skalētā virtuālā darba laika; kvotu pārveidošanai izmanto iepriekš aprēķinātus fiksētā komata apgrieztos skaitļus — pietiek ar vienu reizināšanas-summēšanas un vienu pa labi nobīdes operāciju, vairs neveicot veselo skaitļu dalīšanu; katras apsekošanas laikā maksu aprēķina pēc sienu pulksteņa starpības, un vienas maksas aprēķina augšējo robežu nosaka kooperatīvais laika šķēlums — kodola pavediena operētājsistēmas izraisītais pārtraukums netiek pieskaitīts pārtraukto grupu bilancei; patiesa bloķēšana funkcijā `poll` tiek pieskaitīta arī tikai kā viens laika šķēlums, jo tā jau izlieto visu kodolu, un bloķētajiem uzdevumiem pēc būtības būtu jāiet bloķēšanas baseinā; kodoli, kas nekad nav izmantojuši palīglīmeņa grupas, pilnībā izlaiž neaktivitātes atiestatīšanu.
- Brīvās atmiņas atgriešana: 1 Hz atgriešanas ābols seko ciklam; spragu tabulas, bufera baseini vai piedziņš var izmantot to, lai atgrieztu brīvu fizisko atmiņu, bez specializēta saskaitītāja uzdevuma. Āboli tiek glabāti blīvā spragu tabulā ar paaudzes numuriem; reģistrācijas atcelšana un dzīvības pārbaude ir konstantā laikā, takts kadri lieto kopīgu buferi, un stabilā darbībā vairs nesadala atmiņu. Uzdevumu spragu tabulas brīvās izmēra klases arī ir piesaistītas šim taktam, un tikai tad, kad tiešām ir kešatmiņas bloki, nākamā atgriešana iekļauj palīg augšējā robežā.
- Mēma bloķējošā baseina palaišana: darba pavediens tiek izveidots tikai ar pirmo bloķējošo uzdevumu; pēc brīvā laika izbeigšanās pavediens pats beidzas; kodoli, kas nelieto bloķējošo spēju, atstāj bez atliekām pavedieniem. Rezultāts tiek atgriezts caur slēgu brīvu vienvērtības kanālu; gaidītājs, pārbaudot, nelieto slēgas, un atcelšana un baseina aizvēršana tiek pārvērstas skaidrās kļūdās.
- Kārtīga slēgšana: izpildītājs vispirms aizver saknes pamodināšanu, tad atceļ aktīvos uzdevumus, notīra laika ripu, apvieno darba pavedienus un visbeidzot atbrīvo vadītāju; aizkavēta pamodināšana trāpa tikai jau aizvērtajam signālam.
- `no_std` + `alloc` divceļu: noklusējuma `std` īpašība sniedz sistēmas pulksteni, bloķējošo pavedienu baseinu un standarta bibliotēkas kļūdu pārveidošanu; izslēdzot noklusējuma īpašības, laukšanas kodols, laika ritenis un čekas ienākošā kaste pilnībā tiek kompilēti, vietējais stāvoklis tiek pārnests vienuificētā spragu saskarnē; kailmašīnas platformas var reģistrēt "pašreizējā kodola numurs + katram kodolam spragām rādītājs" atpakaļsaukumu ar `register_bare_tls_hook`; ja nav reģistrēts, izmanto kodola 0 iebūvēto statisko spragu.

## Failu izkārtojums

- `src/lib.rs`: pakotnes līmeņa pārskats un publisko saskarņu eksportēšana.
- `src/task/`: uzdevumu galvenes, nobīdītā atsauce uz skaitītāju, stāvokļu automāts un jēli uzdevumu rokturi.
- `src/slab.rs`: koda kodola izmēra klases uzdevumu spraugu kešatmiņas, 16 KiB lapu sadalīšana blokos un atgūšana lapu līmenī.
- `src/tls.rs`: kodolam lokālu stāvokļu vienotas spraugas, saimniekpavedienu lokālie dati un jēlmašīnas spraugu atgriešanās funkcijas.
- `src/cold_mutex.rs`: aukstā ceļa savstarpējā izslēgšana: saimniekpavediena `Mutex` vai jēlmašīnas viena baita pašgriešanās slēdzene.
- `src/portable.rs`: panikas savākšana, atsauce skaitītāja pārplūšanas izraisīta izbeigšanās un atdošanas atkārtota mēģināšana.
- `src/waker.rs`: divceļu atmodināšanas tabula, aizņēmuma atmodinātāji un starpkodolu biļešu ienākošais kaste.
- `src/queue/`: gatavības gredzens, pārplūdes savienotais saraksts, kooperatīvais budžets un kodola konteksts.
- `src/timer/`: laika rats, miega un laika pagāšanas primatīvi, periodiskā laika noteikšana un atgūšanas ķēsi.
- `src/blocking.rs`: pēc pieprasījuma izveidots un neaktivitātes gadījumā izbeidzamais bloķēšanas pavedienu baseins (tikai `std`).
- `src/exec/`: izpildītāja cikls, sistēmas pulkstenis un slēgšanas secība.
- `src/join.rs`: uzdevumu savienošanas rokturi un rezultātu paplašinājumi.
- `src/comb.rs`: nulles atmiņas piešķiršanas `join`, `try_join`, `select` un `Either`.
- `src/error.rs`: uzdevumu neveiksmes iemesli.
- `examples/exec_loop.rs`: pilnīgs demonstrējums: uzdevumu atvasināšana, atdošana, laika noteikšana, bloķēšana un tīrīšana slēgšanas laikā.

## Lietošana un saskarnes

```rust
//! Deterministiskā aizmugurējā moduļa vadīta `Executor`: atvasina uzdevumus,
//! sadarbojas piešķiršanā, gaida `sleep`, `interval` un `timeout`, atbrīvo
//! bloķējošu slēgtu formulu, pievieno 1 Hz atgriešanas ābolu, un demonstrē izpildītāja iznīcināšanas
//! laikā aizmugurējo uzdevumu atcelšanu.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Skaita saņemto atgriešanas takto skaitu.
struct TickHook {
  /// Saņemto taktu skaits.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Iestata karogu, kad tas turētā `future` tiek izmests.
struct DropProbe {
  /// Karoga, kas kopā ar galveno pavedienu.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrācijas vāktā vērtība.
struct Summary {
  /// Atvasināta uzdevuma izvads, lasīts caur `JoinResultExt`.
  joined: u32,
  /// Caurs brīvu ieejas punktu atvasināta uzdevuma izvads.
  nested: u32,
  /// Atbrīvotā bloķējošā slēgta formulas izvads.
  offloaded: u32,
  /// Atgriešanas taktu skaits saknes `future` gulēšanas laikā.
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
    // Atvasinātais uzdevums trīs reizes piešķir pirms izveidot vērtību.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Brīvais ieejas punkts norāda šī pavediena ienākas kontekstu.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloķējošā slēgtā formula darbojas ārpus kodola un atgriež rezultātu caur ciklu.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Viens takts katru periodu, nodrošināts ar to pašu 4 KB laika riteņa.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Iekšējais `sleep` pārsniedz noslēguma laiku, tāpēc sacensība vispirms beidzas.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Atceltais uzdevums ziņo par atcelšanu, nevis atgriež vērtību.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulēts pulkstenis pārkāpj intervālu, un 1 Hz ābols tiek aktivizēts.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Aizmugurējo uzdevumu palīg ir šeit; izpildītāja izmestana to atceļ.
    // Izpētes punkts tiek uzņemts `future`, tāpēc nenovērtētais uzdevums to vienmēr izmet.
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

Pilnu paraugu skatīt `examples/exec_loop.rs`; tas darbojas deterministiskā testu backendā.

## Saskarnes

### Izpildītājs

`Executor<D, C = SystemClock>` ir `ExecutorWithClock<D, C>` sinonīms `std` kontekstā, kas apvieno vienu kodola kontekstu ar vienu piedziņi; kailmašīnai nav sistēmas pulksteņa, tāpēc `Executor<D, C>` jānorāda pulksteņa tips ekspliciti. Viena ģenerisko struktūra nes abus būvējumus; cikls un izslēgšanas secība tiek rakstīta tikai vienu reizi.

- `new`, `with_driver_clock`, `with_clock`: konstruē ar sistēmas pulksteni, piedziņa paša pulksteni vai jebkuru pulksteni; `new` pieejams tikai `std` kontekstā.
- `driver`, `ctx`, `local_wake`, `enter`: iegūt vadītāju, kodola kontekstu, cilpas pamodināšanas roka vai ienākt kontekstā.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: atvasina uzdevumu, iesniedz bloķējošu slēgtu formulu, iestata baseina konfigurāciju pirms tā izveidošanas; pēdējie divi eksistē tikai `std` kontekstā.
- `set_poll_budget`, `poll_budget`: ieraksta vai nolasīt pārbaudes budžetu; `PollBudget` ietver sadarbošos uzdevumu budžetu un lietotāja stāvokļa aktīvo pārbaudes budžetu; `from_mode` kartē `PollMode::BusyPoll` uz ne lielāku par 50 µs spina logu, pārējie gaidīšanas strategie saglabā pārtraukumu budžetu.
- `register_reclaim`, `unregister_reclaim`: pievienot vai noņemt 1 Hz atgriešanas āķi.
- `block_on`: piedzina saknes `future`. Katrā ritā vispirms iztīra starpkodolu čekas, virza laika riteņa un atgriešanas taktu, izpilda vienu sadarbošanās budžetu; vienkodola ārais ceļš tieši ienāk nākamā rita, ja vietējā rinda, gaidāmajās čekās vai saknes modināšanā ir darbs; tikai tad, ja visas trīs ir tukšas, gaida. Bez saskaitītājiem un, ja piedziņa `has_dirty_reclaim()` ir falsa, pārsūta `None` bez gala gaidīšanas; citādi ar ierobežotu gaidīšanu pēc tuvisākā noslēguma laika. Vietējās tukšās rindas pārbaude nolasīt tikai garuma skaitītāju, neskenē gatavības apli. Ja laika ritenim nav noslēguma laiku, nav atgriešanas ābolu un piedziņa nav netīra, rits izlaiž pulksteņa nolasīšanu; nolasījums paliek iepriekšējā virzīšanas punktā. Pēc tam pievienotie relatīvie noslēguma laiki un periodiskie takti vispirms atsvaidza šo nolasījumu ar pulksteni, tad izsaka to absolūtā laikā. Atkārtota ienākšana pašā piedziņa `future` tieši dala kļūdu.
- Implementē `Clock` un `LocalSpawn`; destruktors fiksētā secībā aizver signālu, atceļ uzdevumus, apvieno darba pavedienus un atbrīvo vadītāju.

`SystemClock` izmanto `Instant` kā izvirzīšanās punktu; nolasījums ir monotoni nanosekundes, izslēdzot sistēmas guļans laiku; pieejams tikai `std` kontekstā. Kailmašīnā saucējs pārsūta savu `Clock` caur `with_clock`.

### Kodola konteksts un uzdevumi

`CoreContext` satur gatavības rindu, aktīvo uzdevumu tabulu, laika ripu, starpkodolu biļešu ienākošo pasta kastīti un bloķējošo bāku.

- `new`, `with_now_ns`: izveido no nulles vai no dotā nolasījuma.
- `enter`: ienāk kontekstā, līdz sargs tiek destruēts; `spawn` izveido uzdevumu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izpilda viena sadarbības budžeta kārta, darbojas līdz bezdarbībai vai apstrādā tikai attālās biļetes.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: laika līnijas virzīšana un vaicāšana; `next_deadline_ns` nolasīt kešatmiņu, kas tiek atsvaidzota katru reizi, kad tiek pievienots, atcelts vai virzīts; pats vaicājums neaizrodz laika riteņa.
- `next_slab_reclaim_ns`: uzdevumu spragu brīvās atgriešanas nākamais 1 Hz takts; atgriežas tikai tad, ja ir kešatmiņas bloki.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` pastāv tikai `std` režīmā.

Gatavības rindu vada `CoreContext::drive_budget` un `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` un `clear` ir crate iekšējas izkārtojuma detaļas. `drive_budget` atgriež `DriveStat { polled, has_more }`. `COOP_BUDGET` ir publiskais kooperatīvais budžets; gredzena ietilpība, LIFO secīgas izņemšanas augšējā robeža un fiksētā forma ir crate iekšēji izkārtojuma konstanti, kuras ārpusē neizsauc ar nosaukumiem.

`spawn_local` un `try_spawn_local` atvasina uzdevumus uz pašu ienākušo kontekstu; `yield_now` piešķir vienu reizi un nodod pārkārtošanu FIFO galam. `RawTask` nodrošina uzdevuma laukšanu, atcelšanu, modināšanu un savienošanu; `TaskSched` ir uzdevuma nesamais plānotāja līgums; `TaskHdr` ir fikss 56 baitu uzdevuma virsraksts; `current_owner_id` atgriež paša pavediena īpašnieka numuru.

Gaidīšanas `JoinHandle<T>` sapīšanas uzdevums tiek izkļauts uz FIFO galu, nevis uz tuvākā modināšanas spragu: tikko pabeigtu viena līmeņa uzdevumi parasti beidzas tajā pašā ritā, un sapīšanas puses atbrīvošana to vienkārši atkal nobloķē. `JoinHandle<T>` realizē `Future<Output = ExecResult<T>>`; `std` kontekstā šis sinonīms ir `io::Result<T>`, kailmašā tas ir atmiņai neatkarīgs `hio_trait::IoResult<T>`; nodrošina `is_finished`, `cancel`, `detach` un `abort`. `JoinResultExt` sniedz `exec_error`, `is_cancelled`, `is_panicked` un `unwrap_or_cancel` rezultātā, ļaujot atcelšanu un paniku apstrādāt atsevišķi.

### Sinhronizācija

`TimerWheel` ir četru līmeņu bitu karte laika rats; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` un `next_deadline_ns` aptver piesaistīšanu, atcelšanu, pārejošanu un vaicājumus; `SLOT_CNT` un `WHEEL_SPAN` ir crate iekšējas izkārtojuma konstantes, `NS_PER_TICK` ir publiskais noklusētais soļa izmērs, `NS_PER_TICK_NZ` ir tā `NonZeroU64` forma, ko izmanto soļa konstruktori; `tick_ns` un `span_ns` norāda darbības laika soli un izteicamo maksimālo ilgumu. `WHEEL_SPAN` vienmēr tiek skaitīts soļos (2²⁣⁴ sitieni), tādēļ `span_ns = WHEEL_SPAN × tick_ns`: noklusētie 1 ms ir aptuveni 4,7 stundas, 250 µs — aptuveni 70 minūtes, 125 µs — aptuveni 35 minūtes.

`sleep` un `sleep_until` atgriež iebūvēta `TimerNode` `Sleep`, nesadala atmiņu; viens tiek inicializēts viļus vietā pirmajā novērtējumā, tāpēc iekšējais `future`, kas jau ir gatavs, un `Timeout`, kas nekad netiek novērtēts, raksta tikai noslēguma laika aprakstu, neizveido vienu; `node` atgriež `None` pirms tā pirmā novērtēšanas. `timeout` un `timeout_at` atgriež `Timeout<F>`, noilgums ziņo `Elapsed`; `interval` atgriež `Interval`, `tick` virza periodiski, izlaižot atpalikušos taktus. `Deadline` pieņem `Instant` (tikai `std`) vai nanosekunžu nolasījumu.

`register_reclaim`, `try_register_reclaim` un `unregister_reclaim` pārvalda 1 Hz atgūšanas ķēses, kas tiek pievienotas kontekstam, ar periodu `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ziņo par viena pārejošanas kārta aktivizēto mezglu un izpildīto ķešu skaitu. Reģistrācija notiek tajā kontekstā, kurā notiek izsaukums, vai `Executor`/`CoreContext` nosauktajā kontekstā; atgrieztā `ReclaimId` reģistrē saimniekkontekstu un ar paaudzi saistīto spraugas atslēgu un ir `!Send`: atreģistrācija pārbauda tikai saimniekkontekstu neatkarīgi no tā, kurš konteksts pašlaik ir ievākts; pēc saimniekkonteksta iznīcināšanas atgriež `false`.

`WeakReclaim<T>` reģistrē pēc `Rc<T>` samazināšanas līdz vājai atsaucei; atgūšanas ritms nepagarina īpašnieka mūžu: katrs ritms mēģina paaugstināt tikai vienu reizi, ja īpašnieks jau atbrīvots, tas kļūst par tukšu operāciju; gan `is_alive`, gan `has_reclaim` atgriež `false`, un darblessas cikls, balstoties uz to, bezgala apstājas. `new` ietīno īpašnieku, `is_alive` tieši pārbaža dzīvotspēju.

### Bloķējošā bāka

Bloķējošais baseins pilnībā atrodas `std` īpašībā. `BlockingPool` izveido pirmo darba pavedienu tikai pirmajā `spawn`; pavediens, kura brīvais laiks pārsniedz `idle_timeout`, pats beidzas.

- `new(cfg)`, `with_wake(cfg, wake)`: veido kopojumu pēc konfigurācijas; otrais piedāvā arī cikla modināšanas avotu.
- `spawn`: iesniedz slēdzeni un atgriež `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: novērot skaitītājus vai aizvērt bāku.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: noklusējuma augšējā robeža `DEFAULT_MAX_THREAD`, noklusējuma brīvais laiks `DEFAULT_IDLE_TIMEOUT`; `worker_init` ir katram darba pavedienam vienu reizi pirms pirmā uzdevuma izpildes ābols; noklusējuma nav, platforma var to izmantot, lai iestatītu energoefektivitātes kodola piesaisti vai aizmugurējā QoS.
- `BlockingHandle` implementē `Future<Output = io::Result<R>>`, nodrošojot `is_finished`, `cancel` un `abort`; rokas pamešana atceļ uzdevumu.
- `spawn_blocking` un `try_spawn_blocking`: iesniedz slēdzeni pašreizēajā ienāktajā kontekstā.

### Starpkodolu pamodināšana un kļūdas

`WakeDrainQueue` ir īpašnieka šķiedras puses biļešu saņemšanas kaste; `set_remote_wake` uzstāda cikla modināšanas avotu; `WakeReturn` ir ražotāja rokturis, kas tiek nodevts tālējai šķiedrai.

Starpkodolu biļetes nonāk tieši uz uzdevuma ierakstā esošā ienākošās kastes norādītāja, neizvietojot ne reģistru, ne slēdzi; ienākošā kaste tiek atkārtoti izmantota pēc paaudzes, un biļetes ar neatbilstošu paaudzi tiek atgrieztas nosūtītājam, tādēļ novēloti atmodinātāji neraksta jaunā kontekstā; konteksta iznīcināšanas brīdī ienākošā kaste atgriežas procesa iekšējā atkārtotas izmantošanas baseinā, nevis tiek atreģistrēta.

`ExecError` atšķir uzdevuma atcelšanu, uzdevuma paniku, izpildītāja trūkumu un izpildītāja aizvēršanu; `std` kontekstā pārvērš `std::io::Error`, kailmašā `hio_trait::IoError`, un konkrētais iemesls tiek kodēts sākotnējā sistēmas koda laukā; `JoinResultExt` tāpēc var atšķirt atcelšanu un paniku. `TaskWakeRef` saglabā 8 baitu nulle atomāru rokasspragu, `TaskHdr` saglabā 56 baitus; abi tiek fiksēti kompilācijas laikā ar `assert_size!`.

## Veiktspējas izmērinājumu sīki

${ ./bench/detail.md }
