# hio_posix

Fælles POSIX-underlag for hio-runtime, som samler de almindelige Unix-funktioner, som Linux- og macOS-backend deler: systemkalds genprøvning, socketadresser og -tilvalg, Unix-domænesokker, filsystemkald og signalmappning. Linux-specifik topologiopdagelse, signalmotor, batchkatalogscanning, procesafledning og filovervågning leveres af [hio_linux_sys](https://docs.rs/hio_linux_sys); den portabable del af shared memory-mappning og underproces miljøkoding forbliver her; blokerende filpulje og generel filkontrakt leveres af [hio_fsblock](https://docs.rs/hio_fsblock).

De to systemers backends har hver sin ready-loop, men de underliggende systemkald er næsten identiske. Ved at samle denne kode ét sted bevarer hver backend kun sin egen kompletionsmekanisme, og forskellene i kernetilpasning udtrykkes samlet i `cfg`-grene.

## Kerneegenskaber

- Éngangskoderet socketadresse: `SockAddrBuf` understøtter både Linux' fastlængdeadresser og Darwins `sin_len`-præfiks; bind, connect, accept og navnssøgning deler samme buffer.
- Eliminerer tre kopier af Unix-domænesokker: `SockAddrUn`, `bind_fd` og `reclaim_stale` håndterer samlet filstier, Linux' abstrakte navnerum og opdagelse af resterende sokker.
- Samlet signalmappning: Konversionen mellem POSIX-signalnumre og `SignalKind` vedligeholdes ét sted. Linux' `sigaction`-behandlere, wake-up-descriptors slotte og procesniveauregister håndteres af hio_linux_sys; macOS `kqueue` bevarer sin egen installations- og transmissionsmekanisme.
- Portabel shared memory: `PosixShm` samler `MAP_SHARED`-mappning, validering af backende objekts længde, descriptor-indtagelse og frigivelse; oprettelsesmetode forbliver ved hver backend.
- Underprocesunderlag: `encode_env_pair` / `build_envp` færdiggør miljøkoding før fork eller `posix_spawn`, og `proc_kill` leverer standard-signaler samlet.
- Svage hooks-register: `AuxList` bruger [hio_slab](https://docs.rs/hio_slab)'s `WeakHookList` til at opbevare dræningshooks; hver runde opgraderes levende hooks til `Rc` og overlades til kalderen; callbacks udføres efter lånets afslutning, er genindgangsfrie, og døde hooks fjernes med samme dræning.

## Featuregating

| Feature | Sammenhængende aktivering | Tilføjede funktioner |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Default (tomt) | Ingen | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Ingen | `SockAddrBuf`, `sock_name`, integersockettilvalg, ikke-blokerende konfiguration, lyttehjælp og eksplicit `sock_fionread` |
| `tcp` | `net` | `iov_dst` og `class_for_hint` |
| `udp` | `net` | Datagram trafikkategori-modtageroption |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Ingen | POSIX åbn/synkroniser/præalloker/raader/område-låse/link-hjælp |
| `signal` | Ingen | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Ingen | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Ingen | `encode_env_pair`, `build_envp`, `proc_kill` |

Ikke-Unix-mål kompilerer ingen moduler; crate'en kan stadig bygges normalt, hvilket gør det let at udføre slicesjæk på hele arbejdsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisation og featuregating.
- `src/err.rs`: Fejlcatching, signalafbrydelsens genprøvning og konstruktion af ugyldige parametre.
- `src/aux.rs`: Hjælpende kompletionshooks-register `AuxList` (underliggende: `hio_slab::WeakHookList`) og genindvinding af vågneliste.
- `src/guard.rs`: Rådescriptorhjælp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Socketadresser, navnssøgning, integer-tilvalg og send/modtag-størrelsesklassificering.
- `src/uds.rs`: Unix-domænesocket-adresser, åbning, binding og genindvinding af resterende filer.
- `src/fs.rs`: POSIX fil- og katalogsystemkaldshjælp.
- `src/signal.rs`: POSIX signalnumre og signaltype-mappning, delt af alle backends og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappning og indtagelse af shared memory-descriptors.
- `src/proc.rs`: Underproces miljøkoding og signallevering.

## Brug og grænseflade

Følgende eksempler kræver, at `net`-feature er aktiveret:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Éngangskoderet IPv4- og IPv6-adresse; bind, connect og accept deler samme buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemkald genprøves, når de afbrydes af signaler; andre fejl returneres uændret.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Afviser lukkede descriptors for at undgå at overgive -1 til kernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresse

`SockAddrBuf` rummer både Linux' fastlængdeadresser og Darwins `sin_len`-præfiks; `from_addr`, `as_ptr`, `addr_len` og `to_addr` dækker bind, connect, accept og navnssøgning.

### Systemkalds genprøvning

`retry_eintr` genkører closuren ved `EINTR`-returnering; `retry_eintr_size` håndterer systemkald, der returnerer `isize`; andre fejl returneres øjeblikkeligt som `IoError`, og `interrupted` og `would_block` bruges til at skelne mellem genprøvning og beredskab.

### Descriptorhjælp

`check_raw_fd` afviser lukkede descriptors før overgivelse til kernen; `set_cloexec` markerer descriptor som close-on-exec.

### Svage hooks-register

`AuxList` registrerer dræningshooks med `Weak<dyn AuxDrain>`; `register` tilføjer, `reclaim_idle` fjerner døde elementer efter kapacitet, og `has_idle_capacity` giver event-loop mulighed for at vurdere, om dræning er nødvendig.
