# hio_exec

Nucleul de planificare monocentru al hio. Un fir de sistem operațional deține exclusiv un nucleu de execuție; taskurile, coada de gata, roata temporală și piscina de blocare aparțin acestui fir, iar calea fierbinte de planificare nu folosește blocaje și nu emite instrucțiuni atomice.

Oferă straturilor superioare trei lucruri: crearea și trezirea taskurilor, trezirea taskurilor la termen limită și predarea apelurilor de blocare firelor din afara nucleului. Evenimentele de finalizare sunt furnizate de driverul apelantului, deci același nucleu poate rula atât pe drivere reale de platformă, cât și pe un backend de testare determinist, în memorie pură.

## Evaluarea performanței

${ ./bench.md }

## Caracteristici principale

- Numărare de referințe cu bias: antetul de 56 de octeți al taskului folosește o numărătoare obișnuită pe firul proprietar; doar trezitoarele clonate inter-nuclear trec prin numărătoarea remote. Trezirea locală, clonarea și eliberarea sunt toate citiri/scrieri obișnuite.
- Sloturi de taskuri paginate: cinci clase de dimensiune de la 128 la 2048 de octeți, aliniate la 16 octeți, se decupează din pagini de 16 KiB; fiecare nucleu păstrează în cache blocurile libere, calea fierbinte de derivare și finalizare nu emite instrucțiuni atomice, iar adresa rămâne invariantă pe toată durata de viață a taskului; când toate blocurile unei pagini întregi sunt returnate, pagina este restituită direct allocatorului global; o clasă de dimensiune neutilizată timp de o bătăi de 1 Hz consecutiv înapoiază și blocurile cache-uite în pagini, astfel încât nucleele libere nu rețin memorie pe termen lung. Future-urile cu cerințe de aliniere peste 16 octeți revin la alocare independentă pe heap.
- Trezire de rădăcină zero-atomică: trezitorul future-ului de rădăcină al `block_on` plasează contorul de referințe și bitul de trezire în unitățile obișnuite ale firului deținător; trezirea locală, clonarea și eliberarea nu emit instrucțiuni atomice; doar trezitorii clonați în alte fire sunt promoți la referințe puternice și notifică bucla prin câmpuri atomice. Trezirea inter-nucleară este emisă printr-o poziție de cârlig fără blocaj, eliminând încuietoarea la fiecare trezire; la semnalizarea închiderii se așteaptă mai întâi ieșirea semnalelor inter-nucleare în tranzit, apoi referințele locale restante sunt convertite în contor de referințe puternice, iar trezitorii întârziați sunt reciclați de ultimul fir care îi eliberează.
- Intrare unică în buclă: executorul efectuează o singură intrare în context pe tură; biletele de trezire, avansarea timpului și pornirea taskurilor reutilizează aceeași stare de intrare; pe o tură fără cronometre, recuperarea ceasului se eșantionează pe traseu lent la un bătăi de 64 de ture, iar buclele libere sau strict locale nu mai apelează ceasul la fiecare tură.
- Rotire adaptivă condusă de treziri la distanță: bugetul de așteptare se reia la `SHORT_SPIN_CNT` doar când biletele au curs efectiv între nuclee sau când future-ul de rădăcină observă o trezire la distanță; fiecare rotire care nu primește muncă se înjumătățește. O buclă de I/O strict monocentru nu mai efectuează nicio rotire înainte de așteptarea în nucleu, iar la o rafală a producătorilor la distanță prinde imediat următoarea trezire.
- Taskurile nu dețin referințe: taskurile derivate prin contextul nuclear înregistrează doar numărul de context, indicatorul coșului de primire și generația, economisind o operație de incrementare și o operație de decrementare a contorului de referințe; biletele inter-nucleare ajung direct în acel coș de primire, fără scanare a registrului global. Coșul de primire se reutilizează pe generații; biletele expirate sunt returnate expeditorului, astfel încât trezitorii întârziați nu scriu în contextul nou.
- Coadă de gata fără alocare: un inel fix de 2 KB rezident în memoria L1, plus un slot pentru ultima trezire și o listă invazivă de overflow care reutilizează câmpurile antetului de task; după ce vârfura se retrage, coada revine la ocupația fixă.
- Planificare în timp constant: roata de timp pe 4 niveluri, cu 64 de sloturi bitmap, ocupă în total 4 KB; următorul termen limită este calculat o singură dată prin rotirea bitmap-ului și numărarea zerourilor de la coadă, sărind peste toate sloturile goale; se oferă, de asemenea, un `TimerSlot` independent, care poate fi reinstalat pe loc și anulat. `with_tick_ns` poate modifica intervalul de timp la 250 µs sau 500 µs, păstrând neschimbată structura cu 4 niveluri și 64 de sloturi, precum și ocuparea de 4 KB; durata totală reprezentabilă pe o rundă scade odată cu reducerea intervalului. Termenii limita sub-graduati folosesc o cale rapidă cu precizie de nanosecunde; până la expirare, lista înlănțuită rămâne neschimbată, iar la trecerea între niveluri, întreaga listă a elementelor expirate este redistribuită în bloc, menținând ordinea FIFO în cadrul aceluiași slot. Anularea în masă efectuează o singură recalculare după eliminarea valorii minime curente, evitând reexaminarea element cu element.
- Ceas de perete leneș și hook-uri la trezire: `now_ns` / `now_ms` citesc ceasul monoton din cache-ul executantului fiecărei runde; `wall_clock_us` / `wall_clock_ms` folosesc o calibrare leneșă pentru a evita apelurile de sistem `clock_gettime` de înaltă frecvență; `register_wake_hook` permite grupurilor de conexiuni sau mașinilor de stări să înregistreze callback-uri cu overhead redus după revenirea din trezirea de către nucleu, pe generații.
- Planificare pe grupuri ponderate: grupurile auxiliare de planificare selectează opțiunea optimă pe baza timpului de rulare virtual minim scalat; conversia cotelor folosește inverse precalculate în format fix, permițând facturarea printr-o singură operație de înmulțire-acumulare și o deplasare la dreapta, fără împărțiri întregi; la fiecare interogare, facturarea se bazează pe diferența de ceas de perete, iar o facturare individuală are ca limită superioară o fereastră cooperantă; timpul în care un fir de nucleu este preluat de sistemul de operare nu este înregistrat în grupul preluat; blocarea reală în interiorul unui `poll` este, de asemenea, înregistrată ca o singură fereastră, deoarece a preluat nucleul întreg, iar sarcinile blocate ar trebui gestionate de grupul de blocare; nucleele care nu au folosit niciodată grupuri auxiliare omit complet resetarea în stare de inactivitate.
- Recuperarea memoriei libere: cârligul de recuperare de 1 Hz avansează odată cu bucla; tabelul de sloturi, piscina de tampon sau un driver pot astfel restitui memorie fizică liberă, fără a necesita o sarcină periodică dedicată; cârligul este stocat într-o tabelă de sloturi dense cu generații, deînregistrarea și verificarea stării live sunt operații în timp constant, instantaneul bătăului reutilizează același tampon, iar în regim stabil nu se mai efectuează alocări; clasele de dimensiune libere ale tabelului de sloturi de taskuri sunt, de asemenea, atașate acestui bătăi, iar ora următoare de recuperare este inclusă în pragul de așteptare doar când există efectiv blocuri în cache.
- Pornire difuză a piscinei de blocare: primul task de blocare creează primul fir de lucru; după depășirea timpului limită la gol, firul iese de la sine; nucleele care nu folosesc capacitatea de blocare nu rămân cu fire reziduale; rezultatul este returnat printr-un canal fără blocaj cu o singură valoare, iar așteptarea prin interogare nu blochează; anularea și închiderea piscinei se traduc în erori explicite.
- Închidere ordonată: executorul închide mai întâi trezirea rădăcină, apoi anulează taskurile active, golește roata temporală, unește firele de lucru și abia la final eliberează driverul; trezirile întârziate ating doar semnalul deja închis.
- Dublă pistă `no_std` + `alloc`: trăsătura implicită `std` oferă ceasul de sistem, piscina de fire de blocare și conversia erorilor din biblioteca standard; cu trăsătura implicită dezactivată, nucleul de planificare, roata temporală și coșul de primire a biletelor se compilează integral, starea locală fiind preluată de o interfață unificată de sloturi; pe platformele bare-metal se poate folosi `register_bare_tls_hook` pentru a înregistra un callback „numărul nucleului curent + pointerul de slot pe nucleu", iar în lipsa registrării se revine la slotul static încorporat al nucleului 0.

