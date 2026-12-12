[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ಒಳದ TLS ಪದರ. ಇದು [rustls](https://docs.rs/rustls) ನ ಬಾಫರ್‌ರಹಿತ ಸ್ಥಿತಿ ಯಂತ್ರವನ್ನು ನೇರವಾಗಿ ಚಲಾಯಿಸುತ್ತದೆ, ಯಾವುದೇ `AsyncReadRent + AsyncWriteRent` ಪ್ರವಾಹದ ಮೇಲೆ ನಡೆಯುತ್ತದೆ, ಪ್ರತಿ ಸಂಪರ್ಕಕ್ಕೆ 16 KB ಕಳುಹಿಸುವಿಕೆ/ಓದುವಿಕೆ ಬಾಫರ್‌ಗಳು ಶಾಶ್ವತವಾಗಿ ಇರುವುದಿಲ್ಲ.

ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್‌ನನ್ನು ಒಂದು ಬಾಫರ್‌ ಪೂಲ್‌ ಬ್ಲಾಗ್‌ನಲ್ಲಿ ಓದಿದ ನಂತರ, ಅದನ್ನು ಮೂಲ ಸ್ಥಾನದಲ್ಲಿ rustls ಗೆ ನೀಡಲಾಗುತ್ತದೆ; ಅಭಿಸಂವಾದನೆಯಾದ ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್‌ನ್ನು ಕರೆಯುವವರ ಬಾಫರ್‌ಗೆ ನೇರವಾಗಿ ಬರೆಯಲಾಗುತ್ತದೆ; ಬ್ಲಾಕ್‌ ಉಪಯೋಗ ಮುಗಿದ ತಕ್ಷಣ ಅದು ಪೂಲ್‌ಗೆ ಮರಳುತ್ತದೆ. ಖಾಲಿ ಸಮಯದಲ್ಲಿ ಕೆಪ್-ಅಲೈವ್ ಸಂಪರ್ಕಗಳು ಯಾವುದೇ ಬಾಫರ್‌ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಅಲವಾಯಿಸುವುದಿಲ್ಲ; ಯೂಜರ್-ಸ್ಪೇಸ್ ಸ್ಥಿತಿ ಯಂತ್ರವು ಸುಮಾರು 1.2 KB.

Linux ನಲ್ಲಿ `ktls` ಫೀಚರ್‌ವನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿದ ನಂತರ, ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದ ತಕ್ಷಣ ಕಳುಹಿಸುವಿಕೆ/ಓದುವಿಕೆ ಕೀಗಳನ್ನು ಕರ್ನಲ್‌ಗೆ ಒಪ್ಪಿಸಲಾಗುತ್ತದೆ: ರೆಕಾರ್ಡ್ ರಕ್ಷಣೆ ಸಾಕೆಟ್‌ಗೆ ಸ್ಥಳಾಂತರವಾಗುತ್ತದೆ, ಯೂಜರ್-ಸ್ಪೇಸ್ TLS ಸ್ಮೆರಿಯು 0 ಗೆ ಇಳಿಯುತ್ತದೆ, `send_file` ಮೊದಲಾದ ಜೀರೋ-ಕೋಪಿ ಕಳುಹಿಸುವಿಕೆಗಳನ್ನು ನೇರವಾಗಿ ಎನ್‌ಕ್ರಿಪ್ಟೆಡ್ ಸಂಪರ್ಕಗಳ ಮೇಲೆ ನಡೆಸಬಹುದು.

## ಮುಖ್ಯ ವಿಶೇಷತೆಗಳು

- ಬಾಫರ್‌ರಹಿತ ಸ್ಥಿತಿ ಯಂತ್ರ: ಸಂಪರ್ಕವು rustls ನ ಸ್ಥಿತಿಯನ್ನು ಮತ್ತು ಕೀ ಪ್ರಕರಣವನ್ನು ಮಾತ್ರ ಒಯ್ಯುತ್ತದೆ, ಬೆಳೆಯಬಹುದಾದ ರೆಕಾರ್ಡ್ ಡೌಬಲ್ ಬಾಫರ್‌ ಇಲ್ಲ.
- ಖಾಲಿ ಸಮಯದಲ್ಲಿ ಶೂನ್ಯ ಲವಾಯಿಕೆ: ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ವಿಂಡೋ (`rx_buf`) ಮತ್ತು ತಾತ್ಕಾಲಿಕ ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್ (`PlainBuf`) ಎರಡು ಸ್ವಾವಲಂಬಿ ಆವಶ್ಯಕತೆ-ಪ್ರಕಾರ-ಅರ್ಥಹೀನ ಬ್ಲಾಕ್‌ಗಳು; ಪ್ರತಿಯೊಂದು ಕರಗಿರುವಾಗ ಅಥವಾ ಖಾಲಿ ಇರುವಾಗ ತಕ್ಷಣ `BufPool` ಗೆ ಮರಳುತ್ತದೆ, `live_block_cnt` 0 ಗೆ ಹಿಂತಿರುಗುತ್ತದೆ; ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ವಿಂಡೋ 4 KB ನಿಂದ ಆವಶ್ಯಕತೆ ಪ್ರಕಾರ ಬೆಳೆಯುತ್ತದೆ.
- ರೆಕಾರ್ಡ್-ಮಟ್ಟದ ಸ್ಟ್ರೀಮಿಂಗ್ ಓದು/ಬರಹ: ಒಂದೇ ಓದು/ಬರಹ ಒಂದು ರೆಕಾರ್ಡ್‌ನನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ; ದೊಡ್ಡ ಬಾಫರ್‌ಗಳನ್ನು ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಕಡಿತಗೊಳಿಸಲಾಗುತ್ತದೆ, ಕಿರಿದಾದ ಬಾಫರ್‌ಗಳಲ್ಲಿ ಉಳಿದ ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್‌ನ್ನು ಮುಂದಿನ ಓದಿನವರೆಗೆ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ.
- ಸ್ವಚ್ಛ ಏಕಾಂಶ-ಮುಚ್ಚುವಿಕೆ: ಯೂಜರ್-ಸ್ಪೇಸ್ ಮಾರ್ಗದ `shutdown` ಮೊದಲು `close_notify` ಕಳುಹಿಸಿ ನಂತರ ಆಧಾರದ ಬರಹ ದಿಕ್ಕನ್ನು ಮುಚ್ಚುತ್ತದೆ; ಪಾರ್ಟ್‌ನರ್ ಮುಚ್ಚಿದ ನಂತರ ಓದು 0 ಗೆ ವಾಪಸು ಮಾಡುತ್ತದೆ, ಕಡಿತವಾದರೆ `UnexpectedEof` ವರದಿ ಮಾಡುತ್ತದೆ.
- ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್: `ktls` ಫೀಚರ್‌ ಅಡಿಯಲ್ಲಿ ಕರ್ನಲ್ `tls` ಮಾಡ್ಯೂಲ್‌ವನ್ನು ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಪತ್ತೆಹಚ್ಚಲಾಗುತ್ತದೆ; ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದು ಉಳಿಕೆ ಡೇಟಾ ಇಲ್ಲದಾಗ ಕರ್ನಲ್‌ಗೆ ಬದಲಾಯಿಸಲಾಗುತ್ತದೆ; ಕರ್ನಲ್ ಬೆಂಬಲಿಸದಿದ್ದರೆ ಸೀಮ್‌ಲೆಸ್‌ವಾಗಿ ಯೂಜರ್-ಸ್ಪೇಸ್‌ನಲ್ಲಿರುತ್ತದೆ.
- ಪಾಸ್-ಥ್ರೂ ಡ್ರೈವರ್: `TlsStream` `AsDriverSock` ಅನ್ನು ಮುಂದೆ ಸಾಗಿಸುತ್ತದೆ, `hio_fs::send_file` TLS ಪ್ರವಾಹದ ಮೇಲೆ ನೇರವಾಗಿ ಬರೆಯಬಹುದು.
- ALPN ಮುತಾಲಿಕೆ: `alpn_protocol` ಹ್ಯಾಂಡ್‌ಶೇಕ್‌ನಲ್ಲಿ ಆಯ್ಕೆ ಮಾಡಲಾದ ಅಪ್ಲಿಕೇಶನ್ ಪ್ರೋಟೋಕಾಲ್ ಅನ್ನು ವಾಪಸು ಮಾಡುತ್ತದೆ; `h2` ಮತ್ತು `http/1.1` ಒಂದು ಬೈಟ್ ಮಾರ್ಕರ್‌ ಆಗಿ ಸಂಗ್ರಹಿಸಲ್ಪಡುತ್ತವೆ, ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್‌ನ ನಂತರವೂ ಓದಬಹುದು.
- ಪೂರ್ಣ ದ್ವಿದಿಕ್ಕು ವಿಭಜನೆ: `into_split_with` ಕರೆಯುವವರು ನೀಡಿದ ಕ್ಲೋಜರ್‌ ಬಳಸಿ ಸಂಪರ್ಕವನ್ನು ಓದು/ಬರಹ ಎರಡು ಅರ್ಧಗಳಾಗಿ ವಿಭಜಿಸುತ್ತದೆ; ಎರಡೂ ಬದಿಗಳು ಒಂದೇ TLS ಸ್ಥಿತಿಯನ್ನು ಪಾಲಿಸುತ್ತವೆ, ಪ್ರತಿ ದಿಕ್ಕಿಗೆ ಒಂದು ಏಕ-ಕೋರ್ ಲಾಕ್, ಓದು ಮತ್ತು ಬರಹ ಒಂದೇ ಸಮಯದಲ್ಲಿ ಮುಂದುವರಿಯಬಹುದು.

## ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್‌ನ ನಂತರದ ಅರ್ಥೈಸಿಕೆಗಳು

ರೆಕಾರ್ಡ್ ರಕ್ಷಣೆಯನ್ನು ಕರ್ನಲ್‌ಗೆ ಒಪ್ಪಿಸಿದ ನಂತರ, ಯೂಜರ್-ಸ್ಪೇಸ್ ಯಾವ TLS ರೆಕಾರ್ಡ್‌ಗಳನ್ನೂ ಪಾರ್ಸ್ ಮಾಡುವುದಿಲ್ಲ, ಇದರಿಂದ ಮೂರು ವ್ಯತ್ಯಾಸಗಳು ಉಂಟಾಗುತ್ತವೆ:

- ಟ್ರಾನ್ಸ್‌ಪೋರ್ಟ್ `TLS_GET_RECORD_TYPE` ನಿಯಂತ್ರಣ ಸಂದೇಶಗಳನ್ನು (`recvmsg` cmsg) ಬೆಂಬಲಿಸದಿದ್ದರೆ, ಹ್ಯಾಂಡ್‌ಶೇಕ್‌ನ ನಂತರದ ನಿಯಂತ್ರಣ ರೆಕಾರ್ಡ್‌ಗಳು (TLS 1.3 `NewSessionTicket`, `close_notify` ಮೊದಲಾದವು) ಕರ್ನಲ್ ಓದು `EIO` ನಿಂದ ಫೇಲ್‌ ಆಗಲು ಕಾರಣವಾಗುತ್ತವೆ, ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್‌‌ಾಗಿ ವಾಪಸು ಮಾಡಲ್ಪಡುವುದಿಲ್ಲ. ಆಫ್‌ಲೋಡ್‌ನ ನಂತರ ಸರ್ವರ್‌ನ ಪಾರ್ಟ್‌ನರ್ ಸಾಮಾನ್ಯ `recv`/`read` ಬಳಸಿ ಓದಿದರೆ, `send_tls13_tickets = 0` ಅನ್ನು ಸೆಟ್ ಮಾಡಬೇಕು.
- ಕರ್ನಲ್ ಸಕ್ರಿಯವಾಗಿ `close_notify` ಕಳುಹಿಸಲು ಸಾಧ್ಯವಿಲ್ಲ; ಆಫ್‌ಲೋಡ್‌ನ ನಂತರ `shutdown` TCP ಏಕಾಂಶ-ಮುಚ್ಚುವಿಕೆಯನ್ನು ಮಾತ್ರ ಮಾಡುತ್ತದೆ.
- KeyUpdate ಮತ್ತು ಸೆಷನ್ ಟಿಕೆಟ್ ಕ್ಯಾಶ್ ಯೂಜರ್-ಸ್ಪೇಸ್ ಸ್ಥಿತಿ ಯಂತ್ರದೊಂದಿಗೆ ಮುಕ್ತಗೊಳಿಸಲ್ಪಡುತ್ತವೆ; ಆಫ್‌ಲೋಡ್‌ನ ನಂತರ ಅವುಗಳನ್ನು ಇನ್ನು ನಿರ್ವಹಿಸಲಾಗುವುದಿಲ್ಲ.

## ಮಾಡ್ಯೂಲ್ ರಚನೆ

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ಮತ್ತು ಸ್ಥಿತಿ ಯಂತ್ರ ಡ್ರೈವರ್.
- `src/ktls.rs`: ಟ್ರಾಫಿಕ್ ಕೀಗಳನ್ನು `KtlsKey` ಗೆ ಶುದ್ಧ Rust ಪರಿವರ್ತನೆ, ಮತ್ತು Linux ಕರ್ನಲ್ `tls` ಮೇಲ್-ವರ್ಗ ಪ್ರೋಟೋಕಾಲ್ ಪತ್ತೆ.
- `src/error.rs`: `TlsError` ಮತ್ತು `io::Error` ಗೆ ಮ್ಯಾಪಿಂಗ್.
- `examples/tls_echo.rs`: ಹ್ಯಾಂಡ್‌ಶೇಕ್, ಎಕೋ ಮತ್ತು ಮುಚ್ಚುವಿಕೆಯ ಸಂಪೂರ್ಣ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ

ಕ್ಲೈಂಟ್ `TlsConnector::connect` ಬಳಸುತ್ತದೆ, ಸರ್ವರ್ `TlsAcceptor::accept` ಬಳಸುತ್ತದೆ. ಎರಡೂ `TlsIo` ಅನ್ನು ಅನುಷ್ಠಾನಿಸುವ ಯಾವುದೇ ಪ್ರವಾಹವನ್ನು ಸ್ವೀಕರಿಸುತ್ತವೆ, ಮತ್ತು ಒಂದೇ `BufPool` ಅನ್ನು ಪಾಲಿಸಬಹುದು.

ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್ ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಲು, ಮೊದಲು ಕೀ ನಡಹಿಕೆಯನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿ, ನಂತರ Linux ಬೀಲ್ಡ್‌ನಲ್ಲಿ `ktls` ಫೀಚರ್‌ ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿ:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls ಸಂರಚನೆಯಲ್ಲಿ `alpn_protocols` ಅನ್ನು ಹೊಂದಿಸಿದ ನಂತರ, ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದಾಗ ಮುತಾಲಿಕೆ ಫಲಿತಾಂಶವನ್ನು ಪ್ರಶ್ನಿಸಬಹುದು:

```rust
let proto = tls.alpn_protocol();
```

## ಓದು/ಬರಹ ವಿಭಜನೆ

ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದ ನಂತರ `TlsStream` ಅನ್ನು ಎರಡು ಅರ್ಧಗಳಾಗಿ ವಿಭಜಿಸಬಹುದು, ಓದು ಮತ್ತು ಬರಹ ಪ್ರತ್ಯೇಕವಾಗಿ ಮುಂದುವರಿಯಲು:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ಒಂದೇ `FnOnce(S) -> (R, W)` ಅನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ, ಆದ್ದರಿಂದ TLS ಪದರವು ನಿರ್ದಿಷ್ಟ ಸಾಕೆಟ್ ಪ್ರಕಾರದ ಮೇಲೆ ಅವಲಂಬಿತವಲ್ಲ; ಟ್ರಾನ್ಸ್‌ಪೋರ್ಟ್ ಅನ್ನು ವಿಭಜಿಸಲು ಸಾಧ್ಯವಿರುವ ಯಾವುದೇ ಕ್ಲೋಜರ್‌ ವರ್ತಿಸುತ್ತದೆ.

ಎರಡು ಅರ್ಧಗಳು TLS ಸ್ಥಿತಿಯನ್ನು ಮತ್ತು ಎರಡೂ ದಿಕ್ಕುಗಳ ಏಕ-ಕೋರ್ ಲಾಕ್‌ಗಳನ್ನು ಪಾಲಿಸುತ್ತವೆ: ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ಓದುವಿಕೆ ಓದು ಲಾಕ್‌ ಅನ್ನು ಮಾತ್ರ ಅಲವಾಯಿಸುತ್ತದೆ, ರೆಕಾರ್ಡ್ ಕಳುಹಿಸುವಿಕೆ ಬರಹ ಲಾಕ್‌ ಅನ್ನು ಮಾತ್ರ ಅಲವಾಯಿಸುತ್ತದೆ; ಒಂದು ತುದಿ ನೆಟ್‌ವರ್ಕ್‌ಗೆ ಕಾಯುತ್ತಿರುವಾಗ ಇನ್ನೊಂದು ತುದಿ ಆಗಿ ಕಳುಹಿಸಬಹುದು. ಪ್ರತಿ ಅರ್ಧವೂ `is_ktls_offloaded`, `user_tls_size`, ಮತ್ತು `alpn_protocol` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ. ವಿಭಜನೆಯ ನಂತರದ ALPN ಒಂದು ಬೈಟ್ ಕ್ಯಾಶ್‌ ನಿಂದ ಉತ್ತರಿಸಲ್ಪಡುತ್ತದೆ; `h2`, `http/1.1` ಅಥವಾ ಹೊರತುಪಟ್ಟ ಪ್ರೋಟೋಕಾಲ್‌ಗಳು ವಿಭಜನೆ ಮೊದಲು `TlsStream` ದಿಂದ ಮಾತ್ರ ವರದಿ ಮಾಡಲ್ಪಡುತ್ತವೆ.

ಕೆಳಗಿನ ಸಂಪೂರ್ಣ ಚಾಲನಾ ಪ್ರಯೋಗ `examples/tls_echo.rs` ಗೆ ಸಂಬಂಧಿಸಿದೆ:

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
