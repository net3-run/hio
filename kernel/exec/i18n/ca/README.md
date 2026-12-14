# hio_exec

El nucli de planificació mononuclear de hio. Un fil del sistema operatiu ocupa exclusivament un nucli d'execució; les tasques, les cues de llestos, la roda de temporitzadors i els piscs de bloqueig pertanyen tots a aquest fil. El circuit crític de planificació no fa servir panyos ni emet instruccions atòmiques.

Proporciona tres coses a les capes superiors: crear i despertar tasques, despertar tasques segons un límit de temps, i delegar crides bloquejants en fils fora del nucli. Els esdeveniments de completament els injecta el conductor de la banda de la crida, de manera que el mateix nucli pot executar-se tant en conductors de plataformes reals com en un backend de proves determinista de memòria pura.

## Avaluació del rendiment

${ ./bench.md }

## Característiques principals

- Comptació de referències amb biaix: la capçalera de tasca de 56 bytes utilitza un comptador normal al fil propietari; només els despertadors clonats entre nuclis fan servir el comptador remot; el despertar local, el clonat i l'alliberament són lectures i escriptures normals.
- Cau de tasques per pàgines: cinc classes de mida de 128 a 2048 octets es tallen en blocs alineats a 16 octets a partir de pàgines de 16 KiB; cada nucli guarda en memòria cau els blocs lliures; els circuits crítics de derivació i finalització no emeten instruccions atòmiques, i l'adreça no canvia durant el temps de vida de la tasca; quan tots els blocs d'una pàgina completa es devolven, la pàgina es lliura directament al distribuïdor global; una classe de mida que no s'ha utilitzat durant un cicle de 1 Hz també es buida de nou a la pàgina, de manera que un nucli inactiu no reté memòria durant temps excessius. Els futurs amb requeriments d'alineament superiors a 16 octets retrocedeixen a la distribució de memòria dinàmica.
- Activació arrel sense àtoms: l'activador del futur arrel de `block_on` situa el comptador de referències i el bit d'activació en cèl·lules ordinàries del fil propietari; les activacions locals, les clonacions i les alliberaments no emeten instruccions atòmiques; només els activadors clonats a un altre fil es promouen a referències fortes i noten el cicle mitjançant camps atòmics. Les activacions entre nuclis s'emetten a través d'un lloc de ganxo sense panyos; ja no es fa servir un pany per a cada activació. Quan s'envia la senyal de tancament, primer s'espera que les senyals inter-nucli en curs finalitzin; després, les referències locals restants es converteixen en un comptador de referències fortes, i els activadors tardans els recull el darrer fil que els allibera.
- Entrada única al cicle: l'executor fa només una entrada de context per torn; els tals d'activació, l'avanç del temps i l'impuls de tasques reutilitzen el mateix estat d'entrada; un torn sense temporitzadors mostra una mostra de recollida del rellotge cada 64 torns, i els cicles inactius o purament locals ja no criden el rellotge cada torn.
- Gir adaptatiu impulsat per activacions remotes: només quan realment s'ha retornat un tal entre nuclis, o quan el futur arrel ha observat una activació remota, el pressupost d'aturada es reinicia a `SHORT_SPIN_CNT`; cada gir que no troba feina es redueix per la meitat. Un cicle d'E/S mononuclear pur, per tant, fa zero girs abans de la espera al nucli, i quan un productor remot fa un esclat, aprofita la següent activació immediatament després.
- Les tasques no mantenen referències: les tasques derivades pel context del nucli només registren el número de context, el punter de la bústia i la generació; la creació i l'alliberament estalvien un compt de referències cadascun; els tals inter-nucli arriben directament a aquesta bústia, sense escanear el registre global. La bústia es reutilitza per generació; els tals caducats tornen al remitent, de manera que els activadors tardans no escriuen en un context nou.
- Cua de tasques preparades sense allocacions: un anell fix de 2 KB resideix permanentment a la memòria cau de primer nivell; a més, hi ha un cau de despertar recent i una llista enllaçada intrusiva d'estopament que reutilitza camps de la capçalera de tasca; quan retrocedeix el pic, la cua torna a la seva ocupació fixa.
- Temporització en temps constant: la roda de temps de mapa de bits de quatre nivells i 64 ranures ocupa un total de 4 KB; el següent termini es calcula una sola vegada mitjançant la rotació del mapa de bits i el recompte dels zeros finals, ometent totes les ranures buides; s'ofereix també un `TimerSlot` independent que es pot reinstal·lar i cancel·lar in situ. `with_tick_ns` permet canviar la tick a 250 µs o 500 µs, sense alterar la disposició de quatre nivells amb 64 ranures ni l'ocupació de 4 KB; la durada màxima representable per una volta completa es redueix en proporció a la tick. Els terminis sub-tick segueixen el camí ràpid de nanosegons precisos: mentre no s'hagi assolit el termini, la llista enllaçada no es modifica; en un enllaç entre nivells, tota la llista de terminis vençuts es redistribueix en massa, mantenint l'ordre FIFO dins de cada ranura. La cancel·lació en massa només recalcula una vegada després d'eliminar el valor mínim actual, evitant una nova exploració element per element.
- Rellotge de paret inercial i ganxos postdespert: `now_ns` / `now_ms` llegeixen el rellotge monòton emmagatzemat en memòria cau de l'executor de cada volta; `wall_clock_us` / `wall_clock_ms` utilitzen calibració inercial per evitar trucades de sistema `clock_gettime` de alta freqüència; `register_wake_hook` permet que un grup de connexions o una màquina d'estats registri, per generació, retornables de baix cost després del retorn del despert del nucli.
- Planificació per grups ponderats: els grups auxiliars de planificació trien l'opció amb el temps d'execució virtual escalat mínim; la conversió de quotes passa a utilitzar recíprocs fixos precalculats, de manera que la facturació es fa amb una única multiplicació-acumulació i un desplaçament a la dreta, sense divisions enteres; cada sondeig es factura segons la diferència del rellotge de paret, amb un tall cooperatiu com a límit superior per facturació; el temps durant el qual el sistema operatiu desplaça un fil de nucli no es registra en el grup desplaçat; un bloqueig real dins de `poll` també es registra com un únic tall, ja que ha ocupat exclusivament tot el nucli i la tasca bloquejada hauria d'haver-se delegat al grup de bloqueig; els nuclis que mai no utilitzen grups auxiliars ometen completament la reinicialització en estat inactiu.
- Recollida de memòria inactiva: el ganxo de recollida de 1 Hz avança amb el cicle; les taules de llocs, els piscs de búfers o els controladors en poden aprofitar per devolver memòria física lliure, sense necessitat d'una tasca de temporització dedicada; els ganxos es desen en una taula de llocs densa amb generació, i tant el registre com la consulta de viabilitat són en temps constant; la instantani del cicle reutilitza el mateix buffer, i en estat estable ja no s'assigna; les classes de mida lliures de la taula de llocs de tasques també es penjen d'aquest cicle, i només quan realment hi ha blocs en memòria cau s'inclou el proper temps de recollida en el límit d'aturada.
- Inici diferit del pis de bloqueig: el primer fil de treball només es crea quan arriba la primera tasca de bloqueig; un cop excedeix el temps d'inactivitat, el fil surt per si sol; els nuclis que no fan servir la capacitat de bloqueig no deixen fils residus; el resultat es devolup a través d'un canal de valor únic sense panyos; la part que espera no fa servir panyos en fer sondeig, i tant la cancel·lació com el tancament del pis es converteixen en errors explícits.
- Tancament ordenat: l'executor primer tanca el despertar arrel, a continuació cancel·la les tasques actives, buida el rodat de temps i reunifica els fils de treball, i finalment lliura el conductor; els desperts tardans només arribaran a la senyal ja tancada.
- `no_std` + `alloc` en doble via: el caràcter per defecte `std` proporciona el rellotge del sistema, el pis de fils de bloqueig i la conversió d'errors de la biblioteca estàndard; en desactivar el caràcter per defecte, el nucli de planificació, la roda de temporitzadors i la bústia de tals es compilen íntegrament; l'estat local el porta ara una interfície unificada de lloc; les plataformes bare metal poden registrar mitjançant `register_bare_tls_hook` un callback de "número de nucli actual + punter de lloc per nucli"; si no s'ha registrat, es retrocedeix al lloc estàtic integrat del nucli 0.

