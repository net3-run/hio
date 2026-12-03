# hio_linux

Il backend Linux per il runtime di hio, fornisce simultaneamente l'event loop a completamento `io_uring` e l'event loop a readiness `epoll`, offrendo al ciclo di esecuzione monocore: rilevamento topologia, risveglio inter-thread, slot file fissi, TCP, TLS di kernel, batch UDP e aggregazione segmenti, socket di dominio Unix e primitive asincrone per file.

Un rilascio seleziona automaticamente il backend in base all'ambiente di esecuzione: i kernel nuovi usano `io_uring`, i kernel vecchi o i container limitati ripiegano su `epoll`. I due cicli condividono lo stesso set di tipi pubblici, `LinuxDriver` e le handle sono enum a livello di compilazione per il backend, il layer di protocollo non deve percepire l'implementazione effettiva.

Le richieste a completamento di kernel trattengono buffer e stato descrittivo fino al ritorno, i thread di sistema normali non appartengono a nessun ring. `hio_linux` fissa istanze ring, slot in transito e pool buffer su un singolo core worker, condivide solo la handle di risveglio `LinuxWake` tra thread; il risveglio preferisce la flag atomica di wake condivisa, il core worker dello stesso processo può consegnare direttamente eventi di completamento tramite il ring di messaggi.

## Caratteristiche principali

