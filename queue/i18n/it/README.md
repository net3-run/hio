# hio_queue

Componenti di code lock-free e memoria condivisa tra processi per il runtime hio. Offre anelli limitati, handoff a capacità 1, code segmentate illimitate, liste intrusive, nonché anelli e slab paginati su mapping di memoria condivisa. Il lato di risveglio fornisce flag a tre stati, backoff sensibile alla topologia, attesa su indirizzi intra-processo e driver futex e wait-on-address tra processi.

Le code utilizzano esclusivamente operazioni atomiche e chiamate di sistema della piattaforma, senza detenere lock globali. Gli anelli, le code a slot singolo e le code segmentate intra-processo confluiscono tutti nell’interfaccia `RawQueue`, così i selettori e la logica di attesa non devono distinguere il tipo concreto di coda.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Isolamento delle linee di cache: `CachePad` si allinea alla linea di cache dell’architettura di destinazione (128 byte per x86_64, aarch64, arm64ec e powerpc64), mentre i cursori di produttore e consumatore risiedono su linee diverse, evitando il false sharing.
- Anelli limitati: gli array di slot di `SpscRing`, `MpscRing` e `MpmcRing` sono disposti in base alla capacità logica, i numeri di ticket saltano le posizioni finali inutilizzate di ogni giro e i produttori non leggono il cursore del consumatore sul percorso veloce. `SpscRing` e `LazySpscRing` supportano inserimenti ed estrazioni in batch, mentre `MpscRing` supporta le estrazioni in batch; `LazySpscRing` non alloca memoria per gli slot prima della prima scrittura.
- Handoff a slot singolo: `OneSpsc` utilizza un singolo slot e una parola di stato atomica, mentre `OneMpsc` e `OneMpmc` utilizzano due slot e numeri di ticket; la capacità logica è fissa a 1, lo storage è inline e non viene allocata memoria sullo heap.
- Code segmentate: `SpscSeg`, `MpscSeg` e `MpmcSeg` hanno capacità illimitata. I blocchi SPSC e MPSC contengono 128 slot, quelli MPMC 63; i blocchi letti completamente entrano in un pool di riserva e, a regime, l’allocatore non viene richiamato ripetutamente. Ogni slot MPMC presenta gli stati `WRITE`, `READ` e `DESTROY`, e l’ultimo lettore recupera l’intero blocco; i produttori reclamano i ticket tramite CAS e il produttore dell’ultimo slot disponibile installa il blocco successore prima di scrivere il valore. I consumatori prelevano esclusivamente slot pubblicati, quindi un produttore lento, durante la ricerca dei blocchi, non attraverserà blocchi già recuperati. La coda MPMC illimitata offre inoltre `MpmcShardSeg`, suddivisa in corsie per thread produttore: 16 corsie `MpmcSeg` indipendenti conservano ciascuna l’intero protocollo di recupero, così produttori e consumatori non contendono più la stessa linea dei ticket; il consumatore, tramite la bitmap `used`, analizza soltanto le corsie effettivamente utilizzate. Le corsie partizionate vengono installate su richiesta e ciascuna conserva nella cache solo 1 / 2 blocchi di riserva; su un canale vuoto, `MpscShardSeg` / `MpmcShardSeg` occupa circa 1.2 KB / 0.9 KB (payload `u64`), mentre un `SegFifo` a corsia singola occupa circa 2.0 KB / 1.4 KB. Le corsie inutilizzate non allocano blocchi di messaggi; ogni corsia utilizzata alloca l’involucro della corsia e il primo blocco soltanto al primo invio (con `u64`, involucro di 512 byte e blocchi di 2072 / 1024 byte).
- MPSC intrusiva: `IntrusiveMpsc` incorpora `MpscNode` negli oggetti applicativi; l’accodamento richiede un solo `swap`, la rimozione restituisce `PopRes::Item`, `PopRes::Empty` o `PopRes::Busy`, mentre `drain_batch` elabora i nodi in batch.
- Flag di risveglio: `AwakeFlag` mantiene i tre stati `IDLE`, `NOTIFIED` e `AWAKE`; `mark_notified` restituisce immediatamente se la destinazione è già sveglia. Se rileva che il risveglio di un altro soggetto è ancora in corso, attende prima che il reclamo giunga a conclusione; in caso di revoca, reclama nuovamente ed esegue la chiamata di sistema. `reset_to_idle` restituisce i risvegli in competizione con l’ingresso in sospensione, evitando che vadano perduti.
- Porta di sospensione unificata: `SleepGate` riunisce in un unico punto lo stato del gate, il padding della linea di cache e l’abbinamento `light_barrier` / `heavy_barrier`, per l’uso condiviso da selettori, nucleo del runtime e cicli UI. Gli stati sono `IDLE`, `ARMED`, `PENDING` e `SIGNALED`: dopo il reclamo ci si ferma inizialmente in `PENDING`; solo un risveglio riuscito imposta `SIGNALED`, mentre un fallimento riporta lo stato ad `ARMED`. Chi osserva un reclamo in corso ne attende quindi la conclusione, invece di considerare notificato un risveglio non ancora consegnato. In caso di risveglio non riuscito, `AwakeFlag` revoca il bit `NOTIFIED`, impedendo che il proprio contrassegno precedente ostacoli i tentativi successivi.
- Handoff monouso: `oneshot` pubblica il valore e il risveglio con un solo `fetch_or`, consentendo al ricevente di prelevarli con una singola lettura; supporta operazioni bloccanti e asincrone, timeout e annullamento.
- Backoff e parcheggio: `Backoff` e `BackoffCfg` avanzano secondo un budget a due livelli, spin e yield; i valori predefiniti sono scelti in base all’architettura e al numero di CPU disponibili, mentre `set_cfg` consente di sovrascrivere la configurazione globale. Il modulo `park` fornisce `wait`, `wait_timeout`, `wake_one` e `wake_all` intra-processo, nonché `Doorbell`, abbinato a una barriera asimmetrica.
- Interfaccia di coda di basso livello: `RawQueue` uniforma inserimento, estrazione e interrogazione di lunghezza e capacità; `RawSelectQueue` utilizza `try_select` per ottenere un token e `read_token` per spostare gli elementi, mentre le implementazioni MPMC riservano lo slot durante la fase di select.
- Il fingerprint del layout dell’intestazione della memoria condivisa è calcolato localmente con FNV-1a; gli anelli e gli slab condivisi non utilizzano librerie di hash. `ihash` è impiegato esclusivamente per la cache della tabella di attesa dei semafori con nome su Windows.
- Attesa tra processi: `OsSharedPark` implementa `SharedPark` di [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs); macOS utilizza `os_sync_wait_on_address`, mentre Linux utilizza `FUTEX_WAIT_BITSET` con una scadenza basata sul clock monotonico. `ShmParkTable` e `ShmParkCtx` collocano la tabella dei conteggi di attesa nel mapping condiviso e convertono gli offset in base all’indirizzo di base del mapping.
- Anelli e slab in memoria condivisa: `ShmSpscRing` e `ShmMpscRing` rappresentano i puntatori interni come offset in byte rispetto all’indirizzo di base del mapping, consentendo il collegamento a indirizzi virtuali differenti in processi differenti; `ShmPagedSlab` utilizza pagine fisse, bitmap e seqlock generazionali per fornire letture di snapshot.

