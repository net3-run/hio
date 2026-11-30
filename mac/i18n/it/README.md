# hio_mac

Il backend per macOS del runtime hio, implementato direttamente sull'interfaccia `kevent64` di `kqueue`, fornisce al ciclo di esecuzione su singolo core la gestione della topologia e della qualità del servizio, il risveglio interthread, la cache di readiness dei socket, TCP, UDP, socket Unix domain e un pool di file avviato on-demand.

macOS non dispone di `eventfd` e non consente l'invio asincrono su socket. `hio_mac` gestisce il ciclo tramite un descrittore `kqueue`; invio, raccolta e risveglio convergono tutti sullo stesso percorso; i file regolari non possono essere guidati da `kqueue` e vengono affidati a un thread del pool di file avviato on-demand.

## Caratteristiche principali

- Event loop a singolo descrittore: sottomissione, raccolta e risveglio condividono un unico `kqueue`; le modifiche sono inviate al kernel in batch da 128 voci e si leggono i riscontri `EV_ERROR`; il limite dei batch di eventi è anch'esso 128.
- Readiness a trigger di bordo: alla prima adozione si mettono in buffer `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`), registrati in batch con il successivo `submit_wait`; in regime stazionario invio e ricezione non generano più modifiche. Il wrapping del handle usa il `hio_reactor::Sock` del motore condiviso, con collegamento diretto alla cache monocre `Rc<SockReady>`, senza lock nel percorso critico. Dopo il successo dell'invio, il prefisso già consumato scrive direttamente `set_registered(true)`, senza più decodificare `udata` né effettuare ricerche in tabella: l'overhead di marcatura dei filtri accoppiati è indipendente dalla lunghezza della modifica; il prefisso consumato viene avanzato dal cursore `change_head`, senza più spostamenti della coda. Se il prefisso viene troncato a metà coppia, quella coppia resta in pending e viene sottratto solo il numero consumato; il rilascio di un socket pone un tombstone sulle sue modifiche e rimuove gli elementi pending corrispondenti, mentre la coda viene compattata in un'unica passata al prossimo invio, senza più riordino degli altri indici per ogni socket.
- Rilascio ritardato a partizione: quando un ciclo con descrittore in prestito viene chiuso, gli elementi da rilasciare vengono messi in coda raggruppati per ciclo di appartenenza; ogni turno estrae solo la partizione del ciclo corrente, gli elementi da rilasciare degli altri cicli non partecipano allo scansione, e le partizioni dei cicli già scomparsi sono rilasciate in modo unificato da questo thread prima del completamento del kernel.
- Adattamento a pagina base e allineamento: il buffer batch di `getattrlistbulk` viene arrotondato per eccesso a `hio_buf::page_byte()`, le informazioni di volume ricadono sulla pagina base quando `statfs` non riporta la dimensione del blocco; gli intervalli di `F_PREALLOCATE` vengono arrotondati per eccesso a `hio_buf::io_align()` (pagina base non inferiore a 4 KiB), non si tratta più 4 KiB come dimensione di pagina per Apple Silicon.
- Risveglio inter-thread: `MacWake` detiene un flag condiviso di stato sveglio e un `EVFILT_USER` registrato; quando il loop di destinazione è attivo si modifica solo il flag, si entra nel kernel con `NOTE_TRIGGER` solo quando il thread di destinazione è in ibernazione o sta per ibernarsi.
- Posizionamento della qualità del servizio: `MacTopo` analizza da `hw.perflevel*` i core di performance e quelli di efficienza, al posizionamento imposta la classe QoS di `pthread` e aggiunge un suggerimento di affinità cache Mach; il ciclo di eventi usa `QOS_CLASS_USER_INTERACTIVE`, i thread di lavoro bloccanti possono assumere `QOS_CLASS_UTILITY` tramite `background_worker_init`, in caso di rifiuto del kernel si conserva solo la classe ereditata; la classe dei worker del pool disco è rilevata autonomamente da `hio_fsblock`.
- Pool disco opzionale: `hio_fsblock::FsPool` viene avviato alla prima operazione file, i thread di lavoro risiedono sui core di performance con `QOS_CLASS_USER_INITIATED`, evitando di pagare la latenza di risveglio intercluster nei picchi sincrni; il core e i thread di lavoro comunicano tramite due anelli a singolo produttore e singolo consumatore allineati a 128 byte, con slot dell'anello contenuti in una singola cache line (`FsOp` ≤ 48 byte, `SubJob` e `DoneJob` ≤ 64 byte); i box `OpenPath` e `IovSet` inattivi vengono rimessi nel pool per il riuso.
- Drop sincrono: il `Drop` di `MacFile` e `MacSock` rilascia direttamente i descrittori e le registrazioni di readiness tramite il `file_drop` / `sock_drop` predefinito nel thread chiamante, senza allocare task e senza dipendere dall'esecuzione del loop.
- Fette di funzionalità ortogonali: `net`, `tcp`, `udp`, `uds`, `fs` sono ciascuna gate-gated, con introduzione on demand dei relativi primitivi.

