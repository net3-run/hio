# hio

Facciata del runtime asincrono a singolo thread per core. L'applicazione dipende solo da questo crate; il backend della piattaforma viene selezionato staticamente in fase di compilazione: Linux usa io_uring o epoll, macOS usa kqueue, Windows usa IOCP, il bare metal usa il completion ring fornito dalla scheda.

Il nome del pacchetto e il nome della libreria sono entrambi `hio`. I simboli di cablaggio come i gruppi di scheduling, le etichette del tipo di canale e la conversione kTLS sono contrassegnati con `#[doc(hidden)]`; i contratti di backend come `DriverCfg` e `PollMode` sono esposti da `hio::r#trait`, e la superficie pubblica è definita dai moduli seguenti.

Ciascuno strato è abilitato on demand: rete (TCP/UDP/UDS), file, DNS, TLS, client HTTP, segnali, timer, scheduling inter-core e canali. Non c'è work-stealing globale né stato condiviso inter-core; ogni core possiede il proprio driver, pool di buffer e coda di task, e la collaborazione inter-core avviene solo tramite messaggi e wakeup.

## Caratteristiche principali

- Dipendenza unica: l'applicazione scrive solo `use hio::...`, i backend e i crate di dominio sono assemblati staticamente tramite feature; la selezione della piattaforma non è rimandata a ogni chiamata.
- Esclusiva per core: un `Runtime` pilota un core; i task non richiedono `Send`, e driver, pool di buffer e code non attraversano i thread.
- Alias di piattaforma statici: `PlatPlatform`, `PlatDriver` e `PlatTopo` sono associati al sistema target in fase di compilazione; il codice applicativo viene monomorfizzato di conseguenza; `PlatWake` è l'handle di wake-up restituito da `local_wake`.
- Profili hardware: `RuntimeBuilder` deriva la profondità dell'anello, il metodo di attesa e il limite della pool di blocco in base a preset e rilevazione hardware; `Runtime::profile` riporta i valori effettivamente in vigore.
- Entrata bimodale: `Runtime::block_on` per il controllo manuale, `#[hio::main]` e `#[hio::test]` assemblano in fase di compilazione un'entrata single-core o a processori simmetrici multi-nucleo.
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
- `spawn` / `spawn_in`: accodano un task `!Send` nel gruppo di scheduling del core corrente e restituiscono un `JoinHandle` awaitable; gli strumenti di tuning per i gruppi di scheduling e per le quote si ottengono da `hio::rt::tuning`.
- `spawn_blocking`: affida il blocco a una pool di thread di lavoro con avvio pigro sul core locale.
- `set_group_share` / `group_share`: regola la quota di equità del gruppo di scheduling.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leggono il driver, le capacità, il profilo e i handle di wakeup del core locale.
- `current_driver` / `try_current_driver`: recuperano il driver del core corrente all'interno del runtime.

### Buffer fissi

`hio::fs` espone le operazioni di lettura/scrittura su buffer registrati già implementate dal backend; il chiamante non ha bisogno di nominare i tipi `io_uring`:

- `fixed_buf`: indica se il driver corrente utilizza buffer registrati fissi; `epoll`, `kqueue` e IOCP restituiscono `false`; il bare metal non fornisce questa serie di facciate.
- `register_buf_li` / `unregister_buf_li`: registrano una porzione di memoria contigua come buffer fisso; durante la registrazione questa memoria non deve essere liberata né riallocata.

Dopo la registrazione, le normali `read_at` / `write_at` passano automaticamente a `READ_FIXED` / `WRITE_FIXED` quando il buffer rientra interamente in uno slot registrato; i buffer che restano fuori continuano a seguire il percorso normale. I trasferimenti fissi conservano comunque la proprietà del buffer; quando il future viene cancellato, il driver mantiene il buffer fino al completamento, quindi non è necessaria un'interfaccia aggiuntiva con puntatori raw. La causa comune del fallimento della registrazione è il limite di locked-memory del kernel; in questo caso `fixed_buf` rimane `true` e il chiamante deve decidere se continuare la registrazione in base al valore restituito da `register_buf_li`. `unregister_buf_li` è `unsafe`: è necessario attendere il completamento di tutti i trasferimenti fissi prima di poter annullare la registrazione.