## Attivazione tramite feature

| Nome della feature | Abilita anche | Nuove funzionalità |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`、`shm`                      | Abilita entrambe le voci seguenti |
| `std`     | `hio_trait/std`、`thiserror?/std`、`libc`、`ihash`（solo Windows） | Attesa su indirizzi intra-processo e campanello (`park`, `Doorbell`, `OsSharedPark`), handoff monouso `Oneshot`, conversione da `ShmError` a `std::io::Error` e rilevamento della configurazione di backoff in base al numero di CPU; la tabella di attesa dei semafori con nome sulle destinazioni Windows utilizza `ihash` |
| `shm`     | Introduce `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` e le costanti `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Disattivando `std` (`--no-default-features`), l’intero crate viene compilato con `#![no_std]` + `alloc`: gli anelli intra-processo, le code a slot singolo, le code segmentate, la MPSC intrusiva, `Backoff`, `AwakeFlag` e `ShmParkTable`/`ShmParkCtx` restano disponibili; la fase di yield del backoff degenera in `core::hint::spin_loop()` e le barriere utilizzano esclusivamente `fence` hardware. Vengono rimossi `park`, `Doorbell`, `OsSharedPark` e la conversione in `std::io::Error`. Disattivando anche `shm`, vengono inoltre rimossi gli anelli in memoria condivisa, gli slab in memoria condivisa, `ShmError` e la dipendenza da `thiserror`; a quel punto l’albero delle dipendenze non contiene `std`, `libc` né `windows-sys`.

