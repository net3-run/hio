//! Turns one loaded bundle into reusable TCP and QUIC server configurations.

use std::{sync::Arc, time::SystemTime};

use graviola_quic::hashing::{Hash, Sha256};
use hio_cert_trait::{CertBundle, CertChain, PrivateKey};
use rustls::{
  ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer},
  sign::{CertifiedKey, SingleCertAndKey},
};
use rustls_graviola_quic::default_provider;

use crate::{
  CertStoreCfg, SharedCfg, SharedQuicServerConfig, der::parse_not_after, error::CertError,
};

/// Certificate material shared by both cached server configurations.
pub(crate) struct Prepared {
  /// Configuration for a TCP TLS listener.
  pub(crate) tcp: SharedCfg<ServerConfig>,
  /// Configuration for a QUIC TLS endpoint.
  pub(crate) quic: SharedQuicServerConfig,
  /// Leaf certificate expiry.
  pub(crate) not_after: SystemTime,
  /// SHA-256 digest of the leaf certificate DER.
  pub(crate) sha256: [u8; 32],
}

/// Builds the shared configurations one bundle describes.
///
/// The private key is loaded and matched against the leaf certificate through
/// the graviola provider, the leaf expiry is parsed from DER without an X.509
/// dependency, and both configurations share the parsed
/// [`CertifiedKey`].
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub(crate) fn prepare(bundle: CertBundle, cfg: &CertStoreCfg) -> Result<Prepared, CertError> {
  let CertBundle { chain, key, .. } = bundle;
  let chain = chain_der(chain)?;
  let key = key_der(key)?;
  let certified = CertifiedKey::from_der(chain, key, &default_provider())?;
  let leaf = certified.cert.first().ok_or(CertError::EmptyChain)?;
  let not_after = parse_not_after(leaf.as_ref()).ok_or(CertError::InvalidValidity)?;
  let mut sha256 = [0_u8; 32];
  sha256.copy_from_slice(Sha256::hash(leaf.as_ref()).as_ref());
  let certified = Arc::new(certified);
  let tcp = build_cfg(&certified, cfg.alpn_tcp.clone())?;
  let quic = build_cfg(&certified, cfg.alpn_quic.clone())?;
  Ok(Prepared {
    tcp,
    quic,
    not_after,
    sha256,
  })
}

/// Decodes the certificate chain into DER entries, leaf first.
fn chain_der(chain: CertChain) -> Result<Vec<CertificateDer<'static>>, CertError> {
  let der_li = match chain {
    CertChain::Pem(pem) => {
      let mut reader = pem.as_bytes();
      rustls_pemfile::certs(&mut reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(CertError::Pem)?
    }
    CertChain::Der(der_li) => der_li
      .into_iter()
      .map(|der| CertificateDer::from(der.into_vec()))
      .collect(),
  };
  if der_li.is_empty() {
    return Err(CertError::EmptyChain);
  }
  Ok(der_li)
}

/// Decodes the private key into a rustls key handle.
fn key_der(key: PrivateKey) -> Result<PrivateKeyDer<'static>, CertError> {
  match key {
    PrivateKey::Pem(pem) => {
      let mut reader = pem.as_bytes();
      rustls_pemfile::private_key(&mut reader)
        .map_err(CertError::Pem)?
        .ok_or(CertError::MissingKey)
    }
    PrivateKey::Der(der) => {
      PrivateKeyDer::try_from(der.into_vec()).map_err(|_| CertError::InvalidKey)
    }
  }
}

/// Builds one server configuration around the shared certified key.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn build_cfg(
  certified: &Arc<CertifiedKey>,
  alpn: Vec<Vec<u8>>,
) -> Result<SharedCfg<ServerConfig>, CertError> {
  let provider = Arc::new(default_provider());
  let mut cfg = ServerConfig::builder_with_provider(provider)
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_cert_resolver(Arc::new(SingleCertAndKey::from(Arc::clone(certified))));
  cfg.alpn_protocols = alpn;
  Ok(Arc::new(cfg))
}
