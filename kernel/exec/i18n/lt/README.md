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
- Pastovaus laiko laiko nustatymas: keturių lygmių 64 vietų bitų laiko ratas bendruoju užima 4 KB; kitas galiojimo laikas apskaičiuojamas bitų matricos sukimas ir nulinių baiginių skaičiavimas vienu metu, tuščios vietos visos praleidžiamos. „with_tick_ns" leidžia žingsnį pakeisti į 250 µs arba 500 µs; keturių lygmių 64 vietų išdėstymas ir 4 KB užimtis nekinta, viso rato atstovaujamas laikas sutrumpėja su žingsniu. Sub-žingsnio galiojimo laikai eina tiksliu nanosekundžių greitu keliu; nenaudojus laiką liekama grandinė nepaliesta, tarpu-kaskadinant visa pasibaigusi grandinė perkasanti kartu, toje pačioje vietoje išlaikoma FIFO. Masės anulavimas perskaičiuojamas tik po to, kai pašalintas mažiausias esamas, kad išvengti vieno po kitą peržiūrą.
- Svorio grupių planavimas: pagalbinės planavimo grupės selekcijuoja pagal mažiausią mastelio virtualų veikimo laiką; dalies skaičiavimas perskaičiuojamas iš ankst skaičiuojamais fiksuotojo pločio atvirkštiniais reikšmenimis, vieno daugybos-prielaidos ir vieno poslinkio į dešinę pakanka įkainojimui, sveikojo dalijimo nebeatliekama; įkainojimas kiekvienais 8 užduotimis imamas vieningas laikrodis, pagal grupės vidurkį užduotys įkainojamos atskirai, išsaugant dalies grįžtamąjį ryšį ir mažinant laikrodžio kvietimus; branduoliai, niekada nesenaudojantys pagalbos grupių, visiškai praleidžia laisvą atstatymą.
- Laisvos atminties surinkimas: 1 Hz surinkimo kabliukas stumiamas kartu su cirkliu; laidos lentelė, buferių baseinas ar pavaras tuo galimi grąžinti laisvą fizinių atmintį be specialaus laikmačio užduoties; kabliukas laikomas kartomis aprašytoje tankio laidos lentelėje, registracijos ir gyvumo tikrinimo laikas pastovus, žingsnio snapshot dalijasi tuo pačiu bufferiu, stabiliai dirbant daugiau nebeskuria; užduočių laidos lentelės laisvos dydžio lygiai taip pat prikaldo prie to paties žingsnio ir tik kai tikrai yra kašo segmentai, kitas surinkimo laikas įtraukiamas į sustojimo viršutinę ribą.
- Lėtas blokavimo baseino paleidimas: pirmoji blokavimo užduotis sukuria darbo gyvą, po laisvo laiko galiojimo pabaigos gyva pati išeina; branduoliai, nenaudojantys blokavimo, liekančių gyvų neturi; rezultatai grąžinami per be-uzrakto vienos reikšmės kanalą, lauktojas apžiūrėjant be užrakto, anulavimas ir baseino uždarymas konvertuojami į aiškias klaidas.
- Kontroliuojamas išjungimas: vykdytojas pirmiausia uždaro šakninį pažadinimą, tada atšaukia aktyvias užduotis, išvalo laiko ratą, palaukia darbo gijų užbaigimo ir tik galiausiai atlaisvina tvarkyklę; pavėluoti pažadinimai pataiko tik į jau uždarytą signalą.
- „no_std" + „alloc" dviejų kelių: numatytoji „std" savybė teikia sistemos laikrodį, blokavimo gyvų baseiną ir standartinės bibliotekos klaidų konversiją; išjungus numatytas savybes, planavimo branduolys, laiko ratas ir čekių pašto dėžutė pilnai kompiliuojami; vietinė būsena perkeliama į vieną bendrą laidojimo sąsają; švariame platformoje „register_bare_tls_hook" galima registrą „esamą branduolio numerį + per branduolį laido rodyklę" atšaukimą, neregistruojant – grįžta į 0 branduolio įterptą statinę laidojimo vietą.

## Failų išdėstymas

| Failas                  | Turinys                                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paketo apžvalga ir viešos sąsajos eksportai.                                                              |
| `src/task/`             | Užduočių antraštės, poslinkio nuorodų skaičiavimas, būsenų mašina ir pirminiai užduočių rankenėliai.       |
| `src/slab.rs`           | Kiekvieno branduolio dydžio lygių užduočių laido kašas, 16 KiB puslapio segmentai ir puslapio lygio surinkimas.  |
| `src/tls.rs`            | Branduolio vietinės būsenos bendra laidojimo vieta, šeimininko gyvos vietinis ir švarios platformos laidojimo atšaukimas.   |
| `src/cold_mutex.rs`     | Šalto keliu užraktas: šeimininko `Mutex` arba švari platforma vieno bito sukinio užraktas.      |
| `src/portable.rs`       | Panikos surinkimas, reference skaičiaus perkrovos nutraukimas ir praleidimo atgal.             |
| `src/waker.rs`          | Dviejų kelių pažadinimo lentelė, pasiskolintas pažadintuvas ir tarpbranduolinių kvitų gautųjų dėžutė.     |
| `src/queue/`            | Pasirengimo žiedas, perpildymo susietas sąrašas, bendradarbiavimo biudžas ir branduolio kontekstas.             |
| `src/timer/`            | Laiko ratas, miego ir laiko trūkumo pirminiai vienetai, periodinis laikinimas ir atgavimo kabliukai.       |
| `src/blocking.rs`       | Pagal poreikį sukuriamas, laisvo laiko išeinantys blokavimo gyvų baseinas (tik `std`).       |
| `src/exec/`             | Vykdytojo ciklas, sistemos laikrodis ir išjungimo seka.                   |
| `src/join.rs`           | Užduoties sujungimo rankenėlė ir rezultato plėtiniai.                                                     |
| `src/comb.rs`           | Nuli priskirties `join`, `try_join`, `select` ir `Either`. |
| `src/error.rs`          | Užduoties nesėkmės priežastys.                                                                            |
| `examples/exec_loop.rs` | Išsami demonstracija: užduočių kūrimas, vykdymo perdavimas, laikmačiai, blokavimas ir valymas išjungiant. |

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
- „register_reclaim", „unregister_reclaim", „set_remote_wake", „has_active", „ready", „wake_sink", „shutdown_active"; „set_clock_anchor", „set_blocking_cfg", „spawn_blocking", „blocking_worker_cnt", „has_blocking_pool" egzistuoja tik „std" aplinkoje.