## Layout dei file

Solo le implementazioni referenziate esternamente tramite percorso mantengono `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); gli altri moduli restano privati e gli elementi pubblici sono riesportati in modo piatto dalla radice del crate.

- `src/lib.rs`: dichiarazioni dei moduli, attivazione tramite feature ed esportazioni pubbliche.
- `src/raw.rs`: trait `RawQueue` e `RawSelectQueue`.
- `src/pad.rs`: wrapper `CachePad` con allineamento alla linea di cache.
- `src/lap.rs`: aritmetica dei ticket e mapping degli slot per gli anelli limitati.
- `src/spsc_ring.rs`: anello SPSC limitato e variante con allocazione lazy.
- `src/mpsc_ring.rs`: anello MPSC limitato.
- `src/mpmc_ring.rs`: anello MPMC limitato.
- `src/one.rs`: code SPSC, MPSC e MPMC con capacità 1.
- `src/seg_spsc.rs`: coda SPSC segmentata illimitata.
- `src/seg_mpsc.rs`: coda MPSC segmentata illimitata, con una singola catena di ticket e FIFO globale tra produttori.
- `src/seg_shard.rs`: meccanismo delle corsie condiviso dalle code MPSC e MPMC suddivise in corsie: cache delle corsie per thread, tabella di installazione lazy a 16 slot, contesa alla prima installazione, recupero dei blocchi di riserva, scansione della bitmap e distruzione (feature `std`).
- `src/seg_mpsc_shard.rs`: variante della MPSC illimitata suddivisa in corsie per thread produttore, con 16 corsie `MpscSeg` indipendenti; FIFO all’interno dello stesso thread e nessun ordinamento tra thread (feature `std`).
- `src/seg_mpmc.rs`: coda MPMC segmentata illimitata, con una singola catena di ticket e FIFO globale tra produttori.
- `src/seg_mpmc_shard.rs`: variante della MPMC illimitata suddivisa in corsie per thread produttore, con 16 corsie `MpmcSeg` indipendenti; il consumatore analizza tutte le corsie. FIFO all’interno dello stesso thread e nessun ordinamento tra thread (feature `std`).
- `src/intrusive.rs`: coda MPSC intrusiva e relativi nodi.
- `src/awake.rs`: flag di risveglio a tre stati.
- `src/sleep_gate.rs`: porta di sospensione `SleepGate`, con lo stato `PENDING` per i reclami in corso.
- `src/oneshot.rs`: handoff monouso di un singolo valore tramite `OneshotTx`, `OneshotRx` e `oneshot` (feature `std`).
- `src/backoff.rs`: backoff con spin e yield.
- `src/park.rs`: attesa su indirizzi intra-processo, risveglio e campanello (feature `std`).
- `src/barrier.rs`: barriere di memoria ai confini del risveglio. `light_barrier` / `heavy_barrier` formano una coppia asimmetrica (su Linux, quando viene registrato il `membarrier` expedited, il percorso caldo non richiede fence hardware; su Windows si utilizzano `compiler_fence` + `FlushProcessWriteBuffers` sul percorso freddo). `sc_fence` è l’unica barriera hardware del protocollo SC simmetrico, mentre `light_barrier_free` indica se la metà leggera del protocollo asimmetrico nativo è esente da fence hardware; il chiamante usa questa informazione per scegliere il proprio lato tra i due protocolli.
- `src/park_shared.rs`: driver `SharedPark` tra processi (feature `std`) e tabella di attesa condivisa utilizzabile senza `std`.
- `src/shm_ring.rs`: anelli SPSC e MPSC in memoria condivisa (feature `shm`).
- `src/shm_slab.rs`: slab paginato in memoria condivisa (feature `shm`).
- `src/error.rs`: `ShmError` (feature `shm`).

## Uso e interfacce

Gli anelli, le code a slot singolo e le code segmentate intra-processo implementano tutti `hio_queue::RawQueue`. Dopo aver importato il trait, utilizzare `try_push` e `try_pop`. `LazySpscRing` implementa soltanto `RawQueue`; gli altri anelli limitati, le code a slot singolo e le code segmentate implementano anche `RawSelectQueue`, consentendo ai selettori di prelevare i dati in due fasi.

### Anelli limitati

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` e `MpmcRing::new(cap)` creano code con capacità logica `cap`.