## Disposició dels fitxers

- `src/lib.rs`: ressenya a nivell de paquet i exportació de la interfície pública.
- `src/task/`: capçaleres de tasques, recompte de referències amb desplaçament, màquines d'estat i manetes de tasques primitives.
- `src/slab.rs`: memòries cau de ranures de tasques per classe de mida i per nucli, divisions de pàgines de 16 KiB i recuperació a nivell de pàgina.
- `src/tls.rs`: ranures unificades per a l'estat local del nucli, dades locals del fil amfitrió i retornables de ranures en mode brut.
- `src/cold_mutex.rs`: exclusió mútua per a camins freds: `Mutex` de l'amfitrió o bloqueig d'espera d'un sol byte en mode brut.
- `src/portable.rs`: convergència en pànic, terminació per desbordament del recompte de referències i retrocés en cedir l'execució.
- `src/waker.rs`: taula de despertadors de doble camí, despertadors prestats i bústies de tiquets entre nuclis.
- `src/queue/`: anell de tasques preparades, llistes enllaçades de desbordament, pressupost cooperatiu i context del nucli.
- `src/timer/`: rodes de temps, primitives de son i temps d'espera, temporització periòdica i ganxos de recuperació.
- `src/blocking.rs`: grup de fils de bloqueig creat sota demanda i eliminat en estat inactiu (només amb `std`).
- `src/exec/`: bucle de l'executor, rellotge del sistema i ordre d'apagada.
- `src/join.rs`: manetes per unir-se a tasques i ampliació de resultats.
- `src/comb.rs`: `join`, `try_join`, `select` i `Either` sense assignació.
- `src/error.rs`: causes d'error de les tasques.
- `examples/exec_loop.rs`: demostració completa: derivació de tasques, cessió d'execució, temporització, bloqueig i neteja en apagar.

