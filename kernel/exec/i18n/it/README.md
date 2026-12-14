# hio_exec

Kernel di scheduling a core singolo di hio. Un thread del sistema operativo occupa in esclusiva un core di esecuzione; task, code di ready, wheel temporali e pool di blocco appartengono tutti a tale thread. Il percorso caldo di scheduling non utilizza lock né emette istruzioni atomiche.

Offre tre funzionalità al livello superiore: creare e risvegliare task, risvegliare task in base a una scadenza e affidare le chiamate bloccanti a thread esterni al core. Gli eventi di completamento vengono inseriti dal driver del chiamante, quindi lo stesso kernel può funzionare sia su driver di piattaforme reali sia su un backend di test deterministico puramente in memoria.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Conteggio dei riferimenti con bias: nell’intestazione del task da 56 byte il thread proprietario usa conteggi ordinari; solo i waker clonati tra core usano il conteggio remoto, mentre risveglio, clonazione e rilascio locali sono semplici letture e scritture.
- Slot per task a paginazione: cinque classi di dimensione da 128 a 2048 byte, allineate su 16 byte, tagliate da pagine di 16 KiB. Ogni core mette in cache i blocchi liberi; il percorso caldo di spawn e completamento non emette istruzioni atomiche e l'indirizzo resta invariato per l'intera durata del task. Quando tutti i blocchi di una pagina vengono restituiti, la pagina viene riconsegnata direttamente all'allocator globale; una classe di dimensione non utilizzata per un intero tick a 1 Hz fa flush dei blocchi in cache alla pagina, così un core inattivo non trattiene memoria per lunghi periodi. Un future con requisiti di allineamento superiori a 16 byte ricade su un'allocazione di heap indipendente.
- Wakeup radice a zero atomiche: il wake-up del future radice di `block_on` colloca il contatore di riferimenti e la flag di wake-up nelle unità ordinarie del thread proprietario; wake-up locali, clonazione e rilascio non emettono istruzioni atomiche. Solo i wake-up clonati su un altro thread vengono promossi a riferimenti forti e notificano il loop tramite campi atomici. Il wake-up inter-core viene emesso tramite uno slot di hook senza lock, eliminando la necessità di lockare a ogni wake-up; al segnale di chiusura si attende prima che i segnali inter-core in volo terminino, poi si convertono i riferimenti locali residui in contatori di riferimenti forti e il wake-up tardivo viene recuperato dall'ultimo thread che lo rilascia.
- Loop a singola entry: l'esecutore effettua un'unica entry nel contesto per ogni giro; ticket di wake-up, avanzamento del tempo e drive dei task riutilizzano lo stesso stato di entry. Un giro senza timer campiona in modo pigro il clock di recovery ogni 64 giri; i loop inattivi o puramente locali non chiamano più il clock a ogni giro.
- Spin adattivo guidato da wake-up remoti: il budget di stallo viene resettato a `SHORT_SPIN_CNT` solo quando un ticket effettivamente torna inter-core o quando il future radice osserva un wake-up remoto; a ogni spin senza lavoro il budget si dimezza. Un loop I/O a core singolo ha così zero spin prima di attendere in kernel, ma riesce a catturare il wake-up immediatamente successivo a un burst da un producer remoto.
- I task non mantengono riferimenti: i task derivati tramite un contesto di core registrano solo il numero del contesto, il puntatore alla casella in ingresso e la generazione; spawn e rilascio evitano ciascuno un'operazione di conteggio riferimenti. I ticket inter-core cadono direttamente nella casella in ingresso, senza più scansioni della tabella di registrazione globale. La casella viene riutilizzata per generazione; i ticket scaduti restano al mittente, così un wake-up tardivo non scrive nel nuovo contesto.
- Coda dei task pronti senza allocazioni: un anello fisso da 2 KB resta residente nella cache L1; vi sono inoltre uno slot per il risveglio più recente e una lista intrusiva di overflow che riutilizza i campi dell’intestazione del task. Quando il picco si esaurisce, la coda torna a occupare uno spazio fisso.
- Temporizzazione a tempo costante: una ruota temporale a bitmap con 64 slot su 4 livelli occupa in totale 4 KB; la scadenza successiva viene determinata in un'unica passata tramite rotazione della bitmap e conteggio degli zeri di coda, saltando tutti gli slot vuoti; è inoltre disponibile un `TimerSlot` indipendente, ricaricabile in loco e annullabile. `with_tick_ns` consente di impostare il tick a 250 µs o 500 µs; la disposizione a 64 slot su 4 livelli e l'occupazione di 4 KB restano invariate, mentre la durata massima rappresentabile in un ciclo completo si riduce al diminuire del tick; le scadenze sub-tick seguono un percorso rapido a nanosecondi precisi: finché non è giunto il termine la lista collegata non viene modificata; in caso di cascata tra livelli l'intera lista delle scadenze viene ridistribuita in blocco, mantenendo l'ordine FIFO all'interno dello stesso slot. L'annullamento in blocco esegue un solo ricalcolo dopo la rimozione del valore minimo corrente, evitando un nuovo scan elementare.
- Orologio a muro pigro e hook post-sveglia: `now_ns` / `now_ms` leggono l'orologio monotono memorizzato nella cache per turno dell'esecutore; `wall_clock_us` / `wall_clock_ms` impiegano una calibrazione pigra per evitare chiamate di sistema `clock_gettime` ad alta frequenza; `register_wake_hook` consente a pool di connessioni o macchine a stati di registrare callback a basso costo da eseguire al ritorno dal kernel dopo una sveglia, su base generazionale.
- Scheduling a gruppi ponderati: i gruppi di scheduling ausiliari vengono selezionati in base al tempo di esecuzione virtuale scalato minimo; la conversione delle quote impiega il reciproco fisso precalcolato, sufficiente una moltiplicazione-accumulo e uno shift a destra per la contabilizzazione, senza più divisioni intere; ogni poll addebita in base alla differenza dell'orologio a muro, con una singola addebitazione limitata superiormente da una slice collaborativa; il tempo in cui un thread del core viene preemptato dal sistema operativo non viene imputato al gruppo preemptato; anche un blocco effettivo all'interno del poll viene addebitato come una sola slice, poiché il thread occupa già l'intero core e il task bloccato dovrebbe essere delegato al pool di blocchi; i core che non hanno mai utilizzato gruppi ausiliari saltano completamente il reset di inattività.
- Recupero della memoria inattiva: un hook di recovery a 1 Hz avanza con il loop; tabelle di slot, pool di buffer o driver possono così restituire la memoria fisica inattiva, senza bisogno di un task periodico dedicato. Gli hook risiedono in una tabella di slot densa con generazione; deregistrazione e verifica di attività sono a tempo costante, la snapshot del tick riusa lo stesso buffer e in regime stazionario non avvengono più allocazioni. Le classi di dimensioni inattive della tabella di slot dei task sono agganciate a questo stesso tick, e il tempo del prossimo recovery viene incluso nel limite di stallo solo se esistono effettivamente blocchi in cache.
- Pool di blocco a avvio pigro: il primo task bloccante crea il thread worker; dopo il timeout di inattività il thread si auto-termina, e i core che non usano la capacità di blocco non lasciano thread residui. Il risultato viene restituito tramite un canale a singolo valore senza lock; il thread attendente non locka durante il polling, e sia la cancellazione che la chiusura del pool si traducono in errori espliciti.
- Chiusura ordinata: l’esecutore chiude per prima cosa il risveglio radice, poi annulla i task attivi, svuota la ruota temporale, esegue il join dei thread di lavoro e solo alla fine rilascia il driver; i risvegli tardivi raggiungono soltanto un segnale già chiuso.
- Doppia traccia `no_std` + `alloc`: la feature predefinita `std` fornisce orologio di sistema, pool di thread bloccanti e conversione errori della libreria standard; disattivando le feature predefinite, il kernel di scheduling, la wheel temporale e le caselle in ingresso dei ticket si compilano integralmente; lo stato locale passa a essere gestito da un'interfaccia di slot unificata. Le piattaforme bare-metal possono registrare con `register_bare_tls_hook` un callback "numero di core corrente + puntatore allo slot per core"; in assenza di registrazione si ricade sullo slot statico incorporato del core 0.

