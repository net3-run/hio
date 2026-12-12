# hio_posix

hio-runtimein POSIX-yhteisperusta, joka yhdistää Linuxin ja macOSin backendtien välillä jaettavat perus-Unix-ominaisuudet: järjestelmäkuulujen uudelleenyritys, pistorasi osoitteet ja optiot, Unix-domain-pistorasiat, tiedostojärjestelmän kutsut ja signaalikartta. Linuxin erikoiset topologian tunnistus, signaalimoottori, eräkköiset hakemistoscanit, prosessien luonti ja tiedostoseuranta on [hio_linux_sys](https://docs.rs/hio_linux_sys) -tarjoama; jakaman muistimappaukset ja aliprosessin ympäristökoodauksen siirrettävät osat jäävät tänne; blokkaava tiedostoalusta ja yleinen tiedostosopimus on [hio_fsblock](https://docs.rs/hio_fsblock) -tarjoama.

Kuiden järjestelmäbackendien valmiuskiertojen ovat erilaisia, mutta pohjatasoisen järjestelmäkuulut ovat lähes identtisiä. Tämän koodin sijoittaminen yhteen kohtaan, backendit pitävät vain omat suoritusmekanisminsa, ja ytimen mukautusvaihtelut ilmaistaan keskitetysti `cfg`-haaroilla.

## Keskeiset ominaisuudet

- Yhteinen koodaus pistorasi osoitteille: `SockAddrBuf` tukee sekä Linuxin kiinteän pituuden osoitteita että Darwinin `sin_len`-etuliitteen, ja bind, connect, accept ja nimenhaku jakavat sen.
- Poistetaan kolme kopiota Unix-domain-pistorasista: `SockAddrUn`, `bind_fd` ja `reclaim_stale` käsittelevät yhtenäisesti tiedostopolun, Linuxin abstraktin nimeavaruuden ja vanhentuneiden pistorasioiden havaitsemisen.
- Yhteinen signaalikartta: POSIX-signaalienumeroiden ja `SignalKind`:n välinen muunnos ylläpidetään vain yhdessä. Linuxin `sigaction`-käsittelijä, herätyskuvauksen sijo ja prosessitasoisen rekisterin tarjoaa hio_linux_sys; macOS `kqueue` säilyttää omat asennus- ja siirto-mekanisminsa.
- Siirrettävä jakama muisti: `PosixShm` yhdistää `MAP_SHARED`-mappauksen, taustalehtion pituuden tarkistuksen, kuvauksen rekisteröinnin ja vapautuksen; luontotavan tarjoavat silti kumpikin backend.
- Aliprosessin perusta: `encode_env_pair` / `build_envp` suorittaa ympäristön koodauksen ennen forkia tai `posix_spawn`ia; `proc_kill` lähettää standardin signaalit yhtenäisesti.
- Heikkojen hookkien rekisteri: `AuxList` käyttää [hio_slab](https://docs.rs/hio_slab) `WeakHookList`ia tyhjennyskienten säilyttämiseen; jokaisella kierrolla elävät kieleet päivitetään `Rc`:ksi ja luovutetaan kutsujalle; palautuskutsut ajetaan lainauksen päätyttyä, ne voivat pyrkiä uudelleen kiertoa, ja kuolleet kieleet poistetaan samassa tyhjennyksessä.

## Ominaisuusportin

| Ominaisuuden nimi | Kytkeytyy mukana | Uudet ominaisuudet |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Oletuksena tyhjä ominaisuus | Ei | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Ei | `SockAddrBuf`, `sock_name`, kokonaislukuiset pistorasi optiot, ei-blokkaava konfiguraatio, kuunteluavustimet ja eksplisiittinen `sock_fionread` |
| `tcp` | `net` | `iov_dst` ja `class_for_hint` |
| `udp` | `net` | Datagram-liikenne- ja luokitus-vastausoptiot |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Ei | POSIX-avauksen, synkronoinnin, ennakoivan varauksen, suositelun, alue- lukituksen ja linkkaamisen avustimet |
| `signal` | Ei | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Ei | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Ei | `encode_env_pair`, `build_envp`, `proc_kill` |

Unixin ulkopuolisilla alustoilla yhdenkään moduulia ei koota; kriteen rakennus toimii silti normaalisti, mikä helpottaa koko workspaceen leikkaustarkistusta.

## Tiedostorakenne

- `src/lib.rs`: moduulien organisointi ja ominaisuusportit.
- `src/err.rs`: virheen käsittely, signaalikatkaisun uudelleenyritys ja virheellisten argumenttien rakenne.
- `src/aux.rs`: avustavien suorituskiertä rekisteri `AuxList` (alustana `hio_slab::WeakHookList`) ja herätyslistojen palautus.
- `src/guard.rs`: alkuperäisten kuvauksien avustimet `check_raw_fd` ja `set_cloexec`.
- `src/net.rs`: pistorasi osoitteet, nimenhaku, kokonaisluku optiot ja lähetyksen/vastauksen kokoluokat.
- `src/uds.rs`: Unix-domain-pistorasi osoitteet, avaus, sitominen ja jääneiden tiedostojen palautus.
- `src/fs.rs`: POSIX-tiedostojen ja hakemistojen järjestelmäkuulujen avustimet.
- `src/signal.rs`: POSIX-signaalienumeroiden ja signaalilajien kartta, jota backendit ja hio_linux_sys jakavat.
- `src/shm.rs`: `MAP_SHARED`-mappaus ja jakaman muistin kuvauksien rekisteröinti.
- `src/proc.rs`: aliprosessin ympäristön koodaus ja signaalien lähettäminen.

## Käyttö ja rajapinta

Seuraava esimerkki vaatii `net`-ominaisuuden:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Yhteinen koodaus IPv4- ja IPv6-osoitteille; bind, connect ja accept jakavat saman puskin.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Uudelleenyritys, jos järjestelmäkuulu katkaistaan signaalilla; muut virheet palautetaan sellaisenaan.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Hylätty suljetut kuvaukset, jotta -1 ei mene ytimeen。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Pistorasi osoitteet

`SockAddrBuf` sisältää sekä Linuxin kiinteän pituuden osoitteet että Darwinin `sin_len`-etuliitteen; `from_addr`, `as_ptr`, `addr_len` ja `to_addr` kattavat bind, connect, accept ja nimenhaku.

### Järjestelmäkuulujen uudelleenyritys

`retry_eintr` toistaa sulkemiskutsun, kun paluuarvo on `EINTR`; `retry_eintr_size` käsittelee `isize`-arvoa palauttavat järjestelmäkuulut; muut virheet palautetaan heti `IoError`:na; `interrupted` ja `would_block` erottavat uudelleenyrityksen valmiudesta.

### Kuvauksen avustimet

`check_raw_fd` hylkää suljetut kuvaukset ennen ytimelle luovuttamista; `set_cloexec` merkitsee kuvauksen sulkemisvapautettavaksi.

### Heikkojen hookkien rekisteri

`AuxList` käyttää `Weak<dyn AuxDrain>`ia tyhjennyskienten rekisteröintiin; `register` lisää, `reclaim_idle` poistaa kuolleet kohtat kapasiteetin mukaan ja `has_idle_capacity` mahdollistaa tapahtumakiertojen tarkastelun siitä, onko tyhjennys tarpeellinen.