## Ús i interfícies

```rust
//! Impulsar un `Executor` sobre un backend mock determinista: derivar tasques,
//! cessions col·laboratives, esperar `sleep`, `interval` i `timeout`, descarregar un
//! tancament de bloqueig, muntar un ganxo de recollida de 1 Hz i demostrar que en destruir l'executor
//! les tasques en segon pla es cancel·len.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Compta el nombre de cicles de recollida rebuts.
struct TickHook {
  /// Nombre de cicles rebuts.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Estableix un senyal quan el futur que el manté es descarta.
struct DropProbe {
  /// Senyal compartit amb el fil principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor de recollida per a la demostració.
struct Summary {
  /// Sortida de la tasca derivada, llegida mitjançant `JoinResultExt`.
  joined: u32,
  /// Sortida de la tasca derivada per l'entrada lliure.
  nested: u32,
  /// Sortida del tancament de bloqueig descarregat.
  offloaded: u32,
  /// Nombre de cicles de recollida rebuts durant el son del futur arrel.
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
    // La tasca derivada cedeix tres vegades abans de produir el valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'entrada lliure apunta al context en el que el fil actual ha entrat.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // El tancament de bloqueig s'executa fora del nucli i el resultat es devolup a través del cicle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un cicle per període, proporcionat per la mateixa roda de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // El `sleep` intern supera el termini, per la qual cosa la cursa caduca primer.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tasca cancel·lada informa de la cancel·lació en lloc del valor de retorn.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Després que el rellotge simulat superi un interval, el ganxo de 1 Hz es dispara.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tasca en segon pla s'atura aquí; en descartar l'executor, es cancel·la.
    // La sondeja és capturada pel futur, de manera que una tasca no sondejada la descartarà igualment.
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

Vegeu la demostració completa a `examples/exec_loop.rs`, que s'executa sobre un backend de proves determinista.

## Interfícies

### Executor

`Executor<D, C = SystemClock>` és un àlies de `ExecutorWithClock<D, C>` sota `std`, que lliga un context de nucli amb un controlador; en bare metal no hi ha rellotge del sistema, per la qual cosa `Executor<D, C>` ha de especificar explícitament el tipus de rellotge. Una sola estructura genèrica porta les dues configuracions, i l'ordre del cicle i del tancament s'escriu un cop sol.

- `new`, `with_driver_clock`, `with_clock`: construeixen respectivament amb el rellotge del sistema, el rellotge propi del controlador o un rellotge qualsevol; `new` només és disponible sota `std`.
- `driver`, `ctx`, `local_wake`, `enter`: recuperen el conductor, el context del nucli, el mànec de despertar del cicle o entren al context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivar tasques, enviar tancaments de bloqueig, configurar el pis abans de crear-lo; els dos darrers només existeixen sota `std`.
- `set_poll_budget`, `poll_budget`: instal·lar o llegir el pressupost de sondeig; `PollBudget` distingeix entre el pressupost de tasques col·laboratives i el pressupost de sondeig actiu en espai d'usuari; `from_mode` mapeja `PollMode::BusyPoll` a una finestra de gir que no supera 50 µs, i les estratègies d'espera restants mantenen el pressupost d'interrupcions.
- `register_reclaim`, `unregister_reclaim`: afegeixen o eliminen ganchos de recuperació de 1 Hz.
- `block_on`: impulsa el futur arrel. Cada torn primer es buiden els tals inter-nucli, s'avancen la roda de temporitzadors i el cicle de recollida, i s'executa un torn de pressupost col·laboratiu; el circuit ràpid mononuclear entra directament al torn següent si la cua local, els tals pendents o l'activació arrel encara tenen feina; només quan els tres estan buits s'espera. Sense temporització i quan el controlador té `has_dirty_reclaim()` fals, es passa `None` per bloquejar indefinidament; en cas contrari, s'espera de forma acotada fins al termini més proper. La comprovació de cua local buida només llegeix el comptador de longitud, sense escanejar l'anell de llestos. En un torn on la roda no té terminis ni ganxos de recollida i el controlador no està brut, s'omet la lectura del rellotge; la lectura roman a la posició de l'últim avenç; els terminis relatius i els cicles periòdics muntats després primer actualitzen aquesta lectura amb el rellotge i després es resolen a temps absolut. Reentrar dins d'un futur que s'impulsa a si mateix retorna un error directament.
- Implementa `Clock` i `LocalSpawn`; la destrucció tanca la senyal, cancel·la les tasques, reunifica els fils de treball i lliura el conductor en un ordre fix.

`SystemClock` utilitza `Instant` com a origen; les lectures són nanosegons monòtons, excloent el temps d'hibernació del sistema; només es proporciona sota `std`. En bare metal, el trucador hi passa el propi `Clock` mitjançant `with_clock`.

### Context del nucli i tasques

`CoreContext` conté la cua de tasques preparades, la taula de tasques actives, el rodat de temps, la bústia de tiquets entre nuclis i el pool de bloqueig.

- `new`, `with_now_ns`: creen des de zero o amb una lectura donada.
- `enter`: entra al context fins que el guarda es destrueix; `spawn` deriva tasques.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executen un cicle de pressupost de cooperació, fins a l'inactivitat, o només processen tiquets remots.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avençament i consulta de la línia temporal; `next_deadline_ns` llegeix una memòria cau que s'actualitza en cada muntatge, desmuntatge i avençament; la consulta en si mateixa no pren la roda de temporitzadors.
- `next_slab_reclaim_ns`: el proper cicle de 1 Hz de recollida de llocs de tasques lliures; només retorna un valor quan hi ha blocs en memòria cau.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt` i `has_blocking_pool` només existeixen sota `std`.