## Struttura dei file

- `src/lib.rs`: panoramica a livello di pacchetto ed esportazione delle interfacce pubbliche.
- `src/task/`: intestazioni dei task, conteggio dei riferimenti con bias, macchine a stati e handle grezzi dei task.
- `src/slab.rs`: cache per slot di task per classe dimensionale e per core, suddivisione in blocchi da 16 KiB e riciclo a livello di pagina.
- `src/tls.rs`: slot unificati per lo stato per-core, dati thread-loc dell'host e callback per slot in modalità bare-metal.
- `src/cold_mutex.rs`: mutua esclusione per percorsi freddi: `Mutex` dell'host o spinlock a un byte in modalità bare-metal.
- `src/portable.rs`: convergenza in caso di panic, terminazione per overflow del conteggio dei riferimenti e resa del tempo di esecuzione come fallback.
- `src/waker.rs`: tabelle di risveglio a doppio percorso, waker presi in prestito e caselle di posta per ticket inter-core.
- `src/queue/`: anello delle task pronte, liste di overflow, budget collaborativo e contesto per-core.
- `src/timer/`: ruote temporali, primitive per sonno e timeout, temporizzatori periodici e hook per il riciclo.
- `src/blocking.rs`: pool di thread per blocchi creati on-demand e terminati in inattività (solo `std`).
- `src/exec/`: ciclo dell'esecutore, orologio di sistema e sequenza di spegnimento.
- `src/join.rs`: handle per l'unione di task ed estensioni dei risultati.
- `src/comb.rs`: `join`, `try_join`, `select` ed `Either` senza allocazioni.
- `src/error.rs`: cause di fallimento dei task.
- `examples/exec_loop.rs`: esempio completo: spawn di task derivati, cessione del tempo, temporizzazione, blocchi e pulizia allo spegnimento.

