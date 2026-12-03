# hio_posix

hio-runtidens gemensamma POSIX-baslager, som samlar de vanliga Unix-funktionerna som Linux- och macOS-bakändarna delar: systemanrop med omtag, socketadresser och -flaggor, Unix-domänsockar, filsystemanrop och signalmappning. Linux-specifika funktioner som topologiprövning, signalmotor, samlad katalogskanning, processavledning och filövervakning tillhandahålls av [hio_linux_sys](https://docs.rs/hio_linux_sys); de portabla delarna av gemensamt minnesmappning och avkomprocessmiljökodning finns kvar här; blockerande filpool och generella filkontrakt tillhandahålls av [hio_fsblock](https://docs.rs/hio_fsblock).

De två systembakändarnas redo-cykler skiljer sig åt, men de underliggande systemanropena är i stort sett identiska. Genom att samla denna kod på ett ställe behåller varje bakände bara sin egen slutförandemekanism, medan kärnanspassningsskillnader samlas i `cfg`-grener.

## Huvudegenskaper

- Engångskodning av socketadresser: `SockAddrBuf` stödjer både Linux' fasta-längdsadresser och Darwins `sin_len`-prefix; bind, connect, accept och namnfrågor delar samma buffert.
- Eliminera tre kopia av Unix-domänsockar: `SockAddrUn`, `bind_fd` och `reclaim_stale` hanterar gemensamt filstigar, Linux' abstrakta namnrymd och detektering av resterande socketar.
- Enhetsmappning av signaler: konverteringen mellan POSIX-signalnummer och `SignalKind` underhålls på en enda plats. Linux' `sigaction`-hanterare, vaktdeskriptorslotar och processregistret hanteras av hio_linux_sys; macOS' `kqueue` behåller sina egna installations- och leveransmekanismer.
- Portabelt gemensamt minne: `PosixShm` samlar `MAP_SHARED`-mappning, längdvalidering av underliggande objekt, deskriptorövertagande och frigivning; skapningssätt tillhandahålls fortfarande av respektive bakände.
- Avkomprocessbas: `encode_env_pair` / `build_envp` slutför miljökodningen före fork eller `posix_spawn`; `proc_kill` levererar standard signaler på ett enhetligt sätt.
- Vagghäkregistry: `AuxList` lagrar tömningshakar med [hio_slab](https://docs.rs/hio_slab)'s `WeakHookList`; varje runda uppgraderas levande hakar till `Rc` och lämnas över till anroparen; kallbacker körs efter att lånet avslutats, kan återträda loopen, och döda hakar klippas bort under samma tömning.

## Egenskapsportar

| Egenskapsnamn       | Aktiverar även | Nya funktioner                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| tom standardegenskap   | inga       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | inga       | `SockAddrBuf`, `sock_name`, heltaalssocketflaggor, icke-blockerande inställning, lyssnhjälprutiner och explicit `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` och `class_for_hint`                                              |
| `udp`        | `net`    | mottagningsflagga för datagramströmklass                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | inga       | POSIX öppna/synkronisera/förutallokera/förslag/områdeslås/länkhjälprutiner                                |
| `signal`     | inga       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | inga       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | inga       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

För icke-Unixmål kompileras inga moduler; kretsen kan byggas som vanligt, vilket underlättar delvis kontroll i hela arbetsområdet.

## Filstruktur

- `src/lib.rs`: modulstruktur och egenskapsportar.
- `src/err.rs`: felfångst, omtag vid signalavbrott och konstruktion av felaktiga parametrar.
- `src/aux.rs`: hjälphäkregistry för slutförandehakar `AuxList` (underlag `hio_slab::WeakHookList`) och återhämtning av vaklistan.
- `src/guard.rs`: rådeskriptorhjälpare `check_raw_fd` och `set_cloexec`.
- `src/net.rs`: socketadresser, namnfrågor, heltaalsflaggor och storleksklassificering av sändning och mottagning.
- `src/uds.rs`: Unix-domänsocketadresser, öppna, binda och återhämtning av resterande filer.
- `src/fs.rs`: POSIX-hjälprutiner för fil- och katalogsystemanrop.
- `src/signal.rs`: mappning mellan POSIX-signalnummer och signalarter, gemensam för alla bakändar och hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappning och deskriptorövertagande för gemensamt minne.
- `src/proc.rs`: avkomprocessmiljökodning och signalleverans.

## Användning och gränssnitt

Följande exempel kräver att `net`-egenskapen är aktiverad:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Engångskodning av IPv4- och IPv6-adresser; bind, connect och accept delar samma buffert.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Om ett systemanrop avbryts av en signal försöks det igen; andra fel returneras oförändrade.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avslår stängda deskriptorer för att undvika att skicka -1 till kärnan.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresser

`SockAddrBuf` rymmer både Linux' fasta-längdsadresser och Darwins `sin_len`-prefix; `from_addr`, `as_ptr`, `addr_len` och `to_addr` täcker bind, connect, accept och namnfrågor.

### Systemanrop med omtag

`retry_eintr` körs om igen när `EINTR` returneras; `retry_eintr_size` hanterar systemanrop som returnerar `isize`; andra fel returneras omedelbart som `IoError`. `interrupted` och `would_block` används för att skilja omtag från redo.

### Deskriptorhjälpare

`check_raw_fd` avslår stängda deskriptorer innan de lämnas till kärnan; `set_cloexec` markerar deskriptoren för stängning vid exec.

### Vagghäkregistry

`AuxList` registrerar tömningshakar via `Weak<dyn AuxDrain>`; `register` lägger till, `reclaim_idle` klipper bort döda poster enligt kapacitet, och `has_idle_capacity` låter händelseloopen avgöra om tömning behövs.
