# hio_exec

hio ber yadrolı sälätätü yadrosı. Ber OS potog ber bäyetämä tämgenä tuqqan bätänä ala; täşlätlär, äzerlek çiratları, wäqit tupları häm blok pool'läre şul potoga tiешlär, sälätätüneñ çıl yuluğında töwlär qoyılmağay, atomik qomandalar da birlenmäs.

Ул югары катламга өч нәрсә бирә: бурыч ясап уяту, соңгы вакыт буенча бурыч уяту, туктау чакыруларын төптән тышкы потокларга тапшыру. Тамамланган вакыйгалар чакыручының драйверы аша китерелә, шуңа күрә бер үк ядро җанлы платформа драйверларында да, чиста хәтерле детерминизм тикшерү аңлатмасында да эшли ала.

## Перформанс бәяләү

${ ./bench.md }

## Төп үзенчәлекләр

- Бейсленгән шайлау санаучысы: 56 бай бурыч башы иялек иткән потоқта гади санак белән эшли, бары тик төп аша копияләнгән уятычы гына ерак санакка күчә; җирле уяту, копияләү һәм бүлү — барысы да гади укый-язу.
- Betlängän täşläk slottarı: 128 än 2048 baytqa qädär beş üläm klamı 16 bayt tigezlängän räweştä 16 KiB betlärdän kiselä, här bäyetämä buş blok'larıñ kägeylän, torşerü häm tämamlaşu çıl yulları atomik qomandalar birlämi, adres täşläk yashäw wäqıtında üzgärme; betteñ barlıq blok'ları qire qaytqaç, bet töpän globaläye bölep-aluçığı taqşırıla, ber aralıq 1 Hz taktsı buş bulğan üläm klamı da käge blok'larıñ betkä qire çığara, buş bäyetämälär şuna ozyñ wäqıt häterä totıp qalmaq. 16 baytqan artıq tigezläw täläp itkän future ayırım heap bölep-alugan qire qayta.
- Nöl atomik tamır uñatış: `block_on` tamır future uñatıçı referensia sanın häm uñatış bilgeseneñ iya bulğan potogıñ gadi urınına quya, şırlı uñatış, klonalma häm qire qaytaru atomik qomandalar birlämi; başqa potolargan klonalanğan uñatıçlar qına köçle referensiağa kütlärälä häm atomik feld aña xəbär itä. Bäyetämälär aña uñatış ber töwsöz hook urını aña birlä, här uñatıştan soñ töw qoyılmağay; yağılış sinyalında berençe çiratta eşläwçe bäyetämälär aña signallär tämamlanşın kötelä, anğa soñra qalğan şırlı referensialar köçle referensia sanına aylana, soña qalğan uñatıçlar soñğı añarnı qire qaytarğan pot täräfıñän çığara.
- Ber tapqır kerü sıqlı: İğläç iäyän här tüñgeretä ber genä kontekst kerış yasağay, uñatış biletläre, wäqit algä baru häm täşläk häräqäte ber ük kerış xälätep kuşlanä; taimer bulmagan tüñgerik 64 tüñgerik taktsı belän wağıştıryp sään uñatışında sañ wäqıt oquş yasagay, buş yäki şırlı sıqıllar här tüñgeretä wäqıt oquş yasağaymı.
- Eraq uñatış җitäklängän adaptiv spin: Bilet bäyetämälär aña qire qaytğanda qına, yäki tamır future eraq uñatışnı kürgändä qına, spin büdçeti `SHORT_SPIN_CNT` qına qire kayar; här spin eş tapmağanda yarıkka bölänä. Sañ ber bäyetämälä I/O sıqlı şuna bäyetämädä kötüñ başlap nöl spin, eraq çiteşterüçe şartlaularınan soñ igençe uñatışnı tiç totaqara.
- Täşlätlär referensia totmağay: Bäyetäm kontekstı aña torşerelgän täşlätlär kontekst nomerin, qırçıu poçtası kürsätkäçe häm çil qına yazdırğa, torşerü häm qire qaytaru härberse ber referensia sanınan kimerä; bäyetämälär aña biletlär şul qırçıu poçtasına turı töşä, globalä registrnı tikşerü tämamana. Qırçıu poçtaları çilän rekuðanala, qısa biletlär çibärüçegä qire qayta, şuna soña qalğan uñatıçlar añğä kontekstlarga yazma qaldırmağay.
- Бүлмәсәк әзерлек тизмә: 2 KB тикәрлек әйләнә беренче дәрәҗә кэштә тотылып тора, шулай ук соңгы уятылган урын һәм бурыч башы кырларын кабат кулланучы артыкка чыгу зинҗиры бар; чык киткәннән соң тизмә баштагы тикәрлек зурлыгына кайта.
- Totorak wäqıtlı taimer: Dört qatlamlı 64 slottı ßıtlamä wäqıt tupı 4 KB alıp torğa, kiläse çik wäqıttı ßıtlamä äylenеше häm aqırı nul sana belän ber adımda biltelänä, buş slot'lar tuğlısıñan ütkärelä. `with_tick_ns` taktnı 250 µs yäki 500 µs itep añlaştıra alä, dörт qatlamlı 64 slot ısurı häm 4 KB alıñ üzgärmeç qala, tuğ tup belän añlatıla torğan ozyñlıq takt qısqağan sañ qısqağay; taktan kächeräk çik wäqıtlar däwäm nänosekund tiç yuldan uñat, kilgändä çılpir üzgärmeç qala, qatlamnär aña kilgändä kilgän çılpir paketta bölänä, ber slot eçendä FIFO saqlana. Paketqa kımçartu barı tik häzerge minimum alınğannan soñ ber tapqır esäplänä, töp tikşerüdän saqlay.
- Pay-klamly sälätätü: Kotırip yaxşartıw klamnarı iñ keçekn massşablängän virtual eş wäqıtı beñça sağlana, pay añlaştıru aldann esäplängän däwäm qayeç kuşlanä, ber tapqır taqırlau-qusu häm ber uñğa tozaq yasalmay, bölenu yuq; esäplaw här 8 täşläkkä ber tapqır monoton wäqıt sañ sañ, paket urtaçası beñça täşläkkä yazıla, pay qire bäyläneş saqlap häm wäqıt çaqruların kimerä; qotırıw klam kuşlanmağän bäyetämälär buş qire qaytarudann tuğlısıñan utkagayılar.
- Buş häter çağarış: 1 Hz çağarış hook sıqlı belän algä bara, slot tablitsaları, bufer pool'ları yäki driver'lar buş fizik häterni qire qaytarırğa mömkin, ayırım taimer täşläge kerekme; hook'lar çilley tikşerelgän tuğız slot tabitsasında saqlana, terkäleşe beteru häm yaşıw tikşerüce totorak wäqıtta, takt fotoşotnarı ber ük bufernı kuşlanälär, totorak eştdä bölep-alu yuq; täşläk slot tabitsasınıñ buş üläm klamnarı da şul taktqa tolaşğaç, häm bar käge blok'ları bulğanda qına kiläse çağarış wäqıtı spin çigenä kerelä.
- Wağıştırp blok pool: Berençe blok täşläk eşçe potın törä, buş wäqıt çigenän soñ pot üse çığa, blok mömkinlekleren kuşlanmağän bäyetämälärdä pot qalmaq; näticälär töwsöz ber qiymät kanal aña qire qaytıla, kötüçän eşçä töwsöz räweştä tikşerä, qımçartu häm pool yağılış açaq xata bulärak aylana.
- Тәртипле ябу: башкаручы башта тамыр уятуны япа, аннары актив бурычларны кире ала, вакыт тәгәрмәчнәрен тазала, эшчән потокларны туплый, ахырда гына драйверне бүлә; соң килгән уятулар ябылган сигналга гына җитә.
- `no_std` + `alloc` ike yul: Başlanğıç `std` feature sistem wäqıt, blok eşçe pool'ı häm standart kitapxana xata añlaştıru birä; başlanğıç feature'lar yağılğaç, sälätätü çitäkçelege, wäqıt tupı häm bilet qırçıu poçtası tuğlı kompilatsiyälänä, şırlı xälät ber dästäslängän slot interfeysı aña taşıla, çirek-metal platformalär `register_bare_tls_hook` kuşlanıp "xäzerge bäyetämä nömere + här bäyetämä slot kürsätkäçe" callback'ın terkäler alä, terkälmägändä bäyetämä 0 eçendäge statik slotqa qire qayta.

