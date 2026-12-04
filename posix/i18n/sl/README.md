# hio_posix

Skupna POSIX osnova vrtnega okolja hio, ki vsebuje običajne Unix zmogljivosti, skupne za Linux in macOS strežnika: ponovni poskusi sistemskih klicev, naslovi in možnosti vtičnic, Unix-odrske vtičnice, klici v sistemu datotek in preslikava signalov. Iskanje topologije, signalni pogon, pošiljsko skeniranje imenikov, izviranje procesov in spremljanje datotek, značilno samo za Linux, zagotavlja [hio_linux_sys](https://docs.rs/hio_linux_sys); prenosljivi del preslikave skupnega pomnilnika in kodiranja okolja podprocesov pa ostaja tukaj; blokiralni datotečni bazen in splošna datotečna pogodba pa jih zagotavlja [hio_fsblock](https://docs.rs/hio_fsblock).

Cikli pripravljenosti dveh sistemskih strežnikov se razlikujeta, a osnovni sistemski klici so skoraj enaki. S to kodo na enem mestu se strežniki ohranijo le s svojimi mehanizmi dokončanja; razlike v prilagoditvi jedru pa se centralno izražajo prek `cfg` veji.

## Osnovne značilnosti

- Enokratno kodiranje naslova vtičnice: `SockAddrBuf` hkrati podpira Linuxove naslove s fiksno dolžino in Darwinov `sin_len` predpono; `bind`, `connect`, `accept` in poizvedba imena jih uporabljajo skupaj.
- Odprava treh kopij Unix-odrske vtičnice: `SockAddrUn`, `bind_fd` in `reclaim_stale` enotno obdelujejo datotečne poti, Linuxov abstraktni imenski prostor in zaznavanje preostalih vtičnic.
- Enotna preslikava signalov: pretvorba med POSIX oznakami signalov in `SignalKind` se vzdržuje le na enem mestu. `sigaction` obravnavalci, vrstice za bujenje deskriptorja in procesna registracija, značilni za Linux, so nosilci hio_linux_sys; macOS `kqueue` pa obdrži svoj mehanizem namestitve in posredovanja.
- Prenosljivi skupni pomnilnik: `PosixShm` enotno obravnava `MAP_SHARED` preslikavo, preverjanje dolžine podpornega predmeta, prevzem in sproščanje deskriptorja; način ustvarjanja pa še vedno zagotavljajo posamezni strežniki.
- Osnova podprocesov: `encode_env_pair` / `build_envp` dokončata kodiranje okolja pred `fork` ali `posix_spawn`; `proc_kill` pa enotno posreduje standardne signale.
- Registracija šibkih kljuk: `AuxList` z `WeakHookList` iz [hio_slab](https://docs.rs/hio_slab) shranjuje izpraznilne kljuke; v vsakem krogu preživele kljuke povzdigne v `Rc` in jih izroči klicatelju; povratni klici se izvedejo po koncu posojenja in so ponovno vstopni v zanko, umrle kljuke pa se obrežejo pri isti izpraznitvi.

## Vrati značilnosti

| Ime značilnosti | Povezano omogočanje | Nove zmogljivosti |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Privzeto prazna značilnost | Nič | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Nič | `SockAddrBuf`, `sock_name`, celoštevilčne možnosti vtičnic, neblokiralna nastavitev, pomožni elementi za poslušanje in izpostavljen `sock_fionread` |
| `tcp` | `net` | `iov_dst` in `class_for_hint` |
| `udp` | `net` | Prijemna možnost ravninske vrste datagramskega prometa |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Nič | Pomožni elementi za POSIX odpiranje/sinhronizacijo/predalokacijo/predlog/zaklep območja/sklice |
| `signal` | Nič | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Nič | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Nič | `encode_env_pair`, `build_envp`, `proc_kill` |

Cilji, ki niso Unix, ne prevajajo nobenega modula; crate se lahko še vedno pravilno sestavi, kar omogoča preverjanje posameznih rezov čez celo delovno področje.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in vrati značilnosti.
- `src/err.rs`: ujetje napak, ponovni poskusi ob prekinitvi signala in gradnja neveljavnih parametrov.
- `src/aux.rs`: registracija pomožnih dokončevalnih kljuk `AuxList` (v osnovi `hio_slab::WeakHookList`) in prenova seznama za bujenje.
- `src/guard.rs`: pomožni elementi za surovi deskriptor `check_raw_fd` in `set_cloexec`.
- `src/net.rs`: naslovi vtičnic, poizvedba imen, celoštevilčne možnosti in razvrščanje velikosti prejemka in oddajanja.
- `src/uds.rs`: naslovi Unix-odrske vtičnice, odpiranje, vezanje in prenova preostalih datotek.
- `src/fs.rs`: pomožni elementi za POSIX sistemske klice datotek in imenikov.
- `src/signal.rs`: preslikava oznak signalov in vrst signalov po POSIX, skupna vsem strežnikom in hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` preslikava in prevzem deskriptorjev skupnega pomnilnika.
- `src/proc.rs`: kodiranje okolja podprocesov in posredovanje signalov.

## Uporaba in vmesnik

Spodnji primeri zahtevajo omogočeno značilnost `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Enokratno kodiranje naslovov IPv4 in IPv6; `bind`, `connect` in `accept` uporabljajo isti vpad.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ko sistemski klic prekli signal, se ponovno poskusi; ostale napake se vrnejo nespremenjene.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zavrne zaprte deskriptorje, da se jedru ne odda -1.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Naslovi vtičnic

`SockAddrBuf` hkrati vsebuje Linuxove naslove s fiksno dolžino in Darwinov `sin_len` predpono; `from_addr`, `as_ptr`, `addr_len` in `to_addr` pokrijejo `bind`, `connect`, `accept` in poizvedbo imena.

### Ponovni poskusi sistemskih klicev

`retry_eintr` ponovno izvede zaprto funkcijo ob vrnitvi `EINTR`; `retry_eintr_size` obravnava sistemske klice, ki vrnejo `isize`; ostale napake se takoj vrnejo kot `IoError`, `interrupted` in `would_block` pa služita za ločitev ponovnih poskusov in pripravljenosti.

### Pomožni elementi za deskriptorje

`check_raw_fd` pred oddajo jedru zavrne zaprte deskriptorje; `set_cloexec` označi deskriptor, da se ob izvedbi sprosti.

### Registracija šibkih kljuk

`AuxList` z `Weak<dyn AuxDrain>` registrira izpraznilne kljuke; `register` jih doda, `reclaim_idle` po prostosti prostora obreže umrle vnose, `has_idle_capacity` pa omogoča dogodkovni zanki, da presodi, ali je izpraznitev potrebna.
