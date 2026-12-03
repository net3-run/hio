# hio_epoll

Backend a readiness Linux per il runtime hio. Gestisce un event loop a singolo core tramite un singolo descrittore `epoll`, offrendo risveglio inter-thread, topologia e orologio, gestione della readiness dei socket, TCP, UDP, socket Unix domain, operazioni su file, ascolto dei segnali e invio tramite `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) può essere utilizzato direttamente tramite questo crate oppure, in modalità automatica, si ricade su questo crate quando il kernel non supporta `io_uring` (ad esempio versioni precedenti a 5.1) o quando i permessi del contenitore sono limitati. Entrambi condividono lo stesso insieme di tipi pubblici e il contratto di driver [hio_trait](https://docs.rs/hio_trait); i protocolli a livello superiore non devono essere a conoscenza del backend effettivo.

`epoll` non può guidare file regolari; le chiamate che coinvolgono il disco vengono delegate a un thread di pool condiviso avviato on-demand, e gli eventi di completamento ritornano nell'event loop tramite il risveglio.

## Caratteristiche principali

- Event loop a singolo descrittore: `epoll_create1` crea il loop, `epoll_pwait2` raccoglie gli eventi in ready con timeout in nanosecondi (su kernel vecchi si ricade su `epoll_wait` arrotondato al millisecondo superiore), massimo 128 eventi per giro; dopo il riutilizzo in idle si conservano 32 slot.
- Edge-triggered: all'adozione del socket viene registrata una sola volta `EPOLLIN | EPOLLET | EPOLLRDHUP` per l'interesse in lettura; il lato edge in lettura riporta solo le transizioni di stato vere; `HIO_EPOLL_ET=0` consente di ricadere su level-triggered alla creazione del loop. `EPOLLOUT` resta level-triggered e viene equipaggiato solo quando lo scrittore è parcheggiato, per evitare che lo stato quasi sempre scrivibile impedisca al loop di addormentarsi. Per ogni socket viene registrato il pattern di interesse già noto al kernel e `EPOLL_CTL_MOD` viene emesso solo quando il pattern cambia; in caso di fallimento della modifica si cancellano i bit di readiness in cache e si passa l'errore alla prossima attesa, non si tratta mai come readiness.
- Gating della cache di readiness lato lettura: quando una lettura è più corta della capacità del buffer si dimostra che il socket è esaurito, si cancellano immediatamente `RD_READY` / `RD_ASSUMED` e la ricezione successiva si ferma su `epoll_pwait2`; quando la lettura riempie l'intera finestra si mantengono i bit in cache, il kernel edge-triggered non riporterà ripetutamente lo stesso stato di leggibilità e i bit in cache consentono alla ricezione successiva di entrare direttamente nel kernel senza parcheggiare permanentemente. Il risultato di zero byte (chiusura parziale della controparte) mantiene i bit in cache e le letture successive continuano a restituire 0. La documentazione del modulo specifica questo invariante di "esaurire fino a `EAGAIN` o mantenere finestra piena".
- Cache di readiness e validazione generazionale: i handle che wrap l'engine condiviso [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` detengono direttamente `Rc<SockReady>`; il percorso caldo legge i bit in cache senza prendere in prestito il driver né fare ricerche tabellari; `SockReadyTable` valida la generazione di `ReadyKey` per ogni slot e gli eventi kernel in ritardo non colpiscono slot già rilasciati o riutilizzati.
- Isolamento di half-close ed errori scaduti: `EPOLLRDHUP` viene registrato come `RD_EOF`, indica solo che la controparte ha chiuso il lato di scrittura e non sveglia gli attesi in scrittura; in caso di `WouldBlock` si cancellano i bit in cache e il `RD_ERR` scaduto, gli errori ancora esistenti verranno riportati dal successivo `EPOLLERR`.
- Invio senza segnali: il percorso di `send` usa uniformemente `MSG_NOSIGNAL`; il reset della controparte viene restituito come errore, senza generare `SIGPIPE`.
- Busy polling dei socket: quando `DriverCfg.net_busy_poll_us` è diverso da zero, i socket adottati (inclusi `sock_from_std_tcp` / `sock_from_std_udp`) impostano `SO_BUSY_POLL` una sola volta e configurano `SO_INCOMING_CPU` in base alla CPU corrente del thread chiamante, lasciando lo soft IRQ di ricezione di quel socket sulla stessa CPU. Se il kernel non supporta o rifiuta una delle opzioni, si mantiene semplicemente il percorso di interruzione predefinito e l'adozione riesce comunque.
- Risveglio inter-thread: `EpollWake` è composto da `eventfd` e `AwakeFlag` condiviso. Se il loop di destinazione è in esecuzione si imposta solo la flag; si scrive sul contatore solo quando il loop sta per addormentarsi; il risveglio dopo la chiusura del loop è un'operazione nulla.
- Giri puliti senza borrowing: lo stato di armo dei segnali è in cache su `EpollDriver`; in assenza di ascolto l'intero giro salta il borrowing dello stato dei segnali; le quattro code thread-local a rilascio differito verificano prima se sono vuote e i giri vuoti non fanno downgrade di riferimento debole né prendono borrowing della coda.
- Riutilizzo della tabella a slot generazionali: gli slot per monitor di directory / processi / descrittori grezzi e monitor di mount sono gestiti da `GenSlab` di [hio_slab](https://docs.rs/hio_slab), individuati in O(1) per indice e generazione; gli eventi kernel in ritardo non colpiscono slot già rilasciati o riutilizzati.
- Riutilizzo della base condivisa: [hio_posix](https://docs.rs/hio_posix) fornisce il pool di thread per file e ausili per socket; [hio_linux_sys](https://docs.rs/hio_linux_sys) fornisce topologia, orologio, engine dei segnali, scansione batch di directory, derivation di processi, memoria condivisa, monitoraggio file e polling di descrittori grezzi; i due backend Linux condividono la stessa implementazione.
- Zero-copy nel kernel: quando sia `fs` che `tcp` sono abilitate, implementa `SendFileDriver`; tramite `libc::sendfile` sposta intervalli di file nel socket di streaming, massimo 1 MiB per invio; quando il buffer di invio è pieno si ferma sulla readiness scrivibile per riprendere.
- Distruzione sincrona: `Drop` di `EpollSock` deregistra gli interessi in modo sicuro alla cancellazione sul thread chiamante, restituisce lo slot, chiude il descrittore e sveglia i task parcheggiati; `EpollFile` condivide il descrittore tramite `Rc<OwnedFd>`, le operazioni in volo detengono ciascuna un clone e l'ultimo detentore chiude. Il livello superiore scarta il handle tramite `sock_drop` / `file_drop` predefiniti; il rilascio non dispatcha task.
- Fette di funzionalità ortogonali: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sono ciascuna protetta da un feature gate, introducendo i relativi primitivi on demand; i target non Linux restano compilabili.

## Gate delle feature

| Feature     | Abilita | Nuove capacità                                                                                           |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Feature predefinita vuota | Nessuna | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stato di readiness dei socket e `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementazione di `TcpDriver`, I/O vettoriale, ricezione gestita con allocazione slab per classe di dimensione adattiva                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementazione di `UdpDriver`, invio/ricezione in batch di 64 pacchetti, invio/ricezione ECN e invio frammentato                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementazione di `UdsDriver`, socket a percorso e a spazio dei nomi astratto                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, motore condiviso di [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Quando è abilitato anche `tcp`, `EpollSock` implementa `AsKtlsFd`: `ktls_supported` riporta il risultato della probe, `install_ktls` installa le chiavi di invio/ricezione tramite `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, l'handle del segnale è `LinuxSignal` di hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` e `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` e `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` e `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, monitoraggio directory, attesa di terminazione processi, attesa su descrittori grezzi e monitoraggio della tabella di mount `EpollMountWatch`            |

Quando sia `fs` che `tcp` sono abilitate, `EpollDriver` implementa additionally `SendFileDriver`.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli, gate delle feature ed esportazione pubblica alla radice del crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, ciclo di eventi `epoll`, stato di readiness condiviso `ReactorInner`, svuotamento ausiliario e coda differita `hio_slab::DeferQueue` (cambiamento di interesse in scrittura, rilascio di socket/listen).
- `src/wake.rs`: `EpollWake` composto da `eventfd` e `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementazioni di `ReactorHost`, forwarding di `NetDriver` / `NetStdDriver` verso l'engine condiviso, e gating della cache di readiness lato lettura (`note_stream_read`).
- `src/tcp.rs`: forwarding di `TcpDriver` e invio scatter `MSG_NOSIGNAL` di `StreamVecHost`.
- `src/udp.rs`: forwarding di `UdpDriver` e fallback pacchetto-per-pacchetto di `UdpBatchHost`.
- `src/uds.rs`: forwarding di `UdsDriver`; percorso e namespace astratto codificati dall'engine condiviso.
- `src/fs.rs`: handle opaco `EpollFile`, binding di `FsBlockHost` e forwarding di `FsDriver`; operazioni generali fornite da `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, I/O scatter-gather, lock a intervallo, link e timestamp.
- `src/fs_bulk.rs`: delega la scansione batch di directory e le query di informazioni su volume di hio_linux_sys al pool di disco.
- `src/signal.rs`: `SignalDriver`, collegato al registro di segnali a livello processo di hio_linux_sys.
- `src/watch.rs`: `WatchDriver` e tabella a slot di token basata su `GenSlab`; attesa su directory, terminazione di processi e descrittori grezzi.
- `src/mount.rs`: ascolto della tabella di mount `EpollMountWatch` e tabella a slot di attesa basata su `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, binding dell'implementazione di derivation di processi di hio_linux_sys.
- `src/shm.rs`: `ShmDriver` e `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, trasporto di intervalli di file tramite `libc::sendfile`.
- `src/net_ext.rs`: tuning dei socket ed esportazione di handle nativi di `NetExtDriver`.
- `src/uds_pass.rs`: passaggio di più descrittori; `MAX_PASS_FD` e ausili di I/O provengono dall'engine condiviso.
- `src/tty.rs`: modalità raw del terminale e lettura/scrittura delle dimensioni.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ed `epoll.rs` coprono gate di readiness, tabella dei slot e coda differita; i test di integrazione si trovano nella directory radice di `tests/`.
- Topologia e orologio sono forniti da hio_linux_sys; questo crate non li ri-esporta.

## Uso e interfaccia

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Altri thread possono clonare EpollWake e quindi chiamare wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver di base e risveglio inter-thread

- `EpollPlatform` implementa `Platform`: `probe_topo` restituisce `LinuxTopo` di hio_linux_sys, `new_driver` crea un `Rc<EpollDriver>` legato al thread corrente e un `EpollWake` clonabile inter-thread. `EpollDriver::new` è privato; la costruzione avviene uniformemente tramite questa entry point.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (il modello a readiness non ha una coda di submit, restituisce il numero di consegne di segnali già bloccati nel giro corrente), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (restituisce il descrittore `epoll`) e `local_wake`.
- `EpollDriver::cfg()` restituisce il `DriverCfg` della costruzione; `register_aux_drain` registra un hook di drain ausiliare a riferimento debole; con `fs` abilitata, `fs_pool_started` e `fs_pool` riportano rispettivamente e avviano il pool di disco del loop corrente.
- `EpollWake` implementa `RemoteWake`; `wake` può essere chiamato da qualsiasi thread. L'handle è generato da `new_driver`; i cloni condividono lo stesso `eventfd`; dopo la chiusura del loop le chiamate diventano operazioni nulle.
- `hio_posix::aux::AuxDrain::drain` restituisce il numero di elementi elaborati nel giro corrente. `submit_wait` esegue il drain delle fonti registrate una volta prima del sonno e una volta al ritorno; gli elementi inseriti dal thread core non richiedono l'attesa di un timer.

### Topologia e orologio

- `LinuxTopo` di hio_linux_sys implementa `Topology`, legge le CPU logiche utilizzabili e fornisce `pin_current` e `pin_verify` per il binding alla CPU.
- `LinuxClock` di hio_linux_sys implementa `Clock`; `now_ns` legge l'orologio monotono; `mono_now_ns` restituisce il timestamp in nanosecondi dello stesso orologio.
- `platform::IS_NATIVE` indica se la build corrente è destinata alla piattaforma Linux.

### Socket e buffer

Richiede l'abilitazione della feature `net`.

- `UnboundSock` incapsula un descrittore non ancora assegnato a un loop; implementa `AsRawFd` e `AsFd`; `domain` e `sock_type` consentono di ispezionare la famiglia di protocolli e il tipo; migrazione per valore alla CPU di destinazione.
- `EpollSock` è un socket già adottato dal loop; fornisce `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Questo tipo non è Send; dopo la chiusura `raw_fd` restituisce `-1`.
- `EpollBufPool` e `EpollManagedBuf` sono rispettivamente alias di tipo di `ManagedBufPool` e `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf); condividono la stessa implementazione degli altri backend.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` e il `sock_drop` predefinito; implementa inoltre `NetStdDriver`, fornendo `sock_from_std_tcp` e `sock_from_std_udp`.
- I nuovi descrittori sono impostati uniformemente come non-bloccanti con `FD_CLOEXEC` e, in base a `SockCfg`, vengono applicate opzioni come riutilizzo dell'indirizzo, buffer di I/O e `IPV6_V6ONLY`.

### TCP e sendfile

Richiede l'abilitazione della feature `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` completa prima la normale connessione e poi invia il primo pacchetto; la connessione asincrona usa la readiness scrivibile come segnale e impiega `SO_ERROR` per distinguere successo da rifiuto.
- `tcp_recv_managed` accetta solo la readiness in lettura consegnata dal kernel e noleggia blocchi dal pool secondo la classe di dimensione adattiva a 3 bit per socket (K1/K2/K4/K16/K64, iniziale K4): se la lettura riempie la capacità del blocco si sale di un livello, dopo letture corte consecutive si scende di un livello, `EAGAIN` mantiene il livello corrente. Il percorso caldo non chiama più `FIONREAD` né richiede `MSG_PEEK` per rivedere edge datati; `FIONREAD` è conservato solo come interfaccia pubblica di query capability in `NetExtDriver::sock_fionread`.
- La ricezione vettoriale usa `readv`, l'invio vettoriale usa `sendmsg` con `MSG_NOSIGNAL`; fino a 16 `iovec` sono allocati in stack, oltre vengono spostati in heap e sono soggetti a `UIO_MAXIOV`. `tcp_send_zc` su `epoll` non ha un percorso zero-copy ed è identico a `tcp_send`.
- Quando sia `fs` che `tcp` sono abilitate, `SendFileDriver::send_file_raw` trasporta intervalli di file tramite `sendfile`; un offset che supera il range rappresentabile in `i64` genera un errore, la lunghezza viene troncata all'intervallo residuo rappresentabile e una richiesta di lunghezza zero viene restituita direttamente.
- Con `ktls` abilitato, l'implementazione di `AsKtlsFd` per `EpollSock` riporta tramite `ktls_supported` il risultato in cache di `probe_kernel_tls`, mentre `install_ktls` installa le chiavi di invio/ricezione tramite `install_ktls_stream` dopo aver rifiutato gli handle non stream; con il feature disabilitato, `AsKtlsFd` è un'implementazione vuota e il flag di capacità è false.

### Trasferimento UDP

Richiede l'abilitazione della feature `udp`.

- `EpollDriver` implementa `UdpDriver`: configurazione sincrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; invio/ricezione asincrona `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; percorso rapido non bloccante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Il limite per batch è di 64 datagrammi. La ricezione/invio batch preferisce un singolo `recvmmsg` / `sendmmsg` per completare l'intero batch; se il kernel non li implementa si ricade su `recvmsg` / `sendmsg` pacchetto-per-pacchetto.
- `set_gro` imposta `UDP_GRO`; `gso_max_seg` esplora il supporto di `UDP_SEGMENT` con una singola prova di set e restituisce il limite di payload per famiglia di indirizzi (IPv4 65507, IPv6 65487); in caso di fallimento della prova o del reset restituisce 1; `udp_send_gso` fonde al massimo 64 segmenti in un singolo `sendmsg` con `UDP_SEGMENT`.
- Per i socket connessi l'indirizzo di destinazione è validato dalla controparte in cache dall'adozione e da `udp_connect`; l'invio batch non chiama `getpeername` per ogni batch; in caso di non corrispondenza dell'indirizzo di destinazione si rifiuta comunque con `EISCONN`.

### Socket Unix domain

Richiede l'abilitazione della feature `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; supporta percorsi di filesystem e nomi astratti con primo byte NUL.
- `uds_bind` in caso di `EADDRINUSE` esplora prima il percorso; solo le voci stantie ancora esistenti come file di socket e con connessione rifiutata vengono rimosse e ritentate; i listener attivi e i file comuni restano invariati.

### Operazioni su file

Richiede l'abilitazione della feature `fs`.

- `EpollFile` fornisce `raw_fd`, `AsRawFd` e `Debug`. Dopo la chiusura `raw_fd` restituisce `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, il `file_drop` predefinito, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` supporta `O_DIRECT` e l'indicazione per disattivare la cache; la lettura/scrittura posizionata usa `pread` e `pwrite` senza spostare il cursore del file condiviso; `SyncMode::Data` e `Barrier` di `file_sync` passano da `fdatasync`, `Full` passa da `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` e `fs_set_time`.

### Segnali

Richiede l'abilitazione della feature `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` è `POSIX_SUPPORTED`; fornisce `signal_open`, `signal_next` e `signal_close`; l'handle del segnale è `hio_linux_sys::signal::LinuxSignal`, condiviso con il backend `io_uring` per la registrazione e il handler di segnali a livello di processo.
- Lo stato di armo è in cache sul driver: `signal_open` lo pone a true, `signal_close` e la chiusura del loop lo aggiornano in base allo stato reale; i giri senza ascolto non fanno borrowing dello stato dei segnali.

### Build multipiattaforma

Su target non Linux il corpo del crate è vuoto: i tipi per driver, rete, file e segnali non esistono. Il workspace a livello superiore può quindi completare la compilazione e i controlli multipiattaforma su ambienti come macOS, Windows e altro.