## Utilizzo e interfacce

```rust
//! Guida un `Executor` su un backend mock deterministico: spawn di task,
//! yield cooperativo, attesa di sleep, interval e timeout, offload di un
//! closure bloccante, montaggio di un hook di recovery a 1 Hz, e dimostrazione
//! della cancellazione dei task di sfondo alla distruzione dell'esecutore.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Conta i tick di recovery ricevuti.
struct TickHook {
  /// Numero di tick ricevuti.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Imposta una flag quando il future che lo detiene viene scartato.
struct DropProbe {
  /// Flag condiviso con il thread principale.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valore di esempio raccolto.
struct Summary {
  /// Output del task derivato, letto tramite `JoinResultExt`.
  joined: u32,
  /// Output di un task derivato tramite l'ingresso libero.
  nested: u32,
  /// Output della closure bloccante offloadata.
  offloaded: u32,
  /// Numero di tick di recovery ricevuti durante il sonno del future radice.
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
    // Il task derivato effettua tre yield prima di produrre il valore.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'ingresso libero punta al contesto di entry di questo thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // La closure bloccante viene eseguita fuori dal core e riporta il risultato tramite il loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un tick per periodo, forniti dalla stessa wheel di 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Il sleep interno supera il deadline, quindi la corsa scade per prima.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Il task cancellato riporta la cancellazione anziché un valore di ritorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Dopo che l'orologio simulato ha superato un intervallo, l'hook a 1 Hz viene attivato.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Il task di sfondo è in stallo qui; lo scarto dell'esecutore lo cancella.
    // La sonda è catturata dal future, quindi un task non pollato la scarta comunque.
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

Per una demo completa, vedere `examples/exec_loop.rs`, eseguita sul backend di test deterministico.

## Interfaccia

### Esecutore

`Executor<D, C = SystemClock>` è un alias di `ExecutorWithClock<D, C>` in regime `std`, che lega un contesto di core a un driver; il bare-metal non dispone di un orologio di sistema, pertanto `Executor<D, C>` richiede la specificazione esplicita del tipo di clock. Un unico struct generico ospita entrambe le varianti; il loop e l'ordine di chiusura vengono scritti una sola volta.

- `new`, `with_driver_clock`, `with_clock`: costruzione rispettivamente con l'orologio di sistema, l'orologio proprio del driver o un orologio arbitrario; `new` è disponibile solo in regime `std`.
- `driver`, `ctx`, `local_wake`, `enter`: restituiscono il driver, il contesto del core o l’handle di risveglio del loop, oppure consentono di entrare nel contesto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: spawn di task, sottomissione di una closure bloccante, configurazione del pool prima della sua creazione; gli ultimi due esistono solo in regime `std`.
- `set_poll_budget`, `poll_budget`: installazione o lettura del budget di polling; `PollBudget` distingue tra budget per task cooperativi e budget di busy-polling in user space; `from_mode` mappa `PollMode::BusyPoll` in una finestra di spin non superiore a 50 µs, mentre le altre strategie di attesa mantengono il budget di interruzione.
- `register_reclaim`, `unregister_reclaim`: aggiungono o rimuovono hook di recupero a 1 Hz.
- `block_on`: guida il future radice. A ogni giro si svuotano prima i ticket inter-core, si avanza la wheel temporale e i tick di recovery e si esegue un giro di budget cooperativo; il percorso rapido a core singolo passa direttamente al giro successivo se la coda locale, i ticket pendenti o il wake-up radice contengono ancora lavoro, e attende solo quando tutti e tre sono vuoti. In assenza di timer e con `has_dirty_reclaim()` del driver false si passa `None` per un blocco infinito; altrimenti si attende in modo limitato al deadline più prossimo. Il controllo della coda locale vuota legge solo il contatore di lunghezza, senza scansionare l'anello di ready. Un giro in cui la wheel non ha deadline, non ha hook di recovery e il driver non è dirty salta la lettura del clock; la lettura resta ferma all'ultima posizione di avanzamento. I deadline relativi e i tick periodici montati successivamente aggiornano prima la lettura con il clock, poi la risolvono in tempo assoluto. Il reingresso all'interno di un future guidato dallo stesso esecutore restituisce un errore diretto.
- Implementa `Clock` e `LocalSpawn`; il distruttore chiude il segnale, annulla i task, esegue il join dei thread di lavoro e rilascia il driver secondo un ordine fisso.

`SystemClock` ha come origine `Instant` e restituisce letture in nanosecondi monotoni, escludendo il tempo di hibernation del sistema; è disponibile solo in regime `std`. Sul bare-metal il chiamante fornisce il proprio `Clock` tramite `with_clock`.

### Contesto del core e task

`CoreContext` contiene la coda dei task pronti, la tabella dei task attivi, la ruota temporale, l’inbox dei ticket tra core e il pool di blocco.

- `new`, `with_now_ns`: creano un’istanza partendo da zero o da una lettura specificata.
- `enter`: entra nel contesto finché il guard non viene distrutto; `spawn` crea un task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eseguono un ciclo nell’ambito del budget cooperativo, proseguono fino all’inattività oppure elaborano solo i ticket remoti.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanzamento e interrogazione della timeline; `next_deadline_ns` legge una cache rinfrescata a ogni montaggio, dismissione e avanzamento; la query non prende in prestito la wheel temporale.
- `next_slab_reclaim_ns`: prossimo tick a 1 Hz per il recovery degli slot per task inattivi, restituito solo in presenza di blocchi in cache.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` sono disponibili solo con `std`.

