# hio_exec

hio vieno branduolio planavimo branduolys. Viena operacinės sistemos gyva užsiima vienu atlikimo branduoliu; užduotys, paruoštosios eilės, laiko ratas ir blokavimo baseinas priklauso tai gyvai. Karštojoje planavimo kelyje užraktais nenaudojama ir atominių instrukcijų neišsiunčiama.

Aukštesniajam sluoksniui jis teikia tris galimybes: kurti ir pažadinti užduotis, pažadinti užduotis pagal terminus ir perduoti blokuojančius iškvietimus už branduolio esančioms gijoms. Užbaigimo įvykius pateikia iškvietėjo tvarkyklė, todėl tas pats branduolys gali veikti tiek su realios platformos tvarkykle, tiek su deterministiniu testavimo posistemiu, veikiančiu tik atmintyje.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės ypatybės

- Šališkas nuorodų skaičiavimas: 56 baitų užduoties antraštėje savininko gijoje naudojamas įprastas skaitliukas, o nuotolinis skaičiavimas taikomas tik tarp branduolių klonuotiems pažadintuvams; vietiniai pažadinimai, klonavimas ir atlaisvinimas atliekami įprastais skaitymais ir rašymais.
- Puslapinės užduočių laidos: penki dydžių lygiai (nuo 128 iki 2048 B) supjaustomi iš 16 KiB puslapių su 16 B pakopa; kiekvienas branduolys kaše saugo laisvus segmentus. Karštojoje derivacijos ir užbaigimo kelyje atominių instrukcijų neišsiunčiama, adresas nekeičiamas, kol užduotis gyva. Visus puslapio segmentus grąžinus, puslapis tiesiogiai perduodamas globaliam skirstytuvui; dydžio lygis, per vieną 1 Hz žingsnį nesenaudotas, taip pat grąžina kašo segmentus atgal į puslapį, todėl laisvas branduolys ilguoju laiku atminties nenešio. „future", kuriam reikia didesnės nei 16 B pakopos, persijungia į atskirą krūvos priskirtį.
- Nulinis atominių šaknies žadinimas: „block_on" šaknies „future" žadintuvas reference skaičių ir žadinimo bitą laiko savininko gyvos paprastoje vietoje; lokalaus žadinimo, klonavimo ir atpalaidavimo metu atominių instrukcijų nebeatliekama. Tik klonuotas į kitą gyvą žadintuvas atnaujinamas į stiprų reference ir per atominius laukus praneša cirkuliui. Tarpu-branduolinis žadinimas siunčiamas per be-uzrakto kabliuko vietą, todėl kiekvieno žadinimo metu užraktas nebesikreipiamas. Uždarymo signalo metu pirmiausia laukiama, kol atliekami tarpu-branduoliniai signalai baigsis, tada likę vietiniai reference perskaičiuojami į stipriųjų reference skaičių, vėluojantį žadintuvą surinks paskutinė jį atpalaidavusi gyva.
- Vienkartinis įėjimo ciklas: vykdytojas kiekviename rate atlieka tik vieną kartą konteksto įėjimą; žadinimo čekiai, laiko stūmimas ir užduoties varymas naudoja tą patį įėjimo būseną. Rate be laikmačio pagal 64 ratų žingsnį atliekamas lėtas laiko surinkimas, todėl laisvi ar tik vietiniai ciklai kiekviename rate laiko nebekviečia.
- Atokio žadinimo varomas adaptatyvus sukimasis: tik kai tikrai tarpu-branduolinis čekis atgal grąžintas arba šaknės „future" pastebėtas atokis žadinimas, sustojimo biudžetas atnaujinamas į „SHORT_SPIN_CNT"; kiekvienas sukimasis, jei darbo nelaukiama, perpus mažinamas. Grynai vieno branduolio I/O ciklas prieš branduolio laukimą nuli sukimasi, o kai atokas gamintojas atlieka sprogimą, sėkmingai sugauti kitą žadinimą iškart po to.
- Užduotys reference nelaiko: per branduolio kontekstą išvestos užduotys fiksuoja tik konteksto numerį, pašto dėžutės rodyklę ir kartą, generavimui ir atpalaidavimui po vieną reference skaičių mažiau; tarpu-branduoliniai čekiai tiesiogiai krenta į tą pašto dėžutę, globalaus registracijos lentelės skenavimas nebeatliekamas. Pašto dėžutės per kartas panaudojamos, pasenusi čekiai grąžinami siuntėjui, todėl vėluojantys žadintuvai į naują kontekstą neužrašo.
- Paskirstymų nereikalaujanti pasiruošusiųjų eilė: 2 KB fiksuotas žiedas nuolat lieka pirmojo lygio podėlyje, taip pat yra vienas paskutinio pažadinimo lizdas ir intruzinis perpildymo susietasis sąrašas, pakartotinai naudojantis užduoties antraštės laukus; apkrovos antplūdžiui nurimus eilė vėl užima fiksuotą vietą.
- Konstantaus laiko laikmatis: keturių lygių 64 lizdų bitų vaizdinio rato laikrodis užima iš viso 4 KB, kitas terminas apskaičiuojamas vienu bitų vaizdinio posūkiu ir galinių nulių skaičiavimu, visi tuščiai lizdai praleidžiami; taip pat teikiamas nepriklausomas `TimerSlot`, kurį galima perkrauti vietoje ir panaikinti. `with_tick_ns` leidžia pakeisti intervalą į 250 µs arba 500 µs, keturių lygių 64 lizdų struktūra ir 4 KB užimta vieta lieka nepakitusios, viso rato galimas laikotarpis sutrumpėja pagal intervalą; subintervalio terminai eina per tikslų nanosekundžių greitąjį kelią, kol terminas nepasibaigęs, sąrašas lieka nepakitęs, o peržengiant lygius visas pasibaigusio termino sąrašas iš naujo paskirstomas vienu kartu, tame pačiame lizde išlaikoma FIFO tvarka. Masinis panaikinimas perskaičiuoja tik pašalinus dabartinę mažiausią reikšmę, išvengiant poskaitinio peržiūrėjimo.
- Tingus sieninis laikrodis ir pažadinimo kabliukai: `now_ns` / `now_ms` skaito kiekvieno rato vykdytojo talpykloje saugomą monotonišką laikrodį, `wall_clock_us` / `wall_clock_ms` naudojant tingų kalibravimą išvengia dažnų `clock_gettime` sisteminių kvietimų; `register_wake_hook` leidžia ryšio baseinui arba būsenos automatu pagal kartotines reikšmes užregistruoti mažos sąnaudos grįžtamuosius skambučius po branduolio pažadinimo grįžimo.
- Svertinis grupių planavimas: pagalbinės planavimo grupės parenkamos pagal mažiausią suskaidytą virtualųjį vykdymo laiką, dalių konversijai taikomi iš anksto apskaičiuoti fiksuotojo kablelio atvirkštiniai skaičiai — apskaitai pakanka vieno daugybos su papildymu ir vieno poslinkio dešinėn, nebereikia sveikųjų skaičių dalybos; kiekvieno apklausos ciklo metu mokestis skaičiuojamas pagal sieninio laikrodžio skirtumą, vienkartinis apskaičiavimas ribojamas bendradarbiavimo supjaustymo dydžiu; branduolio gijų, kurias perima operacinė sistema, laikas neįskaitomas į perimamą grupę; tikras blokavimas `poll` viduje taip pat įskaitomas tik kaip vienas supjaustymas, nes jis jau užima visą branduolį, o blokuojamos užduotys turėtų būti perduotos blokavimo baseinui; branduoliai, kurie niekada nenaudojo pagalbinės grupės, visiškai praleidžia tuščios būsenos atstatymą.
- Laisvos atminties surinkimas: 1 Hz surinkimo kabliukas stumiamas kartu su cirkliu; laidos lentelė, buferių baseinas ar pavaras tuo galimi grąžinti laisvą fizinių atmintį be specialaus laikmačio užduoties; kabliukas laikomas kartomis aprašytoje tankio laidos lentelėje, registracijos ir gyvumo tikrinimo laikas pastovus, žingsnio snapshot dalijasi tuo pačiu bufferiu, stabiliai dirbant daugiau nebeskuria; užduočių laidos lentelės laisvos dydžio lygiai taip pat prikaldo prie to paties žingsnio ir tik kai tikrai yra kašo segmentai, kitas surinkimo laikas įtraukiamas į sustojimo viršutinę ribą.
- Lėtas blokavimo baseino paleidimas: pirmoji blokavimo užduotis sukuria darbo gyvą, po laisvo laiko galiojimo pabaigos gyva pati išeina; branduoliai, nenaudojantys blokavimo, liekančių gyvų neturi; rezultatai grąžinami per be-uzrakto vienos reikšmės kanalą, lauktojas apžiūrėjant be užrakto, anulavimas ir baseino uždarymas konvertuojami į aiškias klaidas.
- Kontroliuojamas išjungimas: vykdytojas pirmiausia uždaro šakninį pažadinimą, tada atšaukia aktyvias užduotis, išvalo laiko ratą, palaukia darbo gijų užbaigimo ir tik galiausiai atlaisvina tvarkyklę; pavėluoti pažadinimai pataiko tik į jau uždarytą signalą.
- „no_std" + „alloc" dviejų kelių: numatytoji „std" savybė teikia sistemos laikrodį, blokavimo gyvų baseiną ir standartinės bibliotekos klaidų konversiją; išjungus numatytas savybes, planavimo branduolys, laiko ratas ir čekių pašto dėžutė pilnai kompiliuojami; vietinė būsena perkeliama į vieną bendrą laidojimo sąsają; švariame platformoje „register_bare_tls_hook" galima registrą „esamą branduolio numerį + per branduolį laido rodyklę" atšaukimą, neregistruojant – grįžta į 0 branduolio įterptą statinę laidojimo vietą.

