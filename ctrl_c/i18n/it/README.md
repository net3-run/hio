# hio_ctrl_c

Le interfacce a terminale, i game loop o i programmi di rendering in genere non possono effettuare un `.await` a metà frame: quando il processo riceve `Ctrl+C` viene terminato a metà output, senza il tempo di ripristinare lo stato del terminale.

`hio_ctrl_c` installa un listener di segnali one-shot sul runtime [hio](https://crates.io/crates/hio), registrando `Ctrl+C` (e `SIGTERM` su Unix) in un latch senza lock condivisibile tra core; il codice di business deve solo eseguire polling a fine frame.

L'intercettazione del segnale posticipa solo il momento di terminazione, non assorbe la richiesta di uscita: dopo il rilevamento del segnale, chi chiama decide se ripristinare il terminale, salvare i progressi o uscire direttamente.

## Uso

Il codice dimostrativo si trova in [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comando di esecuzione: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Attendere Ctrl+C e riferire l'esito
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` deve essere eseguito all'interno del runtime hio; un ritorno di `false` indica che non è presente un runtime e il comportamento predefinito del sistema operativo non viene modificato.

### Polling nel loop a frame

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Disegna un frame, poi verifica se è stata ricevuta un'interruzione
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` esegue solo una lettura acquire, non alloca né acquisisce lock; può essere chiamata in ogni frame nel percorso critico.

### Notifica inter-core

`flag()` restituisce il `hio::signal::ShutdownFlag` sottostante; il costo del clone è un incremento del contatore di riferimenti, e può essere passato ad altri core di esecuzione o thread in blocco per il polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Passa la flag ad altri core che devono rilevare l'uscita
  while !flag.hit() {
    // ...
  }
}
```

### Esecuzione di una pulizia prima dell'uscita

`watch_with` chiama il closure alla prima ricezione del segnale; è adatto per ripristinare il terminale, scrivere su disco o stampare statistiche; i segnali ripetuti non ne innescheranno una seconda esecuzione.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Ripristina il terminale, salva i progressi
  }));
  // Ciclo principale
}
```

Per monitorare anche `SIGTERM` su Unix, utilizzare `watch_shutdown` o `watch_shutdown_with`.

## Interfaccia

### CtrlC

Latch clonabile e punto di accesso al monitoraggio.

- `CtrlC::new()`: crea un latch in stato idle, senza installare un gestore di segnali.
- `watch()`: installa un monitoraggio di `Ctrl+C` sul runtime hio corrente; restituisce se l'installazione è andata a buon fine.
- `watch_shutdown()`: monitora anche `SIGTERM` su Unix; su Windows monitora solo `Ctrl+C`.
- `hit()`: indica se il latch è stato impostato da un segnale o da una richiesta manuale.
- `set()`: imposta manualmente il latch; utile per test, tasti personalizzati o instradamento di altre fonti di uscita.
- `flag()`: clona il `ShutdownFlag` sottostante, per il polling da parte di altri core.

Ogni chiamata a `watch` / `watch_shutdown` installa un compito di monitoraggio indipendente; il compito appartiene al runtime corrente e persiste per l'intera durata del suo ciclo di vita.

### watch_with e watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installare il monitoraggio sul runtime corrente ed eseguire `on_signal` una sola volta alla prima ricezione del segnale. Il closure viene eseguito nel task del segnale e non può bloccarsi; se è necessaria una pulizia asincrona, si deve svegliare il task di business tramite un channel.

Un ritorno di `false` indica che non è presente un runtime hio e il monitoraggio non è stato installato.

## Relazione con hio::signal

Il latch riutilizza direttamente `hio::signal::ShutdownFlag`, senza un secondo insieme di channel o lock:

- `CtrlC` è solo una sottile incapsulazione di `ShutdownFlag`, che si occupa di individuare il driver del runtime corrente durante `watch`.
- Il backend dei segnali, la disambiguazione e la sveglia inter-core sono forniti da `hio::signal`; questo crate non registra alcun stato globale.
- Supportato su Unix e Windows; altre destinazioni restituiranno un errore in fase di compilazione.