- Adattamento automatico a doppio backend: `LinuxBackend` distingue auto, `io_uring` forzato e `epoll` forzato; la modalità auto salva la conclusione del探测 in una cache tri-stato a livello di processo (sconosciuto, disponibile, non disponibile). Quando sconosciuto si consulta prima `io_uring_disabled` poi si crea realmente il ring, successo registra disponibile, rifiuto di capability registra non disponibile; quando disponibile si crea direttamente il ring, se disabilitato in runtime si cambia a non disponibile; quando non disponibile si va direttamente su `epoll`. Scarsità transitoria di risorse solo fallback, non modifica la cache.
- Fallback immediato al fallimento: quando `io_uring_setup` restituisce `ENOSYS`, `EPERM`, `EACCES` o `EINVAL` si registra come permanentemente non disponibile e si passa a `epoll`; i sistemi con `io_uring_disabled=2` non vengono rilevati. Gli altri errori al di fuori della scarsità transitoria vengono ri-levati inalterati e non memorizzati in cache.
- Errore immediato per handle tra backend: passare una socket o un file del ciclo `epoll` al driver `io_uring` restituisce `InvalidInput`, senza toccare descrittori che non appartengono a quel ciclo.
- Interfacce di kernel senza incapsulamento: le entry della coda di submit, della coda di completion e le intestazioni del ring condiviso sono mappate byte-per-byte secondo l'ABI del kernel, verificate da assert di dimensione e offset a tempo di compilazione, senza librerie di incapsulamento di terze parti.
- Negoziazione progressiva delle funzionalità: l'inizializzazione del ring effettua il fallback dei flag `EINVAL` in base al livello di supporto della versione di kernel; la rilevazione dei codici operativi e la registrazione dei descrittori del ring sono attivate in modo best-effort, con ritorno al percorso generico in caso di mancata disponibilità.
- Risveglio ibrido cross-core: `LinuxWake` detiene il flag di stato attivo, `eventfd` e il descrittore del ring di destinazione; quando il core di destinazione non è in sospensione non viene generata una system call, tra core worker si preferisce la consegna senza handle tramite `IORING_OP_MSG_RING`, i thread normali utilizzano il fallback su `eventfd`.
- Cancellazione asincrona e recupero degli orfani: `OpFuture`, quando viene scartato nello stato in volo, trasferisce la proprietà del buffer al contesto dello slot e mette in coda una cancellazione asincrona; al ritorno differito del kernel si rilasciano buffer, blocchi presi in prestito dal buffer ring o nuovi descrittori in ricezione.
- Attesa di singolo commit: il wake-up del polling e il commit in staging entrano nel kernel tramite la stessa `submit_and_wait(1, ...)`; i round di attesa non pagano più un'ulteriore chiamata di sistema per il commit.
- Reutilizzo dei buffer temporanei: l'apertura in short-path e lo scatter-gather di piccole dimensioni condividono il `ScratchPool` interno al driver; il buffer del percorso e la tabella `iovec` vengono riutilizzati tra i round e, in stato idle, recuperati con throttling in base al limite di ritenzione.
- Ricerca di slot singola: un evento di completamento usa un'unica `get_checked_mut` per validare la generazione e ottenere lo slot; i completamenti già rilasciati o scaduti vengono scartati direttamente, senza ricerche ripetute della tabella.
- Distruttore sincrono: `LinuxFile` e `LinuxSock` condividono un unico `Rc<OwnedFd>`; ogni operazione in transito detiene un clone; `Drop` rilascia in modo sicuro sotto cancellazione tramite il predefinito `file_drop` / `sock_drop` nel thread chiamante, senza accodare task.
- Recupero idle condizionato: `has_dirty_reclaim` diventa true solo quando nello slab sono presenti pagine recuperabili, sono stati registrati hook di recupero o i buffer in staging superano il limite di ritenzione; il loop di idle può quindi bloccarsi all'infinito senza girare a vuoto.
- Fette di feature ortogonali: `uring`, `poll` e `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sono gate di compilazione indipendenti; i target non Linux compilano in una lib vuota, garantendo che il workspace a livello superiore possa completare il check cross-platform.
- Rilevamento hardware e ambiente: il modulo `tune` legge `topology/core_type` e `cpu_capacity` per distinguere core Perf/Eff (file mancanti o valore sconosciuto → tutti considerati Perf), lungo la catena di antenati del cgroup v2 del processo corrente (`cpu.max`, o `cpu.cfs_quota_us` sotto mount v1 `cpu,cpuacct`) determina la quota CPU, e dalla piattaforma ACPI o dallo stato batteria determina la modalità a basso consumo; `profile_env` assembla il risultato in `ProfileEnv`. `probe_eff_cpu_li` restitisce l'elenco core a bassa energia nello stesso探测, `confine_eff_cpu` limita i worker bloccati a quel set, `bind_local_numa` imposta `MPOL_PREFERRED` sul nodo NUMA del primo core consentito, i chiamanti che detengono già la topologia usano `bind_local_numa_node` per specificare direttamente il nodo; kernel non supporta, privilegi insufficienti o nodo fuori intervallo restituisce `false` senza fallire.
- Primitive Linux condivise: topologia, clock, engine segnali, scan directory a batch, spawn processi, memoria condivisa, file watch e TLS di kernel sono implementati centralmente in [hio_linux_sys](https://docs.rs/hio_linux_sys), questo crate si limita a binding contrattuale e riesportazione.

## Gate di funzionalità

| Nome feature   | Abilita di conseguenza              | Nuove capacità                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Feature di default | `uring`, `poll`       | Doppio backend selezionabile                                                                                   |
| `uring`  | Nessuna                    | `io_uring` event loop a completamento, op code grezzi del ring `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` event loop a readiness                                                                             |
| `net`    | Nessuna                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` condivisi dai due backend; tabella slot file fissi `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer ring per ricezione gestita (incluso `ENOBUFS` re-approv) e `SEND_ZC`, `epoll` invio/ricezione a readiness   |
| `ktls`   | Nessuna                    | Installazione chiavi `SOL_TLS` / `TCP_ULP`; con `tcp` attivo `LinuxSock` implementa `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, batch I/O 64 pacchetti e fast path burst non bloccante; `io_uring` inoltre GSO/GRO aggregazione segmenti                   |
| `uds`    | `net`                 | `UdsDriver` implementato, connessioni asincrone e I/O su percorso `AF_UNIX` e socket astratte                                       |
| `fs`     | Nessuna                    | `LinuxFile`, `FsDriver` I/O a punto fisso, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocazione e gestione directory            |
| `signal` | Nessuna                    | `SignalDriver`, `LinuxSignal`; handler `sigaction` e slot descrittore di risveglio condivisi dai due backend                   |
| `shm`    | Nessuna                    | `ShmDriver` e `LinuxShm`                                                                      |
| `proc`   | Nessuna                    | `ProcSpawnDriver`, `proc_spawn` e `proc_kill`                                                  |
| `tty`    | Nessuna                    | `TtyDriver` e `LinuxRawGuard`                                                                 |
| `watch`  | Nessuna                    | `WatchDriver`, monitoraggio directory, attesa terminazione processo e attesa descrittore grezzo                                           |