## Failų išdėstymas

- `src/lib.rs`: paketo lygmens apžvalga ir viešų sąsajų eksportavimas.
- `src/task/`: užduočių galvutės, poslinkio nuorodų skaičiavimas, būsenos automatai ir pradiniai užduočių rankenos.
- `src/slab.rs`: kiekvieno branduolio dydžio klasės užduočių lizdų talpyklos, 16 KiB puslapių skaidymas ir puslapių lygmens atkūrimas.
- `src/tls.rs`: branduoliui vietos būsenos vieninteliai lizdai, priimančiosios gijos vietiniai duomenys ir tiesioginio mašinos lizdų grįžtamieji skambučiai.
- `src/cold_mutex.rs`: šaltojo kelio tarpusavio išskyrimas: priimančiosios `Mutex` arba tiesioginio mašinos vieno baito saviukimo spyna.
- `src/portable.rs`: panikos suvedimas į taiką, nuorodų skaičiaus perpildymo nutraukimas ir pasitraukimo grąžinimas.
- `src/waker.rs`: dviejų kelių pažadinimo lentelė, pasiskolinti pažadintojai ir tarpbranduoliniai bilietų pašto dėžutės.
- `src/queue/`: paruoštų eilės ratas, perpildymo sąrašas, bendradarbiavimo biudžetas ir branduolio kontekstas.
- `src/timer/`: laikas ratas, miego ir laukimo termino primityvai, periodinis laikmatis ir atkūrimo kabliukai.
- `src/blocking.rs`: pagal poreikį kuriamas, tuščios būsenos išeinantis blokuojamų gijų baseinas (tik `std`).
- `src/exec/`: vykdytojo ciklas, sistemos laikrodis ir uždarymo tvarka.
- `src/join.rs`: užduočių prijungimo rankenos ir rezultatų plėtra.
- `src/comb.rs`: nulinio paskirstymo `join`, `try_join`, `select` ir `Either`.
- `src/error.rs`: užduočių nesėkmės priežastys.
- `examples/exec_loop.rs`: išsamus demonstravimas: išvestinių užduočių paleidimas, pasitraukimas, laikmatis, blokavimas ir valymas uždarymo metu.

