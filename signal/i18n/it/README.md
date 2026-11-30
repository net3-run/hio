[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Libreria di hio per il monitoraggio dei segnali di processo, il reload a caldo e lo shutdown elegante su più piattaforme.

Diversi sistemi operativi a livello di base espongono un contratto di segnali uniforme tramite `hio_trait::SignalDriver`. Su questa base, `hio_signal` nasconde le differenze tra piattaforme e offre flussi di segnali persistenti multi-segnale, attese asincrone una tantum, un flusso di controllo del servizio unificato `Control`, flag di reload e shutdown senza lock tra thread e ascolto di callback armato in modo sincrono.

Reload e shutdown sono, a livello di contratto, due insiemi di segnali mutualmente esclusivi: Unix usa `SIGHUP` per il reload, Windows usa l'evento di chiusura della console per lo shutdown. I daemon di conseguenza non confonderanno la chiusura di una finestra con un reload a caldo, né un hangup con uno shutdown.

Chiamare `watch_with`, `ShutdownFlag::watch` o `ReloadFlag::watch` completa in modo sincrono la registrazione del gestore di segnali del sistema operativo prima del ritorno. Anche se un segnale arriva immediatamente dopo il ritorno, viene inserito in coda dal backend nella coda del handle e non va perso nella finestra prima della prima schedulazione del task asincrono.

## Punti di progettazione

- Nessuna compilazione condizionale per piattaforma: il pacchetto non contiene `#[cfg]`, tutto è scritto uniformemente per `SignalDriver` e `SignalSet`.
- Attese consecutive senza perdita di segnali: `Signal` continua a latchare i segnali sottoscritti per l'intera durata del ciclo di vita; gli eventi arrivati tra due chiamate a `recv` vengono restituiti immediatamente alla successiva attesa.
- Flusso di controllo unificato: `Control` riceve in un'unica chiamata a `recv` sia i segnali di reload che di shutdown, interpretandoli come `ControlEvent` in base alla categoria; quando lo stesso segnale appartiene a entrambi gli insiemi, viene trattato come reload.
- Polling senza lock tra thread: `ShutdownFlag` usa uno stato atomico di un byte per registrare se si è in shutdown e il corrispondente `SignalKind`; `ReloadFlag` usa una generazione monotonicamente crescente che consente a più thread di mantenere cursori indipendenti per il controllo del reload.
- Arma sincrona contro le race condition: l'apertura dell'ascolto del backend avviene prima della derivazione del task; se il thread corrente non esegue l'esecutore `hio_exec`, il handle viene rilasciato immediatamente e viene restituito `SignalError::NoRuntime`.

## Disposizione dei file

| File                | Contenuto                                                                           |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Panoramica a livello di pacchetto ed esportazione dei simboli pubblici.            |
| `src/error.rs`      | Definizione dell'errore `SignalError` e conversione in `io::Error`.               |
| `src/signal.rs`     | Flusso di segnali persistente `Signal`, attese asincrone una tantum e flusso di controllo unificato `Control`. |
| `src/flag.rs`       | Flag di shutdown `ShutdownFlag`, generazioni di reload `ReloadFlag`, guardia del task `SignalWatch` e ascolto di callback. |
| `examples/watch.rs` | Demo che esegue il flusso di controllo unificato, il polling delle generazioni di reload e i flag di shutdown su un backend simulato. |

## Utilizzo e interfaccia

```rust
//! Esegue il flusso di controllo del servizio unificato su un backend simulato deterministico: usa un singolo handle [`Control`] per distribuire eventi di reload e shutdown,
//! usa [`ReloadFlag`] per tracciare le generazioni di reload tra thread e [`ShutdownFlag`] per registrare i segnali di shutdown.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Limite di timeout per il thread di polling in attesa del segnale di reload.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Entrambi i flag sono stati atomici condivisi; i thread di lavoro possono usare cursori indipendenti per il polling delle generazioni di reload, mentre l'esecutore detiene
  // il handle di ascolto; leggere la generazione iniziale prima di avviare il thread per evitare di perdere il primo reload se il thread viene avviato in ritardo.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Un singolo handle di controllo gestisce contemporaneamente entrambe le categorie di segnali: al ricezione di un reload si continua a funzionare, al ricezione di uno shutdown si esce.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // La registrazione dei segnali è completata in modo sincrono prima del primo await; i segnali arrivati immediatamente dopo il ritorno vengono messi in coda dal backend e non vanno persi.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Iniettare i segnali uno alla volta e far avanzare l'esecutore tra due iniezioni, garantendo che ogni consegna venga osservata individualmente.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

La demo si esegue su un backend simulato deterministico; l'output ha la forma `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` è la generazione osservata dal thread di polling: occorrerà attendere più a lungo per vedere il secondo reload, quindi potrebbe essere `Some(1)` o `Some(2)`.

## Interfaccia

### Flusso di segnali persistente

`Signal<D>` mette a disposizione `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` e `close`.

- `open` valida rigorosamente che l'insieme non sia vuoto e che tutti i segnali siano supportati dal backend corrente, restituendo rispettivamente `SignalError::EmptySet` o `SignalError::Unsupported`.
- `open_supported` calcola l'intersezione tra l'insieme richiesto e le capacità del backend; se l'intersezione è vuota restituisce `SignalError::Unsupported`. `shutdown` corrisponde a `SignalSet::TERM`, `shutdown_all` a `SignalSet::SHUTDOWN`, `reload` a `SignalSet::RELOAD`.

### Attesa asincrona una tantum

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` e `reload` armano il handle durante un singolo `await` e lo rilasciano al ritorno o all'annullamento. `wait_any` valida rigorosamente l'insieme in ingresso; le altre funzioni di convenienza filtrano automaticamente il sottoinsieme supportato dalla piattaforma corrente.

### Flusso di controllo del servizio unificato

`Control<D>` unisce un insieme di reload e un insieme di shutdown nello stesso handle di ascolto.

- `open` usa la combinazione predefinita: `SignalSet::SHUTDOWN` per lo shutdown, `SignalSet::RELOAD` per il reload.
- `with_set` accetta due insiemi personalizzati; se l'unione è vuota restituisce `SignalError::EmptySet`, se il backend non ne supporta nessuno restituisce `SignalError::Unsupported`.
- `set` restituisce l'insieme di segnali effettivamente armato.
- `recv` attende il prossimo evento e restituisce `ControlEvent::Reload` o `ControlEvent::Shutdown(SignalKind)`. Se gli insiemi hanno un'intersezione, il segnale corrispondente viene trattato come `Reload`; è quindi consigliabile mantenere gli insiemi personalizzati disgiunti, altrimenti i segnali di shutdown verrebbero degradati a reload.
- Per lo stesso handle deve essere in corso al massimo una chiamata a `recv`; il contratto di driver registra un unico waker per handle.
- `close` rilascia il handle di ascolto.

### Flag di shutdown e reload tra thread

`ShutdownFlag` mette a disposizione `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, nonché `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` legate all'esecutore corrente.

`ReloadFlag` è un contatore di generazioni monotonicamente crescente che offre `new`, `epoch`, `trigger`, `changed`, `watch` e `watch_set`. `changed(&mut seen)` aggiorna il cursore e restituisce `true` quando la generazione avanza; più thread possono ciascuno mantenere un cursore per osservare indipendentemente lo stesso evento di reload. I più reload arrivati tra due polling vengono aggregati in un'unica osservazione, ma il valore di generazione non viene perso.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` e `watch_control_with` restituiscono `SignalWatch`. `watch_control_with` richiama il callback per ogni `ControlEvent`, ed è equivalente ad aprire in modo sincrono `Control` e poi inoltrare evento per evento. Alla distruzione di `SignalWatch` il task viene dissociato e l'ascolto resta attivo; è anche possibile chiamare `cancel`, `abort` o `is_finished` per disattivare attivamente e interrogare lo stato.

### Errori

`SignalError` distingue quattro categorie: `Io` inoltra in modo trasparente gli errori di sistema sottostanti, `EmptySet` indica un insieme di segnali vuoto, `Unsupported` indica che il backend non supporta i segnali richiesti, `NoRuntime` indica che il thread corrente non è in un contesto di esecuzione `hio_exec`; implementa inoltre `From<SignalError> for io::Error`.
