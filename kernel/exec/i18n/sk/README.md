# hio_exec

Jadro jednordličkového rozpisovania v hio. Jedno vlákno operačného systému monopolizuje jedno výkonnostné jadro; úlohy, hotová fronta, časové koleso aj blokovací pool sú výhradne vlastníctvom tohto vlákna. Horúca cesta rozpisovania nepoužíva žiadne zámky a nevydáva atómové príkazy.

Horným vrstvám poskytuje tri veci: vytvorenie a prebudenie úlohy, prebudenie úlohy podľa konečného času a odovzdanie blokujúcich volaní vonkajšovému vláknu. Kompletačné udalosti dodáva ovládač volajúcej strany, takže rovnaké jadro beží nielen na skutočných platformových ovládačoch, ale aj na deterministickom testovacom zázere v čistej pamäti.

## Vyhodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Prímka referenčné počítanie: 56-bytová hlavička úlohy v držiacej vlákne používa obyčajné počítanie; iba klonované prebúdzacie prostriedky naprieč jadrá používajú diaľkové počítanie. Lokálne prebudenie, klonovanie a uvoľnenie sú obyčajné čítania a zápisy.
- Stránkované úlohové sloty: päť tried veľkostí (128 až 2048 B) sa 16 B zarovnaným kroidom krájajú z 16 KiB stránok; každé jadro udržiava medz pamäť voľných blokov. Horúce cesty generovania aj dokončenia úloh nevydávajú atómové príkazy, adresa zostáva stabilná počas celej životnosti úlohy. Keď sa vrátia všetky bloky celej stránky, stránka sa odovzdá priamo globálnemu alokátoru. Trieda veľkosti nepoužitá počas celého jedného 1 Hz tepu sa tiež vypustí späť do stránky, takže neaktívne jadrá nenesú dlhodobo pamäť. Future s požadovaným zarovaním nad 16 B sa spadá na nezávislé alokovanie v kóste.
- Nulové atómové koreňové prebudenie: waker koreňového future v `block_on` udržiava počet odkazov a bit prebudenia v bežnej (neatómovej) bunke vlákna-vlastníka; lokálne prebudenie, klonovanie aj uvoľnenie nevydávajú atómové príkazy. Iba waker sklonovaný do iného vlákna sa upgraduje na silný odkaz a slučku notifikuje cez atómové pole. Vymedzikové prebudenie sa odosielá cez jediný bezzámkový hákový slot; pri každom prebudení sa už neberie žiadny zámok. Pri signáli ukončovania sa najprv vyčká na vysunutie v-lete vymedzikových signálov, potom sa prebyvajúce lokálne odkazy previedú na počty silných odkazov; oneskorený waker uvoľní (reclaim) posledné vlákno, ktoré ho prepisuje.
- Jednorázový vstup do slučky: Spúšťač vstupuje do kontextu iba raz za kolo; vstupenky na prebudenie, posúvanie času aj pohon úloh zdieľajú rovnaký stav vstupu. Kolo bez časovačov lenivo vzorkuje hodiny spätného získavania v 64-kolovom tempe; neaktívne alebo čisto lokálne slučky už volajú hodiny nie každé kolo.
- Adaptívne špinovacie čakanie riadené vzdialeným prebudením: rozpočet zdržavania sa obnoví na `SHORT_SPIN_CNT` až keď sa vstupenka skutočne vrátila cez jadrá, alebo keď koreňový future zaznamená vzdialené prebudenie. Každé špinové čakanie, ktoré nezachytí prácu, sa halvuje. Čisto jednordličkový I/O cyklus preto pred jadrným čakacom stavom nešpinuje, a pri výpadku vzdialeného producenta zachytí hneď nasledujúce prebudenie.
- Úlohy nenesú odkazy: úlohy spustené cez jadrový kontext zapisujú iba identifikátor kontextu, ukazovateľ doručovacej schránky a generáciu; generovanie aj uvoľnenie sa oba šetria jedným počítaním odkazov. Vymedzikové vstupenky padajú priamo do tejto schránky; globálny registra sa už nevyhľadáva. Doručovacie schránky sa opakovane používajú podľa generácie; expirované vstupenky sa vracej odosielateľovi, takže oneskorený waker never zapíše do nového kontextu.
- Hotová fronta s nulovou alokáciou: 2 kB fixný prstenec rezidentný v kache L1, plus slot posledného prebudenia a invázny prebytkový zoznam, ktorý opätovne používa pole hlavičky úlohy; po odplynutí špičky sa fronta vráti k fixnej zaneprázdnenosti.
- Časovanie s konštantným časom: štvorúrovňové bitové koleso s 64 slotmi zaberá celkovo 4 KB. Ďalší termín sa jednorazovo vypočíta rotáciou bitového poľa a počítaním nulových bitov na konci, pričom sa všetky prázdne sloty preskočia. K dispozícii je aj nezávislý `TimerSlot`, ktorý možno preinštalovať alebo zrušiť priamo na mieste. `with_tick_ns` umožňuje zmeniť časový krok na 250 µs alebo 500 µs; štvorúrovňová štruktúra so 64 slotmi a zaberaných 4 KB zostávajú nezmenené, pričom celkový vyjadriteľný čas jedného cyklu sa skracuje podľa nového kroku. Subkrokové termíny využívajú presnú nano-cestu: kým termín ešte nenastal, zoznam zostáva bez zmien. Pri prechode medzi úrovňami sa celý zoznam vypršaných položiek hromadne prerozdelí, pričom v rámci rovnakého slotu sa zachováva poradie FIFO. Hromadné zrušenie vykoná prepočet iba raz po odstránení aktuálnej minimálnej položky, čím sa zabráni opakovanému prechádzaniu jednotlivých položiek.
- Línny nástenný čas a háčiky po prebudení: `now_ns` / `now_ms` čítajú monotónny čas uložený v vyrovnávacej pamäti spúšťača pre každý cyklus. `wall_clock_us` / `wall_clock_ms` používajú línne kalibrovanie, aby sa zabránilo častým systémovým volaniam `clock_gettime`. `register_wake_hook` umožňuje pripojiť nízko nákladný spätný volací mechanizmus, ktorý sa spustí po návrate jadra z prebudenia; registrovať ho môžu napríklad zoskupenia pripojení alebo stavové automaty podľa generácie.
- Vážené skupinové plánovanie: pomocné plánovacie skupiny sa vyberajú podľa minimálneho škálovaného virtuálneho času prevádzky. Prepočet podielov sa mení na vopred vypočítané pevné číselné inverzné hodnoty, takže na účtovanie stačí jedno násobenie s akumuláciou a jeden posun doprava, bez celočíselného delenia. Pri každom dotaze sa poplatok vypočíta podľa rozdielu nástenného času; hornou hranicou jednorazového účtovania je kooperatívny časový rez. Čas, počas ktorého bolo vlákno na danom jadre vysadené operačným systémom, sa nezapočítava do vyslanej skupiny. Aj skutočné blokovanie vnútri `poll` sa započíta iba ako jeden časový rez, pretože úloha už monopolne využíva celé jadro a blokovanie malo byť pôvodne zverené blokovaciemu zoskupeniu. Jadrá, ktoré pomocné skupiny nikdy nepoužívajú, úplne preskočia resetovanie v nečinnosti.
- Spätné získavanie neaktívnej pamäte: 1 Hz hák spätného získavania sa posúva so slučkou; tabuľky slotov, pooly bufferov alebo ovládače môžu týmto vrátiť neaktívnu fyzickú pamäť bez potreby venovanej časovačovej úlohy. Háky sa ukladajú do hustej tabuľky slotov s generáciou; odhlásenie aj kontrola života sú constant-time. Snapshot tepu zdieľa ten istý buffer; pri stabilnej prevádzke sa už neallokuje. Neaktívne triedy veľkostí tabuľky úlohových slotov sú tiež zavesené na tento tep, a len keď sa reálne nachádzajú cachované bloky, sa čas ďalšieho spätného získavania zahrá do stropu zdržavania.
- Lenivo spúšťaný blokovací pool: práce vlákno sa vytvorí až po prvej blokujúcej úlohe; neaktívne vlákno samo od seba skončí po výpade. Jadro, ktoré nikdy nepoužíva blokovanie, nemá žiadne zvyšné vlákno. Výsledok sa vracia cez bezzámkový kanál s jednou hodnotou; čakajúca strana polluje bez zámku, a zrušenie aj uzavretie poola sa prevedú na jasnú chybu.
- Poradové ukončenie: Výkonár najprv uzavrie koreňové prebudenie, potom zruší aktívne úlohy, vyčistí časové koleso, zosúladí pracovné vlákna a napokon uvoľní ovládača; oneskorené prebudenia trafi iba už uzavretý signál.
- Dvojaký režim `no_std` + `alloc`: predvolená vlastnosť `std` poskytuje systémové hodiny, blokovací pool vlákien a konverziu chýb knižnice std. Po vypnutí predvolených vlastností sa jadro rozpisovania, časové koleso aj schránka vstupeniek kompilujú v plnom rozsahu; lokálny stav prevzímá jednotné rozhranie slotu. Baremetal platformy môžu cez `register_bare_tls_hook` registrovať späťovú funkciu „identifikátor aktuálneho jadra + ukazovateľ na slot jadra"; bez registrácie sa spadá na vestavaný statický slot jadra 0.

