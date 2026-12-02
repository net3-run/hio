//! Self-signed TLS material shared by the TLS and HTTP request scenes.
//!
//! Both suites need one trusted certificate pair with session resumption and
//! tickets under their own control, so the construction lives here instead of
//! being copied beside each scene.

use std::sync::Arc;

use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  client::Resumption,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
  version::TLS13,
};

/// One client and server configuration built from a shared certificate.
pub(crate) struct CertPair {
  /// Configuration handed to the client.
  pub client: ClientConfig,
  /// Configuration every server handler terminates with.
  pub server: Arc<ServerConfig>,
}

/// Knobs that differ between the TLS and HTTP scenes.
pub(crate) struct CertOpt {
  /// Host name the certificate carries; an IP literal is written as an IP SAN.
  pub host: &'static str,
  /// ALPN protocol both peers negotiate, when the scene uses one.
  pub alpn: Option<&'static [u8]>,
  /// Restrict both peers to TLS 1.3.
  pub tls13_only: bool,
  /// Let the server issue tickets and the client keep its session.
  pub resume: bool,
}

/// Builds one self-signed certificate pair trusted by both peers.
pub(crate) fn build(opt: CertOpt) -> CertPair {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![opt.host.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));

  let mut root_li = RootCertStore::empty();
  root_li.add(cert_der.clone()).expect("tls trust anchor");
  let mut client = if opt.tls13_only {
    ClientConfig::builder_with_protocol_versions(&[&TLS13])
      .with_root_certificates(root_li)
      .with_no_client_auth()
  } else {
    ClientConfig::builder()
      .with_root_certificates(root_li)
      .with_no_client_auth()
  };
  if let Some(alpn) = opt.alpn {
    client.alpn_protocols = vec![alpn.to_vec()];
  }
  if !opt.resume {
    // Without a ticket the client never has a session to resume, so this only
    // makes the full-handshake intent explicit on both sides.
    client.resumption = Resumption::disabled();
  }

  let mut server = if opt.tls13_only {
    ServerConfig::builder_with_protocol_versions(&[&TLS13])
      .with_no_client_auth()
      .with_single_cert(vec![cert_der], key)
      .expect("tls server config")
  } else {
    ServerConfig::builder()
      .with_no_client_auth()
      .with_single_cert(vec![cert_der], key)
      .expect("tls server config")
  };
  if let Some(alpn) = opt.alpn {
    server.alpn_protocols = vec![alpn.to_vec()];
  }
  if !opt.resume {
    // A session ticket would let a later connection skip the full handshake a
    // scene measures, so a non-resuming pair never issues one.
    server.send_tls13_tickets = 0;
  }
  CertPair {
    client,
    server: Arc::new(server),
  }
}