La coda delle task pronte è guidata da `CoreContext::drive_budget` e `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` e `clear` sono dettagli di layout interni al crate. `drive_budget` restituisce `DriveStat { polled, has_more }`. `COOP_BUDGET` è il budget collaborativo pubblico; capacità dell'anello, limite di prelievi consecutivi LIFO e forma fissa sono costanti di layout interne al crate, non nominate dall'esterno.

`spawn_local` e `try_spawn_local` derivano task nel contesto di entry corrente; `yield_now` cede una volta e rimanda il riordino all'estremità FIFO. `RawTask` fornisce scheduling, cancellazione, wake-up e join a livello di task; `TaskSched` è il contratto di schedulato che il task trasporta; `TaskHdr` è un header di task fisso a 56 byte; `current_owner_id` restituisce l'ID proprietario del thread corrente.

Il task di join che attende `JoinHandle<T>` viene inserito dall'avviso di completamento nell'estremità FIFO anziché nello slot di wake-up più recente: i task sibling che hanno appena completato finiscono tipicamente nello stesso giro, e far correre prima il joiner lo farebbe semplicemente bloccare di nuovo. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; in regime `std` l'alias equivale a `io::Result<T>`, in bare-metal a `hio_trait::IoResult<T>` indipendente dall'allocazione; fornisce `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` offre sul risultato `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permettendo di distinguere cancellazione da panico.

### Temporizzazione

`TimerWheel` è una ruota temporale a bitmap su 4 livelli; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` coprono montaggio, revoca, avanzamento e interrogazione; `SLOT_CNT` e `WHEEL_SPAN` sono costanti di layout interne al crate, `NS_PER_TICK` è il tick predefinito pubblico, `NS_PER_TICK_NZ` è la sua forma `NonZeroU64` destinata ai costruttori di tick; `tick_ns` e `span_ns` riportano rispettivamente il tick corrente e la durata massima rappresentabile. `WHEEL_SPAN` è sempre espresso in tick (2²⁴ tick), pertanto `span_ns = WHEEL_SPAN × tick_ns`: con il valore predefinito di 1 ms corrisponde a circa 4,7 ore, con 250 µs a circa 70 minuti, con 125 µs a circa 35 minuti.