## Gate delle funzionalità

| Nome funzione | Abilitato insieme | Nuove capacità |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Feature predefinite (vuote) | Nessuna | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Nessuna | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabella readiness condivisa di `hio_reactor`                    |
| `tcp` | `net` | implementazione di `TcpDriver`, collegamento con `connectx`, I/O vettoriale, ricezione gestita secondo l'indicazione di `kevent64_s::data` |
| `udp` | `net` | implementazione di `UdpDriver`, invio/ricezione in batch di 64 pacchetti, invio/ricezione ECN, verifica del destinatario del socket connesso |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (trasferimento atomico di più handle tramite `SCM_RIGHTS`) |
| `fs`       | Nessuna | `MacFile`, `FsOp`/`FsPool` di `hio_fsblock`, l'intero set di file asincroni con `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nessuna | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Nessuna | `ShmDriver` e `MacShm` (`shm_open` + `mmap`) |
| `proc` | Nessuna | `ProcSpawnDriver` (eredità tramite whitelist con `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Nessuna | `TtyDriver` e `MacRawGuard` |
| `signal` | Nessuna | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`) |

Quando sia `fs` che `tcp` sono abilitati, `MacDriver` implementa inoltre `SendFileDriver`, utilizzando `sendfile` di Darwin per trasmettere intervalli di file nel socket.

## Layout dei file

- `src/lib.rs`: organizzazione moduli, gate delle funzionalità ed esportazioni pubbliche alla radice del crate.
- `src/tune.rs`: deduzione pura indipendente dalla piattaforma: mapping delle classi QoS, arrotondamento dei timeout di attesa al tick, arrotondamento degli intervalli `io_align` e fallback di rilevamento; testabile come unit test su host non Darwin.
- `src/topo.rs`: analisi topologica e posizionamento QoS di `MacTopo`, rilevamento di pagina base e batteria scarica, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag condiviso di stato sveglio e implementazione del risveglio `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` e ciclo di eventi `kevent64`, stato di readiness condiviso `ReactorInner`; l'elenco in buffer usa il cursore `change_head` e marcatori tombstone per eliminare gli spostamenti socket-by-socket, la registrazione dello scarico ausiliario riutilizza `hio_posix::aux`.
- `src/watch.rs`: implementazione `WatchDriver` per il monitoraggio di directory, terminazione processi e descrittori grezzi; la tabella slot riutilizza `hio_slab::GenSlab`, il token di monitoraggio conserva il flag watch nel bit alto.
- `src/net.rs`: implementazioni di `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, e forwarding di `NetDriver` / `NetStdDriver` al motore condiviso.
- `src/tcp.rs`: forwarding di `TcpDriver`, collegamento via `connectx`, invio dispersivo `writev` di `sendfile` e `StreamVecHost`.
- `src/udp.rs`: forwarding di `UdpDriver` e batch `recvmsg_x`/`sendmsg_x` di `UdpBatchHost` con fallback per singolo pacchetto.
- `src/uds.rs`: forwarding di `UdsDriver`; indirizzi, binding e recupero di percorsi obsoleti per Unix domain sono forniti dal motore condiviso e da `hio_posix::uds`.
- `src/fs.rs`: handle `MacFile` opachi, binding `FsBlockHost`, forwarding di `FsDriver` e `SendFileDriver`; `file_alloc` arrotonda l'intervallo a `io_align` prima di passarlo al pool disco, pool disco e operazioni file generali provengono da `hio_fsblock`, utility file POSIX da `hio_posix`.
- `src/fs_bulk.rs`: scansione batch `getattrlistbulk` e lettura informazioni volume di `FsBulkDirDriver`; il buffer batch viene arrotondato per eccesso alla pagina base.
- `src/mount.rs`: snapshot e fusione di delta della tabella di mounting via `EVFILT_FS` + `getfsstat` (riutilizza `hio_trait::diff_mount_li`, le variazioni di spazio residuo e di capacità totale non contano come rimontaggio); i slot degli handle riutilizzano `hio_slab::GenSlab`, in assenza della dimensione del blocco del volume si ricade su `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demo di risveglio inter-thread, drain ausiliario, sottomissione in stesione e raccolta idle.

