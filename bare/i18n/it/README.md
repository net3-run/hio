# hio_bare

Backend bare metal e unikernel di hio. Sostituisce le chiamate al sistema operativo con una `BarePlatHook` fornita dal codice a livello di board: orologio monotono, attesa breve `sevl`/`wfe`, sleep lungo `wfi` e interruzioni inter-core, oltre a due anelli di completamento per dispositivi a blocchi e schede di rete. Le funzionalità di dominio quali enumerazione dei volumi, monitoraggio dei mount, memoria condivisa, isolamento dei task, console e segnali vengono integrate tramite hook di dominio plug-in, senza dover far rientrare tutti i dispositivi in un'unica interfaccia.

Il driver dipende solo da `core` e `alloc` e compila direttamente su `target_os = "none"`. La sottomissione resta affidata al thread di loop: il runtime preleva i descrittori dalla coda di sottomissione e programma il dispositivo; al completamento, reinserisce `BareDoneItem` nell'anello di completamento dell'hook. L'hook esegue solo operazioni lato interruzione, senza allocazione e senza lock bloccanti. Gli hook di dominio si eseguono in modo sincrono sul core proprietario, possono detenere brevemente il lock di livello scheda, ma non devono bloccarsi né addormentarsi.

## Caratteristiche principali

- Due anelli di sottomissione e due anelli di completamento: le richieste a blocchi e di rete sono accodate separatamente; il codice a livello scheda preleva i descrittori per coda e il lato interruzione reinserisce i completamenti per chiave di slot.
- Crescita on-demand della tabella slot: all'avvio del driver non si riserva spazio; la capacità cresce a pagine alla prima scrittura fino al limite `sq_cap` e l'indirizzo dello slot resta stabile per l'intero ciclo di vita del descrittore.
- Protezione anti-riutilizzo: al rilascio dello slot si incrementa il codice epoca; un completamento tardivo dopo l'annullamento del task viene classificato come stantio per disaccordo dell'epoca e non colpisce lo slot riutilizzato.
- Risveglio senza perdite: prima del sonno, nello stesso blocco critico, si verifica il codice epoca di risveglio e il conteggio completamenti; la breve attesa usa `sevl`/`wfe`, la lunga usa `wfi` più interruzione inter-core.
- Funzionalità ortogonali: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sono indipendenti; tutte disattivate di default e componibili liberamente per la compilazione su `aarch64-unknown-none` e `x86_64-unknown-none`.
- Ganci di dominio plug-and-play: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` vengono montati tramite `BareDriver::set_*_hook`; in assenza di un gancio, la corrispondente capacità restituisce `Unsupported` e `cap()` disattiva di conseguenza tale capacità.
- Verifica di appartenenza handle: gli handle di monitoraggio mount e di monitoraggio segnali portano un identificativo del proprietario; passati a un altro driver restituiscono `InvalidInput`, evitando manipolazioni accidentali di slot non correlati.
- Nessuna dipendenza dalla libreria standard: le implementazioni di errore interne ai driver definiscono manualmente `Display` e convertono in `hio_trait::IoError`, preservando il codice di stato originale del dispositivo; gli hook di dominio restituiscono direttamente `IoResult` e l'interfaccia pubblica non espone le enum di errore interne.

## Disposizione file

| File                     | Contenuto                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Esportazione moduli e interfaccia pubblica.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` e il portabile `BareNullHook`.       |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` e tabella slot.|
| `src/future.rs`          | Task di attesa completamento: stato, risultato a lunghezza fissa, buffer di lettura e scrittura. |
| `src/error.rs`           | Classificazione errori interni e decodifica stato di completamento. |
| `src/event_queue.rs`     | Coda eventi condivisa da mount, directory e console.                |
| `src/op.rs`              | Codici operazione, bit opzione e bit flag di completamento.          |
| `src/fs.rs`              | Implementazione `FsDriver` e `BareFile`.                             |
| `src/fs_bulk.rs`         | Implementazione `FsBulkDirDriver`: directory in blocco e informazioni volume. |
| `src/net.rs`             | Implementazione `NetDriver`, `BareSock`, `BareUnboundSock` e `BareBufPool`. |
| `src/watch.rs`           | Implementazione `WatchDriver`, `BareDirWatch` e coda eventi directory.|
| `src/mount.rs`           | Implementazione `MountWatchDriver`, `BareMountWatch` e coda eventi hot-plug. |
| `src/shm.rs`             | Implementazione `ShmDriver` e `BareShmRegion`.                      |
| `src/proc.rs`            | Implementazione `ProcSpawnDriver` e interrogazione stato di uscita.  |
| `src/tty.rs`             | Implementazione `TtyDriver`, `BareRawGuard` e coda eventi console.   |
| `src/signal.rs`          | Implementazione `SignalDriver`, `BareSignal` e invio tramite bitmap interruzione. |
| `tests/bare_sim.rs`      | Simulazione deterministica: iniezione completamenti, interruzioni inter-core, timeout e annullamento. |
| `tests/bare_ext_sim.rs`  | Simulazione hook di dominio: enumerazione volumi, mount, pagine condivise, task, console e segnali. |

## Uso e interfaccia

Il codice a livello scheda implementa prima l'hook, poi passa il driver al thread di loop:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Scheletro hook a livello scheda: ogni metodo legge o guida l'hardware corrispondente.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Legge il timer a livello scheda
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Attiva sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Riverifica il codice epoca di risveglio, poi wfi o hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Attiva interruzione inter-core
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Sposta i completamenti a blocchi pendenti in out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Sposta i completamenti di rete pendenti in out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Il thread di loop prima svuota i descrittori in stacco, li usa per programmare il dispositivo, poi attende completamento o risveglio inter-core.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programma il dispositivo a blocchi con item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accetta `Arc<dyn BarePlatHook>`; il codice a livello scheda può conservare un handle dello stesso hook per l'iniezione di interruzioni, mentre il thread di loop continua a detenere `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: crea driver e handle di risveglio secondo `DriverCfg`; il processore logico predefinito è zero.
- `with_shared_hook`: crea il driver con hook condiviso, utile a livello scheda per conservare l'ingresso di interruzione.
- `now_ns`: legge l'orologio monotono a livello scheda, soddisfacendo anche `Clock`.
- `flush_submit`: sposta i descrittori in stacco nella coda di sottomissione prelevabile; se `submit_all` è falso, al massimo 32 alla volta.
- `drain_blk_submit_li` / `drain_net_submit_li`: preleva i descrittori per categoria di dispositivo e restituisce il numero di voci scritte.
- `submit_wait`: prima sottomette, poi svuota i due anelli di completamento; in assenza di completamenti entra in breve attesa o `wfi` secondo il timeout e, se risvegliato da interruzione inter-core, restituisce zero.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: conteggi di slot in volo, completamenti stantii, completamenti raccolti, descrittori in stacco e descrittori da prelevare.
- `local_wake`: restituisce `BareWake` che punta a questo loop.