`SpscRing` e `LazySpscRing` forniscono `push_batch` e `pop_batch`, mentre `MpscRing` fornisce `pop_batch`. `LazySpscRing` non alloca l’array di slot prima della prima scrittura e `is_allocated` segnala questo stato.

`MpscRing` e `MpmcRing` pubblicano gli elementi tramite marcature di slot `Release` e una barriera asimmetrica abbinata (barriera leggera lato produttore e pesante lato parcheggio), in combinazione con il rilevamento di coda vuota del selettore; il lato consumatore di `MpscRing` scrive soltanto la propria parola nella cache, senza eseguire CAS.

### Handoff a slot singolo e code segmentate

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` e `OneMpmc::new()` non accettano una capacità; la capacità logica è fissa a 1 e stato e slot sono incorporati nella struttura.

`SpscSeg::new()`, `MpscSeg::new()` e `MpmcSeg::new()` creano code illimitate. `push` non restituisce errori; `trim_spare` rilascia i blocchi nel pool di riserva e ne restituisce il numero. I tre tipi di coda conservano rispettivamente 1, 8 e 4 blocchi di riserva.

### Coda intrusiva

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: il nodo è di proprietà esclusiva e il suo indirizzo resta valido fino alla rimozione dalla coda
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` alloca un nodo stub sullo heap. `push` collega il nodo con un solo `swap`; `try_pop` restituisce `PopRes::Busy` se il produttore non ha ancora completato il collegamento, mentre `drain_batch(limit, on_item)` esegue spin su `Busy` e, rispettando il vincolo di consumatore singolo, restituisce il numero di elementi dopo averli rimossi in batch.