## Uso e interfaccia

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

```rust
//! Risveglio interthread, scarico ausiliario e invio in buffer su un singolo ciclo di eventi macOS.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Durata consentita per l'esecuzione del sender nella demo.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervallo tra due risvegli consecutivi del sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Limite di attesa breve per terminare la demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Numero di elementi inseriti dal produttore a ogni risveglio.
  const ITEM_CNT: usize = 3;

  /// Fonti ausiliarie scaricate dal ciclo prima e dopo ogni attesa.
  struct DrainHook {
    /// Numero di elementi inseriti dal produttore ma ancora non rilasciati dal ciclo.
    pending: Arc<AtomicUsize>,
    /// Numero di elementi rilasciati da questo hook durante il ciclo di vita del ciclo.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Esegui la demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS non consente di fissare l'id del thread; al posizionamento si richiede la classe QoS del core scelto,
    // e si aggiunge un suggerimento di affinità cache Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Il ciclo detiene solo un riferimento debole, la fonte gestisce autonomamente il proprio ciclo di vita.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // I thread OS comuni non detengono il ciclo, quindi incrementano solo il conteggio dei risvegli,
    // e inseriscono lavoro per lo scarico ausiliario.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Un risveglio che arriva prima del reset del ciclo a inattivo rende il turno successivo
    // una scansione non bloccante senza eventi kernel; il sender continua a risvegliare finché non viene effettivamente raccolto un evento di risveglio.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // La build base non buffers alcun cambiamento kernel, quindi lo flush non invia nulla.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // L'attesa con bound, anche senza completamento, ritorna alla scadenza del timer.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Il recupero inattivo rilascia i buffer residui dei picchi già scaricati.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Driver di base e risveglio inter-thread

- `MacPlatform` implementa `Platform`, `probe_topo` restituisce `MacTopo`, `new_driver` crea un `Rc<MacDriver>` legato al thread corrente e un `MacWake` trasferibile interthread, cercando di impostare il thread corrente su `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` è equivalente e utilizzabile; `new_with_tick` accetta direttamente il tick di attesa.
- `MacDriver` implementa `IoDriver`, fornendo `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` attende completamento, risveglio o segnale, `Some(d)` limita la durata dell'attesa; con tick installato, un'attesa non nulla viene arrotondata per eccesso a quel tick, senza tick o con attesa nulla si mantiene la durata originale, i timeout oltre `i32::MAX` secondi vengono troncati.
- `MacDriver` espone inoltre `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Con `net` attivo: `ready_live_cnt`, `ready_seg_cnt`; con `fs` attivo: `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` restituisce il numero di voci elaborate in questa tornata. `submit_wait` drena una volta ciascuna le fonti registrate prima dell'ibernazione e dopo il ritorno, quindi le voci inserite dal thread core non richiedono di attendere un timer; quelle inserite da altri thread arrivano insieme al risveglio.
- `MacWake` implementa `RemoteWake`; `wake` è chiamabile da qualsiasi thread. Dopo la chiusura della handle la chiamata diventa no-op; quando il loop di destinazione è attivo si imposta solo il flag condiviso; `EVFILT_USER` viene innescato solo quando il thread di destinazione è idle.

