[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux del runtime hio, implementato direttamente sull'interfaccia di kernel grezza `io_uring`, fornisce al loop di esecuzione su singolo core la rilevazione topologica, il risveglio ibrido, gli slot di file fissi, TCP, TLS di kernel, batch e aggregazione di segmenti UDP, socket di dominio Unix e primitive asincrone di file.

Le richieste di kernel di tipo completion trattengono buffer e stato dei descrittori fino al ritorno, mentre i normali thread di sistema non appartengono ad alcun ring. `hio_linux` fissa gli istanze del ring, gli slot in volo e le pool di buffer su un singolo core worker, condividendo tra thread solo il handle di risveglio `LinuxWake`; il risveglio preferisce il flag atomico condiviso, il core worker dello stesso processo può consegnare eventi di completion direttamente tramite il message ring.

## Caratteristiche principali

- Interfacce di kernel senza incapsulamento: le entry della coda di submit, della coda di completion e le intestazioni del ring condiviso sono mappate byte-per-byte secondo l'ABI del kernel, verificate da assert di dimensione e offset a tempo di compilazione, senza librerie di incapsulamento di terze parti.
- Negoziazione progressiva delle funzionalità: l'inizializzazione del ring effettua il fallback dei flag `EINVAL` in base al livello di supporto della versione di kernel; la rilevazione dei codici operativi e la registrazione dei descrittori del ring sono attivate in modo best-effort, con ritorno al percorso generico in caso di mancata disponibilità.
- Risveglio ibrido cross-core: `LinuxWake` detiene il flag di stato attivo, `eventfd` e il descrittore del ring di destinazione; quando il core di destinazione non è in sospensione non viene generata una system call, tra core worker si preferisce la consegna senza handle tramite `IORING_OP_MSG_RING`, i thread normali utilizzano il fallback su `eventfd`.
- Cancellazione asincrona e recupero degli orfani: `OpFuture`, quando viene scartato nello stato in volo, trasferisce la proprietà del buffer al contesto dello slot e mette in coda una cancellazione asincrona; al ritorno differito del kernel si rilasciano buffer, blocchi presi in prestito dal buffer ring o nuovi descrittori in ricezione.
- Attesa di singolo commit: il wake-up del polling e il commit in staging entrano nel kernel tramite la stessa `submit_and_wait(1, ...)`; i round di attesa non pagano più un'ulteriore chiamata di sistema per il commit.
- Reutilizzo dei buffer temporanei: l'apertura in short-path e lo scatter-gather di piccole dimensioni condividono il `ScratchPool` interno al driver; il buffer del percorso e la tabella `iovec` vengono riutilizzati tra i round e, in stato idle, recuperati con throttling in base al limite di ritenzione.
- Ricerca di slot singola: un evento di completamento usa un'unica `get_checked_mut` per validare la generazione e ottenere lo slot; i completamenti già rilasciati o scaduti vengono scartati direttamente, senza ricerche ripetute della tabella.
- Distruttore sincrono: `LinuxFile` e `LinuxSock` condividono un unico `Rc<OwnedFd>`; ogni operazione in transito detiene un clone; `Drop` rilascia in modo sicuro sotto cancellazione tramite il predefinito `file_drop` / `sock_drop` nel thread chiamante, senza accodare task.
- Recupero idle condizionato: `has_dirty_reclaim` diventa true solo quando nello slab sono presenti pagine recuperabili, sono stati registrati hook di recupero o i buffer in staging superano il limite di ritenzione; il loop di idle può quindi bloccarsi all'infinito senza girare a vuoto.
- Slice ortogonali di funzionalità: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` sono ciascuno compilati con gate indipendenti; i target non Linux restano compilabili normalmente, esportando solo `LinuxError`.

## Gate di funzionalità

| Nome funzionalità              | Abilita anche                  | Nuove capacità                                                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Funzionalità vuota predefinita | Nessuna                        | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                            |
| `net`                          | Nessuna                        | Tabella sparsa di slot di file fissi, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                             |
| `tcp`                          | `net`                          | Implementazione di `TcpDriver`, ricezione gestita tramite buffer ring (con risupplimento `ENOBUFS`) e fallback di scrittura zero-copy `SEND_ZC` |
| `ktls`                         | Nessuna (richiede anche `tcp`) | Installazione chiavi `SOL_TLS` / `TCP_ULP` e `AsKtlsFd`                                                                                         |
| `udp`                          | `net`                          | Implementazione di `UdpDriver`, batch di 64 pacchetti in RX/TX, aggregazione di segmenti GSO/GRO e percorso rapido non bloccante per burst      |
| `uds`                          | `net`                          | Implementazione di `UdsDriver`, connessione e RX/TX asincroni su socket a percorso e namespace astratto `AF_UNIX`                               |
| `fs`                           | Nessuna                        | `LinuxFile`, `FsDriver` con lettura/scrittura a posizione fissa, `O_DIRECT`, `fsync`/`fdatasync`, preallocazione e gestione directory           |

Con `fs` e `tcp` entrambi abilitati, `LinuxDriver` implementa inoltre `SendFileDriver`, completando il trasferimento zero-copy da file a socket tramite `splice` con una pool di pipe.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli, gate di funzionalità ed esportazioni pubbliche a livello crate.
- `src/error.rs`: `LinuxError` e conversione verso `io::Error`.
- `src/topo.rs`: risoluzione topologica di `LinuxTopo` (rispettando quote cgroup/cpuset) e `LinuxClock`.
- `src/uring/abi.rs`: strutture di kernel, costanti, `op_code` e incapsulamento delle system call di `io_uring`.
- `src/uring/ring.rs`: mapping in memoria del ring, avanzamento dei cursori di submit e completion.
- `src/uring/mod.rs`: implementazione del loop degli eventi per `LinuxPlatform` e `LinuxDriver`.
- `src/wake.rs`: implementazione di `LinuxWake` con flag atomico di stato attivo, `eventfd` e risveglio tramite message ring.
- `src/cancel.rs`: macchinario a stati per cancellazione e recupero di `UringOp`, `OpFuture` e primitive di timeout.
- `src/net.rs`: slot di file fissi sparsi, `LinuxSock`, `UnboundSock`, `LinuxBufPool` e `NetDriver`.
- `src/bufring.rs`: buffer ring registrato nel kernel `PbufRing` e recupero degli slot.
- `src/tcp.rs`: `TcpDriver`, RX/TX vettoriali e connessione `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: ricezione gestita, auto-riparazione `ENOBUFS` del buffer ring e invio zero-copy `SEND_ZC`.
- `src/ktls.rs`: strutture di chiave `SOL_TLS` e `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codifica/decodifica dei messaggi di controllo GSO/GRO e fallback automatico per kernel non supportati.
- `src/uds.rs`: `UdsDriver` e recupero dei descrittori di ricezione per connessioni orfane.
- `src/fs.rs`: `LinuxFile` e `FsDriver` con l'intero set di primitive asincrone per file, directory e sincronizzazione.
- `src/splice.rs`: gestione in pool delle pipe e `SendFileDriver`.
- `examples/wake_cancel.rs`: dimostrazione di risveglio cross-thread, operazione no-op asincrona e restituzione del buffer al timeout.

## Utilizzo e interfacce

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Driver di base e risveglio cross-core

- `LinuxPlatform` implementa `Platform`; tramite `new_driver` crea un `Rc<LinuxDriver>` associato al thread corrente e un `LinuxWake` passabile tra thread.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e fornisce `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` oltre a metodi di osservazione dello stato (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementa `RemoteWake`; `wake` è destinato ai thread normali, `wake_from_core` preferisce la consegna diretta tramite message ring quando il thread chiamante detiene il driver.
- `op_code` espone le costanti di codici operativi `io_uring` usate dai probe interni.

### Rilevazione topologica e clock

- `LinuxTopo` implementa `Topology`; legge le CPU di sistema, i nodi NUMA, i gruppi di hyperthreading e i limiti cpuset/cgroup, e fornisce il binding di affinità al core.
- `LinuxClock` implementa `Clock`; `mono_now_ns` restituisce un timestamp monotono in nanosecondi.
- `platform::IS_NATIVE` indica se la build corrente è destinata alla piattaforma Linux.

### Socket generiche e tabella di file fissi

Richiede la funzionalità `net`.

- `UnboundSock` incapsula un descrittore di socket di basso livello non associato a un specifico ring `io_uring` (implementa `AsRawFd` e `AsFd`; `domain` / `sock_type` restituiscono rispettivamente famiglia di protocollo e tipo), e può essere migrato sul core di destinazione tramite `sock_adopt`.
- `LinuxSock` incorpora un indice opzionale di slot di file fisso (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); al drop della proprietà, lo slot viene automaticamente deregistrato e il descrittore chiuso.
- `LinuxBufPool` e `LinuxManagedBuf` forniscono buffer di ricezione gestiti tramite arene di pagine; supporta la registrazione del buffer ring di kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` predefinito) e fornisce l'osservazione e l'interfaccia di polling della tabella file fissa (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Con l'attivazione della feature `fs` viene esportato `LinuxFile` (`raw_fd` e `AsRawFd`); `LinuxDriver` implementa `FsDriver` e fornisce il rilevamento di `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` e `SyncMode::Barrier` passano attraverso `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` predefinito, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Con `fs` e `tcp` entrambi abilitati, `LinuxDriver` implementa `SendFileDriver::send_file_raw`, che memorizza in cache coppie di pipe all'interno del core e trasferisce asincronamente intervalli di file verso socket in streaming tramite `splice`.

### Cross-compilazione per target non Linux

Sui target non Linux non vengono esportati driver, tipi di rete né tipi di file; restano solo `LinuxError` e `From<LinuxError> for io::Error`, garantendo che il workspace superiore possa completare la compilazione e la verifica cross-platform in ambienti come macOS, Windows, ecc.