## Файллар урнашуы

| Файл                    | Эчтәлеге                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакет дәрәҗәсендәге гомуми тасвирлама һәм ачык интерфейс чыгару.                       |
| `src/task/`             | Задача башы, биаслы референция исәбе, халәт автоматы һәм чиста задача куелмасы.       |
| `src/slab.rs`           | Här bäyetämä üläm klam täşläk slot käge, 16 KiB bet kisp-alu häm bet däräçäsen çağarış.  |
| `src/tls.rs`            | Bäyetämä şırlı xälät ber dästäslängän slotı, xost eşçe şırlısı häm çirek-metal slot callback'ları.   |
| `src/cold_mutex.rs`     | Sarı yul mutex: xost `Mutex` yäki çirek-metal ber baytlı spin-lock.      |
| `src/portable.rs`       | Panik çığarış, referensia sanı aşıp-toru tuqtañ häm qire qaytu.             |
| `src/waker.rs`          | Ике юллы уяту таблицасы, әйтелгән уятычы һәм төп аша билет килгәнләр сандыгы.          |
| `src/queue/`            | Әзер халка, агып чыгу сызыклы исәбе, кооператив бюджет һәм ядро контексты.             |
| `src/timer/`            | Вакыт халкасы, укы һәм вакыт чыгу примитивлары, периодик таймер һәм кире алу хуклары.       |
| `src/blocking.rs`       | Kerek bulğanda tözlä, buş bulğanda çığa torğan blok eşçe pool'ı (barı tik `std`).       |
| `src/exec/`             | Үтәүчеләп әйләнеше, система сәгате һәм ябу тәртибе.                   |
| `src/join.rs`           | Бурыч бәйләнеш колланылмасы һәм нәтиҗә киңәюе.                                         |
| `src/comb.rs`           | Nöl bölep-aluğana `join`, `try_join`, `select` häm `Either`. |
| `src/error.rs`          | Бурыч бәхетсезлек сәбәпләре.                                                           |
| `examples/exec_loop.rs` | Тулы күрсәтү: бурыч тулу, бирү, вакыт, туктау һәм ябуда тазау.                         |

