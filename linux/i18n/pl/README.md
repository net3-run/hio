[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux dla runtime'u hio, zaimplementowany bezpośrednio na surowym interfejsie jądra `io_uring`, dostarczający pętli wykonawczej na pojedynczym rdzeniu: wykrywanie topologii, hybrydowe budzenie, sloty plików o stałym rozmiarze, TCP, TLS jądra, partię i agregację segmentów UDP, gniazda domeny Unix oraz prymitywy asynchroniczne plików.

Żądania typu completion typu jądro przytrzymują bufor i stan deskryptora do momentu powrotu, a zwykłe wątki systemowe nie należą do żadnego ringa. `hio_linux` przypina instancję ringa, sloty in-flight i pulę buforów do jednego rdzenia roboczego, udostępniając międzywątkowo wyłącznie uchwyt budzenia `LinuxWake`; budzenie woli współdzieloną atomową flagę przebudzenia, a rdzenie robocze w tym samym procesie mogą bezpośrednio dostarczać zdarzenia ukończenia przez ring wiadomości.

## Kluczowe cechy

- Interfejs jądra bez obudowy: wpisy kolejki wysyłki, kolejki ukończenia i współdzielona głowa ringa są odwzorowane bajt w bajt zgodnie z ABI jądra, weryfikowane asercjami rozmiaru i przesunięcia w czasie kompilacji, bez bibliotek obudowywanych przez stronę trzecią.
- Progresywna negocjacja funkcji: inicjalizacja ringa cofa flagi `EINVAL` w zależności od poziomu wsparcia wersji jądra; detekcja kodów operacji i rejestracja deskryptorów ringa są włączane best-effort, a przy braku wsparcia cofają się do ścieżki uniwersalnej。
- Hybrydowe budzenie międzyrdzeniowe: `LinuxWake` przechowuje flagę przebudzenia, `eventfd` i deskryptor docelowego ringa; gdy docelowy rdzeń nie śpi, nie jest wywoływany system call; między rdzeniami roboczymi woli dostawę zero-handle przez `IORING_OP_MSG_RING`, a zwykłe wątki cofają się do `eventfd`。
- Asynchroniczne anulowanie i odzyskiwanie osieroconych zasobów: `OpFuture` w stanie in-flight po odrzuceniu przekazuje własność bufora do kontekstu slotu i ustawia asynchroniczne anulowanie w kolejce; po opóźnionym powrocie jądra uwalnia bufor, wypożyczony blok ringu buforów lub nowo otrzymany deskryptor。
- Pojedyncze przesłanie z oczekiwaniem: odpytywanie zdarzenia wybudzenia i przesłanie zgromadzonych operacji trafiają do jądra w ramach jednego wywołania `submit_and_wait(1, ...)`, więc cykl oczekiwania nie wymaga już dodatkowego wywołania systemowego do przesłania operacji.
- Ponowne wykorzystywanie buforów tymczasowych: otwieranie plików przy użyciu krótkich ścieżek i niewielkie operacje typu scatter-gather współdzielą pulę `ScratchPool` w sterowniku; bufory ścieżek i tablice `iovec` są ponownie wykorzystywane w kolejnych turach, a w czasie bezczynności ich odzyskiwanie jest ograniczane zgodnie z limitem retencji.
- Jednokrotne wyszukiwanie slotu: zdarzenie zakończenia jednym wywołaniem `get_checked_mut` jednocześnie sprawdza generację i pobiera slot; zakończenia zwolnionych lub nieaktualnych operacji są bezpośrednio odrzucane, bez ponownego przeszukiwania tabeli.
- Synchroniczna destrukcja: `LinuxFile` i `LinuxSock` współdzielą jednowątkowy `Rc<OwnedFd>`, a każda operacja w toku przechowuje własny klon; `Drop`, korzystając z domyślnych metod `file_drop` / `sock_drop`, anuluje operację i bezpiecznie zwalnia zasób w wątku wywołującym, bez kolejkowania zadań.
- Warunkowe odzyskiwanie zasobów w czasie bezczynności: `has_dirty_reclaim` jest ustawiana tylko wtedy, gdy w alokatorze slab znajdują się strony nadające się do odzyskania, zarejestrowano hak odzyskiwania lub bufor tymczasowy przekracza limit retencji; dzięki temu pętla bezczynności może blokować się bezterminowo, nie wykonując pustych obrotów.
- Ortogonalne slice'y funkcji: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` są niezależnie gate'owane w kompilacji; cele inne niż Linux nadal kompilują poprawnie, eksportując wyłącznie `LinuxError`。

## Gateowanie funkcji

| Nazwa funkcji          | Aktywuje łącznie    | Nowe możliwości                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Domyślna pusta funkcja | Brak                | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                     |
| `net`                  | Brak                | Rzadka tabela slotów plików o stałym rozmiarze, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                            |
| `tcp`                  | `net`               | Implementacja `TcpDriver`, hostowane odbieranie pakietów ringu buforów (z uzupełnianiem `ENOBUFS`) i zero-copy fallback zapisu `SEND_ZC` |
| `ktls`                 | Brak (wymaga `tcp`) | Instalacja kluczy `SOL_TLS` / `TCP_ULP` i `AsKtlsFd`                                                                                     |
| `udp`                  | `net`               | Implementacja `UdpDriver`, partia 64 pakietów do nadawania/odbioru, agregacja segmentów GSO/GRO i nieblokująca szybka ścieżka burstów    |
| `uds`                  | `net`               | Implementacja `UdsDriver`, asynchroniczne łączenie i nadawanie/odbieranie przez gniazda `AF_UNIX` (ścieżka i abstrakcja)                 |
| `fs`                   | Brak                | `LinuxFile`, `FsDriver` odczyt/zapis w stałej pozycji, `O_DIRECT`, `fsync`/`fdatasync`, prealokacja i zarządzanie katalogami             |

Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` dodatkowo implementuje `SendFileDriver`, wykonując zero-copy transfer z pliku do gniazda przez `splice` z wykorzystaniem puli pipe'ów.

## Układ plików

- `src/lib.rs`: organizacja modułów, gateowanie funkcji i publiczne eksporty z korzenia crate.
- `src/error.rs`: `LinuxError` i konwersja do `io::Error`.
- `src/topo.rs`: analiza topologii `LinuxTopo` (zgodna z kwotami cgroup/cpuset) i `LinuxClock`.
- `src/uring/abi.rs`: struktury jądra `io_uring`, stałe, `op_code` i obudowa wywołań systemowych.
- `src/uring/ring.rs`: mapowanie pamięci ring, postęp kursorów wysyłki i ukończenia.
- `src/uring/mod.rs`: implementacja pętli zdarzeń `LinuxPlatform` i `LinuxDriver`.
- `src/wake.rs`: atomowa flaga przebudzenia, `eventfd` i implementacja budzenia przez ring wiadomości `LinuxWake`.
- `src/cancel.rs`: maszyna stanów anulowania i odzyskiwania `UringOp`, `OpFuture` oraz prymitywy timeoutów.
- `src/net.rs`: rzadkie sloty plików o stałym rozmiarze, `LinuxSock`, `UnboundSock`, `LinuxBufPool` i `NetDriver`.
- `src/bufring.rs`: zarejestrowany w jądrze ring buforów `PbufRing` i odzyskiwanie slotów.
- `src/tcp.rs`: `TcpDriver`, wektorowe nadawanie/odbieranie i nawiązywanie połączenia `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: hostowane odbieranie pakietów, samonaprawa `ENOBUFS` ringu buforów i zero-copy wysyłanie `SEND_ZC`.
- `src/ktls.rs`: struktury kluczy `SOL_TLS` i `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kodowanie/dekodowanie komunikatów kontrolnych GSO/GRO i automatyczny fallback dla niedostępnych jąder.
- `src/uds.rs`: `UdsDriver` i odzyskiwanie deskryptorów odbioru osieroconych połączeń.
- `src/fs.rs`: `LinuxFile` i pełen zestaw asynchronicznych prymitywów plików, katalogów i synchronizacji `FsDriver`.
- `src/splice.rs`: zarządzanie pulą pipe'ów i `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstracja budzenia międzywłókien, asynchronicznej operacji noop i zwracania buforów po przekroczeniu limitu czasu.

## Użycie i interfejs

Poniższy kompletny, działający przykład odpowiada `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Podstawowy driver i międzyrdzeniowe budzenie

- `LinuxPlatform` implementuje `Platform`, tworząc przez `new_driver` powiązany z bieżącym wątkiem `Rc<LinuxDriver>` oraz przekazywalny między wątkami `LinuxWake`.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), a także udostępnia `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` oraz metody do odczytu stanu (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementuje `RemoteWake`; `wake` służy zwykłym wątkom, a `wake_from_core` w wątku wywołującym trzymającym sterownik woli bezpośrednią dostawę przez ring wiadomości.
- `op_code` udostępnia stałe kodów operacji `io_uring` używane przez wewnętrzne sondy.

### Wykrywanie topologii i zegar

- `LinuxTopo` implementuje `Topology`, odczytując CPU systemu, węzły NUMA, grupy hyperthreadingu oraz ograniczenia cpuset/cgroup i zapewniając wiązanie afinicji rdzeni.
- `LinuxClock` implementuje `Clock`; `mono_now_ns` zwraca monotoniczny znacznik czasu w nanosekundach.
- `platform::IS_NATIVE` wskazuje, czy bieżący build jest skierowany na platformę Linux.

### Uniwersalne gniazda i tabela plików o stałym rozmiarze

Wymaga włączenia funkcji `net`.

- `UnboundSock` encapsuluje deskryptor gniazda nieprzypisany do konkretnego ringa `io_uring` (implementuje `AsRawFd` i `AsFd`; `domain` / `sock_type` ujawniają rodzinę protokołu i typ), który można przenieść do docelowego rdzenia przez `sock_adopt`.
- `LinuxSock` ma opcjonalny indeks slotu pliku o stałym rozmiarze (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); przy niszczeniu własności automatycznie odrejestrowuje slot i zamyka deskryptor.
- `LinuxBufPool` i `LinuxManagedBuf` zapewniają buforzowanie odbioru zarządzane przez arenę stron; wspierają rejestrację ringu buforów jądra (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementuje `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, domyślną metodę `sock_drop`), a także udostępnia metody obserwacji tablicy stałych plików i interfejs odpytywania (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Transmisja TCP i szyfrowanie jądra

- Po włączeniu funkcji `tcp`, `LinuxDriver` implementuje `TcpDriver`, obejmując `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (wspiera nawiązywanie TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Przy jednoczesnym włączeniu `tcp` i `ktls` eksportowane są `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, stałe `TLS_CIPHER_*` oraz struktury serii `TlsCryptoInfo`; `LinuxSock` udostępnia `AsKtlsFd` do wstrzykiwania kluczy nadawania/odbioru do jądra.

### Partia UDP i agregacja segmentów

Wymaga włączenia funkcji `udp`.

- `LinuxDriver` implementuje `UdpDriver`, obejmując konfigurację synchroniczną (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroniczne nadawanie/odbieranie pojedynczych pakietów i partii (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz nieblokujące szybkie ścieżki (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit partii to 64 datagramy; limit payloadu pojedynczego pakietu GSO zbiega do 65507 bajtów dla IPv4 / 65487 bajtów dla natywnego IPv6 (`gso_max_seg` zwraca 1 po nieudanej sondzie lub degradacji); gdy jądro nie wspiera `UDP_SEGMENT` lub zgłasza błąd przekroczenia limitu, automatycznie wykonuje podział lub przełącza na ścieżkę `sendmmsg`.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `LinuxDriver` implementuje `UdsDriver`, dostarczając `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; obsługuje gniazda ścieżkowe i abstrakcyjnej przestrzeni nazw.

### Operacje na plikach i zero-copy wysyłka

- Po włączeniu cechy `fs` eksportowany jest `LinuxFile` (`raw_fd` i `AsRawFd`), a `LinuxDriver` implementuje `FsDriver`, udostępniając sondę `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` i `SyncMode::Barrier` korzystają z `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślną metodę `file_drop`, a także `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` implementuje `SendFileDriver::send_file_raw`, cache'ując sparowane pipe'y wewnątrz rdzenia i asynchronicznie przenosząc zakresy plików do gniazda strumieniowego przez `splice`.

### Cross-build poza Linuksem

Na celach innych niż Linux nie są eksportowane typy driverów, sieci i plików; pozostaje wyłącznie `LinuxError` oraz `From<LinuxError> for io::Error`, co zapewnia kompilację i sprawdzenie cross-platform w środowiskach macOS, Windows itp. dla wyższych warstw.
