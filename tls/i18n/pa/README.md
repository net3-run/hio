[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ਦੀ TLS ਪਰਤ। ਇਹ [rustls](https://docs.rs/rustls) ਦਾ ਬਿਨ੍ਹ ਬੱਫਰ ਵਾਲਾ ਸਟੇਟ ਮਸ਼ੀਨ ਸਿੱਧਾ ਚਲਾਉਂਦੀ ਹੈ, ਕਿਸੇ ਵੀ `AsyncReadRent + AsyncWriteRent` ਸਟ੍ਰੀਮ 'ਤੇ ਚੱਲਦੀ ਹੈ, ਹੁਣ ਹਰ ਕਨੈਕਸ਼ਨ ਲਈ 16 KB ਦਾ ਸੈਂਡ-ਰਿਸੀਵ ਬੱਫਰ ਹਮੇਸ਼ਾ ਮੌਜੂਦ ਨਹੀਂ ਰੱਖਿਆ ਜਾਂਦਾ।

ਸਿਫ਼ਰ ਟੈਕਸਟ ਨੂੰ ਇੱਕ ਬੱਫਰ ਪੂਲ ਬਲੌਕ ਵਿੱਚ ਪੜ੍ਹੀ ਜਾਣ 'ਤੇ ਇਹ ਥਾਂ ਹੀ rustls ਨੂੰ ਸੌਂਪਿਆ ਜਾਂਦਾ ਹੈ, ਡੀਕ੍ਰਿਪਟ ਹੋਇਆ ਪਲੇਨਟੈਕਸਟ ਸਿੱਧਾ ਕਾਲਰ ਦੇ ਬੱਫਰ ਵਿੱਚ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ; ਬਲੌਕ ਇੱਕ ਵਾਰ ਖਤਮ ਹੋਣ 'ਤੇ ਤੁਰੰਤ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਖਾਲੀਆਂ ਕੀਪਅਲਾਈਵ ਕਨੈਕਸ਼ਨਾਂ ਕੋਈ ਬੱਫਰ ਬਲੌਕ ਨਹੀਂ ਆਕ੍ਰਿਤ ਕਰਦੀਆਂ, ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਲਗਭਗ 1.2 KB ਹੈ।

Linux 'ਤੇ `ktls` ਫੀਚਰ ਚਾਲੂ ਕਰਨ 'ਤੇ, ਹੈਂਡਸ਼ੇਕ ਪੂਰਾ ਹੋਣ 'ਤੇ ਸੈਂਡ/ਰਿਸੀਵ ਕੁੰਜੀਆਂ ਕਰਨਲ ਨੂੰ ਸੌਂਪੀਆਂ ਜਾਂਦੀਆਂ ਹਨ: ਰਿਕਾਰਡ ਸੁਰੱਖਿਆ ਸਾਕੇਟ ਵਿੱਚ ਸਰੋਤਾਤ ਹੁੰਦੀ ਹੈ, ਯੂਜ਼ਰ-ਸਪੇਸ TLS ਮੈਮੋਰੀ 0 'ਤੇ ਘਟ ਜਾਂਦੀ ਹੈ, `send_file` ਆਦਿ ਜ਼ੀਰੋ-ਕਾਪੀ ਸੈਂਡਰ ਸਿੱਧੇ ਟਾਂਕੇ ਹੋਏ ਕਨੈਕਸ਼ਨ 'ਤੇ ਕਾਰਜ ਕਰ ਸਕਦੇ ਹਨ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਬਿਨ੍ਹ ਬੱਫਰ ਵਾਲਾ ਸਟੇਟ ਮਸ਼ੀਨ: ਕਨੈਕਸ਼ਨ ਸਿਰਫ਼ rustls ਦੀ ਸਥਿਤੀ ਅਤੇ ਕੁੰਜੀ ਟੇਬਲ ਰੱਖਦਾ ਹੈ, ਵਧਣਯੋਗ ਰਿਕਾਰਡ ਡੱਬਲ ਬੱਫਰ ਨਹੀਂ ਹੈ।
- ਖਾਲੀ ਸਮੇਂ ਜ਼ੀਰੋ ਆਕ੍ਰਿਤੀ: ਸਿਫ਼ਰ ਵਿੰਡੋ (`rx_buf`) ਅਤੇ ਅਸਮਾਂ ਪਲੇਨਟੈਕਸਟ (`PlainBuf`) ਦੋ ਸੁਤੰਤਰ ਓਨ-ਡਿਮੈਂਡ ਅਲੋਟੇ ਬਲੌਕ ਹਨ, ਹਰੇਕ ਖਾਲੀ ਹੋਣ ਜਾਂ ਖਾਲੀ ਸਮੇਂ `BufPool` ਵਿੱਚ ਤੁਰੰਤ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, `live_block_cnt` 0 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ; ਸਿਫ਼ਰ ਵਿੰਡੋ 4 KB ਤੋਂ ਓਨ-ਡਿਮੈਂਡ ਵਧਦੀ ਹੈ।
- ਰਿਕਾਰਡ-ਪੱਧਰੀ ਸਟ੍ਰੀਮਿੰਗ ਪੜ੍ਹ/ਲਿਖ: ਇੱਕ ਪੜ੍ਹ/ਲਿਖ ਇੱਕ ਰਿਕਾਰਡ ਪ੍ਰੋਸੈਸ ਕਰਦਾ ਹੈ, ਵੱਡੇ ਬੱਫਰ ਆਪ-ਆਪੇ ਕਟੀੰਗ ਹੁੰਦੇ ਹਨ, ਛੋਟੇ ਬੱਫਰ ਦਾ ਬਾਕੀ ਪਲੇਨਟੈਕਸਟ ਅਗਲੀ ਪੜ੍ਹੀ ਲਈ ਅਸਮਾਂ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ।
- ਸਾਫ਼ ਅਰਧ-ਬੰਦ: ਯੂਜ਼ਰ-ਸਪੇਸ ਰਾਹ ਦਾ `shutdown` ਪਹਿਲਾਂ `close_notify` ਭੇਜਦਾ ਹੈ ਅਤੇ ਫਿਰ ਹੇਠਲੇ ਲੇਵਲ 'ਤੇ ਲਿਖਣ ਦੀ ਦਿਸ਼ਾ ਬੰਦ ਕਰਦਾ ਹੈ; ਵਿਰੋਧੀ ਪਾਰਸ਼ ਬੰਦ ਕਰਨ 'ਤੇ ਪਾਠ 0 ਮੁੜਦਾ ਹੈ, ਟ੍ਰੰਕੇਟ ਹੋਇਆ ਤਾਂ `UnexpectedEof` ਰਿਪੋਰਟ ਹੁੰਦਾ ਹੈ।
- ਕਰਨਲ ਅਫਲੋਡ: `ktls` ਫੀਚਰ ਹੇਠ ਕਰਨਲ ਦਾ `tls` ਮੋਡਿਊਲ ਆਪ-ਆਪੇ ਡੀਟੈਕਟ ਹੁੰਦਾ ਹੈ, ਹੈਂਡਸ਼ੇਕ ਪੂਰਾ ਅਤੇ ਬਾਕੀ ਡਾਟਾ ਨਾ ਹੋਣ 'ਤੇ ਕਰਨਲ ਵਿੱਚ ਟਾਂਕਿਆ ਜਾਂਦਾ ਹੈ; ਕਰਨਲ ਸਮਰਥਿਤ ਨਾ ਹੋਣ 'ਤੇ ਬਿਨ੍ਹ ਕਿਸੇ ਰੁਕਾਵਟ ਨਾਲ ਯੂਜ਼ਰ-ਸਪੇਸ ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ।
- ਪੈਸਥਰੂ ਡਰਾਇਵਰ: `TlsStream` `AsDriverSock` ਨੂੰ ਫਾਰਵਰਡ ਕਰਦਾ ਹੈ, `hio_fs::send_file` ਸਿੱਧਾ TLS ਸਟ੍ਰੀਮ 'ਤੇ ਲਿਖ ਸਕਦਾ ਹੈ।
- ALPN ਗੱਲਬਾਤ: `alpn_protocol` ਹੈਂਡਸ਼ੇਕ ਵਿੱਚ ਚੁਣੇ ਹੋਏ ਐਪਲੀਕੇਸ਼ਨ ਪ੍ਰੋਟੋਕੋਲ ਨੂੰ ਮੁੜਦਾ ਹੈ; `h2` ਅਤੇ `http/1.1` ਇੱਕ ਬਾਈਟ ਮਾਰਕਰ ਵਿੱਚ ਸੰਗ੍ਰਿਹਿਤ ਹੁੰਦੇ ਹਨ, ਕਰਨਲ ਅਫਲੋਡ ਤੋਂ ਬਾਅਦ ਵੀ ਪੜ੍ਹੇ ਜਾ ਸਕਦੇ ਹਨ।
- ਫੁੱਲ-ਡੁਪਲੈਕਸ ਸਪਲਿਟ: `into_split_with` ਕਾਲਰ ਵੱਲੋਂ ਮਿਲੇ ਕਲੋਜ਼ਰ ਨਾਲ ਕਨੈਕਸ਼ਨ ਨੂੰ ਪੜ੍ਹਨ ਅਤੇ ਲਿਖਣ ਦੇ ਦੋ ਅੱਧੇ ਵਿੱਚ ਵੰਡਦਾ ਹੈ, ਦੋਵੇਂ ਪਾਸੇ ਇੱਕੋ TLS ਸਥਿਤੀ ਸਾਂਝੀ ਕਰਦੇ ਹਨ, ਹਰੇਕ ਦਿਸ਼ਾ ਲਈ ਇੱਕ ਇੱਕ-ਥ੍ਰੈਡ ਲਾਕ, ਪੜ੍ਹਨ ਅਤੇ ਲਿਖਣ ਇੱਕੋ ਸਮੇਂ ਚੱਲ ਸਕਦੇ ਹਨ।

## ਕਰਨਲ ਅਫਲੋਡ ਬਾਅਦ ਦੇ ਅਰਥ

ਰਿਕਾਰਡ ਸੁਰੱਖਿਆ ਕਰਨਲ ਨੂੰ ਸੌਂਪਣ 'ਤੇ, ਯੂਜ਼ਰ-ਸਪੇਸ ਫਿਰ ਕੋਈ ਵੀ TLS ਰਿਕਾਰਡ ਪਾਰਸ ਨਹੀਂ ਕਰਦਾ, ਜਿਸ ਨਾਲ ਤਿੰਨ ਫਰਕ ਦਿਖਦੇ ਹਨ:

- ਜੇ ਟਰਾਂਸਪੋਰਟ `TLS_GET_RECORD_TYPE` ਕੰਟਰੋਲ ਸੁਨੇਹਿਆਂ (`recvmsg` cmsg) ਨੂੰ ਸਮਰਥਿਤ ਨਹੀਂ ਕਰਦਾ, ਹੈਂਡਸ਼ੇਕ ਬਾਅਦ ਦੀਆਂ ਕੰਟਰੋਲ ਰਿਕਾਰਡਾਂ (ਜਿਵੇਂ TLS 1.3 `NewSessionTicket`, `close_notify`) ਕਰਨਲ ਪਾਠਾਂ ਨੂੰ `EIO` ਨਾਲ ਅਸਫਲ ਕਰ ਦੇਣਗੀਆਂ, ਪਲੇਨਟੈਕਸਟ ਵਜੋਂ ਮੁੜਣ ਦੀ ਬਜਾਏ। ਅਫਲੋਡ ਬਾਅਦ ਜੇ ਸਰਵਰ ਵੱਲੋਂ ਵਿਰੋਧੀ ਪਾਰਸ਼ ਆਮ `recv`/`read` ਨਾਲ ਪਾਠ ਕਰਦਾ ਹੈ, ਤਾਂ `send_tls13_tickets = 0` ਸੈੱਤ ਕਰਨਾ ਚਾਹੀਦਾ ਹੈ।
- ਕਰਨਲ ਆਪ-ਸੰਗਤ ਰਾਹੀਂ `close_notify` ਨਹੀਂ ਭੇਜ ਸਕਦਾ, ਅਫਲੋਡ ਬਾਅਦ `shutdown` ਸਿਰਫ਼ TCP ਅਰਧ-ਬੰਦ ਕਰਦਾ ਹੈ।
- KeyUpdate ਅਤੇ ਸੈਸ਼ਨ ਟਿਕਟ ਕੈਸ਼ ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਨਾਲ ਇਕੱਠੇ ਛੋਡੇ ਜਾਂਦੇ ਹਨ, ਅਫਲੋਡ ਬਾਅਦ ਫਿਰ ਪੱਕੇ ਨਹੀਂ ਕੀਤੇ ਜਾਂਦੇ।

## ਮੋਡਿਊਲ ਬਣਤਰ

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ਅਤੇ ਸਟੇਟ ਮਸ਼ੀਨ ਡਰਾਈਵਰ।
- `src/ktls.rs`: ਟਰਾਫਿਕ ਕੁੰਜੀਆਂ ਤੋਂ `KtlsKey` ਵਿੱਚ ਸੁਭਾਵਿਕ Rust ਰੁਪਾਂਤਰਨ, ਅਤੇ Linux ਕਰਨਲ `tls` ਉੱਪਰਲੇ ਪ੍ਰੋਟੋਕੋਲ ਡੀਟੈਕਸ਼ਨ।
- `src/error.rs`: `TlsError` ਅਤੇ `io::Error` ਤੱਕ ਦੀ ਮੈਪਿੰਗ।
- `examples/tls_echo.rs`: ਹੈਂਡਸ਼ੇਕ, ਈਕੋ ਅਤੇ ਬੰਦ ਕਰਨ ਦਾ ਪੂਰਾ ਡੈਮੋ।

## ਵਰਤੋਂ

ਕਲਾਇੰਟ `TlsConnector::connect` ਵਰਤਦਾ ਹੈ, ਸਰਵਰ `TlsAcceptor::accept`। ਦੋਵੇਂ ਕਿਸੇ ਵੀ `TlsIo` ਅਪਨੈਸ਼ਨ ਕਰਨ ਵਾਲੀ ਸਟ੍ਰੀਮ ਲੈਂਦੇ ਹਨ, ਅਤੇ ਇੱਕੋ `BufPool` ਸਾਂਝਾ ਕਰ ਸਕਦੇ ਹਨ।

ਕਰਨਲ ਅਫਲੋਡ ਚਾਲੂ ਕਰਨ ਲਈ, ਪਹਿਲਾਂ ਕੁੰਜੀ ਖਿੱਚਣ ਖੋਲ੍ਹੋ, ਫਿਰ Linux ਬਿਲਡ ਵਿੱਚ `ktls` ਫੀਚਰ ਚਾਲੂ ਕਰੋ:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls ਕਾਨਫਿਗ ਵਿੱਚ `alpn_protocols` ਸੈੱਤ ਕਰਨ 'ਤੇ, ਹੈਂਡਸ਼ੇਕ ਬਾਅਦ ਗੱਲਬਾਤ ਨਤੀਜਾ ਪੁੱਛਿਆ ਜਾ ਸਕਦਾ ਹੈ:

```rust
let proto = tls.alpn_protocol();
```

## ਪੜ੍ਹ/ਲਿਖ ਸਪਲਿਟ

ਹੈਂਡਸ਼ੇਕ ਬਾਅਦ `TlsStream` ਨੂੰ ਦੋ ਅੱਧਿਆਂ ਵਿੱਚ ਵੰਡਿਆ ਜਾ ਸਕਦਾ ਹੈ, ਤਾਂ ਜੋ ਪੜ੍ਹਨ ਅਤੇ ਲਿਖਣ ਆਪਣੇ-ਆਪ ਚੱਲ ਸਕਣ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ਸਿਰਫ਼ ਇੱਕ `FnOnce(S) -> (R, W)` ਲੈਂਦਾ ਹੈ, ਇਸ ਲਈ TLS ਪਰਤ ਕਿਸੇ ਖਾਸ ਸਾਕੇਟ ਤਰ੍ਹਾ 'ਤੇ ਨਿਰਭਰ ਨਹੀਂ ਹੈ, ਜੋ ਵੀ ਕਲੋਜ਼ਰ ਟਰਾਂਸਪੋਰਟ ਨੂੰ ਵੰਡ ਸਕੇ ਚੱਲੇਗਾ।

ਦੋਵੇਂ ਅੱਧੇ TLS ਸਥਿਤੀ ਅਤੇ ਦੋਵਾਂ ਦਿਸ਼ਾਵਾਂ ਦੇ ਇੱਕ-ਥ੍ਰੈਡ ਲਾਕ ਸਾਂਝੇ ਕਰਦੇ ਹਨ: ਸਿਫ਼ਰ ਪਾਠਨਾ ਸਿਰਫ਼ ਪੜ੍ਹਨ ਵਾਲਾ ਗੇਟ ਆਕ੍ਰਿਤ ਕਰਦਾ ਹੈ, ਰਿਕਾਰਡ ਭੇਜਣਾ ਸਿਰਫ਼ ਲਿਖਣ ਵਾਲਾ ਗੇਟ, ਜਦੋਂ ਇੱਕ ਪਾਰਸ਼ ਨੈੱਟਵਰਕ ਦੀ ਉਡਾਣ ਲੈ ਰਿਹਾ ਹੈ ਤਾਂ ਦੂਜਾ ਪਾਰਸ਼ ਫਿਰ ਵੀ ਭੇਜ ਸਕਦਾ ਹੈ। ਹਰੇਕ ਅੱਧੇ 'ਤੇ `is_ktls_offloaded`, `user_tls_size` ਅਤੇ `alpn_protocol` ਮੌਜੂਦ ਹੈ। ਸਪਲਿਟ ਬਾਅਦ ALPN ਇੱਕ ਬਾਈਟ ਕੈਸ਼ ਵੱਲੋਂ ਜਵਾਬ ਦਿੰਦਾ ਹੈ, `h2` ਅਤੇ `http/1.1` ਤੋਂ ਇਲਾਵਾ ਪ੍ਰੋਟੋਕੋਲ ਸਿਰਫ਼ ਸਪਲਿਟ ਤੋਂ ਪਹਿਲਾਂ `TlsStream` ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

ਹੇਠਲਾ ਪੂਰਾ ਚੱਲ ਸਕਣ ਵਾਲਾ ਉਦਾਹਰਨ `examples/tls_echo.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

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
