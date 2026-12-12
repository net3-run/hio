# hio_posix

Base POSIX comune del runtime hio, che raccoglie le funzionalità Unix generiche condivise dai backend Linux e macOS: retry delle chiamate di sistema, indirizzi e opzioni socket, socket di dominio Unix, chiamate al filesystem e mapping dei segnali. La rilevazione della topologia specifica di Linux, il motore dei segnali, la scansione batch dei directory, la derivazione dei processi e la sorveglianza dei file sono forniti da [hio_linux_sys](https://docs.rs/hio_linux_sys); le parti portabili del mapping della memoria condivisa e della codifica dell'ambiente dei subprocess restano qui; la pool di file bloccanti e il contratto di file generico sono forniti da [hio_fsblock](https://docs.rs/hio_fsblock).

I cicli di readiness dei due backend di sistema sono diversi, ma le syscalls sottostanti sono pressoché identiche. Raggruppare questo codice in un unico punto consente ai backend di mantenere solo i propri meccanismi di completamento, mentre le differenze di adattamento al kernel sono centralizzate nei rami `cfg`.

## Funzionalità principali

- Codifica univoca degli indirizzi socket: `SockAddrBuf` supporta contemporaneamente gli indirizzi a lunghezza fissa di Linux e il prefisso `sin_len` di Darwin; bind, connect, accept e query di nome la condividono.
- Eliminazione di tre copie di socket di dominio Unix: `SockAddrUn`, `bind_fd` e `reclaim_stale` gestiscono in modo unificato i percorsi di file, i namespace astratti di Linux e la rilevazione di socket residue.
- Mapping dei segnali unificato: la conversione tra numeri di segnale POSIX e `SignalKind` è mantenuta in un'unica copia. I gestori `sigaction` di Linux, le slot dei descrittori di sveglia e il registro a livello di processo sono gestiti da hio_linux_sys; `kqueue` di macOS mantiene i propri meccanismi di installazione e propagazione.
- Memoria condivisa portabile: `PosixShm` unifica il mapping `MAP_SHARED`, la validazione della lunghezza dell'oggetto di supporto, l'acquisizione e il rilascio dei descrittori; il metodo di creazione resta fornito dai singoli backend.
- Base per subprocess: `encode_env_pair` / `build_envp` completano la codifica dell'ambiente prima di fork o `posix_spawn`; `proc_kill` invia in modo unificato i segnali standard.
- Registro di hook deboli: `AuxList` utilizza `WeakHookList` di [hio_slab](https://docs.rs/hio_slab) per archiviare gli hook di drain; ogni turno promuove gli hook viventi in `Rc` per la consegna al chiamante. I callback vengono eseguiti a prestito concluso, in un ciclo reentrante, e gli hook morti vengono potati nello stesso drain.

## Gate delle feature

| Nome feature   | Abilita        | Nuove capacità                                                             |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Feature vuota di default | Nessuna | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nessuna | `SockAddrBuf`, `sock_name`, opzioni socket a valore intero, configurazione non bloccante, utility di ascolto e `sock_fionread` esplicito |
| `tcp`        | `net`    | `iov_dst` e `class_for_hint`                                              |
| `udp`        | `net`    | Opzione di ricezione della classe di traffico datagramma                 |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nessuna | Utility POSIX per open/sync/fallocate/fadvise/flock/symlink              |
| `signal`     | Nessuna | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nessuna | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nessuna | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Sui target non-Unix nessun modulo viene compilato; il crate resta comunque buildabile senza errori, facilitando i controlli a slice su tutta la workspace.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli e gate delle feature.
- `src/err.rs`: cattura degli errori, retry per interruzione da segnale e costruzione di errori per argomenti invalidi.
- `src/aux.rs`: registro degli hook di completamento ausiliario `AuxList` (sopra `hio_slab::WeakHookList`) e recupero della lista di sveglia.
- `src/guard.rs`: utility sui descrittori grezzi `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: indirizzi socket, query di nome, opzioni a valore intero e classificazione delle dimensioni di I/O.
- `src/uds.rs`: indirizzi socket di dominio Unix, open, bind e recupero di file residui.
- `src/fs.rs`: utility per le syscalls POSIX su file e directory.
- `src/signal.rs`: mapping tra numeri di segnale POSIX e tipi di segnale, condiviso da tutti i backend e da hio_linux_sys.
- `src/shm.rs`: mapping `MAP_SHARED` e acquisizione dei descrittori di memoria condivisa.
- `src/proc.rs`: codifica dell'ambiente dei subprocess e invio di segnali.

## Utilizzo e interfacce

Gli esempi seguenti richiedono la feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codifica univoca di indirizzi IPv4 e IPv6; bind, connect, accept condividono lo stesso buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // In caso di interruzione da segnale durante la syscall si ritenta; gli altri errori vengono restituiti invariati.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rifiuta i descrittori già chiusi per evitare di passare -1 al kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Indirizzi socket

`SockAddrBuf` accoglie contemporaneamente gli indirizzi a lunghezza fissa di Linux e il prefisso `sin_len` di Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` coprono bind, connect, accept e query di nome.

### Retry delle syscalls

`retry_eintr` riesegue la closure quando viene restituito `EINTR`; `retry_eintr_size` gestisce le syscall che restituiscono `isize`. Gli altri errori vengono restituiti immediatamente come `IoError`; `interrupted` e `would_block` servono a distinguere tra retry e readiness.

### Utility sui descrittori

`check_raw_fd` rifiuta i descrittori già chiusi prima di passarli al kernel; `set_cloexec` marca il descrittore come close-on-exec.

### Registro di hook deboli

`AuxList` registra gli hook di drain tramite `Weak<dyn AuxDrain>`; `register` li aggiunge, `reclaim_idle` pota gli elementi morti in base alla capacità, e `has_idle_capacity` consente al loop di eventi di verificare se è necessario un drain.