## Naudojimas ir sąsajos

```rust
//! Deterministiniame mock pavarde varomas `Executor`: užduočių derivacija,
//! bendradarbiško praleidimas, laukimas `sleep`, `interval` ir `timeout`, atkrovi
//! blokavimo uždarosio, 1 Hz surinkimo kabliuko registracija, bei demonstracija
//! kaip vykdytojo ištrijimo metu foninės užduotys anuluojamos.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Skaito gautų surinkimo žingsnių kiekį.
struct TickHook {
  /// Gautų žingsnių skaičius.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Laiko jį, kai „future" apleistas, nustato ženkliuką.
struct DropProbe {
  /// Ženkliukas, dalinamas su pagrindine gyva.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstracijos surenkamos reikšmės.
struct Summary {
  /// Derivuotos užduoties išvestis, perskaityta per `JoinResultExt`.
  joined: u32,
  /// Per laisvą įėjimą derivuotos užduoties išvestis.
  nested: u32,
  /// Atkrovi blokavimo uždarosio išvestis.
  offloaded: u32,
  /// Šaknės „future" miego metu gautų surinkimo žingsnių skaičius.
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
    // Derivuota užduotis prieš išvesties pagamimą tris kartus praleidžia.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Laisvas įėjimas rodo į šios gyvos įėjimo kontekstą.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokavimo uždaras branduolio išorėje vykdomas, rezultatas grąžinamas per ciklą.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Kiekvienas ciklas vienas žingsnis, tie patys 4 KB laiko ratas teikia.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Vidinis „sleep" viršija galiojimo laiką, todėl lenktynės pirmiausia baigiamos per terminą.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Anuliuota užduotis praneša apie anulavimą, o ne grąžinamą reikšmę.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simuliacinio laikrodžio perėjus per intervalą, 1 Hz kabliukas traukiamas.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Foninė užduotis sustingdžiuoja čia; vykdytojo palikimas ją anuliuoja.
    // Probe „future" sugavus, nepatiktą užduotį vis tiek paleis.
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

Išsamią demonstraciją, vykdomą deterministiniame testavimo posistemyje, žr. `examples/exec_loop.rs`.

## Sąsajos

### Vykdytojas

„Executor<D, C = SystemClock>" yra „ExecutorWithClock<D, C>" alias „std" aplinkoje, sujungiantis branduolio kontekstą su pavaža; švariame platformoje sistemos laikrodžio nėra, todėl „Executor<D, C>" turi explicitai nurodyti laikrodžio tipą. Viena bendroji struktūra vienu metu aptveria abu tipus, ciklas ir uždarymo tvarka rašomi tik kartą.

- „new", „with_driver_clock", „with_clock": sukuriamos atitinkamai su sistemos laikrodžiu, pavaros savuoju laikrodžiu arba bet kuriuo laikrodžiu; „new" prieinama tik „std" aplinkoje.
- `driver`, `ctx`, `local_wake`, `enter`: atitinkamai grąžina tvarkyklę, branduolio kontekstą, ciklo pažadinimo rankenėlę arba įžengia į kontekstą.
- „spawn", „spawn_blocking", „set_blocking_cfg": derivuoti užduotį, pateikti blokavimo uždarą, prieš baseino sukūrimui nustatyti jo konfigūraciją; paskutiniai du egzistuoja tik „std" aplinkoje.
- „set_poll_budget", „poll_budget": įdiegti arba perskaityti apžiūros biudžetą; „PollBudget" skirstoma į bendradarbiškų užduočių biudžetą ir vartotojo režimo besilaikančio apžiūros biudžetą, „from_mode" atvaizduoja „PollMode::BusyPoll" į ne daugiau kaip 50 µs sukinio langą, kitos laukimo strategijos išlaiko nutraukimo biudžetą.
- `register_reclaim`, `unregister_reclaim`: prideda arba pašalina 1 Hz atgavimo kabliukus.
- „block_on": varomas šaknies „future". Kiekviename rate pirmiausia išvalomi tarpu-branduoliniai čekiai, stumiamas laiko ratas ir surinkimo žingsnis, atliekamas vienas bendradarbiškumo biudžetas; vieno branduolio greitas kelias, kai vietinė eilė, laukiantys čekiai arba šaknies žadinimas dar turi darbo, tiesiog perkelia į kitą ratą, tik visoms trim buvus tuščias – laukia. Be laiko ir kai pavaros „has_dirty_reclaim()" yra „false", perduodama „None" neišeinančiai blokavimui, kitaip laukiama ribotai pagal artimiausią terminą. Vietinės tuščios eilės patikra skaito tik ilgio skaičių, paruoštojo žiedo neskenuoja. Laiko rato rate be terminų, be surinkimo kabliuko ir kai pavaža nešvari – praleidžiamas laiko skaitymas, skaitymas lieka paskutinio stūmimo vietoje; vėliau prijungti santykiniai terminai ir cikliniai žingsniai pirmiausia per laikrodį atnaujina tą skaitymą, tada išverčia į absoliutų laiką. Savos pavaros „future" viduje reentrantinis kvietimas baigiamas tiesiogine klaida.
- Įgyvendina `Clock` ir `LocalSpawn`; naikinimo metu fiksuota tvarka uždaromas signalas, atšaukiamos užduotys, laukiama darbo gijų užbaigimo ir atlaisvinama tvarkyklė.

„SystemClock" su „Instant" kaip pradžia, skaitymas vieningais nanosekundėmis, neįskaičiuojant sistemos miego laiko, teikiamas tik „std" aplinkoje. Švariame platformoje kvietėjas per „with_clock" perduoda savo „Clock".

### Branduolio kontekstas ir užduotys

`CoreContext` valdo pasiruošusiųjų eilę, aktyvių užduočių lentelę, laiko ratą, tarpbranduolinių kvitų gautųjų dėžutę ir blokavimo telkinį.

- `new`, `with_now_ns`: sukuria kontekstą su nuliniu arba nurodytu laiko rodmeniu.
- `enter`: įžengia į kontekstą ir lieka jame, kol sunaikinamas sargybinis objektas; `spawn` sukuria užduotį.
- `drive_budget`, `drive_until_idle`, `drain_remote`: vykdo vieną kooperatyvinio biudžeto ratą, dirba iki neveiklumo arba apdoroja tik nuotolinius kvitus.
- „advance_time", „now_ns", „next_deadline_ns", „next_wakeup_ns", „set_clock_anchor": laiko linijos stūmimas ir užklausos; „next_deadline_ns" skaitymas atnaujinto kašo, kiekvieną kartą prijungus, atšaukus ar stūmiant; pati užklausa laiko rato nenuskolinėja.
- „next_slab_reclaim_ns": kitas 1 Hz žingsnis užduočių laido laisvumo surinkimui, grąžinamas tik kai yra kašo segmentų.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` egzistuoja tik naudojant `std`.

