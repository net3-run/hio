[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS per il runtime di hio, implementato direttamente sull'interfaccia `kevent64` di `kqueue`, che fornisce al loop di esecuzione su singolo core la gestione della topologia e della qualità del servizio, il risveglio inter-thread, la cache di readiness dei socket, il supporto per TCP, UDP e socket di dominio Unix, nonché un pool di file avviato on demand.

macOS non dispone di `eventfd` e non consente la sottomissione asincrona sui socket. `hio_mac` utilizza un descrittore `kqueue` per gestire il loop: sottomissione, raccolta e risveglio convergono tutti su un unico percorso; i file regolari, non essendo guidabili da `kqueue`, vengono delegati al thread del pool di file avviato on demand.

## Caratteristiche principali

- Event loop a singolo descrittore: sottomissione, raccolta e risveglio condividono un unico `kqueue`; le modifiche sono inviate al kernel in batch da 128 voci e si leggono i riscontri `EV_ERROR`; il limite dei batch di eventi è anch'esso 128.
- Readiness a bordo di salita: al primo adottamento vengono memorizzati `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`), sottomessi in batch nella successiva chiamata a `submit_wait`; in stato stazionario le operazioni di I/O non emettono più modifiche. Ogni socket è collegato direttamente a una cache a singolo core `Rc<SockReady>`; il percorso caldo è senza lock.
- Risveglio inter-thread: `MacWake` detiene un flag condiviso di stato sveglio e un `EVFILT_USER` registrato; quando il loop di destinazione è attivo si modifica solo il flag, si entra nel kernel con `NOTE_TRIGGER` solo quando il thread di destinazione è in ibernazione o sta per ibernarsi.
- Posizionamento QoS: `MacTopo` analizza i core di prestazione e di efficienza da `hw.perflevel*`, imposta la classe QoS di `pthread` al posizionamento e aggiunge indizi di affinità cache Mach.
- Pool di disco opzionale: `FsPool` viene avviato alla prima operazione su file; i thread di lavoro risiedono sui core di prestazione con `QOS_CLASS_USER_INITIATED`, evitando la latenza di risveglio tra cluster nei picchi sincroni; il core e i thread di lavoro comunicano tramite due anelli SPSC allineati a 128 byte, con slot limitati a una singola riga di cache (`FsOp` ≤ 48 byte, `SubJob` e `DoneJob` ≤ 64 byte); gli oggetti `OpenPath` e `IovSet` liberi vengono restituiti al pool per il riuso.
- Drop sincrono: il `Drop` di `MacFile` e `MacSock` rilascia direttamente i descrittori e le registrazioni di readiness tramite il `file_drop` / `sock_drop` predefinito nel thread chiamante, senza allocare task e senza dipendere dall'esecuzione del loop.
- Fette di funzionalità ortogonali: `net`, `tcp`, `udp`, `uds`, `fs` sono ciascuna gate-gated, con introduzione on demand dei relativi primitivi.

## Gate delle funzionalità

| Nome funzione | Abilitato insieme | Nuove capacità |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Funzione vuota di default | Nessuna | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Nessuna | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabella di pronto dei socket |
| `tcp` | `net` | implementazione di `TcpDriver`, collegamento con `connectx`, I/O vettoriale, ricezione gestita secondo l'indicazione di `kevent64_s::data` |
| `udp` | `net` | implementazione di `UdpDriver`, invio/ricezione in batch di 64 pacchetti, invio/ricezione ECN, verifica del destinatario del socket connesso |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (trasferimento atomico di più handle tramite `SCM_RIGHTS`) |
| `fs` | Nessuna | `MacFile`, `FsOp`, `FsPool`, suite completa di file asincroni e `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Nessuna | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Nessuna | `ShmDriver` e `MacShm` (`shm_open` + `mmap`) |
| `proc` | Nessuna | `ProcSpawnDriver` (eredità tramite whitelist con `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Nessuna | `TtyDriver` e `MacRawGuard` |
| `signal` | Nessuna | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`) |

Quando sia `fs` che `tcp` sono abilitati, `MacDriver` implementa inoltre `SendFileDriver`, utilizzando `sendfile` di Darwin per trasmettere intervalli di file nel socket.

## Layout dei file

- `src/lib.rs`: organizzazione moduli, gate delle funzionalità ed esportazioni pubbliche alla radice del crate.
- `src/error.rs`: `MacError` e conversione in `io::Error`.
- `src/topo.rs`: `MacTopo` per parsing della topologia e posizionamento QoS, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag condiviso di stato sveglio e implementazione del risveglio `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` e event loop `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codifica indirizzi socket e attesa readiness.
- `src/tcp.rs`: `TcpDriver`, connessione `connectx`, I/O vettoriale, ricezione gestita e `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, batch di `recvmsg_x`/`sendmsg_x` e fallback per-pacchetto.
- `src/uds.rs`: `UdsDriver`, codifica indirizzi Unix domain e recupero percorsi obsoleti.
- `src/fs_pool.rs`: `FsPool`, anelli single-producer single-consumer, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` e `SendFileDriver`.
- `examples/wake_cancel.rs`: demo di risveglio inter-thread, drain ausiliario, sottomissione in stesione e raccolta idle.

