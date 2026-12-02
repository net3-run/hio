# hio

Transplatforma, po-nukla, unufadena, malmemoria asinkrona rulmedio, specife desegnita por stocmotoroj kaj multvoja retaj transsendoj.

Ĉiu ekzeka nuklo memstare funkcias privatan eventan ciklon kaj memortablon; la varaj vojoj forigas atomajn operaciojn kaj ŝlosilajn konkursojn, kaj post la subiriĝo de la alta konkurenca flodo aŭtomate restarigas liberan fizikan memoron al la operacsistemo.

## Performancaj komparoj

11 realaj maŝinoj, nacie kompilitaj, kompare kun `tokio`, `smol`, `compio`, `monoio` kaj diversaj kanaloj, vicoj kaj bajtarboj sur la samaj maŝinoj; kovrante Linux (x86_64, aarch64), macOS kaj Windows, kun entute 103 kompareblaj scenaroj. La geaŭria mezana akcelerfaktoro por ĉiuj scenaroj estas ×1.4 (pli granda ol 1 indikas, ke hio estas pli rapida):

| Platformo | N-ro de maŝinoj | Geometria meza plirapigfaktoro |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinkronigaj primumoj (×6.6), domajna rezolvo (×4.4), tempigiloj (×3.8), signaloj (×3) kaj taska derivado (×2.6) gvidas; kanaloj, retoj kaj petklientoj egalis la bazlinion (×1); nur la slotaj tabeloj (×0.7) restas malantaŭ. La plibonigaj eroj estas registritaj en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Por klasifika resumo, scen-post-scena komparo kaj detaloj laŭ nodo, vidu la [takso-raporton](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kernaj trajtoj

- Ununura-nera planado: 56-bajta deviite-nombra taska kapo, 2 KB fiksa preta cirklo kun enpenstra superra ligo-listo, 4 KB bitmapa etaga temporoda, ununura-nera rezidanta memoro sub 64 KB, nul atomaj instrukcioj sur la varma vojo.
- Fizika paĝa fleksebla reaperigo: 4-KB mikropaĝa duĉipa bita-mapo slototablo kun monotona generacia suba limo por eviti misklimpojn; kvin-ŝtupa paĝalinia bufrula poŝo laŭ glita akvokontero aŭtomate restarigas fizikan memoron; cent mil liberaj konektoj uzantspaca memoro sub 13 MB.
- Naskaj ĉeplatformaj ŝofaroj: Linux defaŭlte uzas `io_uring` en modernaj kernoj (5.1+) kaj konservas la keron oflodaĵon; en malnovaj kernoj aŭ limigitaj konteneroj ĝi aŭtome rifalinĝas al `epoll`, speificebla per `RuntimeBuilder::backend` / `Backend` aŭ `HIO_LINUX_BACKEND`, kaj la realecan ŝofaron konsultu per `Runtime::backend()`; macOS adaptiĝas al grandaj/malgrandaj nukleaj servniveloj kaj eventaj bajtaj signaloj; Windows kunfuzas nulbajan vivecoprovon kaj senfadenajn enen-elfluajn ringojn. Ĉiu platformo sendepende pakigatas kaj izolite kompilatas.
- Platformo-adapta agordo: dum la kompilo detektas malaltan potencon, cgroup-CPU-kvoton kaj NUMA-ankan nodon, aŭtome ŝanĝas al interrompa atendo, evitas kerajn rondirajn fadenojn kaj dividas ringajn vicojn sur la loka nodo; blokaj fadenoj malaltigiĝas laŭ platformo (macOS-fona servnivelo, Windows EcoQoS, Linux limigita al energisefika nuklea kunveno), superigebla per `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonaj kapacitaj tranĉoj: reta bazo, flua transsendo, datogramoj, lokeca domena soĉeto, dosia lego-skrivo, domajna nombrigo, ĉifrita transsendo kaj hiperteksta petoj reciproke malkupligitaj; trajtoj aktivigataj laŭ bezono, neaktivigitaj moduloj nulaj kompilaj kosto.
- Pura posedeca luporo: tuta stako bazita sur posedeca luporo kaj administrata fenestra nul-kopia modelo; ĉifritaj fluoj uzas du-bufreman lokan ĉifradon kaj malĉifradon kun nukla deŝargada subteno; peto-motoro uzas enlinian retejan ŝlosilon kaj vort-largan vektoran skanon.

## Hierarhia pakstrukturo

La projekto enhavas 32 laborspacajn membrojn: 30 kernaj crate-oj, divititaj en sep grupoj — kontraktoj, fundamento, POSIX-bazo, malantaŭo, agendigo, domajno kaj fasaĵo — krome inter-ekzeka evalu-sarĝo `hio_bench` kaj Ctrl+C adapt-pakaĵo `hio_ctrl_c`.

1. Kontrakta tavolo: `hio_trait` (bufera dekompona protokolo, ĉaspiececa topologio, inter-nuklea vekigo kaj perpendikulaj ŝofaraj trajtoj).
2. Funda tavolo: `hio_slab` (enpenetra ligita listo kaj mikropaĝa fosa tabelo), `hio_buf` (nura-ptraj dekomponoj, neatomaj tranĉaj buferoj, kvinrangaj memorpoŝoj kaj universalaj fluaj kombiniloj), `hio_queue` (inter-procesaj senŝpantaj komuna-memoriaj ringoj, sekvenc-ŝpa fosa tabelo kaj adresa atend-sinkronigo).
3. POSIX-baza nivelo: `hio_posix` (POSIX-ĉirkaŭaĵo komuna por la Linux- kaj macOS-fonoj), `hio_linux_sys` (sistemaj primitivoj komunalaj de la du Linux eventcirkloj), `hio_fsblock` (blokema dosi-motoro, kiu per `fs_driver_impl!` generas dosiajn transdonaĵojn), `hio_reactor` (preta motoro komuna por la du POSIX eventcirkloj, kiu per `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` kaj `uds_driver_impl!` generas soklajn transdonaĵojn).
4. Fona nivelo: `hio_uring` (nula ĉirkaŭaĵo, rekta konekto al la `io_uring` ringo; multaŝaj atendiloj komunalas la `multishot` ŝtato-maŝinon), `hio_linux` (aŭtomata adapto inter `io_uring` kaj `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pura memora determinisma kaosa-testa fono `hio_mock` kaj nuda-maŝina fono `hio_bare`. La soklaj kaj dosiaj transdonaĵoj de `hio_epoll` kaj `hio_mac` estas generitaj per baznivelaj makroj, tenante nur eventcirklojn, publikajn pozojn kaj platformajn sistemajn alvokojn.
5. Ordena tavolo: `hio_exec` (ununuklea eventa buklajo kaj malfru-ekigata blokeca poŝo), `hio_sync` (staka enlinia sinkroniga primumo kun nula kruta dividado), `hio_mesh` (laŭ-bezono malfrue dividata inter-nuklea kanala reto), `hio_chan` (blokaj kaj asinkaj senŝpantaj kanaloj).
6. Domajna tavolo: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` kaj `hio_req`.
7. Fasada nivelo: `hio_macro` (pura standardbiblioteka, sensena dependeco proceza makro) kaj supra statika aranĝa fasado `hio` (paknomo kaj biblioteknomo ambaŭ `hio`; internaj regulpadaĵoj kaj konektaj simboloj fermataj per `#[doc(hidden)]`).
8. Adapta tavolo: `hio_ctrl_c` (la `Ctrl+C`-polluma riglilo super la fasado, kiu dependas de la `signal` trajto de `hio`)。
9. Evala kompleto: `hio_bench` (inter-rundtempa baza evalo).

## Uzado kaj interfacoj

Taska divido kaj arkitektura evoluo: vidu [issue](https://atomgit.com/net3/hio/tree/main/issue). La paka nomo de la fasado-pako estas `hio`, la biblioteka nomo estas `hio`.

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

### Nova interfaco

La fasaĵo `hio::tcp` aldonas konvenajn funkciojn bazitajn sur la nuna kerno, evitante manuelan kreadon de `NetCore`:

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

- `listen` / `listen_reused`: ligo de aŭskulta adreso sur la nuna ekzeka kerno; la duuma aktivigas adres-reuzon.
- `connect`: konekto al cifera adreso.
- `connect_host`: rekta konekto al IP-literaloj; domajnaj nomoj solvitaj per intermiksa A/AAAA-servo, kaj ĉiu adreso kuras per malsamaj tempoj — malbona familio aŭ morta adreso kostas nur frakcion de unu RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: akizi la ĉe-filan solvilon de la nuna kerno.

Du novaj interfacoj por bufro kaj dosiero:

- `hio::buf::ReadRentExt::append(buf)`: legis rekte en la restan kapaciton de `Vec` kaj etendas ĝian longecon; revenas `Ok(0)` kiam la libera kapacito estas nula, sen meza aloko.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: lokigitaj skriboj nun uzas komunan ricevanton; la malantaŭo transdonas per eksplicita deklivo, kaj skriboj al pluraj disaj intervaloŝo povas samtempe esti daŭre.

Por `Ctrl+C` / `SIGTERM` polurado, vidu la sendependan crate-on [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