Paruoštų eilę valdo `CoreContext::drive_budget` ir `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ir `clear` yra kodo rinkinio vidinės išdėstymo detalės. `drive_budget` grąžina `DriveStat { polled, has_more }`. `COOP_BUDGET` yra viešas bendradarbiavimo biudžetas; žiedo talpa, LIFO nuoseklių paėmimų riba ir fiksuota forma yra kodo rinkinio vidiniai išdėstymo konstantai, kurie nėra pavadinami iš išorės.

„spawn_local" ir „try_spawn_local" derivuoja užduotį į dabartinį įėjimo kontekstą, „yield_now" praleidžia kartą ir perkėlimą perduoda FIFO gale. „RawTask" teikia užduoties planavimą, anulavimą, žadinimą ir sujungimą; „TaskSched" yra su užduotimi nešamas planuotojo kontraktas, „TaskHdr" yra fiksuotas 56 baitų užduoties antraštė, „current_owner_id" grąžina dabartinės gyvos savininko numerį.

Laukiančią „JoinHandle<T>" sujungimo užduotį baigimo pranešimas išdėsto į FIFO galą, o ne į artimiausią žadinimo vietą: tik ką baigtos užduoties vieningojo lygio užduotys paprastai baigiasi tame pat rate, pirmiau paleidus sujungimo pusę tik dar kartą ją blokavo. „JoinHandle<T>" įgyvendina „Future<Output = ExecResult<T>>"; „std" aplinkoje šis alias yra „io::Result<T>", švariame platformoje – nesusijęs su priskirtimis „hio_trait::IoResult<T>"; teikia „is_finished", „cancel", „detach" ir „abort". „JoinResultExt" rezultate teikia „exec_error", „is_cancelled", „is_panicked" ir „unwrap_or_cancel", leidžiant anulavimą ir paniką atskirti.

### Laikmačiai

`TimerWheel` yra keturių lygių bitų vaizdinio rato laikmatis; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` apima prijungimą, atšaukimą, pažengimą ir užklausas; `SLOT_CNT` ir `WHEEL_SPAN` yra kodo rinkinio vidiniai išdėstymo konstantai, `NS_PER_TICK` yra viešas numatytasis intervalas, o `NS_PER_TICK_NZ` — jo `NonZeroU64` forma, naudojama intervalo konstruktoriui; `tick_ns` ir `span_ns` praneša apie veikimo momento intervalą ir ilgiausią galimą laikotarpį. `WHEEL_SPAN` visada skaičiuojamas intervalais (2²⁴ kartų), todėl `span_ns = WHEEL_SPAN × tick_ns`: numatytasis 1 ms atitinka maždaug 4,7 valandos, 250 µs — maždaug 70 minučių, o 125 µs — maždaug 35 minutes.