## Ukladanie súborov

- `src/lib.rs`: prehľad na úrovni balíka a export verejných rozhraní.
- `src/task/`: hlavičky úloh, referenčné počítadlá so posunom, stavové automaty a natívne rukoväte úloh.
- `src/slab.rs`: vyrovnávacie pamäte slotov úloh podľa veľkosti pre každé jadro, rozdeľovanie na bloky po 16 KiB a recyklácia na úrovni stránok.
- `src/tls.rs`: jednotné sloty pre lokálny stav jadra, lokálne údaje hostiteľského vlákna a spätné volania pre sloty v holom hardvéri.
- `src/cold_mutex.rs`: mutex pre chladné cesty: hostiteľský `Mutex` alebo samočakací zámok s jediným bajtom v holom hardvéri.
- `src/portable.rs`: konvergencia pri panike, ukončenie pri prekročení referenčného počtu a návrat pri prepustení.
- `src/waker.rs`: dvojcestná tabuľka prebudení, požičiavanie prebúdzacích prostriedkov a doručovacie schránky s lístkami medzi jadrami.
- `src/queue/`: kruhový rad hotových úloh, zoznam pretekov, kooperatívny rozpočet a kontexty jadier.
- `src/timer/`: bitové koleso, primitíva spánku a časového limitu, periodické časovače a háčiky recyklácie.
- `src/blocking.rs`: blokovacie zoskupenie vlákien vytvárané podľa potreby a ukončované v nečinnosti (iba `std`).
- `src/exec/`: cyklus spúšťača, systémové hodiny a poradie vypínania.
- `src/join.rs`: rukoväte na pripojenie úloh a rozšírenie výsledkov.
- `src/comb.rs`: operácie `join`, `try_join`, `select` a `Either` bez alokácie.
- `src/error.rs`: príčiny zlyhania úloh.
- `examples/exec_loop.rs`: kompletná ukážka: vytváranie podúloh, prepúšťanie, časovače, blokovanie a čistenie pri vypínaní.