## Dispoziția fișierelor

- `src/lib.rs`: Prezentare generală la nivel de pachet și exportul interfețelor publice.
- `src/task/`: Antetul sarcinii, numărarea referințelor cu bias, mașina de stări și handle-urile brute ale sarcinilor.
- `src/slab.rs`: Cache pe nucleu pentru sloturi de sarcini pe clase de dimensiune, fragmentare în blocuri de pagini de 16 KiB și reciclare la nivel de pagină.
- `src/tls.rs`: Sloturi unificate pentru starea locală pe nucleu, starea locală a firului gazdă și callback-uri pentru sloturile bare-metal.
- `src/cold_mutex.rs`: Excludere reciprocă pe căile rare: `Mutex` la nivel de gazdă sau lock de auto-spin pe un singur octet bare-metal.
- `src/portable.rs`: Convergență în caz de panică, terminare la depășirea numărării referințelor și revenire prin cedare.
- `src/waker.rs`: Tabel de trezire cu două căi, trezitori împrumutați și cutii poștale pentru tichete inter-nucleu.
- `src/queue/`: Inelul de sarcini gata, lista înlănțuită de depășire, bugetul cooperant și contextul nucleului.
- `src/timer/`: Roata de timp, primitivele de somn și timeout, temporizarea periodică și hook-urile de reciclare.
- `src/blocking.rs`: Grup de fire pentru blocări, creat la cerere și care se retrage la inactivitate (doar `std`).
- `src/exec/`: Bucla executantului, ceasul de sistem și ordinea de închidere.
- `src/join.rs`: Handle-uri pentru conectarea sarcinilor și extinderea rezultatelor.
- `src/comb.rs`: `join`, `try_join`, `select` și `Either` fără alocări.
- `src/error.rs`: Cauzele eșecului sarcinilor.
- `examples/exec_loop.rs`: Demonstrație completă: crearea de sarcini derivate, cedarea, temporizarea, blocarea și curățarea la închidere.