### Risveglio, backoff e parcheggio

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Mittente: restituisce true se la destinazione è già sveglia, senza chiamate di sistema; se un risveglio in corso non si è ancora concluso, esegue direttamente la chiamata di sistema
let already_awake = flag.mark_notified();
// Ciclo della destinazione: pubblica IDLE e restituisce se esiste un risveglio in competizione
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` di `AwakeFlag` restituisce lo stato `AWAKE`; `set_awake` cancella le notifiche pendenti, mentre `reset_to_idle` pubblica `IDLE` prima di entrare in sospensione. `mark_notified` registra il risveglio e segnala se questa operazione richiede una chiamata di sistema: restituisce vero se la destinazione è sveglia. Se è presente soltanto il bit `NOTIFIED`, la chiamata di un altro mittente è ancora in corso; si attende quindi la sua conclusione con uno spin limitato e yield. Se la destinazione passa ad `AWAKE`, il risveglio è considerato consegnato; se il reclamo viene revocato, viene effettuato un nuovo reclamo e la funzione restituisce falso, lasciando al chiamante l’esecuzione della chiamata di sistema.

`BackoffCfg::new(spin_limit, yield_limit)` specifica il budget; `Backoff::new` utilizza la configurazione globale corrente, `with_cfg` una configurazione esplicita, `with_profile` accetta le profondità di spin e yield derivate da `HardwareProfile`, mentre `for_selector_wait` è destinato all’attesa bloccante dei selettori. `spin`, `snooze` e `yield_now` fanno avanzare la sequenza, `is_done` segnala l’esaurimento del budget e `reset` ricomincia da capo. `set_cfg` sovrascrive la configurazione a livello di processo e `active_cfg` restituisce quella effettivamente in uso.

`wait`, `wait_timeout`, `wake_one` e `wake_all` del modulo `hio_queue::park` operano su `AtomicU32`. `Doorbell` fornisce `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` e `park_until`.

### Interfaccia di coda di basso livello

`RawQueue` definisce `Item` e `IS_BOUNDED` e fornisce i metodi seguenti:

- `unsafe try_push_ptr`: sposta un elemento da un puntatore; in caso di successo, la proprietà viene trasferita alla coda.
- `try_push`, `try_push_one`: inseriscono un valore e, in caso di fallimento, restituiscono il valore originale. `try_push_one` esegue un solo tentativo: se l’anello è pieno, fallisce immediatamente senza eseguire lo spin di tolleranza per anello pieno riservato ai mittenti bloccanti, consentendo all’invio asincrono e a `try_send` di gestire autonomamente il budget dei tentativi.
- `try_pop`, `try_pop_final`, `try_pop_cached`: estraggono un elemento; gli ultimi due consentono una nuova verifica nei percorsi di attesa e selezione.
- `len`, `cap`, `is_empty`, `is_full`: interrogano lunghezza e capacità; per le code illimitate, `cap` restituisce `None`.

`RawSelectQueue` aggiunge `Token` e `CLAIM_ON_SELECT` e fornisce:

- `try_select`: tenta di selezionare il successivo elemento leggibile e restituisce un token; quando `CLAIM_ON_SELECT` è true, riserva contemporaneamente lo slot.
- `unsafe read_token`: estrae l’elemento in base al token.
- `unsafe drop_token`: scarta il token di uno slot riservato ma non letto; deve essere chiamato quando `CLAIM_ON_SELECT` è true.

Per `MpmcRing`, `OneMpmc` e `MpmcSeg`, `CLAIM_ON_SELECT` è true; per tutte le altre implementazioni è false.

`CachePad<T>` allinea il valore alla linea di cache; `CachePad::new` esegue la costruzione e `into_inner` estrae il valore interno.

### Attesa tra processi

`OsSharedPark` implementa `wait_u32`, `wake_one` e `wake_all` di `hio_trait::SharedPark`. macOS risolve `os_sync_wait_on_address` tramite `dlsym`, Linux utilizza `FUTEX_WAIT_BITSET` con una scadenza basata sul clock monotonico e Miri utilizza una tabella intra-processo; gli altri sistemi restituiscono `Unsupported`.

`ShmParkTable<BUCKET>` è una tabella dei conteggi di attesa situata all’inizio della regione condivisa e contiene `magic`, `region_hash` e `wait_cnt_li`; `init_in_place(region_hash)` completa l’inizializzazione. La parola di ogni bucket colloca l’epoch rotante nei 16 bit più significativi e il conteggio delle attese per l’epoch corrente nei 16 bit meno significativi; `waiter_epoch` e `waiter_count` leggono rispettivamente le due metà, mentre `pack_waiter(epoch, cnt)` esegue il packing secondo questo layout. L’attesa tra processi su Windows ruota 16 semafori con nome in base a `epoch & 15`, impedendo che indirizzi diversi nello stesso bucket si sottraggano reciprocamente i risvegli.

`ShmParkCtx { table, base_addr }` associa la tabella di attesa all’indirizzo di base del mapping nel processo corrente; `rel_offset` converte l’indirizzo di un atomico in un offset all’interno del mapping.

### Anelli in memoria condivisa e strutture paginate

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

L’indirizzo di base della regione condivisa di `ShmSpscRing` e `ShmMpscRing` deve essere allineato almeno a 128 byte; `ShmRingHdr`, `ShmProducerLine` e `ShmConsumerLine` si trovano rispettivamente agli offset 0, 128 e 256. I tipi degli elementi di entrambi gli anelli e di `ShmPagedSlab` devono implementare `Copy`.

Costruzione e collegamento:

- `required_byte_len(cap)` restituisce il numero esatto di byte.
- `init_in_slice` esegue l’inizializzazione all’interno di uno slice scrivibile.
- `unsafe init_raw` esegue l’inizializzazione su un puntatore grezzo al mapping.
- `unsafe attach_raw` e `unsafe attach_shm` si collegano a un mapping già inizializzato; `attach_shm` accetta `hio_trait::ShmRegion`.

`ShmSpscRing` fornisce `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` e `cap`. `ShmMpscRing` fornisce `try_push`, `try_pop`, `len`, `is_empty` e `cap`.

L’anello SPSC isola gli stati di produttore e consumatore ed è adatto all’uso di un anello per ogni PID di processo worker. L’anello MPSC presuppone che i produttori siano reciprocamente fidati: se un produttore si arresta in modo anomalo dopo aver reclamato `tail` e prima di aver pubblicato `slot.turn`, il consumatore si fermerà su quello slot incompleto.

`ShmPagedSlab` alloca gli slot in un’area fissa pre-mappata e fornisce `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` e `for_each_live`.

Gli stati degli slot sono contrassegnati da `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` e `TAG_RETIRED`; una volta raggiunto `GEN_MAX`, la generazione viene ritirata definitivamente. `ShmHandle` racchiude numero di pagina, numero di slot e generazione e fornisce `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` e `from_u64`.

`ShmError` comprende `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` e `SlabFull`. `ShmSlabHdr` e `ShmSlabSlot` sono le strutture esportate per l’intestazione e gli slot dello slab.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
