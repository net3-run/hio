# hio

Entorn d’execució asíncron multiplataforma, amb un sol fil per nucli i un consum reduit de memòria, dissenyat específicament per a motors d’emmagatzematge i transport de xarxa per múltiples camins.

Cada nucli d’execució executa de manera independent el seu propi bucle d’esdeveniments i la seva pròpia reserva de memòria; la ruta crítica elimina les operacions atòmiques i la contenció de panys i, un cop desaparegut el pic de concurrència elevada, retorna automàticament al sistema operatiu la memòria física lliure.

## Característiques principals

- Planificació d'un sol nucli: capçalera de tasca amb comptador esbiaixat de 56 bytes, anella de llestos fixa de 2 KB amb llista enllaçada d'overflow intrusiva, roda temporal jeràrquica amb bitmap de 4 KB; memòria resident en un sol nucli inferior a 64 KB i zero instruccions atòmiques a la ruta calenta.
- Recuperació elàstica de pàgines físiques: taula de ranures per a micropàgines de 4 KB amb mapa de bits de dos nivells i límit inferior de generació monòton per evitar falsos encerts; una reserva de memòries intermèdies alineades amb pàgines i dividida en cinc categories retorna automàticament memòria física segons un llindar lliscant, i el consum de memòria en espai d’usuari amb cent mil connexions inactives és inferior a 13 MB.
- Drivers natius a totes les plataformes: Linux utilitza per defecte `io_uring` en nuclis moderns (5.1+) i manté l'ofsort al nucli, amb retrocesi automàtic a `epoll` en nuclis antics o contenidors restringits; es pot especificar mitjançant `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, i consultar el backend real a través de `Runtime::backend()`; macOS s'adapta als nivells de servei dels nuclis grans i petits i a les indicacions de bytes d'esdeveniments; Windows integra la detecció de vida amb bytes zero i bucles d'entrada/sortida sense fil. Cada plataforma es compila de manera aïllada en paquets independents.
- Ajust adaptatiu per plataforma: en temps de construcció detecta el mode de baix consum, la quota de CPU de cgroup i els nodes locals de NUMA, i passa automàticament a l'espera d'interrupció, evita els fils de pol·l del nucli i assigna els bucles de cua al node local; els fils bloquejants es degraden segons la plataforma (nivell de servei de segon pla a macOS, EcoQoS a Windows, limitació al conjunt de nuclis d'eficiència energètica a Linux), i es pot anul·lar amb `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` o `HIO_NO_NUMA_LOCAL`.
- Divisió ortogonal de funcionalitats: la base de xarxa, el transport de fluxos, els datagrames, els sòcols de domini local, la lectura i escriptura de fitxers, la resolució de noms de domini, el transport xifrat i les sol·licituds d’hipertext estan desacoblats; les funcionalitats s’activen segons calgui i els mòduls no habilitats tenen un cost de compilació nul.
- Préstec de propietat pur: tota la pila es basa en un model de còpia zero amb préstecs de propietat i finestres gestionades; els fluxos xifrats fan servir xifratge i desxifratge in situ sense doble memòria intermèdia i admeten descàrrega al nucli; el motor de sol·licituds utilitza claus de lloc incrustades i exploració vectorial amb amplada de paraula.

## Avaluació del rendiment

Comparació en la mateixa màquina amb `tokio`, `smol`, `compio`, `monoio` i diverses biblioteques de canals, cues i buffers de bytes en 11 màquines reals, que cobreixen Linux (x86_64, aarch64), macOS i Windows, amb un total de 100 escenaris comparables.

Acceleració mitjana geomètrica respecte al millor competidor (un valor superior a 1 indica que hio és més ràpid):

| Plataforma | Nombre de màquines | Acceleració |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Les primitives de sincronització, la resolució de noms de domini, els senyals, els temporitzadors i la derivació de tasques lideren clarament; l'eco de paquets petits de xarxa i la taula de slots encara van per darrere, i les diferències i els elements de millora es registren a [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). El resum per categories, la comparació escenari per escenari i el detall per màquina es troben a l'[informe d'avaluació](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Estructura de paquets per capes

El projecte inclou 31 membres de l'espai de treball: 30 crates nuclears repartits en sis capes i la capa base POSIX, a més del conjunt d'avaluació entre runtimes `hio_bench`.

1. Capa de contractes: `hio_trait` (protocol de desglossament de búfers, topologia de maquinari, esmaixada entre nuclis i trets de controladors ortogonals).
2. Capa base: `hio_slab` (llistes intrusives i taules d'entrades de micro-pàgines), `hio_buf` (desglossament de punts nus, búfers de talls no atòmics, piscina de memòria de cinc nivells i combinadors de flux genèrics), `hio_queue` (anells de memòria compartida sense pètols entre processos, taula d'entrades de pèrol seqüencial i sincronització d'espera per adreça).
3. Capa base POSIX: `hio_posix` (encapsulament POSIX compartit pels backends de Linux i macOS), `hio_linux_sys` (primitives del sistema compartides pels dos bucles d'esdeveniments de Linux), `hio_fsblock` (motor de fitxers bloquejant), `hio_reactor` (motor de llest compartit pels dos bucles d'esdeveniments POSIX).
4. Capa de backends: `hio_uring` (connexió directa sense encapsulament a l'anell `io_uring`), `hio_linux` (adaptació automàtica entre `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, el backend de proves de caos determinista en memòria pura `hio_mock` i el backend bare-metal `hio_bare`.
5. Capa d'agendament: `hio_exec` (bucle d'esdeveniments uniprocessador i piscina de fils bloquejants amb inici diferit), `hio_sync` (primitives de sincronització enlaçades a la pila sense assignacions al muc), `hio_mesh` (graella de canals entre nuclis amb assignació diferida sota demanda), `hio_chan` (canals sense pètols, bloquejants i asíncrons).
6. Capa de domini: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`.
7. Capa de façana: `hio_macro` (macros de procés amb dependències nul·les, només del núcli estàndard) i la façana d'assembllatge estàtic de cap superior `hio`.
8. Conjunt d'avaluació: `hio_bench` (avaluació de referència entre runtimes).

## Ús i interfícies

La divisió de tasques i l'evolució de l'arquitectura es poden consultar a [issue](https://atomgit.com/net3/hio/tree/main/issue). El nom del paquet del paquet de façana és `hio_runtime` i el nom de la biblioteca és `hio`.

La façana només activa `macro` per defecte; l'exemple de nucli sol següent requereix activar el tret `req` (que incorpora implícitament `tcp`, `dns`, `tls`, `fs`), i l'exemple de multinucli requereix activar `tcp`.

Exemple minimalista d’execució en un sol nucli:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Crea un client i envia una petició HTTPS, llegeix el cos de la resposta complet
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Exemple d’escolta simètrica en diversos nuclis (cost nul de les cues entre nuclis):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Vincula i reutilitza l'adreça d'escolta
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Recepció en finestra gestionada, a continuació escriptura de tornada sense còpia amb les dades originals
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