### Multicore e macro di ingresso

`run_each` crea un `Runtime` vincolato a ciascun core, esegue simmetricamente la stessa closure su tutti, e infine raccoglie i risultati in ordine di core.

```rust
use hio_trait::Placement;

// 4 core, ciascuno restituisce il proprio indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` sono ri-esportati da [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sotto la feature `macro`. Predefinito: `mode = "master"`; con `mode = "each"` ogni nucleo esegue la propria copia e viene restituito il valore del nucleo 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` espongono i tipi del crate corrispondente in base alla feature. `hio::rt` fornisce `Runtime`, `CoreCtx`, `run_each` e alias di piattaforma statici; il suo sottomodulo `tuning` espone il tuning dei gruppi di scheduling, della preemption e dello stato delle core; `hio::r#trait` fornisce contratti backend quali `DriverCfg`, `PollMode` e `SetupTier`. `hio::time` fornisce `sleep`, `timeout` e `interval`; `hio::topo` fornisce il rilevamento della topologia, l'elenco delle core disponibili e il binding delle core. `hio::tcp` fornisce inoltre `listen`, `listen_reused`, `connect` e `connect_host`; `hio::idle` sotto la feature `idle-poll` fornisce `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on`; `hio::dns` sotto la feature `tcp` riesporta `connect_happy` e `connect_happy_with`; `hio::tls` riesporta `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` e `ktls_compiled`.

## Gate delle feature

| Feature    | Abilita anche                  | Capacità aggiuntive                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, alias di piattaforma e macro di ingresso  |
| `macro`    | Nessuna                        | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                     | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Nessuna                        | `hio::sync` primitive di sincronizzazione single-core  |
| `mesh`     | Nessuna                        | `hio::mesh` scheduling tra nuclei                     |
| `chan`     | `hio_chan/rt`                  | `hio::chan` canali bloccanti e asincroni             |
| `bytes`    | `hio_buf/bytes`                | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                  | `hio::net` strato socket                              |
| `tcp`      | `net`                          | `hio::tcp` flussi e ascolto TCP                       |
| `idle-poll`| `tcp`, `hio_idle`               | Ascolto batch ad alta densità di TCP idle di `hio::idle` (nessun overhead nel percorso caldo normale) |
| `udp`      | `net`                          | `hio::udp` datagrammi e invio/ricezione batch         |
| `uds`      | `net`                          | `hio::uds` socket Unix domain                         |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` risolutore                                |
| `fs`       | backend `fs`                   | `hio::fs` file asincroni                              |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Flussi TLS di `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` client HTTP                                |
| `req-json` | `req`                           | Corpo della richiesta JSON                            |
| `signal`   | `hio_signal`, backend `signal`     | Flussi di segnali di `hio::signal`                                 |
| `shm`      | `chan`                         | `hio::shm` memoria condivisa                          |
| `watch`    | backend `watch`               | `hio::watch` ascolto directory e mount                |
| `proc`     | backend `proc`                 | `hio::proc` sottoprocessi                             |
| `tty`      | backend `tty`                  | `hio::tty` informazioni terminali                     |
| `ext`      | Estensioni `fs`, `net`          | Opzioni estese per file e socket                       |
| `pass`     | `uds`                           | Passaggio di descriptor Unix domain                    |
| `bare`     | `hio_bare`                     | backend bare-metal                                    |
| `full`     | Tutte                           | Assembly completo                                      |

`target_os = "none"` ammette solo le feature `bare`, `net`, `fs` e `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock`, riservati all'host, non sono disponibili su bare-metal e, se abilitati, producono una diagnostica esplicita tramite `compile_error!`.