### Sondaggio topologia e orologio

- `MacTopo` implementa `Topology` e legge `hw.nperflevels` oltre a `hw.perflevel{level}.logicalcpu` e `hw.perflevel{level}.physicalcpu`, etichettando il livello zero come core di prestazione e gli altri come core di efficienza; in assenza di tale albero si fa fallback a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` imposta `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` in base al tipo di core e scrive etichette di affinità cache con `thread_affinity_policy`; `pin_verify` legge la policy di affinità, e se il kernel non supporta la query si usa l'indizio QoS del thread corrente.
- `probe_page_byte` legge prioritariamente `hw.pagesize`, in caso di fallimento ricade su `hio_buf::page_byte()`, poi su 4 KiB; `probe_low_power` legge solo `HIO_LOW_POWER`, assenza o valore `0` restituisce `false`, un fallimento di rilevamento non attiva erroneamente la busy polling.
- `profile_env` combina pagina base, batteria scarica e preset in un `ProfileEnv`; macOS non ha NUMA né cgroup, entrambe le opzioni restano disattivate.
- `background_worker_init` può essere passato direttamente a `hio_exec::BlockingCfg::with_worker_init`; alla creazione `MacDriver` usa lo stesso costrutto per impostare il thread corrente sulla classe interattiva. Entrambi utilizzano `pthread_set_qos_class_np` sul thread corrente, in caso di fallimento si conserva solo la classe ereditata.
- `MacClock` implementa `Clock`; sia `now_ns` che `mono_now_ns` leggono da `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Questo orologio è fornito da commpage, il campionamento non passa per syscall e resta monotono per l'intera durata del processo.
- Il modulo `platform` esiste solo nelle build macOS; `IS_NATIVE` è sempre true.

### Profili di adattamento hardware

- La dimensione di pagina segue `hw.pagesize`, `io_align` è `max(4 KiB, page_byte)`; le pagine da 16 KiB di Apple Silicon vincolano quindi sia i buffer di I/O diretto sia gli intervalli di preallocazione.
- Il ciclo di eventi per impostazione predefinita mantiene l'attesa esatta del chiamante; con `new_with_tick` e tick non nullo, il timeout con bound viene arrotondato per eccesso a quel tick, un timeout nullo esegue ancora una singola scansione non bloccante.
- I core P/E sono determinati da `hw.perflevel*`, in assenza tutti ricadono su core di performance; il ciclo di eventi usa la classe interattiva, i thread bloccanti possono installare la classe utility, l'impostazione può fallire in sicurezza a runtime, i thread già legati a un core conservano la loro classe.
- La batteria scarica viene dichiarata dall'avviatore tramite `HIO_LOW_POWER` (non vuoto e diverso da `0` per attivarla); una volta impostata, il runtime forza `Interrupt` e disattiva NAPI, il backend macOS non tenta di indovinare lo stato della batteria.

### Socket e buffer generici

Richiede il gate `net`.