## Uso e interfaccia

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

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

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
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

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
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

- `MacPlatform` implementa `Platform`; `probe_topo` restituisce `MacTopo`; `new_driver` crea un `Rc<MacDriver>` legato al thread corrente e un `MacWake` passabile tra thread. `MacDriver::new` è equivalente.
- `MacDriver` implementa `IoDriver` e fornisce `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` attende completamento, risveglio o segnale; `Some(d)` limita la durata dell'attesa; i timeout superiori a `i32::MAX` secondi vengono troncatti.
- `MacDriver` offre inoltre `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Con `net` abilitato sono disponibili `ready_live_cnt` e `ready_seg_cnt`; con `fs` abilitato sono disponibili `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` restituisce il numero di voci elaborate in questa tornata. `submit_wait` drena una volta ciascuna le fonti registrate prima dell'ibernazione e dopo il ritorno, quindi le voci inserite dal thread core non richiedono di attendere un timer; quelle inserite da altri thread arrivano insieme al risveglio.
- `MacWake` implementa `RemoteWake`; `wake` è chiamabile da qualsiasi thread. Dopo la chiusura della handle la chiamata diventa no-op; quando il loop di destinazione è attivo si imposta solo il flag condiviso; `EVFILT_USER` viene innescato solo quando il thread di destinazione è idle.

### Sondaggio topologia e orologio

- `MacTopo` implementa `Topology` e legge `hw.nperflevels` oltre a `hw.perflevel{level}.logicalcpu` e `hw.perflevel{level}.physicalcpu`, etichettando il livello zero come core di prestazione e gli altri come core di efficienza; in assenza di tale albero si fa fallback a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` imposta `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` in base al tipo di core e scrive etichette di affinità cache con `thread_affinity_policy`; `pin_verify` legge la policy di affinità, e se il kernel non supporta la query si usa l'indizio QoS del thread corrente.
- `MacClock` implementa `Clock`; sia `now_ns` che `mono_now_ns` leggono da `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Questo orologio è fornito da commpage, il campionamento non passa per syscall e resta monotono per l'intera durata del processo.
- Il modulo `platform` esiste solo nelle build macOS; `IS_NATIVE` è sempre true.

### Socket e buffer generici

Richiede il gate `net`.

- `UnboundSock` incapsula un descrittore non ancora assegnato a un loop, implementa `AsRawFd` e `AsFd`, consente di interrogare la famiglia di protocollo e il tipo con `domain` e `sock_type`, ed è trasferibile per valore tra thread core.
- `MacSock` è un socket già adottato dal loop e fornisce `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Questo tipo non è passabile tra thread; alla distruzione rilascia lo slot di readiness.
- `MacBufPool` offre `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `MacManagedBuf` offre `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver` e fornisce `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e il `sock_drop` predefinito. I nuovi descrittori vengono impostati uniformemente in modalità non bloccante, con `FD_CLOEXEC` e `SO_NOSIGPIPE`, e in base a `SockCfg` vengono applicati il riutilizzo degli indirizzi, `TCP_NODELAY`, i buffer di trasmissione/ricezione e `IPV6_V6ONLY`.
- La codifica degli indirizzi scrive `sin_len` o `sin6_len`; al decoding si verifica prima che la lunghezza sia sufficiente a coprire la famiglia e la variante corrispondente, poi si leggono i campi.

### Trasferimento TCP e invio file

