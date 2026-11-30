[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Couche de résolution DNS de hio. Elle effectue les requêtes de noms de domaine au sein du runtime asynchrone mono-noyau, sans plus déléguer les appels bloquants synchrones tels que `getaddrinfo` à un pool de threads. Les sockets proviennent de [hio_net](https://docs.rs/hio_net), et le contrat de pilote d'envoi/réception provient de [hio_trait](https://docs.rs/hio_trait).

Les paquets de requête sont écrits dans un tampon pile fixe ; les réponses sont analysées in situ sur le même tampon. Les résultats d'analyse sont mis en cache par TTL au sein du noyau, et les requêtes concurrentes pour un même nom ne génèrent qu'un seul paquet réseau. Pour les hôtes bipiles, les types `A` et `AAAA` sont résolus en parallèle conformément à la RFC 8305, puis la liste d'adresses entrelacées est utilisée pour la course de connexion.

## Caractéristiques principales

- Encodage/décodage sans allocation sur le tas : `encode_query` écrit la question dans un tableau pile de 512 octets, et `decode_reply` lit la réponse en place. Les pointeurs de compression n'autorisent que des sauts strictement vers l'arrière ; le nombre de sauts, les bornes des cibles et les longueurs de noms sont plafonnés. Un pointeur circulaire malveillant aboutira en `PointerLoop` ou `MalformedPkt`.
- Cache TTL compact : liste double LRU à capacité fixe, les slots sont réutilisés depuis la liste de slots libres ; une fois le cache arrivé à sa limite, il ne croît plus. Chaque entrée enregistre l'instant absolu d'expiration, et un hook de récupération à 1 Hz purge les entrées expirées.
- Fusion des requêtes en cours : les requêtes concurrentes pour un même `(nom, type)` partagent un unique `Notify` ; seul le premier appelant accède au réseau, les autres lisent le même résultat après réveil. Si le leader est annulé, un résultat de dépassement de délai est publié, et les retardataires ne restent pas suspendus indéfiniment.
- Course bipile : les requêtes `AAAA` et `A` sont lancées simultanément ; la famille qui réussit d'abord est utilisée immédiatement. Si `A` réussit en premier, l'autre famille bénéficie d'une fenêtre de rattrapage de 50 ms. Si une famille échoue ou renvoie vide, l'autre attend jusqu'à l'expiration de sa propre requête et n'abandonne pas prématurément. À la connexion, les adresses sont triées en alternance IPv6/IPv4 et les tentatives sont espacées de 250 ms. Si la seule tentative en cours échoue, la prochaine adresse est lancée immédiatement ; la première connexion réussie annule toutes les tâches perdantes et réclamation leurs sockets.
- Deux voies, UDP et TCP : les réponses ordinaires transitent par UDP ; lorsque la fonctionnalité `tcp` est activée et que le pilote implémente `TcpDriver`, une réponse portant le drapeau de troncature est automatiquement convertie en requête TCP avec un préfixe de longueur de deux octets.
- Configuration système : `load_system_cfg` lit `/etc/resolv.conf` et `/etc/hosts`. En l'absence des fichiers, il retombe sur `127.0.0.1:53` et une table d'hôtes vide ; le comportement reste cohérent dans un bac à sable ou sous Miri.

## Structure des modules

- `src/codec.rs` : `QType`, `encode_query`, `decode_reply`, `DnsReply` et protection contre les pointeurs de compression.
- `src/conf.rs` : `DnsCfg`, `parse_resolv_conf`, `parse_host_file` et `load_system_cfg`.
- `src/cache.rs` : `DnsCache`, `QueryKey`, table de slots LRU et fusion des requêtes en cours.
- `src/resolver.rs` : `Resolver`, qui gère la table d'hôtes, le cache, les requêtes UDP et la bascule TCP.
- `src/eyeball.rs` : entrelacement des adresses, course de résolution bipile et course de connexion.
- `examples/dns_resolve.rs` : démonstration complète de la résolution, de l'entrelacement des adresses et de la course.

## Exemple d'utilisation

L'exemple exécutable complet ci-dessous correspond à `examples/dns_resolve.rs` :

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Interface de résolution

`Resolver::resolve` interroge dans l'ordre la table d'hôtes, le cache TTL, la fusion des requêtes en cours, puis le réseau UDP, et renvoie la liste d'adresses du type demandé. Les noms de domaine sont convertis en minuscules et privés de leur point final ; les littéraux IP sont renvoyés tels quels.

`Resolver::resolve_auto` est disponible lorsque la fonctionnalité `tcp` est activée. Il suit d'abord le même chemin UDP ; à réception du drapeau de troncature, il bascule automatiquement en requête TCP et écrit le résultat complet dans le même cache.

`connect_happy` résout également les adresses bipiles via `Resolver::resolve_auto` ; une réponse UDP tronquée est d'abord complétée par une requête TCP avant d'entrer dans la course de connexion.

`Resolver::new` utilise l'horloge système et le cache par défaut ; `Resolver::with_cache` accepte un cache personnalisé, pratique pour les tests ou le partage de résultats existants.

## Interface d'encodage/décodage

`QType` représente `A` ou `AAAA`. `encode_query` écrit une requête récursive dans le tableau de 512 octets de l'appelant et renvoie la longueur ; `decode_reply` valide le numéro de transaction, le bit de réponse et les pointeurs de compression, puis extrait le drapeau de troncature, le TTL minimal et les enregistrements d'adresse.

## Interface de configuration

`DnsCfg` conserve la liste des serveurs de noms, la table d'hôtes, le délai d'attente par tentative et le nombre de passes de retry. Le délai par défaut est de 250 ms, avec deux passes de retry.

`parse_resolv_conf` et `parse_host_file` sont des fonctions de parsing de texte pur, sans accès au système de fichiers. `load_system_cfg` lit les fichiers de la plateforme et remplit la configuration ; en l'absence de fichiers, le serveur de boucle et la table d'hôtes vide sont conservés.

## Interface de cache

`DnsCache` utilise `QueryKey` comme clé pour stocker les listes d'adresses. `insert` écrit avec un TTL en secondes, `get` lit et met à jour l'ordre LRU, et `evict_expired` purge immédiatement les entrées expirées. Si le cache est créé dans un contexte de noyau, un hook de récupération à 1 Hz est enregistré automatiquement.

## Interface de course

`interleave_addr_li` génère une liste d'adresses cibles en alternance IPv6/IPv4.

`race_resolve` résout les deux familles en parallèle ; la famille qui arrive d'abord est utilisée immédiatement, tandis que l'autre bénéficie d'une fenêtre de rattrapage de 50 ms.

`race_connect` lance les tentatives de connexion une à une à l'intervalle indiqué ; dès que le premier résultat réussi est renvoyé, les autres tâches sont annulées.

`connect_happy` est disponible lorsque la fonctionnalité `tcp` est activée ; il regroupe la résolution, l'entrelacement des adresses et la course de connexion en un seul appel, et renvoie le flux vainqueur ainsi que l'adresse de l'autre extrémité.
