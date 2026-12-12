# hio_posix

hio ajutäitja POSIX ühine baas, mis hõlmab Linuxi ja macOSi backendide jagatavaid tavalisi Unixi võimeid：süsteemiväljakutsete kordamine, soketi aadressid ja valikud, Unixi domeeni soketid, failisüsteemi väljakutsed ja signaalikaardistamine. Linuxile omased topoloogia tuvastus, signaalimootor, kaustade massiskaneerimine, protsesside häälemine ja failide jälgimine pakub [hio_linux_sys](https://docs.rs/hio_linux_sys)；jagatud mälu kaardistuse ja alamprotsessi keskkonna kodeerimise porteeritavad osad jäävad siia；blokeeriva failipooli ja üldise faililepingu pakub [hio_fsblock](https://docs.rs/hio_fsblock).

Kahe süsteemi backendi valmolekuringid erinevad, kuid aluskihi süsteemiväljakutsed on peaaegu identsed. Need koodid asuvad ühes kohas；backendid hoiavad ainult oma lõpetusmehhanismi，tuuma kohandamise erinevused väljendatakse koondatult `cfg` harudes.

## Põhiomadused

- Ühekordne soketi aadressi kodeerimine：`SockAddrBuf` toetab nii Linuxi fikseeritud pikkusega aadresse kui Darwini `sin_len` eesliitu；bind, connect, accept ja nime päring jagavad sama buferit.
- Kolme Unixi domeeni soketi koopiate elimineerimine：`SockAddrUn`, `bind_fd` ja `reclaim_stale` käsitlevad ühtlaselt failiteid, Linuxi abstraktset nimeruumi ja järelejäänud soketite tuvastamist.
- Ühtne signaalikaardistamine：POSIX signaalide numbrite ja `SignalKind` vaheline teisendus hoitakse ühes kohas. Linuxi `sigaction` käsitleja, äratajamiskirjeldajate kohad ja protsessitasandi registrituur kannab hio_linux_sys；macOS `kqueue` hoiab oma paigaldus- ja edastusmehhanismi.
- Porteeritav jagatud mäluruum：`PosixShm` ühendab `MAP_SHARED` kaardistamise, taustobjekti pikkuse kontrolli, kirjeldajate korje ja vabastamise；loomismeetod pakuvad endiselt iga backend.
- Alamprotsessi baas：`encode_env_pair` / `build_envp` lõpetavad keskkonna kodeerimise enne fork või `posix_spawn`；`proc_kill` edastab ühtlaselt standardseid signaale.
- Nõrga hooja registrituur：`AuxList` kasutab [hio_slab](https://docs.rs/hio_slab) `WeakHookList` tühjendamishoojade hoidmiseks；iga ringi elavad hoojad tõstetakse `Rc`-iks ja antakse kõneleja käsutusse；tagasisidemed käivituvad pärast laenu lõppu, sissepoole tsükli kasutamine on võimalik, surnud hoojalid kaotatakse samas tühjenduses.

## Omaduste väravad

| Omaduse nimi       | Kaasavõtmisel aktiveeritav | Uued võimed                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Vaikimisi tühi omadus   | Puudu       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Puudu       | `SockAddrBuf`, `sock_name`, täisarvulised soketivalikud, mitteblokeeriv konfiguratsioon, kuulamistingimused ja eksponentsiaalne `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` ja `class_for_hint`                                              |
| `udp`        | `net`    | Datagrammi liiklusklassi vastuvõtu valikud                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Puudu       | POSIX avamine/sünkroniseerimine/eelreserveerimine/nõustamine/ala lukud/side abivahendid                                |
| `signal`     | Puudu       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Puudu       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Puudu       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Mitt-Unixi sihtmärgil ei kompileerita ühtegi moodulit；crate ikka ehitatakse korralikult, mis võimaldab kogu töökoha lõikekontrolli.

## Failide paigutus

- `src/lib.rs`：Moodulite korraldus ja omaduste väravad.
- `src/err.rs`：Vead püüdmine, signaaliga katkestamise kordamine ja kehtetu parameetri konstrueerimine.
- `src/aux.rs`：Abilõpetuse hooja registrituur `AuxList` (aluskatana `hio_slab::WeakHookList`) ja äratajanimekirja korje.
- `src/guard.rs`：Toore kirjeldaja abivahendid `check_raw_fd` ja `set_cloexec`.
- `src/net.rs`：Soketi aadressid, nime päringud, täisarvulised valikud ja saatmis-vastuvõtmise suuruste liigitus.
- `src/uds.rs`：Unixi domeeni soketi aadressid, avamine, sidumine ja järelejäänud failide korje.
- `src/fs.rs`：POSIX faili ja kausta süsteemiväljakutsete abivahendid.
- `src/signal.rs`：POSIX signaalide numbrid ja signaaliliikide kaardistamine, jagatud kõikide backendide ja hio_linux_sys vahel.
- `src/shm.rs`：`MAP_SHARED` kaardistamine ja jagatud mälu kirjeldajate korje.
- `src/proc.rs`：Alamprotsessi keskkonna kodeerimine ja signaalide edastamine.

## Kasutamine ja liides

Järgnev näide nõuab `net` omaduse sisselülitamist：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Ühekordne IPv4 ja IPv6 aadressi kodeerimine；bind, connect, accept jagavad sama buferit.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kui süsteemiväljakut katkestab signaal, korratakse；muud vead tagastatakse muutumatult.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Keeld suletud kirjeldajaid, et vältida -1 tuule edastamist.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketi aadressid

`SockAddrBuf` mahutab nii Linuxi fikseeritud pikkusega aadresse kui Darwini `sin_len` eesliitu；`from_addr`, `as_ptr`, `addr_len` ja `to_addr` katavad bind, connect, accept ja nime päringud.

### Süsteemiväljakutsete kordamine

`retry_eintr` käivitab sulge uuesti, kui tagastatakse `EINTR`；`retry_eintr_size` käitleb `isize` tagastavaid süsteemiväljakutseid；muud vead tagastatakse kohe `IoError`-ina；`interrupted` ja `would_block` eristavad kordamist ja valmisolekut.

### Kirjeldajate abivahendid

`check_raw_fd` keeldab enne tuule edastamist suletud kirjeldajaid；`set_cloexec` märgib kirjeldaja käivitamisel suletavaks.

### Nõrga hooja registrituur

`AuxList` registreerib `Weak<dyn AuxDrain>` abil tühjendamishoojad；`register` lisab，`reclaim_idle` kaotab surnud elemendid vastavalt mahtvusele，`has_idle_capacity` võimaldab sündmuste ringluses otsustada, kas tühjendus on vajalik.