## Utilizare și interfață

```rust
//! Conducerea unui `Executor` pe un backend mock determinist: derivare de taskuri,
//! cedare colaborativă, așteptare pe `sleep`, `interval` și `timeout`, transfer
//! unui closure de blocare, montare a unui cârlig de recuperare de 1 Hz,
//! precum demonstrarea anulării taskurilor de fundal la distrugerea executorului.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// :/// Înregistrează numărul de bătăi de recuperare primite.
struct TickHook {
  /// Numărul de bătăi primite.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setează un flag când future-ul care îl deține este eliminat.
struct DropProbe {
  /// Flag partajat cu firul principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valori colectate în demonstrație.
struct Summary {
  /// Ieșirea taskului derivat, citită prin `JoinResultExt`.
  joined: u32,
  /// Ieșirea taskului derivat prin intrare liberă.
  nested: u32,
  /// Ieșirea closure-ului de blocare transferat.
  offloaded: u32,
  /// Numărul de bătăi de recuperare primite în timpul somnului future-ului de rădăcină.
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
    // Taskul derivat cedează de trei ori înainte de a produce o valoare.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Intrarea liberă indică contextul în care firul curent a intrat.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Closure-ul de blocare rulează în afara nucleului, iar rezultatul este raportat prin buclă.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // O bătăi per ciclu, furnizată de aceeași roată temporală de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // `sleep`-ul intern depășește termenul limită, astfel încât competiția expiră mai întâi.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Taskul anulat raportează anularea, nu o valoare de returnare.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // După ce ceasul simulat traversează un interval, cârligul de 1 Hz se activează.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Taskul de fundal așteaptă aici; distrugerea executorului îl anulează.
    // Sonda este capturate de future, astfel încât un task neinterogat o va tot elibera.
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

Demonstrarea completă se găsește în `examples/exec_loop.rs`, rulat pe backendul de testare determinist.

## Interfață

### Executor

`Executor<D, C = SystemClock>` este aliasul în `std` pentru `ExecutorWithClock<D, C>`, legând un context nuclear de un driver; bare-metal nu are ceas de sistem, deci `Executor<D, C>` impune specificarea explicită a tipului de ceas. O singură structură generică poartă ambele variante de construcție, iar ordinea buclei și închiderii se scrie o singură dată.

- `new`, `with_driver_clock`, `with_clock`: construcție cu ceasul de sistem, cu ceasul propriu al driverului sau cu un ceas arbitrary; `new` este disponibil doar sub `std`.
- `driver`, `ctx`, `local_wake`, `enter`: recuperează driverul, contextul nuclear, handle-ul de trezire în buclă, sau intră în context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivare de taskuri, submiterea unui closure de blocare, configurarea piscinei înainte de crearea acesteia; ultimele două există doar sub `std`.
- `set_poll_budget`, `poll_budget`: instalarea sau citirea bugetului de interogare; `PollBudget` distingue bugetul de taskuri colaborative de cel de interogare activă în modul utilizator, `from_mode` mapând `PollMode::BusyPoll` la o fereastră de rotire de cel mult 50 µs, în timp ce celelalte strategii de așteptare păstrează bugetul de întrerupere.
- `register_reclaim`, `unregister_reclaim`: adaugă sau elimină hook-uri de recuperare la 1 Hz.
- `block_on`: conduce future-ul de rădăcină. La fiecare tură se golește mai întâi biletele inter-nucleare, se avansează roata temporală și bătăile de recuperare, apoi se execută o rundă de buget colaborativ; calea rapidă monocentru intră direct în următoarea tură atâta timp cât coada locală, biletele așteptate sau trezirea de rădăcină conțin încă muncă, așteptând doar când toate trei sunt goale. Fără cronometre și cu `has_dirty_reclaim()` al driverului fals, se trece `None` pentru blocare infinită, altfel se așteaptă cu limită până la cel mai apropiat termen limită. Verificarea golirii cozii locale citește doar contorul de lungime, fără scanarea inelului de gata. Pe o tură în care roata temporală nu are termene, nu are cârlig de recuperare și driverul nu este „murdar", se omite citirea ceasului, iar citirea rămâne la poziția de la ultima avansare; termenele limită relative și bătăile periodice montate ulterior reîmprospătă întâi citirea prin ceas, apoi o rezolvă în timp absolut. Reintrarea într-un future condus de sine produce o eroare directă.
- Implementează `Clock` și `LocalSpawn`; distrugerea închide semnalul, anulează taskurile, unește firele de lucru și eliberează driverul, într-o ordine fixă.

`SystemClock` are ca origine `Instant`, cu citiri în nanosecunde monotone, excluzând timpul de hibernare al sistemului; este disponibil doar sub `std`. Pe bare-metal, apelatorul își trece propriul `Clock` prin `with_clock`.

### Context nuclear și taskuri

`CoreContext` deține coada de gata, tabelul de taskuri active, roata temporală, lădița de bilete inter-nuclear și piscina de blocare.

- `new`, `with_now_ns`: creează de la zero sau dintr-o lectură dată.
- `enter`: intră în context până la distrugerea pazașului; `spawn` derivă un task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: execută o rundă de buget de cooperare, rulează până la idle, sau procesează doar biletele remote.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avansarea și interogarea liniei temporale; `next_deadline_ns` citește dintr-un cache reîmprospătat la fiecare montare, dezactivare și avansare; interogarea în sine nu împrumută roata temporală.
- `next_slab_reclaim_ns`: următoarea bătăi de 1 Hz pentru recuperarea sloturilor libere de taskuri, returnată doar când există blocuri în cache.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` există doar sub `std`.