## Použitie a rozhranie

```rust
//! Na deterministickom mock backendi spúšťa jeden `Executor`: generuje úlohy,
//! kooperatívne prepustenie, čaká na sleep, interval a timeout, offloaduje
//! blokujúci uzáver, registrová 1 Hz hák spätného získavania a demonštruje
//! zrušenie pozadiových úloh pri zničení spúšťača.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Počet prijatých teepov spätného získavania.
struct TickHook {
  /// Prijaté teepy.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Nastaví flag, keď sa jeho future zahodí.
struct DropProbe {
  /// Zdieľaný flag s hlavným vláknom.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonštračne zozbieraná hodnota.
struct Summary {
  /// Výstup generovanej úlohy, čítaný cez `JoinResultExt`.
  joined: u32,
  /// Výstup úlohy generovanej cez voľný vchod.
  nested: u32,
  /// Výstup offloadedého blokujúceho uzáveru.
  offloaded: u32,
  /// Počet teepov spätného získavania prijatých počas spánku koreňového future.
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
    // Generovaná úloha prepustí trikrát predtým, než produkuje hodnotu.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Voľný vchod ukazuje na kontext, do ktorého toto vlákno vstupuje.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokujúci uzáver beží mimo jadro a výsledok sa vracia cez slučku.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Jeden tep za cyklus, poskytovaný tým istým 4 KB časovým kolesom.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Vnútorný sleep prekročí deadline, preto závod vyhrá timeout.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Zrušená úloha hlási zrušenie namiesto návratovej hodnoty.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Po posunutí simulovaných hodín cez jeden interval sa 1 Hz hák spustí.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Pozadiová úloha tu čaká; zahodenie spúšťača ju zruší.
    // Sonda sa future zachytí, takže úloha, ktorá sa nepolluje, ju aj tak zahodí.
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

Kompletná ukážka je v `examples/exec_loop.rs`, beží na deterministickom testovacom zázere.

## Rozhranie

### Výkonár

`Executor<D, C = SystemClock>` je alias pre `ExecutorWithClock<D, C>` v `std`, ktorý spája jedno jadrový kontext s jedným ovládačom; baremetal nemá systémové hodiny, preto `Executor<D, C>` musí explicitne dať typ hodín. Jedno generic struct nosí oboje zostavenie; slučka aj poradie ukončovania sa píše raz.

- `new`, `with_driver_clock`, `with_clock`: zostavenie s systémovými hodinami, vlastnými hodinami ovládača alebo ľubovoľnými hodinami; `new` je dostupný iba v `std`.
- `driver`, `ctx`, `local_wake`, `enter`: získať ovládača, jadrový kontext, cyklické prebúdzacie rozhranie alebo vstúpiť do kontextu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: generovanie úlohy, odovzdanie blokujúceho uzáveru, nastavenie konfigurácie poola pred jeho vytvorením; posledné dva existujú iba v `std`.
- `set_poll_budget`, `poll_budget`: nainštaluje alebo prečíta rozpočet pollovania; `PollBudget` rozlišuje rozpočet pre kooperatívne úlohy a rozpočet pre userspace busy-polling, `from_mode` mapuje `PollMode::BusyPoll` na špinové okno do 50 µs, ostatné čakačné stratégie zachovávajú prerušovací rozpočet.
- `register_reclaim`, `unregister_reclaim`: pridanie a odstránenie 1 Hz háku slobodenia.
- `block_on`: poháňa koreňový future. Každé kolo najprv vyčistí vymedzikové vstupenky, posúne časové koleso a tep spätného získavania a vykoná kolo kooperatívneho rozpočtu; jednordličková rýchla cesta vstúpi priamo do ďalšieho kola, ak lokálna fronta, čakajúce vstupenky alebo koreňový waker majú prácu, a čaká len keď sú všetky tri prázdne. Bez časovačov a keď ovládač `has_dirty_reclaim()` je falošné, prenesie `None` a blokuje donekonečna, inak čaká s obmedzením podľa najbližšieho deadline. Lokálny test prázdnej fronty číta len dĺžku počítadiel, nevyhľadáva hotový krúžok. Kolo bez deadline, bez háku spätného získavania a s čistým ovládačom preskočí čítanie hodín; čítanie zostane na poslednom posunutí; relatívne deadline a periodické teepy pridané neskôr najprv osviežia toto čítanie cez hodiny a potom sa prepoja na absolútny čas. Reentracný koreňový future v rámci vlastného ovládača sa hlási ako chyba.
- Implementuje `Clock` a `LocalSpawn`; deštruktory uzavri signály, zruší úlohy, zosúladí pracovné vlákna a uvoľní ovládača v fixnom poradí.

`SystemClock` použije `Instant` ako referenčný bod, čítanie je monotónne nanosekundy, vynecháva systémový spánok, dostupný iba v `std`. Na baremetal volač prenesie vlastné `Clock` cez `with_clock`.

### Jadrový kontext a úlohy

`CoreContext` obsahuje hotovú frontu, tabuľku aktívnych úloh, časové koleso, cross-core lístkovú doručovaciu schránku a blokujúci pool.

- `new`, `with_now_ns`: vytvorenie z nuly alebo z daného čítania.
- `enter`: vstup do kontextu až do zničenia strážcu; `spawn` odvodiť úlohu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: vykonať jeden kooperatívny rozpočet, bežať k nečinnosti, alebo spracovať len diaľkové lístky.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: posúvanie a dotazovanie časovej osi; `next_deadline_ns` číta cache aktualizovanú pri každom pridávaní, odhlásení a posnutí, dotaz samo o sebe nezažičuje časové koleso.
- `next_slab_reclaim_ns`: ďalší 1 Hz tep neaktívneho spätného získavania úlohových slotov; vracia sa len keď existujú cachované bloky.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` existujú iba pri `std`.

