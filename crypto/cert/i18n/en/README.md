[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/crypto/cert/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/crypto/cert/i18n/zh/README.md)

# hio_cert

hio's single-core dynamic certificate cache.

A TLS listener or QUIC endpoint fetches the server-side configuration from the cache by hostname. A cold hostname triggers the load only once, and the load is completed by the `CertLoader` in [hio_cert_trait](https://atomgit.com/net3/hio/blob/main/crypto/cert_trait/i18n/zh/README.md); concurrent requests for the same hostname share that single load, and a wildcard certificate covers all of its single-level subdomains with one copy.

The cache holds no cross-core primitives: state lives in `Rc`, `RefCell`, and `Cell`. Only the shared configuration required by the rustls constructor uses `Arc`.

## Core Features

- On-demand SNI loading: certificates are loaded through the async `CertLoader` contract in `hio_cert_trait`. Each certificate is parsed once; the private key is matched to the leaf certificate by the graviola provider, and every entry retains both a TCP and a QUIC server configuration.
- Cache stampede protection: concurrent misses for the same hostname trigger only one load. Each host has its own `Notify` to wake all waiters; the in-flight load table is bounded, all queued requests are woken when a slot is released, and each load has a timeout.
- Independent negative cache: "no certificate" and "loaded but already expired" are cached for one minute; transient loader errors use a shorter backoff, and `remove` is never called.
- Default S3-FIFO eviction: new entries enter the small queue, reused entries are promoted to the main queue, and pure scans do not pollute the main queue; LRU is also selectable, and `max_cert_cnt` caps the number of host entries.
- Expiration follows two paths: when an entry past its `not_after` is hit, it is removed, reported back to the loader, and reloaded once; if the reload is still expired, it is reported again and written to the negative cache. One scanner task per core removes entries expiring within a day, reports already-expired certificates, and cleans up idle entries and the negative cache.
- A wildcard certificate covers all single-level subdomains; the top-level domain is resolved separately. A default-scope certificate answers any host, including clients that do not send SNI.
- `resolve_tcp` and `resolve_quic` share the same entry but return configurations with their respective ALPN lists; before renewed certificates are published on other cores, `invalidate` can be used to discard the host, its negative answers, and the shared default entry. The default entry serves all hosts, so other hosts that depend on it will also reload the next time they are resolved.
- Leaf certificate validity is parsed by a pure-Rust DER reader supporting RFC 5280 `UTCTime` and `GeneralizedTime`; the leaf certificate fingerprint uses graviola's SHA-256.
- Read the coarse-grained wall clock cached by the current `hio` executor directly via `ExecClock` (falling back to the system clock when no runtime is available), avoiding frequent system calls on handshake and scan paths.
- Expose the `bundle` submodule (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) and `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) for downstream reuse of certificate parsing, kTLS server configuration, and `SSL_CERT_FILE`/`SSL_CERT_DIR` client trust validation.

## Configuration

Initial policy for `CertStoreCfg::new`:

- Defaults to `EvictPolicy::S3Fifo`.
- Exact and wildcard entries have count limits; idle lifetime is disabled by default.
- In-flight loads are bounded in count, and each load has a timeout.
- Negative answers have a lifetime; transient failures use a shorter one, and both are subject to their own count limits.
- How far ahead of expiration entries are swept, and the interval between background scans.
- The ALPN lists for TCP and QUIC default to empty and must be set explicitly.

## Usage

The following example corresponds to `examples/static_cert.rs`.

```rust
//! Serves the same fixture certificate to TCP and QUIC through the cache.
//!
//! The default scope responds to both named hosts and clients that do not send SNI,
//! the cache builds TCP and QUIC server configurations for their respective ALPN lists in a single load.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