La cua de tasques preparades està controlada per `CoreContext::drive_budget` i `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` i `clear` són detalls de disposició interns del crate. `drive_budget` retorna `DriveStat { polled, has_more }`. `COOP_BUDGET` és el pressupost cooperatiu públic; la capacitat de l'anell, el límit màxim d'extraccions LIFO i les formes fixes són constants de disposició internes del crate, no exposades per nom extern.

`spawn_local` i `try_spawn_local` deriven tasques cap al context actualment entrat; `yield_now` cedeix una vegada i encomana la reprogramació a l'extrem FIFO. `RawTask` proporciona planificació, cancel·lació, activació i connexió a nivell de tasca; `TaskSched` és el contracte de planificador que porta la tasca; `TaskHdr` és la capçalera de tasca de 56 octets fixos; `current_owner_id` retorna el número de propietari del fil actual.

La tasca de convergència que espera `JoinHandle<T>` es programa a l'extrem FIFO mitjançant la notificació de finalització en lloc del lloc d'activació més recent: les tasques del mateix nivell que acaben de finalitzar solen concloure al mateix torn; fer anar primer la part que convergeix només la faria bloquejar de nou. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; sota `std` aquest àlies és `io::Result<T>`, i en bare metal és l'`hio_trait::IoResult<T>` independent d'assignacions; proporciona `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` ofereix sobre el resultat `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, permetent tractar la cancel·lació i el pànic de manera diferenciada.

### Programació temporal

`TimerWheel` és una roda de temps de mapa de bits de quatre nivells; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` i `next_deadline_ns` cobreixen la instal·lació, la revocació, l'avançament i la consulta. `SLOT_CNT` i `WHEEL_SPAN` són constants de disposició internes del crate; `NS_PER_TICK` és la tick predeterminada pública i `NS_PER_TICK_NZ` n'és la forma `NonZeroU64` utilitzada pel constructor de tick. `tick_ns` i `span_ns` informen de la tick en execució i de la durada màxima representable. `WHEEL_SPAN` sempre es compta en ticks (2²⁴ pulsacions), de manera que `span_ns = WHEEL_SPAN × tick_ns`: amb el valor predeterminat d'1 ms, representa aproximadament 4,7 hores; amb 250 µs, uns 70 minuts; i amb 125 µs, uns 35 minuts.

