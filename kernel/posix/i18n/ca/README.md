# hio_posix

Fonament POSIX públic del runtime hio, que allotja les capacitats Unix comunes compartides pels backends de Linux i macOS: reintent de crides al sistema, adreces i opcions de socket, sockets de domini Unix, crides al sistema de fitxers i mapeig de senyals. La detecció de topologia exclusiva de Linux, el motor de senyals, l'escaneig massiu de directoris, la derivació de processos i la monitorització de fitxers són proporcionats per [hio_linux_sys](https://docs.rs/hio_linux_sys); la part portàtil del mapeig de memòria compartida i la codificació d'entorn de subprocess es mantenen aquí; el pool de fitxers bloquejant i el contracte genèric de fitxers són proporcionats per [hio_fsblock](https://docs.rs/hio_fsblock).

Els dos backends de sistema tenen bucles de disponibilitat diferents, però les crides al sistema subjacents són gairebé idèntiques. Col·locant aquest codi en un sol lloc, els backends només mantenen els seus respectius mecanismes de finalització; les diferències d'adaptació al nucli s'expressen de forma centralitzada mitjançant branques `cfg`.

## Característiques principals

- Codificació en un sol pas de l'adreça de socket: `SockAddrBuf` admet simultàniament les adreces de longitud fixa de Linux i el prefix `sin_len` de Darwin; bind, connect, accept i la consulta de noms les comparteixen.
- Eliminar les tres còpies de sockets de domini Unix: `SockAddrUn`, `bind_fd` i `reclaim_stale` tracten de forma unificada les vies de fitxer, l'espai de noms abstracte de Linux i la detecció de sockets residus.
- Mapeig de senyals unificat: la conversió de números de senyal POSIX a `SignalKind` es manté en una única còpia. Els gestors `sigaction` de Linux, els llocs de descriptors d'activació i el registre a nivell de procés els porta hio_linux_sys; el `kqueue` de macOS manté el seu propi mecanisme d'instal·lació i pas.
- Memòria compartida portàtil: `PosixShm` unifica el mapeig `MAP_SHARED`, la validació de longitud de l'objecte de suport, l'adopció i alliberament de descriptors; el mètode de creació segueix sent proporcionat per cada backend.
- Fonament de subprocess: `encode_env_pair` / `build_envp` completa la codificació de l'entorn abans de fork o `posix_spawn`; `proc_kill` lliura senyals estàndard de forma unificada.
- Registre de ganxes dèbils: `AuxList` utilitza `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) per emmagatzemar ganxes de buidat; cada ronda promou les ganxes en actiu a `Rc` i les passa al crident; les callbacks s'executen després de finalitzar el prèstec, en un bucle reentrant, i les ganxes mortes es retallen en el mateix buidat.

## Portades de característiques

| Nom de característica | Activació implícita | Noves capacitats |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Característica buida per defecte | Cap | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Cap | `SockAddrBuf`, `sock_name`, opcions enteres de socket, configuració no bloquejant, auxili d'escolta i `sock_fionread` explícit |
| `tcp` | `net` | `iov_dst` i `class_for_hint` |
| `udp` | `net` | Opcions de recepció de classe de trànsit de datagrames |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Cap | Auxilis POSIX d'obertura/sincronització/preasignació/assec/bloqueig per rang/enllaç |
| `signal` | Cap | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Cap | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Cap | `encode_env_pair`, `build_envp`, `proc_kill` |

Els objectius no Unix no compilen cap mòdul; el crate continua construint-se correctament, afavorint la verificació de tallades de tot el workspace.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i portades de característiques.
- `src/err.rs`: captura d'errors, reintent d'interrupció per senyal i construcció de paràmetres invàlids.
- `src/aux.rs`: registre de ganxes auxiliars de finalització `AuxList` (el subjacent és `hio_slab::WeakHookList`) i recuperació de la llista d'activació.
- `src/guard.rs`: auxili de descriptors crús `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adreces de socket, consulta de noms, opcions enteres i gradació de mides d'enviament i rebuda.
- `src/uds.rs`: adreces de socket de domini Unix, obertura, vinculació i recuperació de fitxers residuals.
- `src/fs.rs`: auxili de crides al sistema de fitxers i directoris POSIX.
- `src/signal.rs`: mapeig de números de senyal POSIX i tipus de senyal, compartit per cada backend i hio_linux_sys.
- `src/shm.rs`: mapeig `MAP_SHARED` i adopció de descriptors de memòria compartida.
- `src/proc.rs`: codificació de l'entorn de subprocess i lliurament de senyals.

## Ús i interfície

Els següents exemples requereixen activar la característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificació en un sol pas d'adreces IPv4 i IPv6; bind, connect i accept comparteixen el mateix bufer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Les crides al sistema interrompudes per senyal es reintenten; els altres errors es tornen tal qual.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rebolts els descriptors ja tancats, per evitar passar -1 al nucli.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adreces de socket

`SockAddrBuf` allotja simultàniament les adreces de longitud fixa de Linux i el prefix `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` i `to_addr` cobreixen bind, connect, accept i la consulta de noms.

### Reintent de crides al sistema

`retry_eintr` reinicia el tancament quan es retorna `EINTR`; `retry_eintr_size` tracta crides al sistema que retornen `isize`; els altres errors es retornen immediatament com a `IoError`; `interrupted` i `would_block` serveixen per distingir reintent de disponibilitat.

### Auxilis de descriptors

`check_raw_fd` rebolts els descriptors tancats abans de passar-los al nucli; `set_cloexec` marca el descriptor com a alliberat en tancar.

### Registre de ganxes dèbils

`AuxList` registra ganxes de buidat amb `Weak<dyn AuxDrain>`; `register` les afegeix, `reclaim_idle` retalla elements morts segons la capacitat, i `has_idle_capacity` permet al bucle d'esdeveniments determinar si cal buidar.