`sleep` e `sleep_until` restituiscono un `Sleep` con `TimerNode` incorporato, senza allocazioni; il nodo viene inizializzato in-place al primo polling, così un `Timeout` il cui future interno è già pronto e non viene mai pollato scrive solo il descrittore del deadline senza costruire il nodo, e `node` restituisce `None` prima del primo polling. `timeout` e `timeout_at` restituiscono `Timeout<F>`, con `Elapsed` in caso di timeout; `interval` restituisce `Interval`, `tick` avanza periodicamente e salta i tick arretrati. `Deadline` accetta `Instant` (solo `std`) o una lettura in nanosecondi.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gestiscono gli hook di riciclo a 1 Hz associati al contesto in ingresso, con intervallo pari a `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` riporta il numero di nodi attivati e di hook eseguiti durante un singolo avanzamento. La registrazione avviene nel contesto in ingresso al momento della chiamata o nel contesto nominato da `Executor`/`CoreContext`; il `ReclaimId` restituito registra il contesto proprietario e la chiave dello slot con la relativa generazione, ed è `!Send`: la deregistrazione verifica solo il proprietario, indipendentemente dal contesto attualmente in ingresso; una volta distrutto il proprietario restituisce `false`.

`WeakReclaim<T>` degrada `Rc<T>` a riferimento debole e poi lo registra; il ritmo di reclamation non prolunga la vita del proprietario: ogni tick tenta una sola promozione, se il proprietario è già stato rilasciato diventa un no-op, `is_alive` e `has_reclaim` restituiscono entrambi `false`, e il loop idle si arresta indefinitamente in base a ciò. `new` incapsula il proprietario, `is_alive` verifica direttamente la vitalità.

### Pool di blocco

L'intero pool di blocco risiede sotto la feature `std`. `BlockingPool` crea il primo thread worker solo al primo `spawn`; i thread inattivi oltre `idle_timeout` si auto-terminano.

- `new(cfg)`, `with_wake(cfg, wake)`: crea la pool secondo la configurazione; quest'ultima include una fonte di risveglio del loop.
- `spawn`: invia una closure e restituisce `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: osservano i conteggi o chiudono il pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: limite predefinito `DEFAULT_MAX_THREAD`, inattività predefinita `DEFAULT_IDLE_TIMEOUT`; `worker_init` è un hook eseguito una sola volta da ciascun thread worker prima del primo task, per impostazione predefinita no-op; la piattaforma può usarlo per impostare il binding alle core efficienti o QoS di fondo.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` e offre `is_finished`, `cancel` e `abort`; quando l’handle viene eliminato, il task viene annullato.
- `spawn_blocking` e `try_spawn_blocking`: inviano una closure al contesto attualmente attivo.

### Risveglio tra core ed errori

`WakeDrainQueue` è la casella di ricezione dei ticket sul lato del thread proprietario; `set_remote_wake` installa la fonte di risveglio del loop; `WakeReturn` è il handle del produttore consegnato al thread remoto.

I ticket inter-core vengono consegnati direttamente al puntatore della casella di posta associata al record del task, senza transitare da alcun registro né acquisire lock; le caselle di posta sono riutilizzate per generazione e i ticket con generazione non corrispondente vengono restituiti inalterati al mittente, così da impedire a waker ritardati di scrivere in un contesto nuovo; alla distruzione del contesto la casella di posta torna al pool di riuso a livello di processo, anziché essere deregistrata.

`ExecError` distingue cancellazione del task, panico del task, assenza di esecutore ed esecutore chiuso; in regime `std` viene convertito in `std::io::Error`, in bare-metal in `hio_trait::IoError`, codificando la causa specifica nel campo di codice di sistema originale; `JoinResultExt` può quindi ancora distinguere cancellazione da panico. `TaskWakeRef` mantiene un handle di 8 byte a zero atomiche, `TaskHdr` mantiene 56 byte; entrambi sono fissati a compile time da `assert_size!`.

## Dettaglio della valutazione delle prestazioni

${ ./bench/detail.md }
