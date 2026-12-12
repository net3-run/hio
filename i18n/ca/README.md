# hio

Entorn d’execució asíncron multiplataforma, amb un sol fil per nucli i un consum reduit de memòria, dissenyat específicament per a motors d’emmagatzematge i transport de xarxa per múltiples camins.

Cada nucli d’execució executa de manera independent el seu propi bucle d’esdeveniments i la seva pròpia reserva de memòria; la ruta crítica elimina les operacions atòmiques i la contenció de panys i, un cop desaparegut el pic de concurrència elevada, retorna automàticament al sistema operatiu la memòria física lliure.

## Avaluació del rendiment

Compilació natiu en 11 equips reals, comparació en el mateix equip amb `tokio`, `smol`, `compio`, `monoio` i diverses biblioteques de canals, cues i buffers de bytes, cobrint Linux (x86_64, aarch64), macOS i Windows, per un total de 103 escenaris comparables. La mitjana geomètrica de l'acceleració en tots els escenaris és ×1,4 (un valor superior a 1 indica que hio és més ràpid):

| Plataforma | Nombre de màquines | Mitjana geomètrica de l'acceleració |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitives de sincronització (×6,6), resolució de noms de domini (×4,4), temporitzadors (×3,8), senyals (×3) i derivació de tasques (×2,6) van per davant; els canals, la xarxa i el client de sol·licituds han igualat la referència (×1), només la taula de llocs (×0,7) encara va per darrere. Les millores estan registrades a [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). El resum per categories, la comparació escena per escena i els detalls per matriu es troben a l'[informe d'avaluació](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Característiques principals

- Planificació d'un sol nucli: capçalera de tasca amb comptador esbiaixat de 56 bytes, anella de llestos fixa de 2 KB amb llista enllaçada d'overflow intrusiva, roda temporal jeràrquica amb bitmap de 4 KB; memòria resident en un sol nucli inferior a 64 KB i zero instruccions atòmiques a la ruta calenta.
- Recollida elàstica de pàgines físiques: la taula de llocs de mapa de bits de doble capa per a pàgines micro de 4 KB i el `PagedGenSlab` de discriminador zero, amb el límit inferior monòton de generació per evitar encerts erronis; el grup de memòries cau de pàgines alineades amb cinc nivells retorna automàticament la memòria física segons el nivell lliscant. Junt amb el mòdul `idle` de `hio_tcp`, a Linux 20.000 connexions TCP inactives ocupen només 15 bytes de heap per connexió (311,2 KiB de heap total; vegeu [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) i [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Drivers natius a totes les plataformes: Linux utilitza per defecte `io_uring` en nuclis moderns (5.1+) i manté l'ofsort al nucli, amb retrocesi automàtic a `epoll` en nuclis antics o contenidors restringits; es pot especificar mitjançant `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, i consultar el backend real a través de `Runtime::backend()`; macOS s'adapta als nivells de servei dels nuclis grans i petits i a les indicacions de bytes d'esdeveniments; Windows integra la detecció de vida amb bytes zero i bucles d'entrada/sortida sense fil. Cada plataforma es compila de manera aïllada en paquets independents.
- Ajust adaptatiu per plataforma: en temps de construcció detecta el mode de baix consum, la quota de CPU de cgroup i els nodes locals de NUMA, i passa automàticament a l'espera d'interrupció, evita els fils de pol·l del nucli i assigna els bucles de cua al node local; els fils bloquejants es degraden segons la plataforma (nivell de servei de segon pla a macOS, EcoQoS a Windows, limitació al conjunt de nuclis d'eficiència energètica a Linux), i es pot anul·lar amb `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` o `HIO_NO_NUMA_LOCAL`.
- Divisió ortogonal de funcionalitats: la base de xarxa, el transport de fluxos, els datagrames, els sòcols de domini local, la lectura i escriptura de fitxers, la resolució de noms de domini, el transport xifrat i les sol·licituds d’hipertext estan desacoblats; les funcionalitats s’activen segons calgui i els mòduls no habilitats tenen un cost de compilació nul.
- Préstec de propietat pur: tota la pila es basa en un model de còpia zero amb préstecs de propietat i finestres gestionades; els fluxos xifrats fan servir xifratge i desxifratge in situ sense doble memòria intermèdia i admeten descàrrega al nucli; el motor de sol·licituds utilitza claus de lloc incrustades i exploració vectorial amb amplada de paraula.

## Estructura de paquets per capes

L'espai de treball es divideix en capes segons la direcció de dependències: contractes, base, fonaments POSIX, backends, planificació, domini i protocol·ls, aplicacions i façana, a més de la suite de benchmark entre temps d'execució. Cada capa només depèn de la capa inferior, i els membres es poden publicar de forma independent.

1. Capa de contractes: `hio_trait` (protocol de desglossament de búfers, topologia de maquinari, esmaixada entre nuclis i trets de controladors ortogonals).
2. Capa base: `hio_slab` (llistes intrusives i taules d'entrades de micro-pàgines), `hio_buf` (desglossament de punts nus, búfers de talls no atòmics, piscina de memòria de cinc nivells i combinadors de flux genèrics), `hio_queue` (anells de memòria compartida sense pètols entre processos, taula d'entrades de pèrol seqüencial i sincronització d'espera per adreça).
3. Capa base POSIX: `hio_posix` (empaquetatament POSIX compartit entre els backends de Linux i macOS), `hio_linux_sys` (primitius de sistema compartits pels dos bucles d'esdeveniments de Linux), `hio_fsblock` (motor de fitxers bloquejant, que genera el redirigiment del controlador de fitxers mitjançant `fs_driver_impl!`), `hio_reactor` (motor de preparació compartit pels dos bucles d'esdeveniments POSIX, que genera el redirigiment dels controladors de sòcol mitjançant `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` i `uds_driver_impl!`).
4. Capa de backend: `hio_uring` (connexió directa a l'anell `io_uring` sense cap empaquetatament; els esperadors multishot comparteixen la màquina d'estats `multishot`), `hio_linux` (adaptació automàtica entre `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, el backend de proves de caos deterministes en memòria pura `hio_mock` i el backend bare-metal `hio_bare`. Els controladors de sòcol i fitxers de `hio_epoll` i `hio_mac` es generen amb macros de la capa base; només es mantenen el bucle d'esdeveniments, els manenys públics i les crides de sistema de la plataforma.
5. Capa d'agendament: `hio_exec` (bucle d'esdeveniments uniprocessador i piscina de fils bloquejants amb inici diferit), `hio_sync` (primitives de sincronització enlaçades a la pila sense assignacions al muc), `hio_mesh` (graella de canals entre nuclis amb assignació diferida sota demanda), `hio_chan` (canals sense pètols, bloquejants i asíncrons).
6. Capa de domini i protocol: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`, així com el `hio_http_base` compartit entre client i servidor (gramàtica de camps, Huffman i enters amb prefix compartits entre HTTP/1.1, HTTP/2 i HTTP/3), el `hio_h2` (HPACK, codificació i descodificació de trams de la RFC 9113 i porta de difusió per generació en un nucli únic) i el `hio_http1` (escaneig de bytes de control SIMD, taula de tokens de la RFC 9110, segmentació de línies de camps, finestra de lectura prèvia i descodificació chunked).
7. Capa d'aplicacions: `hio_srv` (servidor HTTP/1.1, HTTP/2 i HTTP/3), `hio_srv_mw` (middleware HTTP genèric: IP de client fiable, CORS, límit de mida del cos de sol·licitud i durada de sol·licitud), `hio_restart` (transferència de l'escolta sense interrupcions i derivació eBPF), `hio_quic` (transmissió QUIC), `hio_quic_dcid` (disposició de l'ID de connexió objectiu de QUIC, compartida entre la pila en mode usuari i l'enrutament de reinici eBPF), `hio_h3` (HTTP/3 i QPACK), `hio_api_core` (nucli RPC icode de nucli únic), `hio_api_cookie` (middleware i extractors de cookies de dispositiu), `hio_api_captcha` (extractor de credencials de reinici de captcha), `hio_api_gen` (escaneig d'API sense macros i generació de codi), `hio_cert` (memòria cau de certificats dinàmics de nucli únic) i `hio_cert_trait` (contracte de càrrega de certificats).
8. Capa de façana: `hio_macro` (macros procedimentals de la biblioteca estàndard pura, sense dependències) i la façana d'assemblatge estàtic de nivell superior `hio` (el nom del paquet i el nom de la biblioteca són `hio`; els symbols de ajust intern i connexió queden restringits amb `#[doc(hidden)]`).
9. Conjunts d'avaluació: `hio_bench` (referent de rendiment entre execucions) i `hio_bench_mem` (demonstració de memòria de connexions inactives en un procés aïllat).

## Ús i interfícies

La descomposició de tasques i l'evolució de l'arquitectura es poden consultar a [issue](https://atomgit.com/net3/hio/tree/main/issue). El nom de paquet del paquet de façana és `hio` i el nom de la biblioteca és `hio`.

La façana activa per defecte `macro`, `epoll` i `uring`; l'exemple de nucli únic següent requereix activar el tret `req` (que implica implícitament `tcp`, `dns`, `tls` i `fs`), i l'exemple multinucli requereix activar `tcp`.

La fachada exposa també la taula de ranures genèrica `hio::slab`, la gramàtica i la codificació/descodificació del format en línia de `hio::http` i el backend de proves determinista `hio::mock`; les implementacions i proves dels protocols es poden reutilitzar directament, sense necessitat de connectar directament als paquets inferiors.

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

### Interfícies pràctiques

Les façanes de `hio::tcp` inclouen noves funcions pràctiques basades en el nucli actual que eviten la creació manual de `NetCore`:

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

- `listen` / `listen_reused`: enllaça una adreça d'escolta al nucli de temps d'execució actual; el segon habilita la reutilització d'adreces.
- `connect`: connecta a una adreça numèrica.
- `connect_host` (requereix el tret `dns`): connexió directa per literal IP; els noms de domini es resolen amb intercalació A/AAAA i s'executa una competició desfasada per adreça, de manera que les famílies defectuoses o les adreces mortes només suposen la pèrdua d'una fracció d'un RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: obté el resolutor intern de fil del nucli actual.

Interfícies pràctiques del costat de memòries cau i fitxers:

- `hio::buf::ReadRentExt::append(buf)`: llegeix directament a la capacitat residual del `Vec` i n'expandeix la longitud; si la capacitat lliure és zero, retorna `Ok(0)` sense generar cap allocació intermèdia.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: l'escriptura posicional passa a fer servir un receptor compartit; el motor emet amb un desplaçament explícit i es poden tenir simultàniament en curs escriptures de diversos intervals disjunts.

Exemple d’escolta simètrica en diversos nuclis (cost nul de les cues entre nuclis):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Vincula i reutilitza l'adreça d'escolta
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Recepció amb finestra gestionada, després reescritura tal com era (`write` utilitza zero-còpia adaptatiu segons la mida de la càrrega)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