„sleep" ir „sleep_until" grąžina „Sleep" su integruotu „TimerNode", atminties neskirsto; mazgas pirmos apžiūros metu inicializuojamas vietoje, todėl, kai vidinis „future" jau paruoštas ir niekada neapžiūrimas „Timeout" rašo tik galiojimo laiko aprašymą, mazgo nesukuria, „node" prieš pirmą apžiūrą grąžina „None". „timeout" ir „timeout_at" grąžina „Timeout<F>", viršijimas pranešamas „Elapsed"; „interval" grąžina „Interval", „tick" stumia pagal ciklą ir peršoka kauptus žingsnius. „Deadline" priima „Instant" (tik „std") arba nanosekundžių skaitymą.

`register_reclaim`, `try_register_reclaim` ir `unregister_reclaim` valdo 1 Hz atkūrimo kabliukus, patenkančius į kontekstą, kurių periodas yra `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` praneša apie vieno pažengimo metu suaktyvintų mazgų ir atliktų kabliukų skaičių. Registracija atliekama kontekste, kuriame vyksta kvietimas, arba `Executor`/`CoreContext` pavadinamame kontekste; grąžinamas `ReclaimId` fiksuoja priklausomą kontekstą ir su kartotine reikšme susietą lizdo raktą, be to, jis yra `!Send`: atšaukimas tikrina tik priklausomą kontekstą ir nepriklauso nuo to, kuris kontekstas šiuo metu aktyvus; sunaikinus priklausomą kontekstą, grąžinama `false`.