Serve almeno `uring` o `poll`, altrimenti la compilazione per target Linux fallisce. Con `fs` e `tcp` attivi contemporaneamente, `LinuxDriver` implementa inoltre `SendFileDriver`: `io_uring` usa pipe pool `splice`, `epoll` usa `sendfile`.

## Layout dei file

Questo crate mantiene solo selezione backend e layer di handle portatili, le implementazioni dei due event loop risiedono nei rispettivi crate di backend.

- `src/lib.rs`: organizzazione dei moduli, gate di funzionalità ed esportazioni pubbliche a livello crate.
- `src/tune.rs`: tipi core P/E e elenco core a bassa energia, quota CPU cgroup, stato a basso consumo e探测 binding NUMA locale.
- `src/select/mod.rs`: selezione `LinuxBackend`,探测 one-shot, inoltro contrattuale di `LinuxDriver` / `LinuxWake` / `LinuxPlatform` e delle enum di handle.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` condivisi dai due backend, e installazione `AsKtlsFd` per chiave su `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: inoltro dei contratti di driver al backend `io_uring` o `epoll` corrente.
- Topologia, clock, engine segnali, scan directory a batch, spawn processi, memoria condivisa, file watch e TLS di kernel sono implementati da hio_linux_sys, la radice del crate riesporta solo `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` e le interfacce kTLS.
- L'implementazione a completamento di `io_uring` (ABI di kernel, ring, cancellazione, risveglio, socket, buffer ring e primitive file) si trova in [hio_uring](https://docs.rs/hio_uring).
- L'implementazione a readiness di `epoll` si trova in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: dimostrazione di risveglio cross-thread, operazione no-op asincrona e restituzione del buffer al timeout.

## Utilizzo e interfacce

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

```rust
//! Wake-up misto, no-op asincrono e riconsegna buffer in timeout su un singolo event loop Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Esecuzione demo.
  pub fn run() -> io::Result<()> {
    // No-op grezzi e slot in timeout esistono solo nel backend a completamento.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Thread di sistema normali non detengono ring, quindi possono solo incrementare il conteggio eventi.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // No-op asincrono completato tramite lo stesso loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout mantiene buffer vivo, alla scadenza riconsegna inalterato.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Selezione del backend

- `LinuxBackend::Auto` auto-detect di default: variabile d'ambiente `HIO_LINUX_BACKEND` ha priorità, poi legge `/proc/sys/kernel/io_uring_disabled`, infine verifica con una `io_uring_setup` reale; il ring creato con successo va direttamente in uso, nessun ring di探测 aggiuntivo.
- `HIO_LINUX_BACKEND` accetta `auto`, `uring`, `io_uring`, `epoll` e `poll`, altri valori restituiscono `InvalidInput`.
- `LinuxDriver::with_backend` forza esplicitamente il backend; backend non compilato restituisce `Unsupported`.
- `LinuxDriver::backend` restituisce il `IoUring` o `Epoll` effettivamente in uso.
- `LinuxPlatform::new_driver` equivale a `LinuxDriver::new`, usa modalità auto.

### Driver di base e risveglio cross-core

- `LinuxPlatform` implementa `Platform`; tramite `new_driver` crea un `Rc<LinuxDriver>` associato al thread corrente e un `LinuxWake` passabile tra thread.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), fornisce `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` e metodi di osservazione stato (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend `epoll` non ha slot di ring grezzi, questi metodi di osservazione restituiscono zero o `false`, metodi di submit restituiscono `Unsupported`.
- `LinuxWake` implementa `RemoteWake`, `wake` per thread normali, `wake_from_core` quando il thread chiamante detiene driver e entrambe le estremità sono `io_uring` preferisce invio diretto via ring di messaggi, altrimenti fallback `eventfd`.
- `op_code` espone le costanti di codici operativi `io_uring` usate dai probe interni.

### Rilevazione topologica e clock

- `LinuxTopo` implementa `Topology`; legge le CPU di sistema, i nodi NUMA, i gruppi di hyperthreading e i limiti cpuset/cgroup, e fornisce il binding di affinità al core.
- `LinuxClock` implementa `Clock`; `mono_now_ns` restituisce un timestamp monotono in nanosecondi.
- `platform::IS_NATIVE` indica se la build corrente è destinata alla piattaforma Linux.

### Socket generiche e tabella di file fissi

Richiede la funzionalità `net`.

- `UnboundSock` incapsula descrittore di socket sottostante non ancora legato a un event loop specifico (implementa `AsRawFd` e `AsFd`, `domain` / `sock_type` consulta famiglia e tipo protocollo), migrabile al core di destinazione via `sock_adopt`.
- `LinuxSock` composto da varianti `io_uring` o `epoll`, fornisce `raw_fd`, `domain`, `sock_type` e `detach_fd`; variante `io_uring` ha inoltre indice slot file fisso `fixed_idx`, al distruttore di ownership deregistra slot e chiude descrittore.
- `LinuxBufPool` e `LinuxManagedBuf` forniscono buffer di ricezione gestiti a livello arena per pagina, osservano `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; variante `io_uring` ha inoltre `pbuf_active`, `enobuf_cnt` e `alloc` diretto, variante `epoll` noleggia on-demand via hint di byte di kernel.
- Entrambi i backend di `LinuxDriver` implementano `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` di default); osservazione tabella file fissi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) restituisce zero sotto `epoll`.