„ReadyQueue" yra nuli priskirties paruoštoji eilė, pasiekta per „CoreContext::ready", viduje sudaryta iš „push_fifo", „push_lifo", „pop_fifo", „pop", „clear" ir ilgio užklausos; „drive_budget" grąžina „DriveStat { polled, has_more }". Fiksuota forma aprašoma konstančiųjų „L1_RING_CAP", „LIFO_STREAK_MAX" ir „COOP_BUDGET".

„spawn_local" ir „try_spawn_local" derivuoja užduotį į dabartinį įėjimo kontekstą, „yield_now" praleidžia kartą ir perkėlimą perduoda FIFO gale. „RawTask" teikia užduoties planavimą, anulavimą, žadinimą ir sujungimą; „TaskSched" yra su užduotimi nešamas planuotojo kontraktas, „TaskHdr" yra fiksuotas 56 baitų užduoties antraštė, „current_owner_id" grąžina dabartinės gyvos savininko numerį.

Laukiančią „JoinHandle<T>" sujungimo užduotį baigimo pranešimas išdėsto į FIFO galą, o ne į artimiausią žadinimo vietą: tik ką baigtos užduoties vieningojo lygio užduotys paprastai baigiasi tame pat rate, pirmiau paleidus sujungimo pusę tik dar kartą ją blokavo. „JoinHandle<T>" įgyvendina „Future<Output = ExecResult<T>>"; „std" aplinkoje šis alias yra „io::Result<T>", švariame platformoje – nesusijęs su priskirtimis „hio_trait::IoResult<T>"; teikia „is_finished", „cancel", „detach" ir „abort". „JoinResultExt" rezultate teikia „exec_error", „is_cancelled", „is_panicked" ir „unwrap_or_cancel", leidžiant anulavimą ir paniką atskirti.

### Laikmačiai

„TimerWheel" yra keturių lygmių bitų laiko ratas; „new", „with_tick_ns", „arm", „disarm", „advance_into", „clear", „next_deadline_ns" aptveria prijungimą, atšaukimą, stūmimą ir užklausas; „SLOT_CNT", „WHEEL_SPAN" ir „NS_PER_TICK" aprašo fiksuotas vietas ir numatytą žingsnį, „tick_ns" ir „span_ns" praneša veikimo žingsnį ir ilgusią atstovojamą trukmę. „WHEEL_SPAN" visada skaitomas žingsniais (2²⁴ šoksniai), todėl „span_ns = WHEEL_SPAN × tick_ns": numatyta 1 ms apie 4,7 valandos, 250 µs apie 70 min., 125 µs apie 35 min.

„sleep" ir „sleep_until" grąžina „Sleep" su integruotu „TimerNode", atminties neskirsto; mazgas pirmos apžiūros metu inicializuojamas vietoje, todėl, kai vidinis „future" jau paruoštas ir niekada neapžiūrimas „Timeout" rašo tik galiojimo laiko aprašymą, mazgo nesukuria, „node" prieš pirmą apžiūrą grąžina „None". „timeout" ir „timeout_at" grąžina „Timeout<F>", viršijimas pranešamas „Elapsed"; „interval" grąžina „Interval", „tick" stumia pagal ciklą ir peršoka kauptus žingsnius. „Deadline" priima „Instant" (tik „std") arba nanosekundžių skaitymą.

`register_reclaim`, `try_register_reclaim` ir `unregister_reclaim` valdo į kontekstą einančius 1 Hz atkūrimo kabliukus; periodas – `RECLAIM_INTERVAL_NS`, registracija grąžina kartą turintį `ReclaimId`; `TimerStat { fired, reclaimed }` praneša apie viename žingsnyje suveikusius mazgų skaičių ir vykdytų kabliukų skaičių.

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

Kiekvieno branduolio konteksto gautųjų dėžutė registruojama segmentuotame registre pagal savininko giją ir konteksto numerį, o gamintojo rankenėlė pagal numerį paimama tik tada, kai užduotis grąžina kvitą. Išregistruojama tik uždarius gautųjų dėžutę, o pavėluotus kvitus siuntėjas atlaisvina vietoje.

„ExecError" atskiria užduoties anulavimą, užduoties paniką, vykdytojo trūkumą ir uždarą vykdytoją; „std" aplinkoje konvertuojama į „std::io::Error", švariame platformoje – į „hio_trait::IoError", konkreti priežastis kodinama pirmtakinio sistemos kodo lauke, „JoinResultExt" todėl vis tiek gali atskirti anulavimą nuo panikos. „TaskWakeRef" išlaiko 8 baitų nulio atominių rankenėlę, „TaskHdr" išlaiko 56 baitus, abi kompiliavimo metu „assert_size!" įtvirtintos.

## Našumo vertinimo detalės

${ ./bench/detail.md }
