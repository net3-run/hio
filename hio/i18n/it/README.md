# hio

Facade per runtime asincrono a thread per core. L'applicazione dipende da questo unico crate; il backend di piattaforma è selezionato staticamente in fase di compilazione: Linux usa io_uring o epoll, macOS usa kqueue, Windows usa IOCP, bare-metal usa l'anello di completion fornito dalla scheda.

Ciascuno strato è abilitato on demand: rete (TCP/UDP/UDS), file, DNS, TLS, client HTTP, segnali, timer, scheduling inter-core e canali. Non c'è work-stealing globale né stato condiviso inter-core; ogni core possiede il proprio driver, pool di buffer e coda di task, e la collaborazione inter-core avviene solo tramite messaggi e wakeup.

## Caratteristiche principali

- Dipendenza unica: l'applicazione scrive solo `use hio::...`, i backend e i crate di dominio sono assemblati staticamente tramite feature; la selezione della piattaforma non è rimandata a ogni chiamata.
- Esclusiva per core: un `Runtime` pilota un core; i task non richiedono `Send`, e driver, pool di buffer e code non attraversano i thread.
- Alias di piattaforma statici: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` vengono legati al sistema target in fase di compilazione; il codice di business viene monomorfizzato di conseguenza.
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

I moduli `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` espongono i tipi del crate corrispondente in base alla feature. `hio::time` fornisce `sleep`, `timeout` e `interval`; `hio::topo` fornisce rilevamento della topologia, elenco dei nuclei disponibili e binding dei nuclei.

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
| `udp`      | `net`                          | `hio::udp` datagrammi e invio/ricezione batch         |
| `uds`      | `net`                          | `hio::uds` socket Unix domain                         |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` risolutore                                |
| `fs`       | backend `fs`                   | `hio::fs` file asincroni                              |
| `tls`      | `hio_tls/ktls`                 | `hio::tls` flussi TLS                                 |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` client HTTP                                |
| `req-json` | `req`                           | Corpo della richiesta JSON                            |
| `signal`   | `hio_signal`                   | `hio::signal` flussi di segnale                       |
| `shm`      | `chan`                         | `hio::shm` memoria condivisa                          |
| `watch`    | backend `watch`               | `hio::watch` ascolto directory e mount                |
| `proc`     | backend `proc`                 | `hio::proc` sottoprocessi                             |
| `tty`      | backend `tty`                  | `hio::tty` informazioni terminali                     |
| `ext`      | Estensioni `fs`, `net`          | Opzioni estese per file e socket                       |
| `pass`     | `uds`                           | Passaggio di descriptor Unix domain                    |
| `bare`     | `hio_bare`                     | backend bare-metal                                    |
| `full`     | Tutte                           | Assembly completo                                      |

`target_os = "none"` ammette solo le feature `bare`, `net`, `fs` e `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock`, riservati all'host, non sono disponibili su bare-metal e, se abilitati, producono una diagnostica esplicita tramite `compile_error!`.
