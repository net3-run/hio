[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Le socle public de la pile réseau hio. Il regroupe au même niveau les parties partagées par les différents backends de transport : le parsing in situ des littéraux d'adresse, les pools de tampons créés paresseusement par noyau, le constructeur d'options de socket, ainsi que les poignées de socket linéaires non encore adoptées par un quelconque noyau.

L'interface est conçue autour d'une boucle d'événements monocore. `NetCore<D>` détient un pilote et un pool de tampons, `Unbound<D>` représente un socket configuré mais non enregistré, `ToSockAddr` ne résout que les adresses numériques, sans consultation de nom de domaine.

## Caractéristiques principales

- Résolution d'adresse sans allocation : `to_sock_addr` et `first_sock_addr` de `ToSockAddr` parsent le texte in situ en `SocketAddr`, sans résolution de nom de domaine. `SingleAddrIter` conserve le résultat dans une `Option<SocketAddr>` sur pile ; `size_hint`, `count` et `ExactSizeIterator::len` en sont tous déduits à partir de ce seul champ. Les implémentations couvrent `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` et `&T` ; un texte invalide renvoie `NetError::InvalidAddr`, une source vide renvoie `NetError::EmptyAddr`.
- Pool de tampons paresseux : `NetBufPool<D>` utilise deux `OnceCell` pour stocker respectivement le pool géré par le pilote et le pool d'arènes local. `NetBufPool::new` et `NetCore::new` ne créent que des emplacements vides, sans allouer de tampons ; `driver_pool` ne sollicite `NetDriver::buf_pool_new` qu'au premier appel, l'échec n'est pas mis en cache et le prochain appel réessaie ; `local_pool` ne crée le pool via `BufPool::with_cfg` qu'au premier appel. `alloc(size)` sélectionne la plus petite `SizeClass` pouvant contenir `size`, `alloc_class(class)` prend directement la classe de taille spécifiée.
- Crochet de réclamation à 1 Hz : si, au moment de sa création, le pool local se trouve déjà dans un `hio_exec::CoreContext`, il s'enregistre via `hio_exec::try_register_reclaim` comme `ReclaimHook` ; le tick de réclamation par seconde de l'exécuteur appelle alors `on_reclaim` pour libérer les arènes inactives. `is_reclaim_registered` rapporte le résultat de l'enregistrement ; hors contexte, le pool reste non enregistré, ce qui permet de le créer avant la boucle de démarrage. `trim_idle_rss(now_ns)` déclenche manuellement le même flux de réclamation si le pool existe déjà ; un pool non créé n'est pas instancié par cet appel. `NetBufPool` désenregistre le crochet à sa destruction.
- Poignée linéaire non liée : `Unbound<D>` encapsule `NetDriver::UnboundSock`, conserve `Domain` et `SockType`, et se déplace par valeur entre threads. `adopt` consomme la poignée et invoque `NetDriver::sock_adopt` sur le noyau cible ; un même descripteur ne peut donc pas être enregistré deux fois. `SockOpt` est un constructeur copiable pour `SockCfg`, offrant `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` et `with_v6_only`. `NetCore<D>` partage pilote et pool par deux `Rc` ; `clone` n'incrémente que le compteur de référence.
- Faible couplage et absence de synchronisation inter-thread : la crate ne dépend, outre `thiserror`, que de `hio_trait`, `hio_buf` et `hio_exec`, sans dépendre de `hio_sync`, `hio_dns` ni de crate de protocole. `NetBufPool` utilise `PhantomData<*mut ()>` pour rester `!Send + !Sync` ; `NetCore<D>` hérite de la même contrainte via son `Rc<NetBufPool<D>>` interne. Le passage inter-thread ne déplace que la propriété de `Unbound<D>`. L'état du pool est organisé par `Rc`, `Cell` et `RefCell`, sans instructions atomiques ni verrous.

## Structure des modules

- `src/lib.rs` : déclarations de modules, documentation de la crate, contraintes lint globales et ré-exports à la racine de la crate.
- `src/error.rs` : branches d'échec de `NetError`, alias `Result<T>` et conversion vers `std::io::Error`.
- `src/addr.rs` : `ToSockAddr`, `SingleAddrIter` et l'ensemble des implémentations de sources d'adresse.
- `src/pool.rs` : `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` et `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs` : `SockOpt`, `Unbound<D>` et `NetCore<D>`.
- `examples/net_base.rs` : démonstration complète de la résolution d'adresse, du pool de tampons paresseux et des sockets non liés.

## Exemples d'utilisation

L'exemple complet et exécutable ci-dessous correspond à `examples/net_base.rs` :

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Contexte de conception

`ToSocketAddrs` de la bibliothèque standard confie le texte à la résolution de nom de domaine, ce qui peut entraîner des allocations et un blocage, et couple la résolution numérique et la résolution nominale sur un même chemin. `hio_net` ne traite que les adresses numériques : le texte est confié in situ à `SocketAddr::parse`, et les chaînes de nom de domaine sont laissées au niveau supérieur, `hio_dns`. `ToSockAddr` unifie via un trait les sources texte, `SocketAddr`, tuples adresse-port et tableaux ; le code de protocole n'a pas à distinguer quel type a été fourni par l'appelant. `SingleAddrIter` permet de retourner un résultat unique sous forme d'itérateur, sans boîte ni allocation de `Vec`.

Le choix du pool de tampons dépend de savoir si les connexions utilisent réellement la réception gérée. Un programme qui ne fait que lire/écrire sur des sockets classiques n'a pas besoin du pool du pilote ; un programme qui effectue peu de parsing protocolaire n'a pas non plus besoin de grandes arènes. Les deux `OnceCell` reportent la création au premier emprunt ; `NetBufPool::new` ne génère aucune allocation sur le tas, `NetCore::new` n'alloue qu'un `Rc` pour la poignée partagée. L'échec de `driver_pool` n'est pas écrit dans l'emplacement, évitant qu'une erreur transitoire ne rende le pool définitivement indisponible. Le pool du pilote est alloué par le backend en blocs de taille fixe, le pool local mappe des arènes par classe de taille ; leurs usages diffèrent, donc l'un ne déclenche pas l'autre.

L'arène s'étend lors des pics de trafic ; une fois le pic passé, les blocs inactifs continuent d'occuper des pages mappées. Chaque noyau dispose déjà du tick de réclamation de l'exécuteur ; il suffit au pool de s'enregistrer comme `ReclaimHook`, sans timer ni thread de fond. Une granularité de une seconde est suffisante pour récupérer la mémoire inactive sans que la réclamation elle-même devienne une charge. La réclamation est accrochée à l'exécuteur plutôt qu'au pool : le déterminisme de l'inactivité a une source d'horloge unifiée, le pool n'a pas besoin de détenir de timer, ni de supposer qu'il se trouve dans une boucle en cours d'exécution.

Un descripteur de socket ne peut être enregistré qu'une seule fois ; `Unbound` encode cette contrainte dans le système de types via un `adopt` consommateur : la poignée est transmise par valeur, et la valeur d'origine n'existe plus après adoption. L'état du pool appartient à un seul noyau ; `!Send + !Sync` de `NetBufPool` transforme tout partage inter-thread en erreur de compilation. Entre cœurs, on ne déplace que `Unbound`, dont la poignée brute est `Send`. Ainsi, aucun comptage atomique ni verrou n'est nécessaire : la justesse est garantie par la propriété, non par des primitives de synchronisation.
