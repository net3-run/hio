# hio_posix

POSIX zajednička podloga hio runtimea, koja obuhvaća uobičajene Unix mogućnosti koje dijele Linux i macOS backendi: ponovno pokretanje sustavnih poziva, adrese i opcije soketa, Unix domenski soketi, pozivi datotečnog sustava i mapiranje signala. Linux-specifično otkrivanje topologije, signalni motor, preračunavanje direktorija u šarži, izvođenje procesa i praćenje datoteka osigurava [hio_linux_sys](https://docs.rs/hio_linux_sys), prijenosive dijelove mapiranja dijeljene memorije i kodiranja okoliša podprocesija ostavljamo ovdje; blokirajući datotečni bazen i opći datotečni ugovor osigurava [hio_fsblock](https://docs.rs/hio_fsblock).

Petlja spremnosti dva sustavska backenda se razlikuje, ali osnovni sustavni pozivi gotovo su identični. Pripisivanjem ovih koda na jedno mjesto, backendi zadržavaju isključivo vlastiti mehanizam dovršavanja, a razlike u prilagodbi jezgre izražava se ujedničeno putem `cfg` grana.

## Ključne značajke

- Jednokratno kodiranje adrese soketa: `SockAddrBuf` podržava i Linuxove adrese fiksne duljine i Darwinov prefiks `sin_len`, a bind, connect, accept i upit imena dijele isti interfejs.
- Uklanjanje tri kopije Unix domenskog soketa: `SockAddrUn`, `bind_fd` i `reclaim_stale` ujednačeno obrađuju putanje datoteka, Linux apstraktne imenske prostore i otkrivanje ostataka soketa.
- Ujednačeno mapiranje signala: pretvorba između POSIX brojeva signala i `SignalKind` održava se na jednom mjestu. Linuxov `sigaction` procesor, sloti budenja opisa i registar na razini procesa preuzima hio_linux_sys; macOS `kqueue` zadržava vlastiti mehanizam instalacije i proslijeđivanja.
- Prijenosiva dijeljena memorija: `PosixShm` ujednačava `MAP_SHARED` mapiranje, provjeru duljine pozadinskog objekta, preuzimanje i oslobađanje opisa, dok se način stvaranja i dalje osigurava od svakog backend-a.
- Podloga podprocesija: `encode_env_pair` / `build_envp` dovršava kodiranje okoliša prije fork-a ili `posix_spawn`-a, a `proc_kill` ujednačeno isporučuje standardne signale.
- Slabi registar sidri: `AuxList` koristi `WeakHookList` iz [hio_slab](https://docs.rs/hio_slab) za pohranjivanje sidri pražnjenja; svaku rundu živa sidra nadgrađuje na `Rc` i predaje pozivaocu, povratne funkcije izvode se nakon završetka pozajme dopuštajući reulazne petlje, a neaktivna sidra odstranjuju se tijekom istog pražnjenja.

## Upravljanje značajkama

| Ime značajke | Uključi zajedno | Novi kapaciteti                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Zadana prazna značajka | Nijedna | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nijedna | `SockAddrBuf`, `sock_name`, cjelobrojne opcije soketa, neblokirajuća konfiguracija, pomoćno praćenje i eksplicitni `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` i `class_for_hint`                                              |
| `udp`        | `net`    | Opcije primanja klase protoka datagrama                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nijedna | Pomoćni POSIX otvaranje/sinhronizacija/predodjela/preporuka/zaključavanje raspona/veza                                |
| `signal`     | Nijedna | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nijedna | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nijedna | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Ciljevi koji nisu Unix ne kompiliraju nijedan modul, crate se i dalje može normalno izgraditi, što olakšava provjeru isječaka cijelog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i upravljanje značajkama.
- `src/err.rs`: hvatanje pogrešaka, ponovno pokretanje nakon prekid signala i konstruiranje nevaljanih parametara.
- `src/aux.rs`: registar pomoćnih sidri dovršavanja `AuxList` (osnovni sloj je `hio_slab::WeakHookList`) i oporavak liste budenja.
- `src/guard.rs`: pomoćni elementi sirovih opisa `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adrese soketa, upiti imena, cjelobrojne opcije i razredna veličina slanja i primanja.
- `src/uds.rs`: adrese Unix domenskog soketa, otvaranje, vezanje i oporavak preostalih datoteka.
- `src/fs.rs`: pomoćni sustavni pozivi za POSIX datoteke i direktorije.
- `src/signal.rs`: mapiranje POSIX brojeva signala i vrsta signala, zajednički za sve backend-e i hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapiranje i preuzimanje opisa dijeljene memorije.
- `src/proc.rs`: kodiranje okoliša podprocesija i isporuka signala.

## Upotreba i sučelje

Slijedeći primjeri zahtijevaju uključenu značajku `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednokratno kodiranje IPv4 i IPv6 adresa; bind, connect i accept dijele isti međuspremnik.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ponovno pokretanje kada sustavni poziv prekinu signal; ostale greške vraćaju se bez promjena.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odbacivanje zatvorenog opisa kako bi se izbjeglo proslijeđivanje -1 jezgri.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese soketa

`SockAddrBuf` istovremeno prima Linuxove adrese fiksne duljine i Darwinov prefiks `sin_len`; `from_addr`, `as_ptr`, `addr_len` i `to_addr` pokrivaju bind, connect, accept i upit imena.

### Ponovno pokretanje sustavnih poziva

`retry_eintr` ponovno izvršava zatvoren kod kada se vrati `EINTR`, a `retry_eintr_size` obrađuje sustavne pozive koji vraćaju `isize`; ostale greške odmah se vraćaju kao `IoError`, a `interrupted` i `would_block` služe za razlikovanje ponovnog pokretanja od spremnosti.

### Pomoćni elementi opisa

`check_raw_fd` odbacuje zatvorene opise prije nego se prosliježe jezgri, a `set_cloexec` označava opis za oslobađanje pri zatvaranju.

### Slabi registar sidri

`AuxList` upisuje sidra pražnjenja putem `Weak<dyn AuxDrain>`; `register` dodaje, `reclaim_idle` po kapacitetu odstranjuje neaktivne stavke, a `has_idle_capacity` događajnoj petlji omogućuje procjenu treba li izvršiti pražnjenje.
