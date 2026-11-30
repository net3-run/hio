# hio

Environnement asynchrone multiplateforme, mono-fil par cœur, à faible consommation mémoire, conçu spécifiquement pour les moteurs de stockage et la transmission réseau multipath.

Chaque cœur d'exécution gère de manière indépendante sa boucle d'événements privée et son pool mémoire ; les chemins critiques sont dépourvus d'opérations atomiques et de concurrence sur les verrous, et la mémoire physique inoccupée est restituée automatiquement au système d'exploitation une fois la pointe de forte concurrence retombée.

## Caractéristiques clés

- Ordonnancement mono-cœur : en-tête de tâche à compteur biaisé de 56 octets, anneau de disponibilité fixe de 2 Ko avec liste chaînée de débordement intrusive, roue temporelle hiérarchique à bitmap de 4 Ko ; mémoire résidente en mono-cœur inférieure à 64 Ko, aucune instruction atomique sur le chemin chaud.
- Récupération élastique des pages physiques : table de slots à double couche de cartes de bits pour micro-pages de 4 KB, combinée à une borne inférieure de génération monotone pour prévenir les faux positifs ; pool de tampons alignés sur page en cinq niveaux restituant automatiquement la mémoire physique selon une jauge à glissement ; mémoire utilisateur inférieure à 13 MB pour cent mille connexions inactives.
- Pilote natif multiplateforme : Linux utilise par défaut `io_uring` sur les noyaux modernes (5.1+) avec délégation au noyau, avec repli automatique vers `epoll` sur les anciens noyaux ou conteneurs restreints ; le backend est sélectionnable via `RuntimeBuilder::backend` / `Backend` ou `HIO_LINUX_BACKEND`, et le backend réellement actif est consultable via `Runtime::backend()` ; macOS adapte les niveaux de service cœur performant/efficace et les indices d'octets d'événements ; Windows intègre la sonde zéro octet et la boucle d'entrée/sortie sans thread. Chaque plateforme compile des paquets isolés et indépendants.
- Réglage adaptatif par plateforme : à la compilation, détection du mode basse consommation, des quotas CPU cgroup et du nœud local NUMA ; bascule automatique en attente par interruption, évitement du thread de polling du noyau et allocation des files circulaires sur le nœud local ; les threads bloquants sont relégués selon la plateforme (niveau de service d'arrière-plan sur macOS, EcoQoS sur Windows, restriction à l'ensemble des cœurs éco sur Linux) ; surchargeable via `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Tranches de capacités orthogonales : socle réseau, transmission en flux, datagrammes, sockets de domaine local, lecture/écriture de fichiers, résolution de noms, transmission chiffrée et requêtes HTTP, mutuellement découplées ; activation des fonctionnalités à la demande, coût de compilation nul pour les modules non activés.
- Bail de propriété pur : l'ensemble de la pile repose sur un modèle de bail de propriété et de fenêtre gérée en zéro copie ; le flux chiffré utilise un chiffrement/déchiffrement in situ sans double tampon, avec prise en charge du déchargement côté noyau ; le moteur de requêtes exploite une clé de site en ligne et un balayage vectoriel de largeur de mot.

## Évaluation des performances

Comparaison sur une même machine avec `tokio`, `smol`, `compio`, `monoio` ainsi que diverses bibliothèques de canaux, de files et de tampons d'octets, sur 11 machines réelles, couvrant Linux (x86_64, aarch64), macOS et Windows, soit un total de 100 scénarios comparables.

Accélération moyenne géométrique par rapport au meilleur concurrent (une valeur supérieure à 1 indique que hio est plus rapide) :

| Plateforme | Nombre d'hôtes | Accélération |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Les primitives de synchronisation, la résolution de noms de domaine, les signaux, les minuteurs et la dérivation de tâches sont nettement en tête ; l'écho de petits paquets réseau et la table de slots restent en retard, les écarts et les points d'amélioration sont consignés dans l'[issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Les synthèses par catégorie, les comparaisons scénario par scénario et les détails par machine figurent dans le [rapport d'évaluation](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Architecture par couches de paquets

Le projet comprend 31 membres de workspace : 30 crates répartis en six couches et une couche de base POSIX, ainsi que le kit de benchmark inter-runtime `hio_bench`.

1. Couche de contrat : `hio_trait` (protocole de décomposition des tampons, topologie matérielle, réveil inter-cœurs et traits de pilote orthogonaux).
2. Couche de base : `hio_slab` (listes intrusives et table de slots micro-pages), `hio_buf` (décomposition de pointeurs bruts, tampons de tranches non atomiques, cinq niveaux de pool mémoire et combinateurs de flux génériques), `hio_queue` (anneaux de mémoire partagée sans verrou inter-processus, table de slots à verrou séquentiel et synchronisation d'attente par adresse).
3. Couche de base POSIX : `hio_posix` (encapsulation POSIX partagée entre les backends Linux et macOS), `hio_linux_sys` (primitives système partagées entre les deux boucles d'événements Linux), `hio_fsblock` (moteur de fichiers bloquant), `hio_reactor` (moteur de prêté partagé par les deux boucles d'événements POSIX).
4. Couche backend : `hio_uring` (connexion directe aux anneaux `io_uring` sans encapsulation), `hio_linux` (adaptation automatique entre `io_uring` et `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend de test de chaos déterministe en mémoire pure `hio_mock` et backend bare-metal `hio_bare`.
5. Couche de planification : `hio_exec` (boucle d'événements mono-cœur et pool bloquant à démarrage différé), `hio_sync` (primitives de synchronisation inlinées sur pile, sans allocation en tas), `hio_mesh` (grille de canaux inter-cœurs à allocation differte sous demande), `hio_chan` (canaux bloquants et asynchrones sans verrou).
6. Couche de domaine : `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` et `hio_req`.
7. Couche de façade : `hio_macro` (macros procédurales purement standard, zéro dépendance) et façade d'assemblage statique de premier niveau `hio`.
8. Kit de benchmark : `hio_bench` (benchmarks inter-runtime).

## Utilisation et interfaces

Le découpage des tâches et l'évolution de l'architecture sont décrits dans l'[issue](https://atomgit.com/net3/hio/tree/main/issue). Le nom du paquet de la façade est `hio_runtime`, le nom de la bibliothèque est `hio`.

La façade n'active par défaut que `macro` ; les exemples monocœur ci-dessous nécessitent l'activation de la fonctionnalité `req` (qui entraîne implicitement `tcp`, `dns`, `tls`, `fs`), et les exemples multicœur celle de `tcp`.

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

Exemple d'écoute symétrique multi-cœurs (coût nul en file inter-cœurs) :

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Lier et réutiliser l'adresse d'écoute
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Recevoir la fenêtre hébergée, puis la réécrire telle quelle en zéro-copie
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
