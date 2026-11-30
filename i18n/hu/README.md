# hio

Krosszplatformos, magonkénti monoszálas, alacsony memóriaigényű aszinkron runtime, tárház-motorokhoz és többútvonalas hálózati adatátvitelhez tervezve.

Minden futtatómag saját, privát eseménykört és memóriatartályt üzemeltet; a kritikus útvonalakon az atomműveletek és a zárviaszk nulla, a magas egyidejűség csúcai után pedig a szabad fizikai memória automatikusan visszaadott az operációs rendszernek.

## Főbb jellemzők

- Egy magos ütemezés: 56 bájtos eltolásos-számlázású feladatfej, 2 KB-os fix kész gyűrű invazív csorgós listajelöléssel, 4 KB-os bitkés hierarchikus időkerék; egy magos állandó memória kevesebb mint 64 KB, a forró útvonalon nulla atomi utasítás.
- Rugalmas fizikai oldal-visszaigénylés: 4 KB-os mikrooldal kétrétegű bitmappás foglalat-táblázata monoton nemzedék-alsóhatár téves találatok elleni védelmével, öt fokozatú, oldalra igazított puffertartályok csúszó vízsint szerinti automatikus fizikai memória-visszaadás; 100 000 inaktív kapcsolat esetén user-space memória 13 MB alatt.
- Natív teljes platfroms-vezérlők: Linux az újabb magokon (5.1+) alapértelmezetten az `io_uring`-t használja a magterhelés-átvitel megtartásával, a régebbi magokon vagy korlátozott konténerekben pedig automatikusan `epoll`-ra tér vissza; a backend megadható a `RuntimeBuilder::backend` / `Backend` vagy a `HIO_LINUX_BACKEND` segítségével, a tényleges backend lekérdezése a `Runtime::backend()`-on keresztül történik; macOS: nagy és kis magok szolgáltatási szintjeihez és eseménybájtos utaláshoz való alkalmazkodás; Windows: nulla bájtos élességellenőrzés és szál nélküli I/O gyűrű ötvözése. Minden platform önálló csomagba van bontva szigetelt fordításhoz.
- Platformra alkalmazkodó hangolás: fordításkor az alacsony fogyasztású üzemmód, a cgroup CPU-kvóta és a NUMA helyi csomópont felismerése, automatikus áttérés megszakításvárakozásra, a magszintű polling-szál elkerülése és a gyűrűs sorok helyi csomópontra való kiosztása; a blokkoló szálak platformonkénti ledegrálása (macOS háttér-szolgáltatási szint, Windows EcoQoS, Linux energiahatékony magcsoportba korlátozás), felülírható a `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` segítségével.
- Ortogonális képtárválaszték: hálózati alapréteg, áramlós áthelyezés, datagramok, helyi domén szivárványok, fájl I/O, doménmegoldás, titkosított áthelyezés és hypertext kérések egymástól teljesen függetlenek; a funkciók igény szerint kapcsolhatók, a nem használt modulok fordítási költsége nulla.
- Tiszta ownership-bérlet: a teljes stack ownership-bérlet és managed ablakos nulla-másolásos modellre épül; a titkosított streamek duplapuffer-mentes, helyszíni titkosítást/dekódolást alkalmaznak kernel offload támogatással; a kérés-motor inline site-kulcsokat és szószélességű vektorszkenelést használ.

## Teljesítmény-elemzés

A `tokio`, `smol`, `compio`, `monoio` és a különböző csatorna-, sor- és bájfogókönyvtárak 11 valós gépen, egyazon gépen végzett összehasonlítás; a lefedettség: Linux (x86_64, aarch64), macOS és Windows, összesen 100 összehasonlítható jelenet.

A legjobb versenytárssal szembeni geometriai átlagos gyorsítási tényező (1-nél nagyobb érték esetén a hio gyorsabb):

| Platform | Gépek száma | Gyorsítási tényező |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Szinkronizációs prímek, domainnév-feloldás, jelek, időzítők és feladatgenerálás területén egyértelműen vezet; a hálózati kis-csomagos echo és a slot-tábla még lemarad, a különbségeket és a fejlesztési teendőket [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) tartjuk nyilván. A kategóriánkénti összesítés, a jelenetenkénti összehasonlítás és a gépenkénti részletek a [tesztlapról](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) érhetők el.

## Rétegesített csomagstruktúra

A projekt 31 munkaterület-tagot tartalmaz: a hat réteg és a POSIX alapréteg összesen 30 alapvető crate-ot, emellett a futtatókör-közti értékelő szoftvercsomag `hio_bench` is.

1. Szerződésréteg: `hio_trait` (puffer-szétválasztási protokoll, hardvertopológia, magok közti ébresztés és ortogonális vezérlő-tulajdonságok).
2. Alapréteg: `hio_slab` (beágyazott láncolt listák és mikrolap-slot táblázatok), `hio_buf` (nyers pointer szétválasztás, nem atomáris szelet-pufferek, ötfokozatú memóriaparkok és általános stream-kombinátorok), `hio_queue` (folyamatok közti zárolásmentes közös memória gyűrű, sorrend-zárolt slot táblázatok és cím-alapú várakozási szinkronizáció).
3. POSIX alapréteg: `hio_posix` (Linux és macOS backendek által megosztott POSIX-burkolat), `hio_linux_sys` (a két Linux eseménykörforgás által megosztott rendszerprímek), `hio_fsblock` (blokkoló fájl-motor), `hio_reactor` (a két POSIX eseménykörforgás által használt készenléti motor).
4. Backendréteg: `hio_uring` (nulla burkolattal közvetlen `io_uring` gyűrűhöz csatlakozás), `hio_linux` (`io_uring` és `epoll` automatikus alkalmazkodása), `hio_epoll`, `hio_mac`, `hio_win`, tisztán memóriás determinisztikus kaoszeszt backend `hio_mock` és nyers hardver (bare-metal) backend `hio_bare`.
5. Ütemezési réteg: `hio_exec` (egymagos eseménykörforgás és késleltetett indítású blokkoló medence), `hio_sync` (stack-en beágyazott, nulla heap-allokációs szinkronizációs prímek), `hio_mesh` (szükségleti alapú késleltetett allokalációjú magok közti csatornarács), `hio_chan` (blokkoló és aszinkron zárolásmentes csatornák).
6. Témakör-reteg: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` és `hio_req`.
7. Fácias réteg: `hio_macro` (tiszta standard könyvtáras, nulla függőségű procedurális makrók) és a felső szintű statikus összeállító facia `hio`.
8. Értékelő szoftvercsomag: `hio_bench` (futtatókör-közti referenciaértékelés).

## Használat és interfész

A feladatfelbontás és az architektúra fejlődése: lásd [issue](https://atomgit.com/net3/hio/tree/main/issue). A kapucsomag csomagneve `hio_runtime`, a könyvtár neve `hio`.

A facadeszolgáltatás alapértelmezettként csak a `macro`-t engedélyezi; az alábbi egyszálas minta a `req` funkció megnyitását igényli (implicíten `tcp`, `dns`, `tls`, `fs` is bevonul), a többmagos minta a `tcp` megnyitását.

Minimális egymagos futási példa:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Klienst hoz létre és HTTPS-kérést indít, majd a teljes választestet beolvassa
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Szimmetrikus többmagos figyelési példa (nulla magok közti sor-költség):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Figyelő címhez kötözés és újrahasznosítás
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Kezelőablakos fogadás, majd nulla másolással az eredeti forma visszaírása
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