Coada de sarcini gata este condusă de `CoreContext::drive_budget` și `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` și `clear` sunt detalii de implementare interne ale crate-ului. `drive_budget` returnează `DriveStat { polled, has_more }`. `COOP_BUDGET` este bugetul cooperant public; capacitatea inelului, limita superioară pentru preluările LIFO și formele fixe sunt constante de implementare ale crate-ului, fără nume expuse extern.

`spawn_local` și `try_spawn_local` derivatează taskuri în contextul curent aflat la intrare, `yield_now` cedează o singură dată și lasă rearanjarea pe partea FIFO. `RawTask` oferă planificare, anulare, trezire și conectare la nivel de task; `TaskSched` este contractul de planificare purtat de task, `TaskHdr` este antetul de task de 56 de octeți fix, iar `current_owner_id` returnează numărul de deținător al firului curent.

Taskul de agregare care așteaptă `JoinHandle<T>` este plasat pe partea FIFO de notificarea de finalizare, nu în slotul de trezire recent: taskurile de același nivel care tocmai s-au terminat încheie de obicei în aceeași tură, iar rularea mai întâi a partenerului de agregare l-ar bloca doar din nou. `JoinHandle<T>` implementează `Future<Output = ExecResult<T>>`; sub `std` aliasul este `io::Result<T>`, pe bare-metal este `hio_trait::IoResult<T>` independent de alocare; se oferă `is_finished`, `cancel`, `detach` și `abort`. `JoinResultExt` oferă pe rezultat `exec_error`, `is_cancelled`, `is_panicked` și `unwrap_or_cancel`, permițând tratarea distinctă a anulării și a panicii.

### Programare temporală

