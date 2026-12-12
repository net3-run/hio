# hio_posix

Themeli i përbashkët POSIX i kohës së ekzekutimit të hio, i cili përmban aftësitë e zakonshme Unix të përbashkuara midis backend-ve Linux dhe macOS: ripërpjekje thirrjesh sisteme, adresa dhe opsione soketesh, soketa në domain Unix, thirrje sisteme të file-ve dhe hartim sinjalesh. Zbulimi i topologjisë, motori i sinjaleve, skanimi në masë i drejtorive, derivimi i proceseve dhe ndjekja e file-ve, të veçanta për Linux, ofrohen nga [hio_linux_sys](https://docs.rs/hio_linux_sys); pjesa e përcjeshme e hartimit të memorisë së përbashkët dhe enkodimit të mjedisit të nënprocesit qendrojnë këtu; puqi i file-ve bllokues dhe kontrata e përgjithshme e file-ve ofrohen nga [hio_fsblock](https://docs.rs/hio_fsblock).

Ciklet e gatishmërisë të dy backend-eve të sistemit nuk janë të njëjta, por thirrjet e nënshtrimit të sistemit janë pothuajse identike. Duke i vendur këto kod në një vend të vetëm, backend-et mbajnë vetëm mekanizmat e tyre të përfundimit, ndërsa dallimet e përshtatjes së bërthamës shprehen në mënyrë të qendërësuar nga degët e `cfg`.

## Karakteristika kryesore

- Kodim i vetëm i adresave të soketeve: `SockAddrBuf` mbështet njëkohësisht adresat me gjatësi fikse të Linux dhe prefiksin `sin_len` të Darwin; bind, connect, accept dhe kërkimet e emrave i përdorin të gjitha.
- Eliminimi i tre kopjeve të soketave në domain Unix: `SockAddrUn`, `bind_fd` dhe `reclaim_stale` trajtojnë në mënyrë të përbashkët shtegjet e file-ve, hapësirat e emrave abstrakte të Linux dhe zbulimin e soketave të mbetura.
- Hartim i përbashkët i sinjaleve: konvertimi midis numrave të sinjaleve POSIX dhe `SignalKind` mbahet në një vend të vetëm. Trajtimi i `sigaction` të Linux, slotet e përshkruesve të zgjimës dhe regjistri në nivel procesi mbahej nga hio_linux_sys; `kqueue` e macOS ruaj mekanizmat e veta për instalim dhe kalim.
- Memori e përbashkët e përcjeshme: `PosixShm` njëeson hartimin e `MAP_SHARED`, validimin e gjatësisë së objekteve të rezervuara, inkorporimin dhe çlirimin e përshkruesve; mënyra e kriimit ofrohet ende nga çdo backend.
- Themeli i nënprocesit: `encode_env_pair` / `build_envp` përfundojnë enkodimin e mjedisit para fork ose `posix_spawn`; `proc_kill` dërgon në mënyrë të përbashkët sinjalet standarde.
- Regjistri i vegjave të dobëta: `AuxList` përdor `WeakHookList` nga [hio_slab](https://docs.rs/hio_slab) për të ruajtur vegjat e zbrazjes; çdo rreth ngre vegjat e gjallë në `Rc` t'ia jep thirrësit; callback-et ekzekutohen pas përfundimit të huaxhes dhe janë të rirekursive, vegjat e vdeka priten gjatë së njëjtë zbrazjes.

## Portat e veçorave

| Emri i veçorisë | Veçorë që aktivizohen | Aftësi të reja |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Veçori default e bosh | Asnjë | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Asnjë | `SockAddrBuf`, `sock_name`, opsione numerike soketesh, konfigurim jo-blokues, ndhjesa për dëgjim dhe `sock_fionread` e eksplcit |
| `tcp` | `net` | `iov_dst` dhe `class_for_hint` |
| `udp` | `net` | Opsione pranimi të klasës së trafikut datagram |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Asnjë | Ndhjesa POSIX: hapje / sinkronizim / paraprëzervim / këshillim / çelës rangor / lidhje |
| `signal` | Asnjë | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Asnjë | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Asnjë | `encode_env_pair`, `build_envp`, `proc_kill` |

Qëllimet jo-Unix nuk kompilon asnjë modul; crate-ja vazhdon të ndërtohet normalisht, duke lehtësuar kontrollin e fiseve në të gjithë hapësirën e punës.

## Vendosja e file-ve

- `src/lib.rs`: organizimi i moduleve dhe portat e veçorave.
- `src/err.rs`: capim gabimesh, ripërpjekje ndërprerjesh sinjalesh dhe ndërtim argumentesh të pavlefshme.
- `src/aux.rs`: regjistri i vegjave të ndihmës së përfundimit `AuxList` (në bazë `hio_slab::WeakHookList`) dhe rikuperimi i listave të zgjimës.
- `src/guard.rs`: ndhjesa përshkruesesh të papërpunuara `check_raw_fd` dhe `set_cloexec`.
- `src/net.rs`: adresa soketesh, kërkime emrash, opsione numerike dhe klasifikim madhësish dërgimi-pranimi.
- `src/uds.rs`: adresa, hapje, lidhje dhe rikuperimi file-ve të mbetur për soketa në domain Unix.
- `src/fs.rs`: ndhjesa thirrjesh sisteme POSIX për file dhe drejtori.
- `src/signal.rs`: hartim midis numrave të sinjaleve POSIX dhe llojeve të sinjaleve, i përdorur nga backend-et dhe hio_linux_sys.
- `src/shm.rs`: hartim `MAP_SHARED` dhe inkorporim i përshkruesve të memorisë së përbashkët.
- `src/proc.rs`: enkodim i mjedisit të nënprocesit dhe dërgim sinjalesh.

## Përdorimi dhe ndërfaqja

Shembulli më poshtë kërkon aktivizimin e veçorisë `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kodim i vetëm i adresave IPv4 dhe IPv6; bind, connect, accept përdorin të njëjtin bufer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ripërpjekje kur thirrja e sistemit ndërprehet nga sinjal; gabimet e tjera kthehen siç janë.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuzon përshkruesit e mbyllur, duke shmangur dhënien e -1 te bërthama.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketesh

`SockAddrBuf` përmban njëkohësisht adresat me gjatësi fikse të Linux dhe prefiksin `sin_len` të Darwin; `from_addr`, `as_ptr`, `addr_len` dhe `to_addr` mbulojnë bind, connect, accept dhe kërkime emrash.

### Ripërpjekje thirrjesh sisteme

`retry_eintr` ekzekuton përsëri kapjen kur kthehet `EINTR`; `retry_eintr_size` trajton thirrjet e sistemit që kthejnë `isize`; gabimet e tjera kthehen menjëherë si `IoError`; `interrupted` dhe `would_block` përdoren për të dalluar ripërpjekjen nga gatishmëria.

### Ndhjesa përshkruesesh

`check_raw_fd` refuzon përshkruesit e mbyllur para dorëzimit te bërthama; `set_cloexec` e shënon përshkruesin si lëshohet-nga-mbyllja.

### Regjistri i vegjave të dobëta

`AuxList` regjistron vegjat e zbrazjes me `Weak<dyn AuxDrain>`; `register` shton, `reclaim_idle` pret elementët e vdekat sipas kapacitetit, `has_idle_capacity` i jep cikleve të ngjarjeve vendim se nëse nevojitet zbrazje.