Rad hotových úloh je riadený pomocou `CoreContext::drive_budget` a `has_queued`. `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` a `clear` predstavujú interné detaily usporiadania v krate. `drive_budget` vracia `DriveStat { polled, has_more }`. `COOP_BUDGET` je verejne dostupný kooperatívny rozpočet. Kapacita kruhového radu, horná hranica po sebe nasledujúcich výberov z LIFO a pevné tvary sú interné konštanty usporiadania v krate a nie sú externé.

`spawn_local` a `try_spawn_local` generujú úlohy do aktuálneho vstupujúceho kontextu, `yield_now` prepustí raz a prepis prepíše na FIFO koniec. `RawTask` poskytuje úlohu rozpisovanie, zrušenie, prebudenie a pripojenie; `TaskSched` je kontrakt rozpisovateľa niesenej úlohou, `TaskHdr` je fixná 56 B hlavička úlohy, `current_owner_id` vráti identifikátor vlastníka aktuálneho vlákna.

Čakacia join úloha `JoinHandle<T>` sa z poradí na FIFO koniec, nie na posledný prebudene slot: roveňová úloha, ktorá sa práve dokončila, zvyčajne skončí v tom istom kole; spustenie joinujúceho najprv iba znova zablokuje. `JoinHandle<T>` implementuje `Future<Output = ExecResult<T>>`; v `std` je tento alias `io::Result<T>`, na baremetal `hio_trait::IoResult<T>`; poskytuje `is_finished`, `cancel`, `detach` a `abort`. `JoinResultExt` na výsledku ponúka `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel`, čím umožňuje odlišné zaobchádzanie so zrušením aj s panicom.

