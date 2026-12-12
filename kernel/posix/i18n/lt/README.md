# hio_posix

hio vykdomosios aplinkos POSIX bendrasis pagrindas, kuriame kaupiamos Linux ir macOS backendams bendros paprastosios Unix galimybės: sistemos iškvietimų pakartojimas, lizdų adresai ir parinktys, Unix domenų lizdai, failų sistemos iškvietimai ir signalų atvaizdavimas. Tik Linux skirtas topologijos aptikimas, signalų variklis, masinis katalogų nuskaitymas, procesų generavimas ir failų stebėjimas teikiami per [hio_linux_sys](https://docs.rs/hio_linux_sys), bendrojo atminio atvaizdavimo ir dukros proceso aplinkos kodavimo portuojamosios dalys lieka čia; blokuojantis failų baseinas ir bendrasis failų sutarties aprašymas teikiami per [hio_fsblock](https://docs.rs/hio_fsblock).

Abiejų sistemos backendų pasirengimo ciklai skiriasi, bet apatiniai sistemos iškvietimai beveik identiški. Šį kodą suskeliame vienoje vietoje, backendai laiko tik savo užbaigimo mechanizmus, o branduolio adaptacijos skirtumus centruotai reiškia `cfg` šakos.

## Pagrindinės savybės

- Vieno kartų lizdo adreso kodavimas: `SockAddrBuf` vienu metu palaiko Linux fikso ilgio adresus ir Darwin `sin_len` prefiksą; bind, connect, accept ir pavadinimo užlausos juos pasidalija.
- Šalina tris Unix domenų lizdų kopijas: `SockAddrUn`, `bind_fd`, `reclaim_stale` vieningai tvarko failo kelius, Linux abstrakčių pavadinimų erdves ir likusio lizdo aptikimą.
- Bendras signalų atvaizdavimas: POSIX signalų numerių ir `SignalKind` konversija palaikoma vienoje vietoje. Linux `sigaction` apdorotojai, pabudimo deskriptoriaus vietos ir procesų registras nešami per hio_linux_sys; macOS `kqueue` laiko savo diegimo ir perdavimo mechanizmus.
- Portuojama bendroji atmintis: `PosixShm` vieningai valdo `MAP_SHARED` atvaizdavimą, rezervinio objekto ilgio patikrinimą, descriptorių perėmimą ir atlaisvinimą; sukūrimo būdą vis tiek teikia kiekvienas backendas.
- Dukros proceso pagrindas: `encode_env_pair` / `build_envp` prieš fork arba `posix_spawn` užbaigia aplinkos kodavimą, `proc_kill` vieningai perduoda standartinius signalus.
- Silpnas pakabų registras: `AuxList` per [hio_slab](https://docs.rs/hio_slab) `WeakHookList` saugo ištuštinimo pakabas, kiekviename rate gyvas pakabas pakelia į `Rc` ir perduoda iškvietėjui; pakartojimai paleidžiami po skolos pabaigos, leidžiamas pakartojamasis ciklas, mirusios pakabas iškertamos to paties ištuštinimo metu.

## Funkcijų valdymas

| Funkcijos pavadinimas | Kartu įjungta | Naujos galimybės |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Numatytoji tuščia funkcija | Nieko | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Nieko | `SockAddrBuf`, `sock_name`, skaitmeniniai lizdo parinktys, neblokavimo konfigūracija, klausymo pagalba ir aiškus `sock_fionread` |
| `tcp` | `net` | `iov_dst` ir `class_for_hint` |
| `udp` | `net` | Duktakinių srauto kategorijos priėmimo parinktys |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Nieko | POSIX atidarymo / sinchronizavimo / išankstinio priskyrimo / pasiūlymo / intervalo raktų / nuorodų pagalba |
| `signal` | Nieko | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Nieko | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Nieko | `encode_env_pair`, `build_envp`, `proc_kill` |

Ne-Unix tikslams nei vienas modulis nekompiliuojamas, crate vis tiek sėkmingai pastatoma, palengvina visos darbo erdvės pjūvio patikrinimą.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas ir funkcijų valdymas.
- `src/err.rs`: klaidų gaudymas, signalo nutraukimo pakartojimas ir netinkamų parametrų konstravimas.
- `src/aux.rs`: papildomo užbaigimo pakabų registras `AuxList` (apatinis lygis – `hio_slab::WeakHookList`) ir pabudimo sąrašo atgavimas.
- `src/guard.rs`: žiedo deskriptoriaus pagalba `check_raw_fd` ir `set_cloexec`.
- `src/net.rs`: lizdo adresai, pavadinimo užlausos, skaitmeninės parinktys ir siuntimo/gavimo dydžių klasifikacija.
- `src/uds.rs`: Unix domenų lizdų adresai, atidarymas, prisijungimas ir likusio failo atgavimas.
- `src/fs.rs`: POSIX failų ir katalogų sistemos iškvietimų pagalba.
- `src/signal.rs`: POSIX signalų numerių ir signalų rūšių atvaizdavimas, skirtas bendram naudojimui backendams ir hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` atvaizdavimas ir bendrojo atminio deskriptorių perėmimas.
- `src/proc.rs`: dukros proceso aplinkos kodavimas ir signalų perdavimas.

## Naudojimas ir sąsaja

Toliau pateikiami pavyzdžiai reikalauja įjungto `net` funkcijos:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Vieno kartų IPv4 ir IPv6 adresų kodavimas, bind, connect, accept dalijasi tuo pačiu buferiu.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kai sistemos iškvietimas nutraukiamas signalu, jis pakartojamas; kitos klaidos grąžinamos be pakeitimų.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Atmetamas jau uždarytas deskriptorius, kad -1 nebūtų perduotas branduoliui.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Lizdo adresas

`SockAddrBuf` vienu metu talpina Linux fikso ilgio adresus ir Darwin `sin_len` prefiksą; `from_addr`, `as_ptr`, `addr_len` ir `to_addr` apima bind, connect, accept ir pavadinimo užlausas.

### Sistemos iškvietimų pakartojimas

`retry_eintr` grįžus `EINTR` pakartotinai paleidžia uždarymą, `retry_eintr_size` tvarko sistemos iškvietimus, grąžinančius `isize`; kitos klaidos立biau grąžinamos kaip `IoError`, o `interrupted` ir `would_block` naudojami skirti pakartojimą nuo pasirengimo.

### Deskriptorių pagalba

`check_raw_fd` prieš perduodant branduoliui atmeta jau uždarytus deskriptorius, `set_cloexec` žymima deskriptorių kaip uždarymo-atliejamas.

### Silpnas pakabų registras

`AuxList` per `Weak<dyn AuxDrain>` registruoja ištuštinimo pakabas; `register` įtraukia, `reclaim_idle` pagal talpą iškiauna mirusias įrašus, o `has_idle_capacity` leidžia įvykių ciklui spręsti, ar reikia ištuštinti.