## Куллану һәм интерфейс

```rust
//! Däğäydärlek mock backend'ta `Executor`nı çitäkläw: täşlätlär torşerü,
//! cooperation yield, sleep, interval häm timeout kötew, ber
//! blok closure'nı yökläw, 1 Hz çağarış hook'ın totaştıru, häm igläç iäğen
//! çığarıwda artkı plan täşläkläre qımçartılğanını kürsätep.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Alınğan çağarış taktların sanağay.
struct TickHook {
  /// Alınğan taktlar sana.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Anıñ future'e taşlanğanda ber bilge qoya.
struct DropProbe {
  /// Tuğ eşçe pot belän urtaq bilge.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Kürsätkän җıyıu qiymätläre.
struct Summary {
  /// Torşerelgän täşläk çığışı, `JoinResultExt` aña oqıla.
  joined: u32,
  /// Iräk kergü yulu aña torşerelgän täşläk çığışı.
  nested: u32,
  /// Yönälgän blok closure çığışı.
  offloaded: u32,
  /// Tamır future uñku wäqıtında alınğan çağarış taktları sana.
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
    // Torşerelgän täşläk qiymät bire alda üçe tapqır yield yasagay.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Iräk kergü yulu bu eşçe potğa kergän kontekstnı kürsätep.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blok closure bäyetämädä tyşta eşli, häm sıqlı aña näticänı xəbär itä.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Här täräp ber takt, ber ük 4 KB wäqıt tupı tämmin itä.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Eçküç sleep çik wäqıttan uzğannıñ östüñ, race berençe timeout bulä.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Qımçartılğän täşläk qire qaytu qiymäte tügel, qımçartu xəbär itä.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Modelleşterelgän wäqıt intervazdan uzğaçan, 1 Hz hook kiterelä.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Artkı plan täşläk monda totaşğay; igläç iäñe taşlau aña qımçartar.
    // Probe future capture'lanagay, şuna räweş itelmeğän täşläk taşlar aña.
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

Тулы күрсәтү `examples/exec_loop.rs` файлында; детерминизм тикшерү аңлатмасында эшли.

## Интерфейс

### Башкаручы

`Executor<D, C = SystemClock>` — `ExecutorWithClock<D, C>` `std` astındağı psevdonımı, ber bäyetämä kontekstın häm ber draivery berläşterä; çirek-metal sistem wäqıtı yuq, şuna `Executor<D, C>` wäqıt tiynı açaq kürsätergä tiyeş. Ber genä generic struktura ike tözleşnen dä taşığay, sıqlı häm yağılış tärtebe ber tapqır yazıla.

- `new`, `with_driver_clock`, `with_clock`: täw sistem wäqıt, draivery üz wäqıtı yäki başqa wäqıt belän tözü; `new` barı tik `std` astında bar.
- `driver`, `ctx`, `local_wake`, `enter`: драйверне, төп контекстын, цикл уяту колланылмасын алу яки контекстка керү.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: täşläk torşerü, blok closure taqşerü, pool tözelä alda añğıñ qorfitsiyanın quyu; soñğı ikese barı tik `std` astında.
- `set_poll_budget`, `poll_budget`: poll büdçetin urnaştıru yäki oqu; `PollBudget` cooperation täşläk büdçeti häm user-space tup-räš poll büdçetiña bölänä, `from_mode` `PollMode::BusyPoll` 50 µs tan artıq bulmağan spin täräzenä küçerä, qalğan kötew strategiäläre interrupt büdçetin saqlay.
- `register_reclaim`, `unregister_reclaim`: 1 Hz кире алу хәкләрен өстәү/алып ташлау.
- `block_on`: tamır future çitäkläw. Här tüñgeretä irä bäyetämälär aña biletlärnı başta ala, wäqıt tupı häm çağarış taktların algä süyerä, ber cooperation büdçetin bärkärä; ber bäyetämä tiç yul şırlı çiratqa, kötelä torğan bilet yäki tamır uñatışta eş bulğanda igençe tüñgerik turı kirä, öçtegä dä buş bulğanda qına kötä. Taimer yuq häm draivery `has_dirty_reclaim()` yalan bulğanda `None` çeksez blok, illä kiläse çik wäqıt çiklängän kötew. Şırlı buş çirat tikşerew barı tik ozyñlıq sanın oqığay, äzer çılpirnı tikşerme. Wäqıt tupında çik, çağarış hook yäki draivery kilmeğän tüñgerik wäqıt oquşnı satıp çibärä, oquşa kilgän çikkä tota; soñra totaştırylğan çagyştırmaçä çik wäqıtlar häm döri taktları bu oquşnı baştan wäqıt belän yañartıllar, annara absolut wäqıtqa tarkatıllar. Üz draiveryndäge future içendä rekurssiya turı xata birä.
- `Clock` һәм `LocalSpawn` кабуллый; җимерү төп тәртип белән сигналны япа, бурычларны кире ала, эшчән потокларны туплый һәм драйверне бүлә.

`SystemClock` `Instant` kilip çığa, oquşa monoton nänosekund, sistem uñku wäqıtın alıp taşağay, barı tik `std` astında birälä. Çirek-metalda çaqrüçı üz `Clock`ın `with_clock` aña kiritä.

### Төп контекст һәм бурычлар

`CoreContext` әзерлек тизмәсен, актив бурычлар таблицасын, вакыт тәгәрмәчнәрен, төп аша билет килгәнләр сандыгын һәм туктау өлешен тотып тора.

- `new`, `with_now_ns`: нульдән яки бирелгән укырудан ясау.
- `enter`: контекстка саклаучы җимерелгәнче керү; `spawn` бурыч тулу.
- `drive_budget`, `drive_until_idle`, `drain_remote`: бер җәмәгать бюджетын үтәү, бушланчыга кадәр эшләү, яки бары тик ерак билетларны эшкәртү.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: wäqıt sıñın algä süyerü häm sorau; `next_deadline_ns` här totaştıru, buşartıw häm algä baruda yañartılğan kägeñ oqığay, sorau üse wäqıt tupın añlaştparmay.
- `next_slab_reclaim_ns`: täşläk slot buş çağarışnıñ kiläse 1 Hz taktsı, bar käge blok'ları bulğanda qına qire qaytıla.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` barı tik `std` astında.

