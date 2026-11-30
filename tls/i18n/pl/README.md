[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Warstwa TLS w hio. Napędza bezpośrednio maszynę stanów bez buforowania z [rustls](https://docs.rs/rustls), działając na dowolnym strumieniu `AsyncReadRent + AsyncWriteRent`, eliminując stały bufor nadawczo-odbiorczy 16 KB na połączenie.

Zaszyfrowane dane odczytywane do bloku puli buforów są przetwarzane in place przez rustls; odszyfrowany tekst jawny jest zapisywany bezpośrednio do buforu wywołującego. Blok jest zwracany do puli zaraz po wyczerpaniu. Nieużywane połączenia utrzymujące żywość nie zajmują żadnego bloku bufora; maszyna stanów w przestrzeni użytkownika zajmuje ok. 1,2 KB.

Po włączeniu funkcji `ktls` na Linuxie, tuż po zakończeniu negocjacji klucze nadawczo-odbiorcze są przekazywane do jądra: ochrona rekordów przenoszona jest do gniazda, pamięć TLS w przestrzeni użytkownika spada do 0, a nadawcy zerokopiowania takie jak `send_file` mogą działać bezpośrednio na zaszyfrowanym połączeniu.

## Kluczowe cechy

- Maszyna stanów bez buforowania: połączenie przechowuje wyłącznie stan rustls i tabelę kluczy, bez rozszerzalnego podwójnego bufora rekordów.
- Zero zajęcia w stanie bezczynnym: okno szyfrogramu (`rx_buf`) i tymczasowy tekst jawny (`PlainBuf`) to dwa niezależne bloki przydzielane na żądanie; po opróżnieniu lub przejściu w stan bezczynności są natychmiast zwracane do `BufPool`, `live_block_cnt` wraca do 0; okno szyfrogramu rośnie na żądanie od 4 KB.
- Przetwarzanie strumieniowe na poziomie rekordów: jedna operacja odczytu/zapisu obsługuje jeden rekord, duże bufory są automatycznie dzielone, reszta tekstu jawnego z małych buforów jest przechowywana do kolejnego odczytu.
- Czyste częściowe zamknięcie: `shutdown` w ścieżce użytkownika najpierw wysyła `close_notify`, a następnie zamyka dolny kierunek zapisu; po zamknięciu przez drugą stronę odczyt zwraca 0, a przecięcie zgłasza `UnexpectedEof`.
- Offloading do jądra: w funkcji `ktls` automatycznie wykrywany jest moduł `tls` jądra; po zakończeniu negocjacji i braku pozostałych danych przełączanie odbywa się do jądra; jeśli jądro nie obsługuje, pozostawanie w przestrzeni użytkownika jest bezszwowe.
- Przejrzyste przekazywanie sterownika: `TlsStream` przekazuje `AsDriverSock`, `hio_fs::send_file` może zapisywać bezpośrednio na strumieniu TLS.
- Negocjacja ALPN: `alpn_protocol` zwraca protokół aplikacji wybrany podczas negocjacji; `h2` i `http/1.1` są przechowywane w jednym bajcie znacznika, czytelne także po offloadzie do jądra.
- Rozdział pełnego duplexu: `into_split_with` dzieli połączenie na połówkę odczytu i zapisu według zamknięcia dostarczonego przez wywołującego; obie strony współdzielą ten sam stan TLS, każdy kierunek ma po jednym spinlocku, odczyt i zapis mogą postępować równolegle.

## Semantyka po offloadzie do jądra

Po przekazaniu ochrony rekordów do jądra przestrzeń użytkownika nie dekoduje już żadnych rekordów TLS, co powoduje trzy różnice:

- Jeśli transport nie obsługuje komunikatów kontrolnych `TLS_GET_RECORD_TYPE` (cmsg w `recvmsg`), rekordy kontrolne po negocjacji (np. `NewSessionTicket` i `close_notify` w TLS 1.3) powodują, że odczyt w jądru kończy się błędem `EIO`, a nie zwracają się jako tekst jawny. Po offloadzie, jeśli strona przeciwna używa zwykłego `recv`/`read`, serwer powinien ustawić `send_tls13_tickets = 0`.
- Jądro nie może aktywnie wysłać `close_notify`; `shutdown` po offloadzie wykonuje jedynie częściowe zamknięcie TCP.
- KeyUpdate i bufor biletów sesji są uwalniane wraz z maszyną stanów w przestrzeni użytkownika; po offloadzie nie są już utrzymywane.

## Struktura modułów

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` oraz napęd maszyny stanów.
- `src/ktls.rs`: czysta konwersja w Rust z kluczy strumienia na `KtlsKey` oraz wykrywanie protokołu górnej warstwy `tls` w jądrze Linux.
- `src/error.rs`: `TlsError` i mapowanie na `io::Error`.
- `examples/tls_echo.rs`: pełna demonstracja negocjacji, echa i zamykania.

## Użycie

Klient używa `TlsConnector::connect`, serwer `TlsAcceptor::accept`. Oba akceptują dowolny strumień implementujący `TlsIo` i mogą współdzielić ten sam `BufPool`.

Aby włączyć offloading do jądra, najpierw włącz wydobycie kluczy, a następnie włącz funkcję `ktls` w budowaniu na Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Po ustawieniu `alpn_protocols` w konfiguracji rustls, po zakończeniu negocjacji można odczytać wynik:

```rust
let proto = tls.alpn_protocol();
```

## Rozdzielanie odczytu i zapisu

Po zakończeniu negocjacji można rozdzielić `TlsStream` na dwie połówki, aby odczyt i zapis postępowały niezależnie:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` przyjmuje wyłącznie `FnOnce(S) -> (R, W)`, więc warstwa TLS nie zależy od konkretnego typu gniazda — wystarczy dowolne zamknięcie potrafiące rozdzielić transport.

Obie połówki współdzielą stan TLS i spinlocki w obu kierunkach: odczyt szyfrogramu blokuje tylko spinlock czytania, wysyłanie rekordów tylko spinlock zapisu — gdy jedna strona czeka na sieć, druga wciąż może wysyłać. Każda połówka udostępnia `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN po rozdzielaniu jest zwracany z jednobajtowej pamięci podręcznej; protokoły inne niż `h2` i `http/1.1` są raportowane wyłącznie przez `TlsStream` przed rozdzielaniem.

Poniżej pełny, działający przykład odpowiadający `examples/tls_echo.rs`:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