- Con `tcp` abilitato, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` privilegia `connectx` per inviare il primo pacchetto con il SYN; se il kernel rifiuta la chiamata si ricorre al normale `connect` più invio. Al completamento della connessione asincrona si distingue successo da rifiuto tramite `SO_ERROR`.
- L'I/O vettoriale usa `readv` e `writev`; fino a 16 `iovec` restano in stack, oltre si allocano in heap con limite `IOV_MAX`. `tcp_send_zc` su Darwin non ha un percorso zero-copy ed è identico a `tcp_send`.
- `tcp_recv_managed` legge l'indizio di byte portato dall'evento di readiness; al necessario verifica con `FIONREAD` e un `MSG_PEEK`, poi prende in prestito il blocco della pool di dimensioni minime secondo l'indizio; se l'indizio non regge si restituisce il blocco e si ritorna in ibernazione.
- Quando sia `fs` che `tcp` sono abilitati, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usano `sendfile` per trasportare intervalli di file. Il kernel restituisce i byte già avanzati anche su `EAGAIN` o interruzione da segnale; il loop avanza l'offset di conseguenza. Le richieste a lunghezza zero restituiscono immediatamente prima della chiamata.

### Batch UDP ed ECN

Richiede il gate `udp`.

- `MacDriver` implementa `UdpDriver` e include configurazione sincrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O asincrono singolo e batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e fast path non bloccante (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Il limite per batch è di 64 datagrammi. `recvmsg_x` e `sendmsg_x` vengono risolte al primo uso tramite `dlsym(RTLD_DEFAULT, ...)` e cacheate a livello di processo; in assenza del simbolo o con ritorno di `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` si ricorre al fallback per-pacchetto `recvmsg` e `sendmsg`. Nelle build di debug, impostando `HIO_MAC_UDP_NO_MSG_X` si forza il percorso di fallback.
- `MsghdrX` è dichiarato secondo `struct msghdr_x` di XNU; assert di compilazione fissano ogni offset dei campi del `msghdr` pubblico, oltre a dimensione e allineamento complessivo, alla struttura.
- Il lato ricevente legge la classe di traffico per-pacchetto tramite `IP_RECVTOS` o `IPV6_RECVTCLASS` e ne prende i due bit bassi come codici ECN; `set_tos_ecn` scrive rispettivamente `IP_TOS` e `IPV6_TCLASS`.
- L'invio batch su socket connessi legge prima il peer con `getpeername` e confronta per pacchetto; in caso di disaccordo si riporta `EISCONN`, evitando che `sendmsg_x` ignori silenziosamente l'indirizzo di destinazione nel fast path connesso.
- `set_gro` accetta la richiesta ma non effettua il merging; `gso_max_seg` restituisce 1; `udp_send_gso` tratta ogni segmento come datagramma indipendente da passare alla chiamata batch.

### Socket Unix domain

Richiede il gate `uds`.

- `MacDriver` implementa `UdsDriver` e fornisce `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- Il percorso deve essere un percorso filesystem non vuoto: i nomi astratti con primo byte NUL sono rifiutati, NUL interni e un percorso più NUL di fine che non stanno in `sun_path` restituiscono anch'essi errore; in codifica si scrive `sun_len` che copre famiglia, percorso e NUL finale.
- `uds_bind` su `EADDRINUSE` prova prima a connettersi al percorso con un datagramma di probe: solo le voci obsolete ancora file socket che restituiscono `ECONNREFUSED` vengono rimosse e il tentativo ripreso; listener attivi, file regolari, directory e symlink restano inalterati.

### Operazioni su file e pool disco

Richiede il gate `fs`.

- `MacFile` offre `raw_fd`, `AsRawFd` e `Debug`. I descrittori sono custoditi in `Rc<OwnedFd>`; le operazioni in corso detengono il proprio clone; dopo annullamento della future e rilascio della handle, l'ultimo detentore effettua la chiusura.
- `FsPool` viene avviato on demand da `MacDriver::fs_pool`. `submit` restituisce `FsFuture`; `submit_batch` restituisce `Vec<FsFuture<R>>` nell'ordine di input; tutte le uscite sono `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` sono per osservabilità.
- `FsOp` offre `nop`, `callback` e i costruttori unsafe `read_at` e `write_at` che richiedono al chiamante di garantire la sopravvivenza di descrittore e buffer. Se la future viene scartata in anticipo si scorcia per il flag di annullamento dello slot; il payload abbandonato resta agganciato allo slot e viene rilasciato dal thread core durante il drain degli eventi di completamento.
- Tra thread core e thread worker ci sono due anelli SPSC da 256 slot; i due indici occupano ciascuno una cache line da 128 byte; il thread worker esegue una fence `SeqCst` prima di ibernarsi e il thread core prima di suonare la sveglia, per evitare che su ARM64 un riordinamento di store e load faccia perdere il risveglio. Il thread worker cattura i panic delle operazioni e pubblica un completamento con errore, evitando la perdita permanente dello slot.
- `MacDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, il `file_drop` predefinito, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- Su Darwin non esiste `O_DIRECT`; `direct_supported` restituisce true, all'apertura si usa `F_NOCACHE` per disattivare la cache di buffering unified del descrittore; rifiutare l'indizio causerebbe il fallimento dell'apertura. `no_cache` disattiva la cache solo su base best-effort. Lettura e scrittura regolari passano a `pread` e `pwrite` sul thread worker, con lunghezza singola non superiore a `i32::MAX`; i handle con `O_APPEND` usano `write` perché XNU scarta la semantica di append su `pwrite`.
- `file_sync`: `SyncMode::Data` e `SyncMode::Barrier` passano da `F_BARRIERFSYNC`, `SyncMode::Full` da `F_FULLFSYNC`; se il volume non supporta il comando si fa fallback a `fsync`. `fs_sync_dir` apre la directory con `O_DIRECTORY` ed esegue `F_FULLFSYNC`.
- `file_alloc` usa `F_PREALLOCATE` con `F_PEOFPOSMODE` per prenotare fino alla fine target, richiedendo prima continuità e, in caso di fallimento, riprovando senza continuità; `file_advise` usa `F_RDAHEAD` per attivare/disattivare il pre-lettura sequenziale; `Advise::DontNeed` restituisce direttamente.

### Cross-build non macOS

Sui target non macOS i moduli driver, network e file non vengono compilati; si esportano solo `MacError` e `From<MacError> for io::Error`, e il modulo `platform` non esiste. Il workspace superiore può quindi completare compilazione e check cross-platform su Linux, Windows ecc.