### Časovanie

`TimerWheel` je štvorúrovňové bitové koleso. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` a `next_deadline_ns` pokrývajú pripojenie, zrušenie, posúvanie a dopytovanie. `SLOT_CNT` a `WHEEL_SPAN` sú interné konštanty usporiadania v krate. `NS_PER_TICK` je verejne dostupný predvolený časový krok, zatiaľ čo `NS_PER_TICK_NZ` predstavuje jeho formu `NonZeroU64` používanú konštruktormi kroku. `tick_ns` a `span_ns` hlásia aktuálny časový krok a najdlhší vyjadriteľný čas. `WHEEL_SPAN` sa vždy počíta v časových krokoch (2²⁴ tikov), takže `span_ns = WHEEL_SPAN × tick_ns`: pri predvolenom kroku 1 ms približne 4,7 hodiny, 250 µs približne 70 minút a 125 µs približne 35 minút.

`sleep` a `sleep_until` vracajú `Sleep` so zapusteným `TimerNode`, bez alokácie; uzol sa inicializuje na mieste pri prvom pollovaní, takže vnútorný future, ktorý je už hotový a `Timeout` sa nikdy nepolluje, len zapíše popis deadline a nevytvorí uzol; `node` pred prvým pollovaním vráti `None`. `timeout` a `timeout_at` vracajú `Timeout<F>`, timeout hlási `Elapsed`; `interval` vráta `Interval`, `tick` sa posúva po periódach a preskakuje oneskorené teepy. `Deadline` prijme `Instant` (iba `std`) alebo nanosekundové čítanie.

`register_reclaim`, `try_register_reclaim` a `unregister_reclaim` spravujú 1 Hz háčiky recyklácie vstupujúce do kontextu, pričom interval je `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` hlási počet uzlov spustených počas jedného posunu a počet vykonaných háčikov. Registrácia sa vykoná v kontexte, do ktorého sa volanie práve vložilo, alebo v kontexte s názvom `Executor`/`CoreContext`. Vrátená hodnota `ReclaimId` zaznamenáva vlastnícky kontext a kľúč slotu s generáciou a nie je `Send`: odregistrovanie overuje iba vlastníka a nezáleží na tom, do ktorého kontextu sa aktuálne vstupuje. Po zničení vlastníka sa vráti `false`.

`WeakReclaim<T>` sa zaregistruje po prevedení `Rc<T>` na slabý odkaz. Takt uvoľňovania nepredlžuje životnosť vlastníka: v každom takte vykoná len jeden pokus o povýšenie odkazu, ak už bol vlastník uvoľnený, operácia nemá žiadny účinok, `is_alive` aj `has_reclaim` vrátia `false` a slučka nečinnosti sa na základe toho donekonečna zaparkuje. `new` zabalí vlastníka a `is_alive` priamo overí, či je nažive.

### Blokový pool

Blokovací pool ako celok žije pod vlastnosťou `std`. `BlockingPool` vytvorí prvé práce vlákno až pri prvom `spawn`; vlákno neaktívne dlhšie ako `idle_timeout` samo skončí.

- `new(cfg)`, `with_wake(cfg, wake)`: vytvoria pool podľa konfigurácie, pričom druhá z nich pridáva zdroj prebudenia slučky.
- `spawn`: odovzdanie uzatvorenej funkcie a vrátenie `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: pozorovanie počítadiel alebo ukončenie poolu.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: predvolená horná hranica `DEFAULT_MAX_THREAD`, predvolená nečinnosť `DEFAULT_IDLE_TIMEOUT`; `worker_init` je hák, ktorý sa vykoná raz pred prvou úlohou každého práce vlákna, predvolené nečinné operácie; platforma ho môže použiť na viazanie na energeticky úsporné jadro alebo pozadiové QoS.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, poskytuje `is_finished`, `cancel` a `abort`; zahodenie úchopu zruší úlohu.
- `spawn_blocking` a `try_spawn_blocking`: odovzdanie uzatvorenej funkcie do aktuálne vstúpeného kontextu.