### Piattaforma e topologia

- `BarePlatform<H>` implementa `Platform`: `probe_topo` restituisce un `BareTopo` monoprocesso, `new_driver` costruisce l'hook con `H::default()`; le schede che richiedono parametri di runtime usano direttamente `BareDriver::new_on`.
- `BareTopo::with_core_cnt` costruisce core prestazionali omogenei, `with_cpu_li` accetta la tabella processori della scheda; `pin_current` registra il core attuale, `pin_verify` confronta la registrazione.
- `BareWake` implementa `RemoteWake`: `wake` incrementa il codice epoca di risveglio e attiva l'interruzione inter-core, `wake_from_core` usa `sev` quando il core di origine è il core proprietario.

### Sistema di file

Con `fs` abilitato implementa `FsDriver`, tipo handle `BareFile`, `Cap::direct_io` è vero.

- Apri, leggi, scrivi, sincronizza, modifica lunghezza, prealloca, suggerisci accesso e chiudi passano tutti per la coda di sottomissione a blocchi; buffer e percorsi sono trattenuti dal task fino al completamento.
- `file_stat` e `fs_stat` copiano il `FileStat` restituito dal dispositivo dal buffer di risultato dello slot; il buffer di risultato è fisso a 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` e `fs_sync_dir` reinseriscono solo lo stato.
- `fs_read_dir` restituisce `Unsupported`: i record directory portano nomi file a lunghezza variabile, l'ABI dei descrittori a lunghezza fissa non può espprimerli; la scheda deve avere il proprio formato di record.

### Rete

Con `net` abilitato implementa `NetDriver`.

- `sock_open` alloca un numero socket e invia un descrittore di controllo nella coda di sottomissione di rete; i bit opzione sono nel modulo `op`; `sock_adopt` converte un handle non associato in un `BareSock` posseduto dal loop.
- `buf_pool_new` restituisce `BareBufPool` e registra il numero di blocchi e i byte per blocco; rifiuta se il numero di blocchi o i byte per blocco sono zero. `ManagedBuf` è `Vec<u8>`.
- `sock_close` passa per l'anello di completamento di rete; al completamento restituisce l'handle.

### Monitoraggio

Con `watch` abilitato implementa `WatchDriver`.

- `dir_watch_open` salva il percorso e i bit di filtro e rifiuta un filtro vuoto; quando il thread di loop preleva modifiche directory, la scheda chiama `inject_dir_event`, il driver lancia l'evento e risveglia il task corrispondente.
- All'annullamento dell'handle di monitoraggio si cancellano i propri eventi e attesi; anche senza `dir_watch_close` esplicito non restano residui.
- `dir_watch_next` preleva in un'unica chiamata tutti gli eventi di quel monitoraggio; all'annullamento del task si cancellano solo gli attesi, senza residui di eventi.
- `dir_watch_close` è idempotente; gli eventi dopo la chiusura vengono scartati e le attese successive restituiscono `Closed`.
- `proc_wait_exit` e `raw_fd_wait` passano per l'anello di completamento di rete e decodificano rispettivamente lo stato di uscita e il flag di ready; se `proc` è abilitato e l'hook è montato, `proc_wait_exit` consulta prima `BareProcHook::wait_exit` e, se l'hook restituisce `Unsupported`, si ripiega sull'anello di completamento.

### Hook di dominio

I ganci di dominio sono tutti conservati nel driver in forma `&'static dyn` e montati tramite `set_*_hook`. I ganci non montati fanno sì che la chiamata corrispondente restituisca `Unsupported`; `IoDriver::cap()` azzererà il bit corrispondente, mentre la costante `CAP` continua a riflettere le feature di compilazione.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` e `volume_info` supportano `FsBulkDirDriver`; `mount_list` fornisce lo snapshot iniziale al monitoraggio mount. I record directory sono prodotti direttamente dal layer di volume read-only a livello scheda, senza passare per i descrittori a blocchi.
- `MountWatchDriver` (`watch`): `mount_watch_open` alla prima apertura popola lo snapshot con l'hook; la scheda usa `inject_mount_event` per segnalare hot-plug, il driver aggiorna lo snapshot e risveglia i task in attesa. Se il backlog di un singolo monitoraggio supera 8 voci, viene piegato in un `Overflow` e il chiamante deve rileggere `mount_list`. L'handle porta l'identificativo del proprietario; se passato ad altri driver restituisce `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` restituisce dall'pool di pagine fisiche riservate l'indirizzo base di mapping diretto e il handle fisico; il driver verifica allineamento e lunghezza e `BareShmRegion` al drop rilascia la quota tramite `shm_free`. Allineamento predefinito 4 KiB, `shm_create_aligned` supporta fino a 16 KiB; `shm_from_raw` con `shm_adopt` prende in carico una regione già trasferita e di default restituisce `Unsupported`.
- `BareProcHook` (`proc`): `spawn` restituisce pid e handle pipe flussi standard, `signal` invia `ProcSignal`, `wait_exit` riporta `ProcExitStatus`; `proc_wait_status` espone l'interrogazione dello stato di uscita.
- `BareConsoleHook` (`tty`): `info` restituisce `TtyInfo`, `set_raw` restituisce lo stato raw pre-cambio; `BareRawGuard` al drop ripristina esattamente quello stato, con nesting sicuro. La scheda usa `inject_tty_event` per segnalare tasti, tasto di interruzione o cambio dimensioni finestra e `tty_next_event` risveglia i task in attesa.
- `BareSignalHook` (`signal`): la handler di interruzione setta solo la bitmap atomica e `take_pending` la svuota sul core di loop; il driver lancia ogni segnale sul monitoraggio che l'ha richiesto e risveglia il task, con segnali ripetuti accorpati. `inject_signal`/`inject_signal_set` permettono al thread di loop di inviare direttamente. L'handle di monitoraggio verifica anch'esso il proprietario; handle esterni restituiscono `InvalidInput`.

## ABI dei descrittori

`BareSubmitItem` è un descrittore a 12 campi `#[repr(C)]` (con campo di padding esplicito `_pad`); `slot_key` a zero indica solo controllo senza reinserimento completamento. Il modulo `op` definisce i codici operativi stabili:

- Operazioni file 1 a 16, operazioni rete 32 e 33, operazioni monitoraggio 48 e 49.
- `flag` porta opzioni di apertura, livello di sincronizzazione, suggerimento di accesso o direzione di ready; `handle` è file, socket, monitoraggio o handle di processo; `off` con `arg0` e `arg1` portano offset e scalari aggiuntivi; `addr` e `len` descrivono l'input, `out_addr` e `out_len` descrivono l'output a lunghezza fissa.

`BareDoneItem` è un record a 16 byte `#[repr(C)]`: `slot_key` punta al slot, `res` è il numero di byte, un handle o uno stato negativo, `flag` è il flag di ready o di uscita. Gli stati negativi sono mappati su `IoError` e i codici originali sono preservati.