- `UnboundSock` incapsula un descrittore non ancora assegnato a un loop, implementa `AsRawFd` e `AsFd`, consente di interrogare la famiglia di protocollo e il tipo con `domain` e `sock_type`, ed è trasferibile per valore tra thread core.
- `MacSock` è un socket già adottato dal loop e fornisce `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Questo tipo non è passabile tra thread; alla distruzione rilascia lo slot di readiness.
- `MacBufPool` e `MacManagedBuf` sono alias di tipo rispettivamente di `hio_buf::ManagedBufPool` e `ManagedBuf`, condivisi con gli altri backend. Il pool espone `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; il buffer espone `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver` e fornisce `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e il `sock_drop` predefinito. I nuovi descrittori vengono impostati uniformemente in modalità non bloccante, con `FD_CLOEXEC` e `SO_NOSIGPIPE`, e in base a `SockCfg` vengono applicati il riutilizzo degli indirizzi, `TCP_NODELAY`, i buffer di trasmissione/ricezione e `IPV6_V6ONLY`.
- La codifica degli indirizzi scrive `sin_len` o `sin6_len`; al decoding si verifica prima che la lunghezza sia sufficiente a coprire la famiglia e la variante corrispondente, poi si leggono i campi.

### Trasferimento TCP e invio file

- Con `tcp` abilitato, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` privilegia `connectx` per inviare il primo pacchetto con il SYN; se il kernel rifiuta la chiamata si ricorre al normale `connect` più invio. Al completamento della connessione asincrona si distingue successo da rifiuto tramite `SO_ERROR`.
- L'I/O vettoriale usa `readv` e `writev`; fino a 16 `iovec` restano in stack, oltre si allocano in heap con limite `IOV_MAX`. `tcp_send_zc` su Darwin non ha un percorso zero-copy ed è identico a `tcp_send`.
- `tcp_recv_managed` legge l'indizio di byte portato dall'evento di readiness; al necessario verifica con `FIONREAD` e un `MSG_PEEK`, poi prende in prestito il blocco della pool di dimensioni minime secondo l'indizio; se l'indizio non regge si restituisce il blocco e si ritorna in ibernazione.
- Con `fs` e `tcp` attivi simultaneamente, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usano `sendfile` per il trasferimento di intervalli file. Il kernel scrive il numero di byte già avanzati anche in caso di `EAGAIN` o interruzione per segnale, il ciclo avanza l'offset di conseguenza; le richieste di lunghezza zero restituiscono direttamente prima della chiamata, i socket non stream restituiscono `InvalidInput`.

### Batch UDP ed ECN

Richiede il gate `udp`.

