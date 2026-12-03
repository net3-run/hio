# hio_ctrl_c

Les interfícies de terminal, els bucles de joc o els programes de renderització normalment no poden fer `.await` a mitja frame; quan el procés rep `Ctrl+C`, es mata a mitja sortida i no hi ha temps de restituir l'estat de la terminal.

`hio_ctrl_c` instal·la un monitor de senyals d'ús únic per al runtime de [hio](https://crates.io/crates/hio), que registra `Ctrl+C` (i `SIGTERM` de Unix) en un lladret lliure de bloquejos compartible entre nuclis; el codi d'aplicació només ha de fer sondeig proactiu al final de cada frame.

Interceptar el senyal només ajorna el moment de la terminació; no supimeix la sol·licitud de sortida: un cop detectat el senyal, és el crident qui decideix si restableix la terminal, desa el progrés o tanca directament.

## Ús

El codi de demostració es troba a [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comanda d'execució: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Espera el Ctrl+C i informa del resultat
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

`watch()` ha d'executar-se dins del runtime de hio; retornar `false` indica que no hi ha cap runtime actual, en qual cas el comportament per defecte del sistema operatiu es manté inalterat.

### Sondeig al bucle de frames

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Dibuixa un frame i comprova si s'ha rebut una interrupció
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` fa una sola lectura d'adquisició, sense assignacions ni bloquejos; es pot cridar al camí càlid cada frame.

### Notificació entre nuclis

`flag()` retorna el `hio::signal::ShutdownFlag` subjacent; el cost de clonar-lo és un increment del comptador de referències, i es pot entregar a altres nuclis d'execució o fils bloquejants perquè en facin sondeig.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Entrega el flag a altres nuclis que necessitin detectar la sortida
  while !flag.hit() {
    // ...
  }
}
```

### Neteja única abans de la sortida

`watch_with` crida la closura quan es rep el senyal per primera vegada; és adequada per restableir la terminal, buidar a disc o imprimir estadístiques; els senyals repetits no la tornen a activar.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restableix la terminal, desa el progrés
  }));
  // Bucle principal
}
```

Quan cal escoltar també `SIGTERM` de Unix, utilitzeu `watch_shutdown` o `watch_shutdown_with` en el seu lloc.

## Interfície

### CtrlC

Un lladret clonable i un punt d'entrada per al monitor.

- `CtrlC::new()`: Crea un lladret inactiu sense instal·lar cap gestor de senyals.
- `watch()`: Instal·la un monitor de `Ctrl+C` al runtime de hio actual; retorna si la instal·lació ha tingut èxit.
- `watch_shutdown()`: A més, escolta `SIGTERM` de Unix; a Windows només escolta `Ctrl+C`.
- `hit()`: Indica si el lladret s'ha establert per un senyal o una sol·licitud manual.
- `set()`: Estableix manualment; serveix per a proves, combinacions de teclat pròpies o per fer de relè d'altres fonts de sortida.
- `flag()`: Clona el `ShutdownFlag` subjacent perquè altres nuclis puguin fer-hi sondeig.

Cada crida a `watch` / `watch_shutdown` instal·la una tasca de monitorització independent; la tasca pertany al runtime actual i es manté durant tot el cicle de vida del runtime.

### watch_with i watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instal·la un monitor al runtime actual i executa `on_signal` un cop, al primer senyal rebut. La closura s'executa dins la tasca de senyals i no ha de bloquejar; si cal una neteja asíncrona, desperteu la tasca d'aplicació mitjançant un canal.

Retornar `false` indica que no hi ha cap runtime de hio actual; el monitor no s'ha instal·lat.

## Relació amb hio::signal

El lladret reutilitza directament el `hio::signal::ShutdownFlag`; no hi ha un segon conjunt de canals ni de bloquejos:

- `CtrlC` és només un envoltament fi de `ShutdownFlag`; se n'encarrega de trobar el controlador del runtime actual en cridar `watch`.
- El backend de senyals, la deduplicació i l'activació entre nuclis els proporciona `hio::signal`; aquest crate no registra cap estat global.
- S'admeten Unix i Windows; les altres destinacions produeixen un error en temps de compilació.