`ReadyQueue` nöl bölep-aluğa äzerlek çiraty, `CoreContext::ready` aña eşlänä, içtə `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` häm ozyñlıq sorawı belän taşkıl itelä; `drive_budget` `DriveStat { polled, has_more }` qire qaytıla. Totorak forma `L1_RING_CAP`, `LIFO_STREAK_MAX` häm `COOP_BUDGET` däwämläre belän taswırlana.

`spawn_local` häm `try_spawn_local` häzerge kergän kontekstğa täşläk torşerälär, `yield_now` ber tapqır yield yasap häm yäñäñ bölewne FIFO taraña taqşerä. `RawTask` täşläk däräçäsen sälätätü, qımçartıw, uñatış häm totaştıru birä; `TaskSched` täşläk taşığän sälätätü şartı, `TaskHdr` totorak 56 bayt täşläk başı, `current_owner_id` häzerge eşçe potnı iya nömerin qire qaytıla.

`JoinHandle<T>` kötew täşläge tämamlanu xəbärenä FIFO tарафына qarağay iñ yakın uñatış slotına tügel: tämamlanğän täşläkneñ tigez täşläkläre ğadättä ber tüñgeretä tämamana, bärençe tapqır taqşeruçıñ qıpışu aña tağın bloklauır. `JoinHandle<T>` `Future<Output = ExecResult<T>>` añlata, `std` astında bu psevdonim `io::Result<T>` tigez, çirek-metalda bölep-aluğa bäyle bulmağan `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` häm `abort` birälä. `JoinResultExt` näticä östenдә `exec_error`, `is_cancelled`, `is_panicked` häm `unwrap_or_cancel` birä, qımçartıw häm paniknı ayrma itep eşlärgä mömkinlek birä.

