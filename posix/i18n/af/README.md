# hio_posix

Die POSIX-gemeenskaplike basis van die hio-uitytvoering, wat die gewone Unix-funksies huisves wat deur die Linux- en macOS-agterkante gedeel word: stelseloproepe-hersiening, sokkel-adresse en opsies, Unix-domein-sokkels, lêersisteem-oproepe en seine-kartering. Linux-eie topologiese ontginning, seine-enjin, grootskaal omap-skandeer, prosesseraad en lêer-monitoring word deur [hio_linux_sys](https://docs.rs/hio_linux_sys) verskaf; die oorplantbare deel van gedeelde geheue-kartering en subproses-omgewinkodering bly hier; die blokkerende lêerpoel en universele lêer-ooreenkoms word deur [hio_fsblock](https://docs.rs/hio_fsblock) verskaf.

Die twee stelsel-agterkante het verskillende gereedheidslusse, maar die onderliggende stelseloproepe is byna identies. Hierdie kode in een plek te plaas, beteken die agterkante behou slegs hul eie voltoei-meganismes, en kern-aanpassingsverskille word sentraal deur `cfg`-takke uitgedruk.

## Kernkenmerke

- Een-kodeer sokkel-adresse: `SockAddrBuf` ondersteun beide Linux se vaste-lengte-adresse en Darwin se `sin_len`-voorvoegsel; bind, connect, accept en naamkeries word saam gebruik.
- Die drie kopieë van Unix-domein-sokkels uitgeskakel: `SockAddrUn`, `bind_fd`, `reclaim_stale` hanteer lêerpadde, Linux abstrakte naamruimtes en oorblywende sokkel-ontginning saam.
- Gekombineerde seine-kartering: Die omsetting tussen POSIX-seine-nommers en `SignalKind` word slegs in een plek onderhou. Linux se `sigaction`-hanterders, wakker-beskrywer-slotte en prosesse-vregisterruimte word deur hio_linux_sys gedra; macOS se `kqueue` behou sy eie installasie- en oordragmeganisme.
- Oorplantbare gedeelde geheue: `PosixShm` verenig `MAP_SHARED`-kartering, agtersteun-objek-lengteverifikasie, beskrywer-insameling en vrylating; die skepmeganisme word steeds deur die agterkante verskaf.
- Subproses-basis: `encode_env_pair` / `build_envp` voltooi omgewinkodering voor fork of `posix_spawn`; `proc_kill` stuur gestandaardiseerde seine saam.
- Swak-haak-vregisterruimte: `AuxList` gebruik [hio_slab](https://docs.rs/hio_slab) se `WeakHookList` om ontlast-haaks te stoor; elke ronde word lewende haaks opgewaardeer na `Rc` vir die roeper; terugroepaksies loop na lening-einde, is herinvoering-veilig, en dood haaks word in dieselfde ontlaas-aksie uitgesny.

## Funksiegate

| Funksienaam       | Saam geaktiveer | Nuwe vermoëns                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Standaard leë funksie   | Geen       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Geen       | `SockAddrBuf`, `sock_name`, heeltalige sokkelopsies, nie-blokkerende instellings, luisterhulpe en eksplisiete `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` en `class_for_hint`                                              |
| `udp`        | `net`    | Data-pakket-verkeerkategorie-vraagopsie                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Geen       | POSIX oop/sinkroniseer/vatvoorskikking/advies/reikingslot/koppel-hulpe                                |
| `signal`     | Geen       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Geen       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Geen       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Nie-Unix doeleindes kompilieer geen module nie; die pakket kan steeds normaal bou, wat werkruimtesnitkies vergemaklik.

## Lêerplaasverdeling

- `src/lib.rs`: Modulêre organisering en funksiegate.
- `src/err.rs`: Foutvang, seine-interrupsie-hersiening en ongeldige argument-konstruksie.
- `src/aux.rs`: Bykomende voltooi-haak-vregisterruimte `AuxList` (onderliggend is `hio_slab::WeakHookList`) en wakkerlys-herwinnig.
- `src/guard.rs`: Raw-beskrywerhulpe `check_raw_fd` en `set_cloexec`.
- `src/net.rs`: Sokkel-adresse, naamkeries, heelgetalle-opsies en stuur/ontvang-grootte-gradering.
- `src/uds.rs`: Unix-domein-sokkel-adresse, oop, bind en oorblywende lêer-herwinnig.
- `src/fs.rs`: POSIX-lêer- en omapstelseloproep-hulpe.
- `src/signal.rs`: POSIX-seine-nommers en seine-soort-kartering, vir alle agterkante en hio_linux_sys saam.
- `src/shm.rs`: `MAP_SHARED`-kartering en gedeelde geheue-beskrywer-insameling.
- `src/proc.rs`: Subproses-omgewinkodering en seine-lewering.

## Gebruik en koppelvlak

Die volgende voorbeelde vereis die `net`-funksie:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Een-kodeer IPv4- en IPv6-adresse; bind, connect, accept deel dieselfde buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Stelseloproepe wat deur seine onderbreek word, word hersien; ander foute word soos hulle is teruggegee.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Slotte beskrywers word afgewys om -1 aan die kern oorgedra te word.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkel-adresse

`SockAddrBuf` huisves beide Linux se vaste-lengte-adresse en Darwin se `sin_len`-voorvoegsel; `from_addr`, `as_ptr`, `addr_len` en `to_addr` dek bind, connect, accept en naamkeries.

### Stelseloproep-hersiening

`retry_eintr` herloop die sluiting by `EINTR`-terugkeer; `retry_eintr_size` hanteer stelseloproepe wat `isize` teruggee; ander foute word onmiddellik as `IoError` teruggegee; `interrupted` en `would_block` word gebruik om herproe en gereed te onderskei.

### Beskrywerhulpe

`check_raw_fd` wys slotte beskrywers af voor hulle aan die kern oorgedra word; `set_cloexec` merk die beskrywer as sluit-op-vrylating.

### Swak-haak-vregisterruimte

`AuxList` registreer ontlast-haaks met `Weak<dyn AuxDrain>`; `register` voeg by, `reclaim_idle` sny dood items uit volgens kapasiteit, en `has_idle_capacity` help die gebeurtenislus om te bepaal of ontlasting nodig is.
