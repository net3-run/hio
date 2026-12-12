# hio

Environnement asynchrone multiplateforme, mono-fil par cœur, à faible consommation mémoire, conçu spécifiquement pour les moteurs de stockage et la transmission réseau multipath.

Chaque cœur d'exécution gère de manière indépendante sa boucle d'événements privée et son pool mémoire ; les chemins critiques sont dépourvus d'opérations atomiques et de concurrence sur les verrous, et la mémoire physique inoccupée est restituée automatiquement au système d'exploitation une fois la pointe de forte concurrence retombée.

## Évaluation des performances

Compilation native sur 11 machines réelles, comparaison à la même machine contre `tokio`, `smol`, `compio`, `monoio` et diverses bibliothèques de canaux, de files d'attente et de tampons d'octets, couvrant Linux (x86_64, aarch64), macOS et Windows, soit 103 scénarios comparables au total. Le facteur d'accélération moyen géométrique sur l'ensemble des scénarios est de ×1,4 (une valeur supérieure à 1 indique que hio est plus rapide) :

| Plateforme | Nombre de machines | Facteur d'accélération moyen géométrique |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Les primitives de synchronisation (×6,6), la résolution de noms de domaine (×4,4), les temporisateurs (×3,8), les signaux (×3) et la dérivation de tâches (×2,6) sont en tête ; les canaux, le réseau et le client de requêtes ont rattrapé la référence (×1). Seule la table de slots (×0,7) reste en retard. Les améliorations sont documentées dans [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Le résumé par catégorie, la comparaison scénario par scénario et les détails par machine sont disponibles dans le [rapport de benchmark](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Caractéristiques clés