### Cross-core prebudenie a chyby

`WakeDrainQueue` je schránka na príjem tiketov na strane vlákna vlastníka, `set_remote_wake` nainštaluje zdroj prebudenia slučky; `WakeReturn` je popisovač producenta, ktorý sa odovzdáva vzdialenému vláknu.

Lístky medzi jadrami smerujú priamo do ukazovateľa doručovacej schránky v zázname úlohy, bez akéhokoľvek registra alebo zamykania. Doručovacie schránky sa opätovne používajú podľa generácie; lístky s nesúladnou generáciou sa bez úprav vracajú odosielateľovi, takže oneskorené prebúdzacie prostriedky sa nezapisujú do nového kontextu. Po zničení kontextu sa doručovacia schránka vracia do procesného zdieľaného fondu, namiesto toho, aby sa odregistrovala.

`ExecError` rozlišuje zrušenie úlohy, panic úlohy, chýbajúci spúšťač a uzavretý spúšťač; v `std` sa prevádza na `std::io::Error`, na baremetal na `hio_trait::IoError`, a konkrétnu príčinu kóduje v poliach pôvodného systémového kódu; `JoinResultExt` preto stále odlišuje zrušenie od panicu. `TaskWakeRef` zostáva 8 B nulový atómový handle, `TaskHdr` zostáva 56 B, obe sa udržiavajú kompilačnými `assert_size!`.

## Vyhodnotenie výkonu – podrobnosti

${ ./bench/detail.md }
