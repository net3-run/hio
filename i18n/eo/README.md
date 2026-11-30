# hio

Transplatforma, po-nukla, unufadena, malmemoria asinkrona rulmedio, specife desegnita por stocmotoroj kaj multvoja retaj transsendoj.

Ĉiu ekzeka nuklo memstare funkcias privatan eventan ciklon kaj memortablon; la varaj vojoj forigas atomajn operaciojn kaj ŝlosilajn konkursojn, kaj post la subiriĝo de la alta konkurenca flodo aŭtomate restarigas liberan fizikan memoron al la operacsistemo.

## Kernaj trajtoj

- Ununura-nera planado: 56-bajta deviite-nombra taska kapo, 2 KB fiksa preta cirklo kun enpenstra superra ligo-listo, 4 KB bitmapa etaga temporoda, ununura-nera rezidanta memoro sub 64 KB, nul atomaj instrukcioj sur la varma vojo.
- Fizika paĝa fleksebla reaperigo: 4-KB mikropaĝa duĉipa bita-mapo slototablo kun monotona generacia suba limo por eviti misklimpojn; kvin-ŝtupa paĝalinia bufrula poŝo laŭ glita akvokontero aŭtomate restarigas fizikan memoron; cent mil liberaj konektoj uzantspaca memoro sub 13 MB.
- Naskaj ĉeplatformaj ŝofaroj: Linux defaŭlte uzas `io_uring` en modernaj kernoj (5.1+) kaj konservas la keron oflodaĵon; en malnovaj kernoj aŭ limigitaj konteneroj ĝi aŭtome rifalinĝas al `epoll`, speificebla per `RuntimeBuilder::backend` / `Backend` aŭ `HIO_LINUX_BACKEND`, kaj la realecan ŝofaron konsultu per `Runtime::backend()`; macOS adaptiĝas al grandaj/malgrandaj nukleaj servniveloj kaj eventaj bajtaj signaloj; Windows kunfuzas nulbajan vivecoprovon kaj senfadenajn enen-elfluajn ringojn. Ĉiu platformo sendepende pakigatas kaj izolite kompilatas.
- Platformo-adapta agordo: dum la kompilo detektas malaltan potencon, cgroup-CPU-kvoton kaj NUMA-ankan nodon, aŭtome ŝanĝas al interrompa atendo, evitas kerajn rondirajn fadenojn kaj dividas ringajn vicojn sur la loka nodo; blokaj fadenoj malaltigiĝas laŭ platformo (macOS-fona servnivelo, Windows EcoQoS, Linux limigita al energisefika nuklea kunveno), superigebla per `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonaj kapacitaj tranĉoj: reta bazo, flua transsendo, datogramoj, lokeca domena soĉeto, dosia lego-skrivo, domajna nombrigo, ĉifrita transsendo kaj hiperteksta petoj reciproke malkupligitaj; trajtoj aktivigataj laŭ bezono, neaktivigitaj moduloj nulaj kompilaj kosto.
- Pura posedeca luporo: tuta stako bazita sur posedeca luporo kaj administrata fenestra nul-kopia modelo; ĉifritaj fluoj uzas du-bufreman lokan ĉifradon kaj malĉifradon kun nukla deŝargada subteno; peto-motoro uzas enlinian retejan ŝlosilon kaj vort-largan vektoran skanon.

## Performancaj komparoj

Kun `tokio`, `smol`, `compio`, `monoio` kaj diversaj kanaloj, vicoj kaj bajtanufaj bibliotekoj komparitaj sur 11 veraj maŝinoj, kovrante Linux (x86_64, aarch64), macOS kaj Windows, entute 100 kompareblaj scenaroj.

Geometria meza akcelerfaktoro rilate al la plej bona konkuranto (supra 1 indikas ke hio estas pli rapida):

| Platformo | Nombro da maŝinoj | Akcelerfaktoro |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkronigaj prajmoj, domajnomaj solvoj, signaloj, tempoŝlojloj kaj taska generado klare gajnimas; retaj malgrandpaketaj eĥoj kaj ŝlostabeloj ankoraŭ malantaŭas, la malsamoj kaj plibonigaj elementoj estas registritaj en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorigita resumo, scenara komparo kaj maŝindetaĵoj videblas en [raporto](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Hierarhia pakstrukturo

La projekto enhavas 31 laborspacajn membrojn: sesaj tavoloj kaj la POSIX-baza tavolo, sume 30 kernaj crate-joj, krome la inter-rundtempa evala kompleto `hio_bench`.

1. Kontrakta tavolo: `hio_trait` (bufera dekompona protokolo, ĉaspiececa topologio, inter-nuklea vekigo kaj perpendikulaj ŝofaraj trajtoj).
2. Funda tavolo: `hio_slab` (enpenetra ligita listo kaj mikropaĝa fosa tabelo), `hio_buf` (nura-ptraj dekomponoj, neatomaj tranĉaj buferoj, kvinrangaj memorpoŝoj kaj universalaj fluaj kombiniloj), `hio_queue` (inter-procesaj senŝpantaj komuna-memoriaj ringoj, sekvenc-ŝpa fosa tabelo kaj adresa atend-sinkronigo).
3. POSIX-baza tavolo: `hio_posix` (POSIX-ĉirkaŭaĵo komuna al la Linux- kaj macOS-ŝofaroj), `hio_linux_sys` (sistemaj primumoj komuna al ambaŭ Linux-eventaj buklasoj), `hio_fsblock` (blokeca dosiera motoro), `hio_reactor` (preta motoro komuna al ambaŭ POSIX-eventaj buklasoj).
4. Ŝofara tavolo: `hio_uring` (senenŝova rekta konekto al `io_uring`-ringo), `hio_linux` (aŭtomata adapto de `io_uring` kaj `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, purmemora determinisma ĥaosa test-ŝofaro `hio_mock` kaj nura-maŝina ŝofaro `hio_bare`.
5. Ordena tavolo: `hio_exec` (ununuklea eventa buklajo kaj malfru-ekigata blokeca poŝo), `hio_sync` (staka enlinia sinkroniga primumo kun nula kruta dividado), `hio_mesh` (laŭ-bezono malfrue dividata inter-nuklea kanala reto), `hio_chan` (blokaj kaj asinkaj senŝpantaj kanaloj).
6. Domajna tavolo: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` kaj `hio_req`.
7. Fasada tavolo: `hio_macro` (pura normlibra nuldependa proceza makro) kaj la superranga statika aranĝo-fasado `hio`.
8. Evala kompleto: `hio_bench` (inter-rundtempa baza evalo).

## Uzado kaj interfacoj

Taska dividado kaj arkitektura evoluado videblaj en [issue](https://atomgit.com/net3/hio/tree/main/issue). La nomo de la porda pakaĵo estas `hio_runtime`, la nomo de la biblioteko estas `hio`.

La fasado jeĉe aktivigas nur `macro`; la sekvanta unukerna ekzemplo postulas la `req`-econ (implicite enportante `tcp`, `dns`, `tls`, `fs`), la plurkerna ekzemplo postulas la `tcp`-econ.

Ekzemplo de unu-nukla minima funkcio:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Krei klienton kaj sendi HTTPS-petojn, legi la tutan respondkorpon
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Ekzemplo de multnukla simetria aŭskultado (nula transnukla vica kosto):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ligi kaj reuzi la aŭskultan adreson
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Gistita fenestra ricevo, poste nul-kopia originala reskrivo
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