- Ordonnancement mono-cœur : en-tête de tâche à compteur biaisé de 56 octets, anneau de disponibilité fixe de 2 Ko avec liste chaînée de débordement intrusive, roue temporelle hiérarchique à bitmap de 4 Ko ; mémoire résidente en mono-cœur inférieure à 64 Ko, aucune instruction atomique sur le chemin chaud.
- Réutilisation élastique des pages physiques : la table de slots à bitmaps à deux niveaux pour les micro-pages de 4 Ko, associée à un `PagedGenSlab` sans prédicat et à une borne inférieure monotone par génération pour éviter les faux positifs ; un pool de tampons à cinq niveaux d'alignement de pages restitue automatiquement la mémoire physique en fonction d'un seuil glissant. Avec le module `idle` de `hio_tcp`, chaque connexion TCP inactive sur Linux ne consomme que 15 octets de tas pour 20 000 connexions inactives (311,2 KiB au total ; voir [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) et [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Pilote natif multiplateforme : Linux utilise par défaut `io_uring` sur les noyaux modernes (5.1+) avec délégation au noyau, avec repli automatique vers `epoll` sur les anciens noyaux ou conteneurs restreints ; le backend est sélectionnable via `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND`, et le backend réellement actif est consultable via `Runtime::backend()` ; macOS adapte les niveaux de service cœur performant/efficace et les indices d'octets d'événements ; Windows intègre la sonde zéro octet et la boucle d'entrée/sortie sans thread. Chaque plateforme compile des paquets isolés et indépendants.
- Réglage adaptatif par plateforme : à la compilation, détection du mode basse consommation, des quotas CPU cgroup et du nœud local NUMA ; bascule automatique en attente par interruption, évitement du thread de polling du noyau et allocation des files circulaires sur le nœud local ; les threads bloquants sont relégués selon la plateforme (niveau de service d'arrière-plan sur macOS, EcoQoS sur Windows, restriction à l'ensemble des cœurs éco sur Linux) ; surchargeable via `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Tranches de capacités orthogonales : socle réseau, transmission en flux, datagrammes, sockets de domaine local, lecture/écriture de fichiers, résolution de noms, transmission chiffrée et requêtes HTTP, mutuellement découplées ; activation des fonctionnalités à la demande, coût de compilation nul pour les modules non activés.
- Bail de propriété pur : l'ensemble de la pile repose sur un modèle de bail de propriété et de fenêtre gérée en zéro copie ; le flux chiffré utilise un chiffrement/déchiffrement in situ sans double tampon, avec prise en charge du déchargement côté noyau ; le moteur de requêtes exploite une clé de site en ligne et un balayage vectoriel de largeur de mot.

## Architecture par couches de paquets

L'espace de travail est structuré en couches selon la direction des dépendances : contrat, fondations, bases POSIX, backend, ordonnancement, domaines et protocoles, applications, façade, ainsi qu'un kit d'évaluation inter-temps d'exécution. Chaque couche ne dépend que de la couche inférieure ; ses membres peuvent être publiés indépendamment.

1. Couche de contrat : `hio_trait` (protocole de décomposition des tampons, topologie matérielle, réveil inter-cœurs et traits de pilote orthogonaux).
2. Couche de base : `hio_slab` (listes intrusives et table de slots micro-pages), `hio_buf` (décomposition de pointeurs bruts, tampons de tranches non atomiques, cinq niveaux de pool mémoire et combinateurs de flux génériques), `hio_queue` (anneaux de mémoire partagée sans verrou inter-processus, table de slots à verrou séquentiel et synchronisation d'attente par adresse).
3. Couche de base POSIX : `hio_posix` (encapsulation POSIX partagée par les backends Linux et macOS), `hio_linux_sys` (primitièmes système partagées par les deux boucles d'événements Linux), `hio_fsblock` (moteur de fichiers bloquant, générant le routage des pilotes de fichiers via `fs_driver_impl!`), `hio_reactor` (moteur de disponibilité partagé par les deux boucles d'événements POSIX, générant le routage des pilotes de socket via `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` et `uds_driver_impl!`).
4. Couche des backends : `hio_uring` (connexion directe au cycle `io_uring` sans encapsulation, le gestionnaire multi-shot partagé utilise la machine à états `multishot`), `hio_linux` (adaptation automatique entre `io_uring` et `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, le backend de tests de chaos déterministes en mémoire pure `hio_mock` et le backend bare-metal `hio_bare`. Les pilotes de socket et de fichiers de `hio_epoll` et `hio_mac` sont générés par les macros de la couche de base ; seules la boucle d'événements, les poignées publiques et les appels système de la plateforme sont conservés.
5. Couche de planification : `hio_exec` (boucle d'événements mono-cœur et pool bloquant à démarrage différé), `hio_sync` (primitives de synchronisation inlinées sur pile, sans allocation en tas), `hio_mesh` (grille de canaux inter-cœurs à allocation differte sous demande), `hio_chan` (canaux bloquants et asynchrones sans verrou).
6. Couches de domaine et de protocole : `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` et `hio_req`, ainsi que `hio_http_base` commun au client et au serveur (grammaire des champs, Huffman et entiers préfixés communs à HTTP/1.1, HTTP/2 et HTTP/3), `hio_h2` (HPACK, codage-décodage des trames RFC 9113 et porte de diffusion inter-générations sur noyau unique) et `hio_http1` (balayage SIMD des octets de contrôle, table de jetons RFC 9110, découpage des lignes de champs, fenêtre de prélecture et décodage chunked).
7. Couche applicative : `hio_srv` (serveur HTTP/1.1, HTTP/2 et HTTP/3), `hio_srv_mw` (middleware HTTP générique : IP client fiable, CORS, limitation de la taille du corps de requête et délai d'exécution), `hio_restart` (reprise sans interruption des écouteurs et redirection via eBPF), `hio_quic` (transport QUIC), `hio_quic_dcid` (format des ID de connexion cible QUIC, partagé entre la pile en espace utilisateur et la redirection au redémarrage eBPF), `hio_h3` (HTTP/3 et QPACK), `hio_api_core` (noyau RPC monocœur icode), `hio_api_cookie` (middleware et extracteur de cookies d'appareil), `hio_api_captcha` (extracteur d'identifiants de réessai de captcha), `hio_api_gen` (balayage d'API sans macro et génération de code), `hio_cert` (cache de certificats dynamique monocœur) et `hio_cert_trait` (contrat de chargement des certificats).
8. Couche de façade : `hio_macro` (macros procédurales sans dépendance, uniquement sur la bibliothèque standard) et la façade statique de haut niveau `hio` (le nom du package et celui de la bibliothèque sont tous deux `hio` ; les réglages internes et les symboles de raccordement sont masqués par `#[doc(hidden)]`).
9. Suites d'évaluation : `hio_bench` (références de performance inter-runtime) et `hio_bench_mem` (preuve de la mémoire des connexions inactives en processus isolé).

## Utilisation et interfaces

Pour la décomposition des tâches et l'évolution de l'architecture, voir [issue](https://atomgit.com/net3/hio/tree/main/issue). Le nom du package de façade est `hio`, et le nom de la bibliothèque est `hio`.

Par défaut, la façade active `macro`, `epoll` et `uring` ; les exemples monocœur ci-dessous nécessitent d'activer la fonctionnalité `req` (qui inclut implicitement `tcp`, `dns`, `tls` et `fs`), tandis que les exemples multicœur nécessitent d'activer `tcp`.

La façade expose également la table de slots générique `hio::slab`, la grammaire et le codage-décodage des formats sur le fil de `hio::http`, ainsi que le backend de test déterministe `hio::mock` ; les implémentations de protocole et les tests peuvent les réutiliser directement, sans connexion directe aux paquets sous-jacents.

Exemple minimaliste d'exécution mono-cœur :

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Créer un client et émettre une requête HTTPS, lire le corps complet de la réponse
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Interfaces pratiques

La façade `hio::tcp` ajoute des fonctions pratiques basées sur le noyau courant, éliminant la création manuelle de `NetCore` :

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused` : lie une adresse d'écoute sur le noyau runtime courant ; le second active le réemploi d'adresses.
- `connect` : connecte à une adresse numérique.
- `connect_host` (nécessite la fonctionnalité `dns`) : connexion directe à partir d'une adresse IP littérale ; les noms de domaine sont résolus alternativement en A/AAAA, puis les adresses sont testées en parallèle avec des décalages temporels. Une adresse défaillante ou morte ne coûte qu'une fraction d'un RTT.
- `hio::current_resolver` / `hio::try_current_resolver` : obtient le résolveur thread-local du cœur courant.

Interfaces pratiques pour les tampons et les fichiers :

- `hio::buf::ReadRentExt::append(buf)` : lit directement dans la capacité restante d'un `Vec` et étend sa longueur ; renvoie `Ok(0)` si la capacité libre est nulle, sans allocation intermédiaire.
- `AsyncWriteAtRent::write_at(&self, buf, off)` : l'écriture positionnée passe à un récepteur partagé ; le backend soumet avec un décalage explicite, et plusieurs écritures sur des intervalles disjoints peuvent être simultanément en cours.

Exemple d'écoute symétrique multi-cœurs (coût nul en file inter-cœurs) :

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Lier et réutiliser l'adresse d'écoute
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Réception dans une fenêtre gérée, puis réécriture à l'identique (`write` adapte automatiquement le zéro-copiage en fonction de la taille de la charge utile)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
