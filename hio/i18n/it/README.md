# hio

Facade per runtime asincrono a thread per core. L'applicazione dipende da questo unico crate; il backend di piattaforma è selezionato staticamente in fase di compilazione: Linux usa io_uring o epoll, macOS usa kqueue, Windows usa IOCP, bare-metal usa l'anello di completion fornito dalla scheda.

Ciascuno strato è abilitato on demand: rete (TCP/UDP/UDS), file, DNS, TLS, client HTTP, segnali, timer, scheduling inter-core e canali. Non c'è work-stealing globale né stato condiviso inter-core; ogni core possiede il proprio driver, pool di buffer e coda di task, e la collaborazione inter-core avviene solo tramite messaggi e wakeup.

## Caratteristiche principali

- Dipendenza unica: l'applicazione scrive solo `use hio::...`; backend e pacchetti di dominio sono assemblati staticamente tramite feature, e la scelta della piattaforma non ricade su ogni chiamata.
- Esclusiva per core: un `Runtime` pilota un core; i task non richiedono `Send`, e driver, pool di buffer e code non attraversano i thread.
- Alias di piattaforma statici: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` vengono legati al sistema target in fase di compilazione; il codice di business viene monomorfizzato di conseguenza.
- Profili hardware: `RuntimeBuilder` deriva la profondità dell'anello, il metodo di attesa e il limite della pool di blocco in base a preset e rilevazione hardware; `Runtime::profile` riporta i valori effettivamente in vigore.
- Entrate bimodali: `Runtime::block_on` per il pilotaggio manuale; `#[hio::main]` e `#[hio::test]` assemblano in fase di compilazione un'entrata a core singolo o simmetrica multicore.
- Feature ortogonali: rete, file, DNS, TLS, HTTP, segnali, canali e griglia inter-core sono ciascuna gated; gli strati non abilitati non entrano nel grafo delle dipendenze.
- Facade bare-metal: con `target_os = "none"` viene compilato con `#![no_std]` + `alloc`, mantenendo i tipi di dominio e rimuovendo il `Runtime` riservato all'host.

## Utilizzo e interfaccia

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Costruisce un runtime a core singolo, con il loop di eventi legato al thread corrente.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // I task non richiedono Send e possono catturare stati a thread singolo come Rc e RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime a core singolo

`Runtime::new` costruisce con la configurazione predefinita; per specificare backend, profilo o vincolo a un core, usare `RuntimeBuilder`.

- `RuntimeBuilder::new`: di default `Backend::Auto`, `ProfilePreset::Balanced`, nessun vincolo a un core.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` e `Iocp`; se si specifica un loop non supportato dalla piattaforma corrente, `build` restituisce `Unsupported`.
- `preset` / `profile`: seleziona un profilo o installa direttamente un `HardwareProfile` già derivato.
- `pin_cpu` / `pin_li` / `numa_local`: vincola a un singolo core logico, a un gruppo di core o al nodo NUMA più vicino.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: risoluzione della ruota temporale e geometria degli anelli.
- `build`: crea il `Runtime`; le polling o registrazioni rifiutate dal kernel vengono retrocesse e riportate fedelmente da `profile`.

`Runtime` fornisce:

- `block_on`: pilota un future sul thread corrente, installando il contesto del driver attivo durante l'attesa.
- `spawn` / `spawn_in`: inserisce task `!Send` nel gruppo di scheduling del core locale, restituendo un `JoinHandle` attendibile.
- `spawn_blocking`: affida il blocco a una pool di thread di lavoro con avvio pigro sul core locale.
- `set_group_share` / `group_share`: regola la quota di equità del gruppo di scheduling.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leggono il driver, le capacità, il profilo e i handle di wakeup del core locale.
- `current_driver` / `try_current_driver`: recuperano il driver del core corrente all'interno del runtime.

### Multicore e macro di ingresso

`run_each` crea un `Runtime` vincolato a ciascun core, esegue simmetricamente la stessa closure su tutti, e infine raccoglie i risultati in ordine di core.

```rust
use hio_trait::Placement;

// 4 core, ciascuno restituisce il proprio indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` vengono ri-esportati da [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sotto la feature `macro`. Di default `mode = "master"`; con `mode = "each"` ogni core esegue una propria istanza, restituendo il valore del core 0.

```rust
use std::io;

// Assemble un'entrata a core singolo in fase di compilazione.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Profili hardware

`ProfilePreset` comprende `Balanced`, `Latency`, `Throughput` e `LowMemory`. `Runtime::profile` restituisce la profondità dell'anello effettivamente accettata dal driver, `poll_mode`, `napi`, `page_byte` ecc.; le richieste rifiutate dal kernel compaiono come valori di fallback, senza che i valori richiesti siano riportati come fatti.

### Ri-esportazione dei moduli

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` espongono i tipi dei crate corrispondenti in base alle feature. `hio::time` fornisce `sleep`, `timeout` e `interval`; `hio::topo` fornisce la rilevazione della topologia, l'elenco dei core disponibili e il vincolo a un core.

## Gate delle feature

| Feature    | Abilita anche                  | Capacità aggiuntive                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, alias di piattaforma e macro di ingresso  |
| `macro`    | Nessuna                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nessuna                         | Primitivi di sincronizzazione a core singolo di `hio::sync` |
| `mesh`     | Nessuna                         | Scheduling inter-core di `hio::mesh`                 |
| `chan`     | `hio_chan/rt`                   | Canali bloccanti e asincroni di `hio::chan`         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Base di socket di `hio::net`                         |
| `tcp`      | `net`                           | Flussi e listen TCP di `hio::tcp`                    |
| `udp`      | `net`                           | Datagrammi e I/O in batch di `hio::udp`              |
| `uds`      | `net`                           | Socket Unix domain di `hio::uds`                     |
| `dns`      | `net`, `udp`, `sync`           | Risolutore di `hio::dns`                              |
| `fs`       | Backend `fs`                    | File asincroni di `hio::fs`                           |
| `tls`      | `hio_tls/ktls`                  | Flussi TLS di `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Client HTTP di `hio::req`                             |
| `req-json` | `req`                           | Corpo della richiesta JSON                            |
| `signal`   | `hio_signal`                    | Flusso di segnali di `hio::signal`                    |
| `shm`      | `chan`                          | Memoria condivisa di `hio::shm`                       |
| `watch`    | Backend `watch`                 | Watch di directory e mount di `hio::watch`            |
| `proc`     | Backend `proc`                  | Sottoprocessi di `hio::proc`                          |
| `tty`      | Backend `tty`                   | Informazioni terminali di `hio::tty`                  |
| `ext`      | Estensioni `fs`, `net`          | Opzioni estese per file e socket                       |
| `pass`     | `uds`                           | Passaggio di descriptor Unix domain                    |
| `bare`     | `hio_bare`                      | Backend bare-metal                                     |
| `full`     | Tutte                           | Assembly completo                                      |

`target_os = "none"` ammette solo le feature `bare`, `net`, `fs` e `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock`, riservati all'host, non sono disponibili su bare-metal e, se abilitati, producono una diagnostica esplicita tramite `compile_error!`.