`WeakReclaim<T>` registruoja nusileidus `Rc<T>` į silpną nurodymą; atkūrimo taktas nepratęsia savininko gyvavimo: kiekviename takte bandomas atlikti tik vienas atnaujinimas, kai savininkas jau paleistas, tai tampa tuščiu veiksmu, `is_alive` ir `has_reclaim` abu grąžina `false`, o tuščio ciklo laukimas pagal tai sustingsta amžinai. `new` apsupina savininką, `is_alive` tiesiogiai tikrina gyvybingumą.

### Blokavimo telkinys

Blokavimo baseinas bendruoju yra „std" savybės po. „BlockingPool" pirmą darbo gyvą sukuria tik pirmojo „spawn" metu; gyva, laisva ilgiau nei „idle_timeout", pati išeina.

- `new(cfg)`, `with_wake(cfg, wake)`: pagal konfigūraciją sukuriamas baseinas, antrasis įtraukia ciklo pabudinimo šaltinį.
- `spawn`: pateikia uždarymą ir grąžina `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: leidžia stebėti skaitiklius arba išjungti telkinį.
- „BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }": numatyta riba „DEFAULT_MAX_THREAD", numatyta laisva „DEFAULT_IDLE_TIMEOUT"; „worker_init" yra kabliukas, kurią kiekviena darbo gyva vykdo kartą prieš pirmą užduotį, numatyta – be veiksmų, platforma gali ja nustatyti energijos efektyvumo branduolio prisijungimą ar foninį QoS.
- `BlockingHandle` įgyvendina `Future<Output = io::Result<R>>`, teikia `is_finished`, `cancel` ir `abort`; sunaikinus rankenėlę užduotis atšaukiama.
- `spawn_blocking` ir `try_spawn_blocking`: pateikia uždarymą kontekste, į kurį šiuo metu įžengta.

### Tarpbranduoliniai pažadinimai ir klaidos

`WakeDrainQueue` yra savininko greno pusėje esanti bilietų pašto dėžutė; `set_remote_wake` įdiegia ciklo pabudinimo šaltinį; `WakeReturn` yra gamintojo lauselė, perduodama nuotolinei grenei.

Tarpbranduoliniai bilietai patenka tiesiai į užduočių įrašų pašto dėžutės rodyklę, nepraeidami per jokį registrą ir nenaudodami spynų; pašto dėžutės naudojamos pakartotinai pagal kartotines reikšmes, todėl bilietai, kurių kartotinė reikšmė nesutampa, grąžinami siuntėjui nepakeisti, o pavėluoti pažadintojai neįrašomi į naują kontekstą; sunaikinus kontekstą, pašto dėžutė grąžinama į proceso vidinį pakartotinio naudojimo baseiną, o ne atšaukiama.

„ExecError" atskiria užduoties anulavimą, užduoties paniką, vykdytojo trūkumą ir uždarą vykdytoją; „std" aplinkoje konvertuojama į „std::io::Error", švariame platformoje – į „hio_trait::IoError", konkreti priežastis kodinama pirmtakinio sistemos kodo lauke, „JoinResultExt" todėl vis tiek gali atskirti anulavimą nuo panikos. „TaskWakeRef" išlaiko 8 baitų nulio atominių rankenėlę, „TaskHdr" išlaiko 56 baitus, abi kompiliavimo metu „assert_size!" įtvirtintos.

## Našumo vertinimo detalės

${ ./bench/detail.md }
