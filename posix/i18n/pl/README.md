# hio_posix

Współdzielona podstawa POSIX dla runtime'u hio, gromadząca podstawowe funkcje Unix wspólne dla backendów Linux i macOS: ponawianie wywołań systemowych, adresy i opcje gniazd, gniazda domeny Unix, wywołania systemowe systemu plików oraz mapowanie sygnałów. Właściwe wyłącznie dla Linuxu wykrywanie topologii, silnik sygnałów, wsadowe skanowanie katalogów, wyprowadzanie procesów i monitorowanie plików są dostarczane przez [hio_linux_sys](https://docs.rs/hio_linux_sys); przenośna część mapowania pamięci współdzielonej oraz kodowania środowiska podprocesów pozostaje tutaj; blokująca pula plików i ogólny kontrakt operacji na plikach są dostarczane przez [hio_fsblock](https://docs.rs/hio_fsblock).

Pętle gotowości dwóch backendów systemowych różnią się, lecz leżące pod spodem wywołania systemowe są niemal identyczne. Przeniesienie tego kodu w jedno miejsce sprawia, że każdy backend zachowuje jedynie własny mechanizm sygnalizacji ukończenia, a różnice w adaptacji do jądra są centralnie wyrażone przez gałęzie `cfg`.

## Główne cechy

- Jedno kodowanie adresu gniazda: `SockAddrBuf` obsługuje jednocześnie stałodługościowe adresy w Linuxie i prefiks `sin_len` w Darwinie; wspólne dla operacji bind, connect, accept oraz zapytań o nazwę.
- Eliminacja trzech kopii kodu gniazd domeny Unix: `SockAddrUn`, `bind_fd` i `reclaim_stale` jednolicie obsługują ścieżki plików, abstrakcyjną przestrzeń nazw Linuxa oraz wykrywanie przestarzałych gniazd.
- Zjednostczona mapa sygnałów: konwersja między numerami sygnałów POSIX a `SignalKind` jest utrzymywana w jednym miejscu. Procesory `sigaction` Linuxa, sloty deskryptorów wybudzania oraz rejestr na poziomie procesu są przenoszone przez hio_linux_sys; `kqueue` macOS zachowuje własny mechanizm instalacji i przekazywania.
- Przenośna pamięć współdzielona: `PosixShm` jednolicie obsługuje mapowanie `MAP_SHARED`, weryfikację długości obiektu zapasowego, przejęcie i uwalnianie deskryptorów; sposób tworzenia pozostaje po stronie poszczególnych backendów.
- Podstawa podprocesów: `encode_env_pair` / `build_envp` kończy kodowanie środowiska przed fork lub `posix_spawn`; `proc_kill` jednolicie dostarcza standardowe sygnały.
- Rejestr słabych haka: `AuxList` wykorzystuje `WeakHookList` z [hio_slab](https://docs.rs/hio_slab) do przechowywania haków opróżniania; w każdej rundzie aktywne haki są uaktualniane do `Rc` i przekazywane wywołującemu; wywołania zwrotne wykonują się po zakończeniu wypożyczenia i mogą ponownie wejść do pętli, a nieaktywne haki są przycinane w tym samym cyklu opróżniania.

## Bramki cech

| Nazwa cechy       | Włączane łącznie | Nowe możliwości                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Domyślna pusta cecha   | Brak       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Brak       | `SockAddrBuf`, `sock_name`, opcje gniazd całkowite, konfiguracja nieblokująca, pomocnicze operacje nasłuchiwania oraz jawne `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` oraz `class_for_hint`                                              |
| `udp`        | `net`    | opcja odbierania klasy przepływu datagramów                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Brak       | pomocnicze operacje POSIX: otwieranie / synchronizacja / prealokacja / sugestie / blokady zakresowe / dowiązywanie                                |
| `signal`     | Brak       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Brak       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Brak       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Na celach innych niż Unix nie kompiluje się żadnych modułów; crate można nadal poprawnie zbudować, co ułatwia kontrolę przekrojów funkcji w całym obszarze roboczym.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramkowanie cech.
- `src/err.rs`: przechwytywanie błędów, ponawianie po przerwaniu sygnałem oraz konstruowanie błędów nieprawidłowych parametrów.
- `src/aux.rs`: rejestr haka pomocniczego ukończenia `AuxList` (oparty na `hio_slab::WeakHookList`) oraz odzyskiwanie listy wybudzania.
- `src/guard.rs`: pomocnicze operacje na surowych deskryptorach `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adresy gniazd, zapytania o nazwę, opcje całkowite i kategoryzacja rozmiarów wysyłki/odbioru.
- `src/uds.rs`: adresy gniazd domeny Unix, otwieranie, wiązanie i odzyskiwanie pozostałych plików.
- `src/fs.rs`: pomocnicze wywołania systemowe plików i katalogów POSIX.
- `src/signal.rs`: mapowanie numerów sygnałów POSIX na rodzaje sygnałów, współdzielone przez wszystkie backendy i hio_linux_sys.
- `src/shm.rs`: mapowanie `MAP_SHARED` oraz przejmowanie deskryptorów pamięci współdzielonej.
- `src/proc.rs`: kodowanie środowiska podprocesów i dostarczanie sygnałów.

## Użycie i interfejs

Poniższy przykład wymaga włączenia cechy `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jedno kodowanie adresów IPv4 i IPv6; bind, connect i accept współdzielą ten sam bufor.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ponawia wywołanie systemowe, gdy zostanie przerwane sygnałem; inne błędy zwracane są bez zmian.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odrzuca zamknięte deskryptory, unikając przekazywania -1 do jądra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adres gniazda

`SockAddrBuf` mieści jednocześnie stałodługościowe adresy Linuxa i prefiks `sin_len` Darwina; `from_addr`, `as_ptr`, `addr_len` i `to_addr` obejmują operacje bind, connect, accept oraz zapytania o nazwę.

### Ponawianie wywołań systemowych

`retry_eintr` ponownie wykonuje funkcję zamkniętą przy zwróconym `EINTR`; `retry_eintr_size` obsługuje wywołania systemowe zwracające `isize`; inne błędy są natychmiast zwracane jako `IoError`, a `interrupted` i `would_block` służą do rozróżnienia ponowienia od gotowości.

### Pomoc deskryptorów

`check_raw_fd` odrzuca zamknięte deskryptory przed przekazaniem do jądra; `set_cloexec` oznacza deskryptor jako zwalniany przy zamknięciu procesu.

### Rejestr słabych haka

`AuxList` rejestruje haki opróżniania za pomocą `Weak<dyn AuxDrain>`; `register` dodaje, `reclaim_idle` przycina nieaktywne pozycje zgodnie z pojemnością, a `has_idle_capacity` pozwala pętli zdarzeń ocenić, czy jest potrzebne opróżnianie.
