[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

La couche TLS de hio. Elle pilote directement la machine à états sans tampon de [rustls](https://docs.rs/rustls), exécutée sur n'importe quel flux `AsyncReadRent + AsyncWriteRent`, sans plus maintenir de tampons de réception et d'envoi de 16 Ko en permanence par connexion.

Le texte chiffré est lu dans un bloc du pool de tampons puis traité sur place par rustls ; le texte en clair déchiffré est écrit directement dans le tampon de l'appelant. Un bloc est immédiatement restitué au pool dès qu'il est entièrement consommé. Les connexions en veille avec keep-alive n'occupent aucun bloc de tampon, et la machine à états en espace utilisateur fait environ 1,2 Ko.

Sur Linux, avec la fonctionnalité `ktls` activée, dès la fin de la poignée de main les clés de réception et d'envoi sont confiées au noyau : la protection des enregistrements est déportée dans le socket, la mémoire TLS en espace utilisateur tombe à 0, et des émetteurs sans copie comme `send_file` peuvent opérer directement sur la connexion chiffrée.

## Caractéristiques principales

- Machine à états sans tampon : la connexion ne conserve que l'état et la table de clés de rustls, sans double tampon d'enregistrements extensible.
- Occupation nulle en veille : la fenêtre de texte chiffré (`rx_buf`) et le texte en clair mis en attente (`PlainBuf`) sont deux blocs alloués à la demande, indépendants ; chacun est immédiatement restitué au `BufPool` lorsqu'il est vidé ou en veille, `live_block_cnt` retombe à 0 ; la fenêtre de texte chiffré grandit à la demande à partir de 4 Ko.
- Lecture/écriture en flux au niveau enregistrement : chaque opération traite un enregistrement à la fois ; les grands tampons sont découpés automatiquement et le texte en clair résiduel d'un petit tampon est mis en attente pour la lecture suivante.
- Fermeture demi-paire propre : en espace utilisateur, `shutdown` envoie d'abord `close_notify` avant de fermer la direction d'écriture sous-jacente ; après fermeture par l'autre partie, la lecture renvoie 0, et une troncature renvoie `UnexpectedEof`.
- Délégation au noyau : avec la fonctionnalité `ktls`, le module `tls` du noyau est détecté automatiquement ; si la poignée de main est terminée et qu'aucune donnée résiduelle ne subsiste, la bascule vers le noyau s'effectue. Si le noyau ne le supporte pas, on reste sans interruption en espace utilisateur.
- Transparence du pilote : `TlsStream` transmet `AsDriverSock`, ce qui permet à `hio_fs::send_file` d'écrire directement sur le flux TLS.
- Négociation ALPN : `alpn_protocol` renvoie le protocole d'application choisi lors de la poignée de main ; `h2` et `http/1.1` sont stockés dans un octet de marquage, lisible même après délégation au noyau.
- Séparation full-duplex : `into_split_with` divise la connexion en moitiés lecture et écriture selon le closure fournie par l'appelant ; les deux côtés partagent le même état TLS, chaque direction dispose d'un verrou mono-cœur, et lecture et écriture peuvent progresser simultanément.

## Sémantique après délégation au noyau

Une fois la protection des enregistrements déportée dans le noyau, l'espace utilisateur n'analyse plus aucun enregistrement TLS, d'où trois différences :

- Si le transport ne prend pas en charge les messages de contrôle `TLS_GET_RECORD_TYPE` (cmsg de `recvmsg`), les enregistrements de contrôle post-poignée de main (comme `NewSessionTicket` de TLS 1.3, `close_notify`) feront échouer la lecture du noyau avec `EIO` au lieu d'être renvoyés en texte en clair. Côté serveur délégué, si l'autre partie lit avec `recv`/`read` ordinaires, il faut définir `send_tls13_tickets = 0`.
- Le noyau ne peut pas émettre `close_notify` de manière proactive ; après délégation, `shutdown` ne réalise qu'une fermeture demi-paire TCP.
- La mise à jour des clés (KeyUpdate) et le cache de billets de session sont libérés avec la machine à états en espace utilisateur ; ils ne sont plus maintenus après délégation.

## Structure des modules

- `src/stream.rs` : `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` et le pilote de la machine à états.
- `src/ktls.rs` : conversion pure Rust des clés de flux vers `KtlsKey`, ainsi que la détection du protocole de haut niveau `tls` dans le noyau Linux.
- `src/error.rs` : `TlsError` et sa mappage vers `io::Error`.
- `examples/tls_echo.rs` : démonstration complète de la poignée de main, de l'écho et de la fermeture.

## Utilisation

Le client utilise `TlsConnector::connect`, le serveur utilise `TlsAcceptor::accept`. Tous deux acceptent n'importe quel flux implémentant `TlsIo` et peuvent partager le même `BufPool`.

Pour activer la délégation au noyau, d'abord activer l'extraction des clés, puis activer la fonctionnalité `ktls` dans la compilation Linux :

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Après avoir défini `alpn_protocols` dans la configuration rustls, le résultat de la négociation est consultable à la fin de la poignée de main :

```rust
let proto = tls.alpn_protocol();
```

## Séparation lecture/écriture

Une fois la poignée de main terminée, `TlsStream` peut être découpé en deux moitiés, permettant à la lecture et à l'écriture de progresser indépendamment :

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` n'accepte qu'un `FnOnce(S) -> (R, W)` ; la couche TLS ne dépend donc d'aucun type de socket concret, n'importe quel closure capable de séparer le transport convient.

Les deux moitiés partagent l'état TLS et les verrous mono-cœur des deux directions : la lecture du texte chiffré n'occupe que le verrou de lecture, l'envoi d'un enregistrement n'occupe que le verrou d'écriture ; si un côté attend le réseau, l'autre peut toujours envoyer. Chaque moitié expose `is_ktls_offloaded`, `user_tls_size` et `alpn_protocol`. Après séparation, le résultat ALPN est fourni par un octet de cache ; les protocoles autres que `h2` et `http/1.1` ne sont signalés que par `TlsStream` avant la séparation.

L'exemple complet et exécutable ci-dessous correspond à `examples/tls_echo.rs` :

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
