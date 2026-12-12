# hio_posix

hios felles POSIX-grunnlag under kjøring, som samler generelle Unix-funksjoner delt av Linux- og macOS-backendene: nye forsøk på systemkall, socketadresser og -alternativer, Unix-domenesockets, filsystemkall og signalmapping. Linux-spesifikk topologioppdagelse, signalmotor, bulkskanning av kataloger, prosessopprettelse og filovervåking leveres av [hio_linux_sys](https://docs.rs/hio_linux_sys), mens de portable delene av delt minnemapping og koding av underprosessmiljøer ligger her. Den blokkerende filpoolen og de generelle filkontraktene leveres av [hio_fsblock](https://docs.rs/hio_fsblock).

De to system-backendene har ulike klarhetssløyfer, men de underliggende systemkallene er nesten identiske. Ved å samle denne koden på ett sted beholder backendene bare sine egne fullføringsmekanismer, mens forskjellene i kjernetilpasningen uttrykkes samlet gjennom `cfg`-grener.

## Kjernefunksjoner

- Koding av socketadresser én gang: `SockAddrBuf` dekker både Linux' fastlengdeadresser og Darwins `sin_len`-prefiks, og brukes felles av bind, connect, accept og navneoppslag.
- Fjerner tre dupliserte implementasjoner av Unix-domenesockets: `SockAddrUn`, `bind_fd` og `reclaim_stale` håndterer filstier, Linux' abstrakte navnerom og sondering av etterlatte sockets på en enhetlig måte.
- Enhetlig signalmapping: Konverteringen mellom POSIX-signalnumre og `SignalKind` vedlikeholdes bare ett sted. Linux' `sigaction`-håndterere, spor for oppvåkningsdeskriptorer og prosessomfattende register ligger i hio_linux_sys, mens macOS `kqueue` beholder sin egen mekanisme for installasjon og levering.
- Portabelt delt minne: `PosixShm` samler `MAP_SHARED`-mapping, lengdekontroll av underliggende objekter samt overtakelse og frigivelse av deskriptorer, mens opprettelsen fortsatt skjer via hver backend.
- Grunnlag for underprosesser: `encode_env_pair` / `build_envp` koder miljøet før fork eller `posix_spawn`, mens `proc_kill` leverer standardsignaler på en enhetlig måte.
- Register for svake kroker: `AuxList` bruker `WeakHookList` fra [hio_slab](https://docs.rs/hio_slab) til å lagre tømmekroker. I hver runde oppgraderes levende kroker til `Rc` og overleveres til kalleren. Tilbakekallene kjøres etter at lånet er avsluttet og kan gå inn i løkken på nytt, mens døde kroker fjernes under samme tømming.

## Funksjonsstyring

| Funksjonsnavn | Aktiverer også | Ny funksjonalitet |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Ingen standardfunksjoner | Ingen | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec` |
| `net` | Ingen | `SockAddrBuf`、`sock_name`, socketalternativer med heltall, konfigurasjon av ikke-blokkerende modus, hjelpefunksjoner for lytting og eksplisitt `sock_fionread` |
| `tcp` | `net` | `iov_dst` og `class_for_hint` |
| `udp` | `net` | Mottaksalternativer for trafikkklasser for datagrammer |
| `uds` | `net` | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale` |
| `fs` | Ingen | POSIX-hjelp for åpning/synkronisering/forhåndsallokering/anbefalinger/intervallåser/lenker |
| `signal` | Ingen | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind` |
| `shm` | Ingen | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd` |
| `proc` | Ingen | `encode_env_pair`、`build_envp`、`proc_kill` |

På mål som ikke er Unix kompileres ingen moduler, men crate-en kan fortsatt bygges normalt, slik at det er enkelt å kontrollere utsnitt av hele arbeidsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisering og funksjonsstyring.
- `src/err.rs`: Feilfangst, nye forsøk etter signalavbrudd og konstruksjon av feil for ugyldige argumenter.
- `src/aux.rs`: Register over hjelpekroker for fullføring, `AuxList` (med `hio_slab::WeakHookList` i bunnen), og gjenvinning av oppvåkningslister.
- `src/guard.rs`: Hjelpefunksjoner for rå deskriptorer: `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Socketadresser, navneoppslag, heltallsalternativer og størrelsesklassifisering for sending og mottak.
- `src/uds.rs`: Adresser, åpning, binding og gjenvinning av etterlatte filer for Unix-domenesockets.
- `src/fs.rs`: Hjelpefunksjoner for POSIX-systemkall mot filer og kataloger.
- `src/signal.rs`: Mapping mellom POSIX-signalnumre og signaltyper, til felles bruk for backendene og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapping og overtakelse av deskriptorer for delt minne.
- `src/proc.rs`: Miljøkoding og signallevering for underprosesser.

## Bruk og grensesnitt

Eksemplene nedenfor krever at `net`-funksjonen er aktivert:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kod IPv4- og IPv6-adresser én gang, slik at bind, connect og accept deler samme buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Prøv systemkall på nytt når de avbrytes av signaler; andre feil returneres uendret.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avvis lukkede deskriptorer slik at -1 ikke sendes til kjernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresser

`SockAddrBuf` rommer både Linux' fastlengdeadresser og Darwins `sin_len`-prefiks, og `from_addr`, `as_ptr`, `addr_len` og `to_addr` dekker bind, connect, accept og navneoppslag.

### Nye forsøk på systemkall

`retry_eintr` kjører closure-en på nytt når `EINTR` returneres, og `retry_eintr_size` håndterer systemkall som returnerer `isize`. Andre feil returneres umiddelbart som `IoError`, og `interrupted` og `would_block` brukes til å skille mellom nye forsøk og klarhet.

### Hjelpefunksjoner for deskriptorer

`check_raw_fd` avviser lukkede deskriptorer før de overleveres til kjernen, og `set_cloexec` merker deskriptoren for frigivelse ved lukking.

### Register over svake kroker

`AuxList` bruker `Weak<dyn AuxDrain>` til å registrere tømmekroker. `register` legger dem til, `reclaim_idle` fjerner døde oppføringer i forhold til kapasiteten, og `has_idle_capacity` brukes av hendelsesløkken til å avgjøre om tømming er nødvendig.