- `MacDriver` implementa `UdpDriver` e include configurazione sincrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O asincrono singolo e batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e fast path non bloccante (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Il limite per batch è 64 datagrammi. `recvmsg_x` e `sendmsg_x` vengono risolti al primo uso tramite `dlsym(RTLD_DEFAULT, ...)` e cacheati per processo; in assenza del simbolo o con ritorno `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` si ricade su `recvmsg` e `sendmsg` per singolo pacchetto. Nelle build di debug, impostare `HIO_MAC_UDP_NO_MSG_X` forza il percorso di fallback; la variabile viene letta una volta per processo.
- `udp_send_connected` e `try_send_connected` omettono l'indirizzo di destinazione su socket già connessi, evitando che XNU respinga l'indirizzo esplicito con `EISCONN`.
- `MsghdrX` è dichiarato secondo `struct msghdr_x` di XNU; assert di compilazione fissano ogni offset dei campi del `msghdr` pubblico, oltre a dimensione e allineamento complessivo, alla struttura.
- Il lato ricevente legge la classe di traffico per-pacchetto tramite `IP_RECVTOS` o `IPV6_RECVTCLASS` e ne prende i due bit bassi come codici ECN; `set_tos_ecn` scrive rispettivamente `IP_TOS` e `IPV6_TCLASS`.
- L'invio batch su socket connessi legge prima il peer con `getpeername` e confronta per pacchetto; in caso di disaccordo si riporta `EISCONN`, evitando che `sendmsg_x` ignori silenziosamente l'indirizzo di destinazione nel fast path connesso.
- `set_gro` accetta la richiesta ma non effettua il merging; `gso_max_seg` restituisce 1; `udp_send_gso` tratta ogni segmento come datagramma indipendente da passare alla chiamata batch.

### Socket Unix domain

Richiede il gate `uds`.

- `MacDriver` implementa `UdsDriver` e fornisce `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- Il percorso deve essere un percorso filesystem non vuoto: i nomi astratti con primo byte NUL sono rifiutati, NUL interni e un percorso più NUL di fine che non stanno in `sun_path` restituiscono anch'essi errore; in codifica si scrive `sun_len` che copre famiglia, percorso e NUL finale.
- `uds_bind` su `EADDRINUSE` prova prima a connettersi al percorso con un datagramma di probe: solo le voci obsolete ancora file socket che restituiscono `ECONNREFUSED` vengono rimosse e il tentativo ripreso; listener attivi, file regolari, directory e symlink restano inalterati.

### Rilascio ritardato degli handle di ascolto

- Gli handle di monitoraggio directory e di mounting, se distrutti mentre lo stato del ciclo è in prestito, passano slot e descrittore alla coda ritardata thread-local, chiusi dal successivo `submit_wait`; il descrittore resta aperto fino al completamento di `EV_DELETE`, evitando la rimozione di nuovi monitor che riutilizzino lo stesso simbolo descrittore.
- Quando la coda di rilascio socket è vuota si saltano la demozione del riferimento debole e il confronto di ownership, i turni inattivi non pagano più questo overhead.

### Operazioni su file e pool disco

Richiede il gate `fs`.

- `MacFile` offre `raw_fd`, `AsRawFd` e `Debug`. I descrittori sono custoditi in `Rc<OwnedFd>`; le operazioni in corso detengono il proprio clone; dopo annullamento della future e rilascio della handle, l'ultimo detentore effettua la chiusura.
- `hio_fsblock::FsPool` viene avviato on-demand da `MacDriver::fs_pool`. `submit` restituisce `FsFuture`, `submit_batch` restituisce `Vec<FsFuture<R>>` ordinato per input, con output `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` sono per l'osservabilità.
- `FsOp` offre `nop`, `callback` e i costruttori unsafe `read_at` e `write_at` che richiedono al chiamante di garantire la sopravvivenza di descrittore e buffer. Se la future viene scartata in anticipo si scorcia per il flag di annullamento dello slot; il payload abbandonato resta agganciato allo slot e viene rilasciato dal thread core durante il drain degli eventi di completamento.
- Tra thread core e thread worker ci sono due anelli SPSC da 256 slot; i due indici occupano ciascuno una cache line da 128 byte; il thread worker esegue una fence `SeqCst` prima di ibernarsi e il thread core prima di suonare la sveglia, per evitare che su ARM64 un riordinamento di store e load faccia perdere il risveglio. Il thread worker cattura i panic delle operazioni e pubblica un completamento con errore, evitando la perdita permanente dello slot.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, il default `file_drop`, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin non ha `O_DIRECT`; quando `Cap::direct_io` è vero, all'apertura si usa `F_NOCACHE` per disattivare la cache unificata del buffer per quel descrittore, il rifiuto di questo flag farebbe fallire l'apertura; `no_cache` disattiva la cache solo nel migliore dei casi. Le operazioni di lettura e scrittura ordinarie vengono delegate ai worker rispettivamente con `pread` e `pwrite`, con lunghezza singola non oltre `i32::MAX`; gli handle con `O_APPEND` usano `write` al posto di `pwrite`, perché XNU perde la semantica di append su `pwrite`.
- `file_sync`: `SyncMode::Data` e `SyncMode::Barrier` passano da `F_BARRIERFSYNC`, `SyncMode::Full` da `F_FULLFSYNC`; se il volume non supporta il comando si fa fallback a `fsync`. `fs_sync_dir` apre la directory con `O_DIRECTORY` ed esegue `F_FULLFSYNC`.
- `file_alloc` arrotonda prima `[off, off + len)` per eccesso a `io_align`, poi riserva fino alla fine del target con `F_PREALLOCATE` e `F_PEOFPOSMODE`, richiedendo inizialmente la continuità e, in caso di fallimento, riprovando senza; se l'arrotondamento superasse `i64::MAX` si mantiene l'intervallo originale e si lascia al range check la decisione, le richieste già fuori bounds restituiscono input non valido, senza wraparound.
- I descrittori aperti con `F_NOCACHE` non passano dalla cache unificata, buffer di I/O e intervalli file devono allinearsi ai confini `io_align`; il lato buffer è garantito da `hio_buf::AlignedBuf`, `file_advise` usa `F_RDAHEAD` per attivare/disattivare il pre-lettura sequenziale, `Advise::DontNeed` restituisce immediatamente.

### Cross-build non macOS

Su target non macOS non vengono compilati i moduli di driver, rete e file, il modulo `platform` non esiste, la crate mantiene solo il modulo radice vuoto. Il workspace superiore può quindi completare compilazione e check cross-platform su Linux, Windows e altri ambienti.
