# hio_posix

Zajednička POSIX baza za hio runtime; obuhvata opšte Unix sposobnosti koje dele Linux i macOS backendi: ponavljanje sistemskih poziva, adrese i opcije soketa, Unix domain soketi, pozivi datotečnog sistema i mapiranje signala. Isključivo Linux funkcionalnosti — otkrivanje topologije, signalni engine, skupinsko skeniranje direktorijuma, izvođenje procesa i praćenje datoteka — obezbeđuje [hio_linux_sys](https://docs.rs/hio_linux_sys); prenosivi delovi mapiranja deljene memorije i kodiranja okruženja podprocesima ostaju ovde; blokujajući pool datoteka i opšti ugovor za datoteke obezbeđuje [hio_fsblock](https://docs.rs/hio_fsblock).

Petlja spremnosti dva backenda razlikuje se, ali osnovni sistemski pozivi su gotovo identični. Stavljanjem ovih kôda na jednom mestu, backendi zadržavaju samo svoje mehanizme završavanja, a razlike u adaptaciji jezgra centralizovano se izražavaju kroz `cfg` grane.

## Ključne karakteristike

- Jednostruko kodiranje adresa soketa: `SockAddrBuf` podržava i Linux adrese fiksne dužine i Darwin `sin_len` prefiks; bind, connect, accept i upit imena dele isti buffer.
- Eliminisanje tri kopije Unix domain soketa: `SockAddrUn`, `bind_fd` i `reclaim_stale` jedinstveno obrađuju putanje datoteka, Linux apstraktni namespace i detekciju preostalih soketa.
- Unifikovano mapiranje signala: konverzija između POSIX broja signala i `SignalKind` održava se na jednom mestu. Linux `sigaction` procesori, slotovi za opise budnjenja i procesni registar nosi hio_linux_sys; macOS `kqueue` zadržava sopstvene mehanizme instaliranja i prosleđivanja.
- Prenosiva deljena memorija: `PosixShm` unifikuje `MAP_SHARED` mapiranje, proveru dužine pozadinskog objekta, preuzimanje i oslobađanje deskriptora; način stvaranja i dalje obezbeđuju backendi.
- Osnova za podprocese: `encode_env_pair` / `build_envp` završava kodiranje okruženja pre fork ili `posix_spawn`; `proc_kill` jedinstveno dostavlja standardne signale.
- Registar slabih hakova: `AuxList` koristi `WeakHookList` iz [hio_slab](https://docs.rs/hio_slab) za čuvanje hakova za praznjenje; svake rundu žive hakove unajmi u `Rc` i preda pozivaocu; callback se pokreće nakon završetka pozajmice, dopušta ponovni ulazak u petlju, a mrtvi hakovi se isecaju u istom ciklusu praznjenja.

## Kontrole feature-a

| Feature | Omogući zajedno | Nove sposobnosti |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Podrazumevan prazan feature | Nijedan | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Nijedan | `SockAddrBuf`, `sock_name`, celobrojne opcije soketa, podesavanje neblokiranja, pomoć za listen i eksplicitni `sock_fionread` |
| `tcp` | `net` | `iov_dst` i `class_for_hint` |
| `udp` | `net` | Opcije primanja klasa prometnih tokova datagrama |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Nijedan | Pomoć za POSIX otvaranje/sinhronizaciju/prealokaciju/savet/rang-branje/linkovanje |
| `signal` | Nijedan | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Nijedan | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Nijedan | `encode_env_pair`, `build_envp`, `proc_kill` |

Na ne-Unix ciljevima ne prevodi se nijedan modul, ali crate se i dalje normalno izgrađuje, što olakšava prosekiranje celog workspace-a.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i kontrole feature-a.
- `src/err.rs`: hvatanje grešaka, ponavljanje kod prekida signala i konstrukcija nevažećeg parametra.
- `src/aux.rs`: registar pomoćnih hakova za završavanje `AuxList` (osnovan na `hio_slab::WeakHookList`) i prikupljanje liste budnjenja.
- `src/guard.rs`: pomoć za sirove deskriptore `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adrese soketa, upit imena, celobrojne opcije i klasifikacija dimenzija slanja/prijema.
- `src/uds.rs`: adrese Unix domain soketa, otvaranje, vezivanje i prikupljanje preostalih datoteka.
- `src/fs.rs`: pomoć za POSIX sistemske pozive za datoteke i direktorijume.
- `src/signal.rs`: mapiranje POSIX brojeva signala i vrsta signala, zajednički za sve backendе i hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapiranje i preuzimanje deskriptora deljene memorije.
- `src/proc.rs`: kodiranje okruženja podprocesima i dostava signala.

## Upotreba i interfejs

Sledeći primer zahteva aktiviran `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednostruko kodiranje IPv4 i IPv6 adresa; bind, connect i accept dele isti buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistemske pozive prekinute signalom ponovo pokreće, ostale greške vraća ne promenjene.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odbija zatvorene deskriptore, izbegavajući da -1 stigne do jezgra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese soketa

`SockAddrBuf` istovremeno prima Linux adrese fiksne dužine i Darwin `sin_len` prefiks; `from_addr`, `as_ptr`, `addr_len` i `to_addr` pokrivaju bind, connect, accept i upit imena.

### Ponavljanje sistemskih poziva

`retry_eintr` ponovo pokreće closure kada se vrati `EINTR`; `retry_eintr_size` obrađuje sistemske pozive koji vraćaju `isize`; ostale greške se odmah vraćaju kao `IoError`, dok `interrupted` i `would_block` služe za razlikovanje ponavljanja od spremnosti.

### Pomoć za deskriptore

`check_raw_fd` odbija zatvorene deskriptore pre predaje jezgru; `set_cloexec` označava deskriptor da se oslobodi pri zatvaranju.

### Registar slabih hakova

`AuxList` registruje hakove za praznjenje preko `Weak<dyn AuxDrain>`; `register` dodaje, `reclaim_idle` iseče mrtve stavke po kapacitetu, `has_idle_capacity` služi petlji događaja da proceni da li je potrebno praznjenje.