`sleep` i `sleep_until` retornen un `Sleep` amb un `TimerNode` incrustat, sense assignar memòria; el node s'inicialitza in situ a la primera sondeja, de manera que un `Timeout` el futur intern del qual ja està llest i que mai es sondeja només escriu la descripció del termini sense construir el node; `node` retorna `None` abans de la primera sondeja. `timeout` i `timeout_at` retornen `Timeout<F>`; el venciment informa `Elapsed`; `interval` retorna `Interval` i `tick` avança per període oment els cicles acumulats. `Deadline` accepta `Instant` (només `std`) o una lectura en nanosegons.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` gestionen els ganxos de recuperació d'1 Hz que entren en el context, amb un període de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa del nombre de nodes activats i del nombre de ganxos executats durant un avançament. El registre es fa en el context en què s'ha entrat al fer la crida o en el context anomenat per `Executor`/`CoreContext`. El `ReclaimId` retornat registra el context propietari i la clau de ranura amb la seva generació, i és `!Send`: la desregistració només comprova el propietari, independentment del context en què s'ha entrat; un cop el propietari s'ha esvaigut, retorna `false`.

`WeakReclaim<T>` redueix `Rc<T>` a referència feble abans de registrar; el compàs de recollida no allarga la vida de l'amo: cada compàs només intenta una promoció, i quan l'amo ja s'ha alliberat esdevé una operació nul·la; tant `is_alive` com `has_reclaim` tornen `false`, i el bucle ocios queda immobilitzat indefinidament a partir d'això. `new` encapsula l'amo; `is_alive` consulta l'estat de vida directament.

### Pool de bloqueig

El pis de bloqueig en conjunt es troba sota el caràcter `std`. `BlockingPool` només crea el primer fil de treball en la primera `spawn`; els fils que excedeixen `idle_timeout` d'inactivitat surten per si sols.

- `new(cfg)` i `with_wake(cfg, wake)`: creen la piscina segons la configuració; la segona inclou una font d'activació del bucle.
- `spawn`: envia el tancament i retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observen els comptadors o tanquen el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: límit per defecte `DEFAULT_MAX_THREAD`, inactivitat per defecte `DEFAULT_IDLE_TIMEOUT`; `worker_init` és un ganxo que cada fil de treball executa un cop abans de la primera tasca; per defecte no fa res; la plataforma l'ha de fer servir per establir l'acoblament al nucli d'eficiència energètica o la QoS de segon pla.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` i ofereix `is_finished`, `cancel` i `abort`; descartar el mànec cancel·la la tasca.
- `spawn_blocking` i `try_spawn_blocking`: envien tancaments al context actualment actiu.

### Despert entre nuclis i errors

`WakeDrainQueue` és la bústia de tiquets del costat del fil de l'amo; `set_remote_wake` instal·la la font d'activació del bucle; `WakeReturn` és el mànec del productor que es passa al fil remot.

Els tiquets entre nuclis arriben directament al puntador de la bústia de rebuda registrada a la tasca, sense passar per cap registre ni adquirir cap pètal; les bústies es reutilitzen per generació, de manera que els tiquets amb una generació incorrecta es retornen tal qual al remitent i, per tant, un despertador retardat no s'escriu en un context nou; quan un context s'esvaeix, la seva bústia torna al grup de reutilització intern del procés, en lloc de desregistrar-se.

`ExecError` diferencia la cancel·lació de tasca, el pànic de tasca, la manca d'executor i l'executor tancat; sota `std` es converteix a `std::io::Error`, i en bare metal a `hio_trait::IoError`, codificant la causa concreta en el camp de codi de sistema original; `JoinResultExt` per tant encara pot distingir entre cancel·lació i pànic. `TaskWakeRef` manté un mànec d'8 octets sense atòmica; `TaskHdr` manté 56 octets; tots dos queden fixats en temps de compilació mitjançant `assert_size!`.

## Detall de l'avaluació del rendiment

${ ./bench/detail.md }
