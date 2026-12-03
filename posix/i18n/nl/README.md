# hio_posix

POSIX-gedeelde basislaag van de hio-runtime, met daarin de algemene Unix-functies die door de Linux- en macOS-backends worden gedeeld: systeemcall-hervatting, socket-adressen en -opties, Unix domein sockets, bestandssysteemcalls en signaal-mappings. Linux-specifiek topologie-onderzoek, de signaal-engine, batch-verbuuring van mappen, proces-afleiding en bestandsbewaking worden aangeleverd door [hio_linux_sys](https://docs.rs/hio_linux_sys); het portabelle deel van shared-memory-mappings en kindproces-omgevingscodering blijft hier; de blokkerende bestandspool en algemene bestandscontracten worden aangeleverd door [hio_fsblock](https://docs.rs/hio_fsblock).

De ready-loops van de twee systembackends verschillen, maar de onderliggende systeemcalls zijn vrijwel identiek. Door deze code op één plek te concentreren, houdt een backend alleen z'n eigen voltooiingsmechanisme; de verschillen in kernaanpassing worden gecentraliseerd in `cfg`-takken.

## Belangrijkste kenmerken

- Eénmalige codering van socket-adressen: `SockAddrBuf` ondersteunt zowel de vaste-lengte-adressen van Linux als de `sin_len`-prefix van Darwin; bind, connect, accept en naamopvraging delen dezelfde buffer.
- Elimineert drie kopieën van Unix domein socket-code: `SockAddrUn`, `bind_fd` en `reclaim_stale` verwerken unificaat bestandspaden, Linux abstracte namespaces en detectie van residuele sockets.
- Gecombineerde signaal-mapping: de conversie tussen POSIX-signaalnummers en `SignalKind` wordt slechts één keer onderhouden. De `sigaction`-handlers, wake-descriptorslots en procesniveau-registratie van Linux worden gedragen door hio_linux_sys; macOS `kqueue` behoudt z'n eigen installatie- en doorgeefmechanisme.
- Portable shared memory: `PosixShm` verenigt `MAP_SHARED`-mappings, validatie van de lengte van het backing-object, descriptor-inname en -vrijgave; de aanmaakmethode blijft per backend worden geleverd.
- Kindproces-basis: `encode_env_pair` / `build_envp` voltooien de omgevingscodering vóór `fork` of `posix_spawn`; `proc_kill` zendt unificaat standaard signalen.
- Weak-hakenregistratie: `AuxList` gebruikt de `WeakHookList` van [hio_slab](https://docs.rs/hio_slab) om drain-haken op te slaan; per ronde worden levende haken geüpgraded naar `Rc` en aan de aanroeper overhandigd. Callbacks draaien na afloop van de lening en zijn heringaanbaar; dode haken worden in dezelfde drain-ronde geknipt.

## Feature-gating

| Feature-naam | Schakelt mee | Nieuwe functionaliteit                                                     |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Standaard (leeg) feature | Geen | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net` | Geen | `SockAddrBuf`, `sock_name`, gehele getal socket-opties, niet-blokkerende configuratie, listen-hulpen en expliciete `sock_fionread` |
| `tcp` | `net` | `iov_dst` en `class_for_hint`                                              |
| `udp` | `net` | Datagram-trafficclass-ontvangstoptie                                       |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs` | Geen | POSIX open/sync/pref-alloqueer/advies/bereikslot/link-hulpen              |
| `signal` | Geen | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm` | Geen | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`            |
| `proc` | Geen | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Op niet-Unix-doelen wordt geen enkel module gecompileerd; de crate kan nog steeds probleemloos gebouwd worden, wat handig is voor workspace-wide feature-snijcontrole.

## Bestandslayout

- `src/lib.rs`: module-organisatie en feature-gating.
- `src/err.rs`: foutvangst, signaal-interrupt-hervatting en invalid-parameterconstructie.
- `src/aux.rs`: registratie van auxiliary-completielhoeken `AuxList` (onderliggend `hio_slab::WeakHookList`) en hergebruik van de wake-list.
- `src/guard.rs`: raw-descriptorhulpen `check_raw_fd` en `set_cloexec`.
- `src/net.rs`: socket-adressen, naamopvraging, gehele getal opties en afstemming van send/receive-groottes.
- `src/uds.rs`: Unix domein socket-adressen, openen, binden en hergebruik van residuele bestanden.
- `src/fs.rs`: POSIX-bestands- en mappensysteemcall-hulpen.
- `src/signal.rs`: mapping van POSIX-signaalnummers naar signaaltypes, gedeeld door alle backends en hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappings en shared-memory-descriptorinname.
- `src/proc.rs`: kindproces-omgevingscodering en signaalafgifte.

## Gebruik en interfaces

De volgende voorbeelden vereisen dat de `net`-feature is ingeschakeld:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4- en IPv6-adressen worden éénmalig gecodeerd; bind, connect en accept delen dezelfde buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systeemcalls die door een signaal worden onderbroken, worden herhaald; andere fouten worden ongewijzigd teruggegeven.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Weigert reeds gesloten descriptors om te voorkomen dat -1 naar de kernel wordt gestuurd.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-adressen

`SockAddrBuf` huisvest zowel de vaste-lengte-adressen van Linux als de `sin_len`-prefix van Darwin; `from_addr`, `as_ptr`, `addr_len` en `to_addr` dekken bind, connect, accept en naamopvraging.

### Systeemcall-hervatting

`retry_eintr` herstart de closure bij een `EINTR`-return; `retry_eintr_size` behandelt systeemcalls die `isize` teruggeven. Overige fouten worden onmiddellijk als `IoError` teruggegeven; `interrupted` en `would_block` dienen om hervatting van ready te onderscheiden.

### Descriptorhulpen

`check_raw_fd` weigert reeds gesloten descriptors vóór ze aan de kernel worden overhandigd; `set_cloexec` markeert een descriptor als close-on-exec.

### Weak-hakenregistratie

`AuxList` registreert drain-haken via `Weak<dyn AuxDrain>`; `register` voegt toe, `reclaim_idle` knipt dode items op capaciteit, en `has_idle_capacity` laat de eventlus beoordelen of er gedraint moet worden.