### Trasferimento TCP e crittografia di kernel

- Con la funzionalità `tcp` abilitata, `LinuxDriver` implementa `TcpDriver`, coprendo `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (con supporto TFO per la connessione), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- Con `tcp` e `ktls` entrambi abilitati, vengono esportati `install_ktls_key`, le costanti `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` e le strutture della famiglia `TlsCryptoInfo`; `LinuxSock` offre un `AsKtlsFd` disponibile per iniettare le chiavi di RX/TX nel kernel.

### Batch UDP e aggregazione di segmenti

Richiede la funzionalità `udp`.

- `LinuxDriver` implementa `UdpDriver`, comprendendo la configurazione sincrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), la ricezione e l'invio asincroni di pacchetti singoli e in batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e i percorsi rapidi non bloccanti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Il limite per batch è di 64 datagrammi; il limite di payload GSO per singolo pacchetto converge per famiglia di protocollo a 65507 byte per IPv4 / 65487 byte per IPv6 nativo (in caso di esito negativo o downgrade del probe `gso_max_seg`, il valore restituito è 1); se il kernel non supporta `UDP_SEGMENT` o restituisce un errore per superamento del limite, avviene un'automatica frammentazione o commutazione al percorso `sendmmsg`.

### Socket di dominio Unix

Richiede la funzionalità `uds`.

- `LinuxDriver` implementa `UdsDriver`, fornendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, con supporto per socket a percorso e a namespace astratto.

### Operazioni su file e invio zero-copy

- Con feature `fs` attiva esporta `LinuxFile` (`raw_fd` e `AsRawFd`), `LinuxDriver` implementa `FsDriver`, `Cap::direct_io` true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sotto `io_uring` `SyncMode::Data` e `SyncMode::Barrier` usano `IORING_FSYNC_DATASYNC`, sotto `epoll` corrispondono a `fdatasync`, `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` di default, e `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Con `fs` e `tcp` attivi contemporaneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` bufferizza pipe di coppie nel core e trasporta asincronamente intervalli di file via `splice` verso socket stream, `epoll` usa `sendfile(2)` per lo stesso invio zero-copy.
- `io_uring` supporta buffer fissi: `register_buf_li` registra `IORING_REGISTER_BUFFERS` con lista `IoSliceRaw`, `file_read_fixed_at` e `file_write_fixed_at` usano `READ_FIXED` / `WRITE_FIXED` via indice slot, risparmiando l'overhead di page-lock per ogni trasferimento; `unregister_buf_li` deregistra, al distruttore del driver deregistra automaticamente prima della chiusura del ring.
- `register_buf_li` è metodo `unsafe`: durante la registrazione indirizzo e lunghezza del buffer devono permanere validi, non liberabili né riallocabili. Backend `epoll` non ha tabella buffer fissi, registrazione restituisce `Unsupported`, deregistrazione è no-op.

### Cross-compilazione per target non Linux

Sui target non Linux non si esportano driver, tipi di rete e file, il corpo del crate è vuoto, garantisce che il workspace a livello superiore possa completare compilazione e check cross-platform su macOS, Windows ecc.
