# hio_posix

POSIX-fellesgrunnlaget i hio-runtime, som inneheld dei vanlege Unix-evnane som Linux- og macOS-bakendene deler: systemkall-retry, sokkeladresse og -val, Unix-domene-sokklar, filsystemkall og signalkartlegging. Linux-eigne topologideteksjon, signalmotor, partisk mappeinlesing, prosessutleiding og filovervaking blir levert av [hio_linux_sys](https://docs.rs/hio_linux_sys); den overførlege delen av delt minnemapping og barnprosess-miljøkoding heldst her; blokkuande filpool og generisk filkontrakt blir levert av [hio_fsblock](https://docs.rs/hio_fsblock).

Dei to systembakendene har ulike klarheitslupar, men dei underliggjande systemkalla er nesten identiske. Ved å halde denne koden samla på eitt staden, beheld kvar bakende berre sin eigen fullferdingsmekanisme; kjernelagde adaptionsvariar blir sentralisert i `cfg`-greiningar.

## Kjerneegenskapar

- Éin enkel koding av sokkeladresse: `SockAddrBuf` støttar både fastlengde-adressar i Linux og `sin_len`-prefiks i Darwin; bind, connect, accept og namnesøking delar den.
- Sletting av tre kopiar av Unix-domene-sokkelkode: `SockAddrUn`, `bind_fd` og `reclaim_stale` handterer filsti, Linux abstrakt namnerom og deteksjon av gjenværende sokklar i éin samling.
- Samla signalkartlegging: konverteringa mellom POSIX signalnummer og `SignalKind` blir berre vedlikehalden i éin kopi. Linux-`sigaction`-handlarar, vekkjarbeskrivarkvarnatar og prosessnivå-registry blir berre i hio_linux_sys; macOS `kqueue` held sin eigen installasjons- og overføringsmekanisme.
- Overførleg delt minne: `PosixShm` samlar `MAP_SHARED`-mapping, lengdskontroll av bakkonstruktet, innrullering og frigjering av beskrivarar; skapemåten blir levert av kvar sin bakende.
- Barnprosess-grunnlag: `encode_env_pair` / `build_envp` fullfører miljøkoding før fork eller `posix_spawn`; `proc_kill` leverer standardsignal samla.
- Svak-hook-registry: `AuxList` brukar `WeakHookList` frå [hio_slab](https://docs.rs/hio_slab) til å lagra tommingshokkar; kvar runde oppgrader levande hokkar til `Rc` og handar dei til kalleren; tilbakemeldingar køyrar etter at lånet er slutt, kan vere re-entrant i lusa, og døde hokkar kuttast ut under same tommingsrunde.

## Trekkportslar

| Trekknamn       | Medaktivering | Ny evnar                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Standardtôm trekk   | Ingen       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Ingen       | `SockAddrBuf`, `sock_name`, heiltaalsokkelval, ikkje-blokkuande konfig, lyttarhjelp og eksplisitt `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` og `class_for_hint`                                              |
| `udp`        | `net`    | Datamgram-trafikk-klasse-mottaksval                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Ingen       | POSIX-åpne/synk/førelag/råd/område-lås/løypphjelp                                |
| `signal`     | Ingen       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Ingen       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Ingen       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

For ikkje-Unix-mål blir ingen modul komplitert; crate-en kan likevel byggast som vanleg, noko som gjer det enklare å gjere delkontroll over heile arbeidsrommet.

## Filstruktur

- `src/lib.rs`: modultorganisering og trekkportslar.
- `src/err.rs`: feilfangst, signal-interrupt-retry og konstruksjon av uvaldige parameter.
- `src/aux.rs`: hjelpefull fullferdingshook-registry `AuxList` (grunnlag: `hio_slab::WeakHookList`) og vekjarlister-gjenvinning.
- `src/guard.rs`: rå beskrivarhjelp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: sokkeladresse, namnesøking, heiltalsval og innsending/mottaks-storlekklassifisering.
- `src/uds.rs`: Unix-domene-sokkeladresse, åpning, binding og gjenvinning av gjenværende filer.
- `src/fs.rs`: POSIX fil- og mappe systemkall-hjelp.
- `src/signal.rs`: POSIX signalnummer og signaltype-kartlegging, delagt mellom alle bakendar og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapping og delt-minne-beskrivar-innrullering.
- `src/proc.rs`: barnprosess-miljøkoding og signallevering.

## Bruk og grensesnitt

Følgande døme krev at `net`-trekkt er aktivert:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Éin enkel koding av IPv4- og IPv6-adressar; bind, connect og accept delar same buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemkall som blir avbrote av signal vert reatt; andre feil vert returnerte uberyrd.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avviser stengte beskrivarar for å unngå å gje -1 til kjernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkeladresse

`SockAddrBuf` rommar både fastlengde-adressar i Linux og `sin_len`-prefiks i Darwin; `from_addr`, `as_ptr`, `addr_len` og `to_addr` dekk bind, connect, accept og namnesøking.

### Systemkall-retry

`retry_eintr` køyrer lukka på nytt når `EINTR` vert returnert; `retry_eintr_size` handterer systemkall som returnerer `isize`; andre feil vert umiddelbart returnerte som `IoError`, medan `interrupted` og `would_block` skil mellom retry og klarheit.

### Beskrivarhjelp

`check_raw_fd` avviser stengte beskrivarar før dei handast til kjernen; `set_cloexec` markerer beskrivaren som steng-ved-exec.

### Svak-hook-registry

`AuxList` registrerer tommingshokkar med `Weak<dyn AuxDrain>`; `register` legg til, `reclaim_idle` kuttar ut døde element basert på kapasitet, og `has_idle_capacity` gjev hendingsluppa moglegheit til å avgjere om tomming trengst.