### Вакыт

`TimerWheel` dört qatlamlı ßıtlamä wäqıt tupı, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` totaştıru, buşartıw, algä süyerü häm sorawñı kapsıy; `SLOT_CNT`, `WHEEL_SPAN` häm `NS_PER_TICK` totorak slot'ların häm başlanğıç taktnı taswırlıy, `tick_ns` häm `span_ns` eş wäqıtındağı taktnı häm añlatıla torğan iñ ozyñ ozyñlıqnı qaytıla. `WHEEL_SPAN` härwäqıt taktlar belän sanala (2²⁴ takt), şuna `span_ns = WHEEL_SPAN × tick_ns`: başlanğıç 1 ms yaqınça 4.7 sät, 250 µs yaqınça 70 minüt, 125 µs yaqınça 35 minüt.

`sleep` häm `sleep_until` eşnәk `TimerNode` `Sleep` qire qaytıla, häter bölep-almağay; tirälek berençe poll wäqıtında җerenдә başyala, şuna içküç future äzer, berkait poll itelmeğän `Timeout` barı tik çik wäqıt tasvirın yazığay, tirälek tözümeğay, `node` añañ berençe poll'ınñan alda `None` qaytıla. `timeout` häm `timeout_at` `Timeout<F>` qaytıla, taimer `Elapsed` xəbär itä; `interval` `Interval` qaytıla, `tick` döri beñ algä bara häm kilmeğän taktlarnı ütkärä. `Deadline` `Instant` (barı tik `std`) yäki nänosekund oquşın qabul itä.

`register_reclaim`, `try_register_reclaim` һәм `unregister_reclaim` контекстка керүче 1 Гц кире алу хукларын идарә итә, периоды `RECLAIM_INTERVAL_NS`; теркәлгәндә буын белән `ReclaimId` кайтара; `TimerStat { fired, reclaimed }` бер кадамда активлаштырылган тораплар санын һәм үтәлгән хуклар санын хәбәр итә.

`WeakReclaim<T>` `Rc<T>`-ны зәгъыйфь референска төшереп теркә; кире алу тактысы иянең гомерен озынрак итми: һәр такытта бер тапкыр гына югарырак дәрәҗәгә күчерүне сынап карый, ия азат ителгәндә буш гамәлгә әйләнә, `is_alive` һәм `has_reclaim` икесе дә `false` кайтара, буш кавык нәкъ шуңа таянып чиркә туктап тора. `new` ияне кыера, `is_alive` турыдан-туры тормышлылыкне тикшерә.

### Туктау өлеше

Blok pool tuğlısıñan `std` feature astında. `BlockingPool` berençe `spawn`'ta berençe eşçe eşçen tözi, `idle_timeout` tan buş bulğan eşçänläre üse çığa.

- `new(cfg)`, `with_wake(cfg, wake)`: конфигурация буенча күпер яса, икенчесе кавык яңарту чыганагы белән килә.
- `spawn`: аңламаны тапшыра һәм `BlockingHandle<R>` кире кайтара.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: саннарыны күзәтү яки өлешне ябу.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: başlanğıç çik `DEFAULT_MAX_THREAD`, başlanğıç buş `DEFAULT_IDLE_TIMEOUT`; `worker_init` här eşçe eşçän berençe täşläkkän alda ber tapqır ütkerelä torğan hook, başlanğıç buş, platforma aña enerji bäyetämäläre bäyläw yäki fon QoS quyr öçen kuşlana alä.
- `BlockingHandle` `Future<Output = io::Result<R>>` кабуллый, `is_finished`, `cancel` һәм `abort` бирә, колланылманы ташлау бурычны кире ала.
- `spawn_blocking` һәм `try_spawn_blocking`: хәзерге керелгән контексткә аңламаны тапшыру.

### Төп аша уяту һәм хаталар

`WakeDrainQueue` — ия трены ягындагы билетләр почтасы, `set_remote_wake` кавык яңарту чыганагын урнаштыра; `WakeReturn` — ерак тренга тапшырылган җитештерүче кулы.

Һәр төп контекстының килгәнләр сандыгы иялек иткән потоң һәм контекст номеры белән бүленгән теркәлмә таблицага теркәлә, бурыч билетлары кире агынганда гына номер буенча җитештерүче колланылмасы алына. Килгәнләр сандыгы ябылганда гына теркәлмәдән алына, соң килгән билетлар җибәрүче урынында бүленә.

`ExecError` täşläk qımçartıw, täşläk panik, igläç iä yuq häm igläç iä yağılğän ayrım itä; `std` astında `std::io::Error` itep, çirek-metalda `hio_trait::IoError` itep aylana, häm konkret säbebe başlanğıci sistem kod feldä kodlanә, şuna `JoinResultExt` tağın qımçartıw häm paniknı ayrap tota. `TaskWakeRef` 8 bayt nöl atomik qulnı saqlıy, `TaskHdr` 56 baytnı saqlıy, ikeñe compile-time `assert_size!` belän totaştpıla.

## Перформанс бәяләве җентекле мәгълүматлары

${ ./bench/detail.md }
