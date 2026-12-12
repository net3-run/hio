# hio_posix

Baza POSIX comună a runtime-ului hio, care adăpostește capabilitățile Unix obișnuite partajate de backend-urile Linux și macOS: reîncercarea apelurilor de sistem, adresele și opțiunile de socket, socket-urile de domeniu Unix, apelurile de sistem de fișiere și maparea semnalelor. Explorarea topologică specifică Linux, motorul de semnale, scanarea pe lot a directorilor, generarea de procese și monitorizarea fișierelor sunt oferite de [hio_linux_sys](https://docs.rs/hio_linux_sys); porțiunile portabile ale mapării memoriei partajate și a codării mediului de subproces rămân aici; piscina de fișiere blocante și contractul general de fișiere sunt oferite de [hio_fsblock](https://docs.rs/hio_fsblock).

Ciclurile de pregătire ale celor două backend-uri de sistem sunt diferite, dar apelurile de sistem de bază sunt aproape identice. Păstrând aceste coduri într-un singur loc, backend-urile își păstrează doar propriile mecanisme de finalizare, iar diferențele de adaptare la nucleu sunt exprimate centralizat prin ramurile `cfg`.

## Caracteristici principale

- Codificare unică a adreselor de socket: `SockAddrBuf` suportă atât adresele de lungime fixă Linux, cât și prefixul `sin_len` Darwin, fiind partajată de bind, connect, accept și consultarea numelui.
- Elimină trei replici ale codului pentru socket-uri de domeniu Unix: `SockAddrUn`, `bind_fd` și `reclaim_stale` tratează uniform căile de fișiere, spațiul numit abstract Linux și detectarea socket-urilor reziduale.
- Mapare unificată de semnale: conversia dintre numerele de semnale POSIX și `SignalKind` este menținută într-un singur loc. Procesorul `sigaction` Linux, sloturile de descriptor de trezire și registrul la nivel de proces sunt purtate de hio_linux_sys; `kqueue` macOS-ului își păstrează propriul mecanism de instalare și livrare.
- Memorie partajată portabilă: `PosixShm` unifică maparea `MAP_SHARED`, validarea lungiei obiectului de sprijin, adoptarea și eliberarea descriptorilor; metoda de creare este încă oferită de fiecare backend.
- Bază pentru subproces: `encode_env_pair` / `build_envp` finalizează codarea mediului înainte de fork sau `posix_spawn`, iar `proc_kill` livrează uniform semnalele standard.
- Registru de hook-uri slabe: `AuxList` folosește `WeakHookList` din [hio_slab](https://docs.rs/hio_slab) pentru a stoca hook-urile de evacuare, promovând în fiecare rundă hook-urile vii la `Rc` și oferindu-le apelantului; callback-urile se execută după încheierea împrumutului, permițând bucle reintrante, iar hook-urile moarte sunt decimate la aceeași evacuare.

## Porți de funcții

| Nume funcție      | Pornește concomitent | Capacitate nouă                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Funcție implicită vidă | Nimic    | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nimic    | `SockAddrBuf`, `sock_name`, opțiuni întregi de socket, configurare neblocantă, helper de ascultare și `sock_fionread` explicit |
| `tcp`        | `net`    | `iov_dst` și `class_for_hint`                                              |
| `udp`        | `net`    | opțiuni de primire a clasei de trafic datagramă                             |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nimic    | helper POSIX pentru deschidere / sincronizare / prealocare / indicație / blocaj de interval / legătură |
| `signal`     | Nimic    | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nimic    | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nimic    | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Țintele non-Unix nu compilează niciun modul; crate-ul se poate construi în continuare normal, facilitând verificarea pe felii a întregului workspace.

## Structura fișierelor

- `src/lib.rs`: organizarea modulilor și porțile de funcții.
- `src/err.rs`: capturarea erorilor, reîncercarea la întrerupere prin semnal și construirea argumentelor nevalide.
- `src/aux.rs`: registrul de hook-uri de finalizare auxiliare `AuxList` (suportat de `hio_slab::WeakHookList`) și recuperarea listei de trezire.
- `src/guard.rs`: helper pentru descriptori brute `check_raw_fd` și `set_cloexec`.
- `src/net.rs`: adrese de socket, consultarea numelui, opțiuni întregi și ierarhizarea dimensiunilor de trimitere/primire.
- `src/uds.rs`: adresa de socket de domeniu Unix, deschidere, legare și recuperarea fișierelor reziduale.
- `src/fs.rs`: helper pentru apeluri de sistem POSIX pe fișiere și directoare.
- `src/signal.rs`: maparea dintre numerele de semnale POSIX și specia semnalului, partajată de fiecare backend și hio_linux_sys.
- `src/shm.rs`: maparea `MAP_SHARED` și adoptarea descriptorilor de memorie partajată.
- `src/proc.rs`: codarea mediului de subproces și livrarea semnalelor.

## Utilizare și interfață

Următorul exemplu necesită activarea funcției `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificare unică a adreselor IPv4 și IPv6; bind, connect, accept partajând același buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Reîncercare când apelul de sistem este întrerupt de un semnal; celelalte erori se returnează neschimbate.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuză descriptorii deja închisi, evitând transmiterea lui -1 către nucleu.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese de socket

`SockAddrBuf` adăpostește simultan adresele de lungime fixă Linux și prefixul `sin_len` Darwin; `from_addr`, `as_ptr`, `addr_len` și `to_addr` acoperă bind, connect, accept și consultarea numelui.

### Reîncercarea apelurilor de sistem

`retry_eintr` reexecutează închisoarea la returnarea `EINTR`; `retry_eintr_size` tratează apelurile de sistem care returnează `isize`; celelalte erori sunt returnate imediat ca `IoError`, iar `interrupted` și `would_block` distingu reîncercarea de stare de pregătire.

### Helper pentru descriptori

`check_raw_fd` refuză descriptorii deja închisi înainte de a-i preda nucleului; `set_cloexec` marchează descriptorul ca închis-la-execuție.

### Registrul de hook-uri slabe

`AuxList` înregistrează hook-urile de evacuare ca `Weak<dyn AuxDrain>`; `register` adaugă, `reclaim_idle` decimează elementele moarte în funcție de capacitate, iar `has_idle_capacity` permite buclei de evenimente să determine dacă este necesară evacuarea.