`TimerWheel` este o roată de timp pe 4 niveluri cu bitmap; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` și `next_deadline_ns` acoperă montarea, anularea, avansarea și interogarea; `SLOT_CNT` și `WHEEL_SPAN` sunt constante de implementare ale crate-ului, `NS_PER_TICK` este intervalul de timp implicit public, iar `NS_PER_TICK_NZ` este forma sa `NonZeroU64` utilizată de constructorii de intervale; `tick_ns` și `span_ns` raportează intervalul de timp curent și durata maximă reprezentabilă. `WHEEL_SPAN` este întotdeauna exprimat în intervale de timp (2²⁴ de tick-uri), deci `span_ns = WHEEL_SPAN × tick_ns`: la valoarea implicită de 1 ms, aproximativ 4,7 ore; la 250 µs, aproximativ 70 de minute; la 125 µs, aproximativ 35 de minute.

`sleep` și `sleep_until` returnează `Sleep` cu un `TimerNode` încorporat, fără alocare; nodul se inițializează la loc la prima interogare, deci un `Timeout` a cărui future intern este deja gata și care nu este niciodată interogat scrie doar descrierea termenului limită, fără a construi nodul, iar `node` returnează `None` până la prima sa interogare. `timeout` și `timeout_at` returnează `Timeout<F>`, expirarea raportând `Elapsed`; `interval` returnează `Interval`, iar `tick` avansează ciclic, sărind bătăile acumulate. `Deadline` acceptă `Instant` (doar `std`) sau o citire în nanosecunde.

`register_reclaim`, `try_register_reclaim` și `unregister_reclaim` gestionează hook-urile de reciclare de 1 Hz care intră în context, cu o perioadă de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportează numărul de noduri declanșate și numărul de hook-uri executate într-o singură avansare. Înregistrarea se face în contextul în care se află apelul sau în contextul numit de `Executor`/`CoreContext`; `ReclaimId` returnat înregistrează contextul proprietar și cheia slotului cu generația sa, și este `!Send`: anularea verifică doar proprietarul, indiferent de contextul curent; după distrugerea proprietarului, se returnează `false`.

`WeakReclaim<T>` degradează `Rc<T>` la referință slabă și apoi înregistrează; ritmul de reclaimer nu prelungește durata de viață a deținătorului: la fiecare ciclu se încearcă o singură promovare, iar dacă deținătorul a fost eliberat, operația devine nulă; `is_alive` și `has_reclaim` returnează ambele `false`, bucla de așteptare stacionează astfel indefinit. `new` împachetează deținătorul, `is_alive` verifică direct existența.

### Piscina de blocare

Piscina de blocare este în totalitate sub trăsătura `std`. `BlockingPool` creează primul fir de lucru doar la prima `spawn`; firele inactive mai mult de `idle_timeout` ies de la sine.

- `new(cfg)`, `with_wake(cfg, wake)`: creează o piscină conform configurației; cea de-a doua atașează o sursă de trezire a buclei.
- `spawn`: trimite închisorii și returnează `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observă contoarele sau închide piscina.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: plafon implicit `DEFAULT_MAX_THREAD`, gol implicit `DEFAULT_IDLE_TIMEOUT`; `worker_init` este un cârlig rulat o singură dată de fiecare fir de lucru înainte de primul task, implicit fără acțiune; platforma îl poate folosi pentru a configura legarea pe nucleu de eficiență energetică sau QoS de fundal.
- `BlockingHandle` implementează `Future<Output = io::Result<R>>`, oferind `is_finished`, `cancel` și `abort`; abandonarea handle-ului anulează taskul.
- `spawn_blocking` și `try_spawn_blocking`: trimit închisorile în contextul curent intrat.

### Trezire inter-nucleară și erori

`WakeDrainQueue` este cutia de primire a biletelelor pe partea firului deținător; `set_remote_wake` instalează sursa de trezire a buclei; `WakeReturn` este maneta de producător livrată firului remote.

Tichetele inter-nucleu ajung direct la pointerul cutiei poștale din înregistrarea sarcinii, fără a trece printr-un registru și fără a bloca; cutia poștală este reutilizată pe generații, iar tichetele cu generații necorespunzătoare sunt returnate nemodificate expeditorului, astfel încât trezitorii întârziați nu vor scrie în noul context; la distrugerea contextului, cutia poștală revine în pool-ul de reutilizare al procesului, în loc să fie anulată.

`ExecError` diferențiază anularea taskului, panica taskului, lipsa executorului și executorul închis; sub `std` se convertează în `std::io::Error`, pe bare-metal în `hio_trait::IoError`, cauza specifică fiind codificată în câmpul de cod de sistem brut, astfel încât `JoinResultExt` poate tot distinge anularea de panică. `TaskWakeRef` rămâne un handle de 8 octeți zero-atomic, `TaskHdr` rămâne 56 de octeți, ambele fixate prin `assert_size!` la compilare.

## Detaliile evaluării performanței

${ ./bench/detail.md }
