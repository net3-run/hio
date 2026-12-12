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

La sinkronigaj primitivoj (×6.6), domajna nomrezolvo (×4.4), tempigiloj (×3.8), signaloj (×3) kaj taska derivaĵo (×2.6) gvidas; kanaloj, reto kaj petklientoj jam egalis la normon (×1), nur la fenda tabelo (×0.7) ankoraŭ postrestas. La plibonigpunktoj estas registritaj en [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Por klasifikita resumo, scenara komparo kaj detaloj laŭ maŝino, vidu la [taksraporton](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Kernaj trajtoj

- Ununura-nera planado: 56-bajta deviite-nombra taska kapo, 2 KB fiksa preta cirklo kun enpenstra superra ligo-listo, 4 KB bitmapa etaga temporoda, ununura-nera rezidanta memoro sub 64 KB, nul atomaj instrukcioj sur la varma vojo.
- Fleksebla reakiro de fizikaj paĝoj: duĉambara bitmapa fenda tabelo por 4 KB mikro-paĝoj kaj la nul-distinga formulo `PagedGenSlab` kun monota ĝeneracia malsupremo por eviti falan trafon; kvin-nivela paĝalinia buferpulo aŭtomate redonas fizikan memoron laŭ glitanta akvonivelo. Kune kun la `idle`-modulo de `hio_tcp`, sur Linux 20,000 senaktivaj TCP-konektoj okupas nur 15 bajtojn po konekto en la heap (entute 311.2 KiB da heap-memoro; por detaloj, vidu [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) kaj [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Naskaj ĉeplatformaj ŝofaroj: Linux defaŭlte uzas `io_uring` en modernaj kernoj (5.1+) kaj konservas la keron oflodaĵon; en malnovaj kernoj aŭ limigitaj konteneroj ĝi aŭtome rifalinĝas al `epoll`, speificebla per `RuntimeBuilder::backend` / `Backend` aŭ `HIO_LINUX_BACKEND`, kaj la realecan ŝofaron konsultu per `Runtime::backend()`; macOS adaptiĝas al grandaj/malgrandaj nukleaj servniveloj kaj eventaj bajtaj signaloj; Windows kunfuzas nulbajan vivecoprovon kaj senfadenajn enen-elfluajn ringojn. Ĉiu platformo sendepende pakigatas kaj izolite kompilatas.
- Platformo-adapta agordo: dum la kompilo detektas malaltan potencon, cgroup-CPU-kvoton kaj NUMA-ankan nodon, aŭtome ŝanĝas al interrompa atendo, evitas kerajn rondirajn fadenojn kaj dividas ringajn vicojn sur la loka nodo; blokaj fadenoj malaltigiĝas laŭ platformo (macOS-fona servnivelo, Windows EcoQoS, Linux limigita al energisefika nuklea kunveno), superigebla per `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonaj kapacitaj tranĉoj: reta bazo, flua transsendo, datogramoj, lokeca domena soĉeto, dosia lego-skrivo, domajna nombrigo, ĉifrita transsendo kaj hiperteksta petoj reciproke malkupligitaj; trajtoj aktivigataj laŭ bezono, neaktivigitaj moduloj nulaj kompilaj kosto.
- Pura posedeca luporo: tuta stako bazita sur posedeca luporo kaj administrata fenestra nul-kopia modelo; ĉifritaj fluoj uzas du-bufreman lokan ĉifradon kaj malĉifradon kun nukla deŝargada subteno; peto-motoro uzas enlinian retejan ŝlosilon kaj vort-largan vektoran skanon.

## Hierarhia pakstrukturo

La laborspaco estas stratigita laŭ la dependeco-direkto: kontrakto, bazo, POSIX-fundamento, backendo, programado, domajno kaj protokolo, aplikoj, fasado; plu troviĝas trans-rundiga taksa kitaro. Ĉiu nivelo dependas nur de la subaj niveloj; la membroj povas esti sendepende publikigitaj.

1. Kontrakta tavolo: `hio_trait` (bufera dekompona protokolo, ĉaspiececa topologio, inter-nuklea vekigo kaj perpendikulaj ŝofaraj trajtoj).
2. Funda tavolo: `hio_slab` (enpenetra ligita listo kaj mikropaĝa fosa tabelo), `hio_buf` (nura-ptraj dekomponoj, neatomaj tranĉaj buferoj, kvinrangaj memorpoŝoj kaj universalaj fluaj kombiniloj), `hio_queue` (inter-procesaj senŝpantaj komuna-memoriaj ringoj, sekvenc-ŝpa fosa tabelo kaj adresa atend-sinkronigo).
3. POSIX-baza nivelo: `hio_posix` (POSIX-ĉirkaŭaĵo komuna por la Linux- kaj macOS-fonoj), `hio_linux_sys` (sistemaj primitivoj komunalaj de la du Linux eventcirkloj), `hio_fsblock` (blokema dosi-motoro, kiu per `fs_driver_impl!` generas dosiajn transdonaĵojn), `hio_reactor` (preta motoro komuna por la du POSIX eventcirkloj, kiu per `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` kaj `uds_driver_impl!` generas soklajn transdonaĵojn).
4. Fona nivelo: `hio_uring` (nula ĉirkaŭaĵo, rekta konekto al la `io_uring` ringo; multaŝaj atendiloj komunalas la `multishot` ŝtato-maŝinon), `hio_linux` (aŭtomata adapto inter `io_uring` kaj `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pura memora determinisma kaosa-testa fono `hio_mock` kaj nuda-maŝina fono `hio_bare`. La soklaj kaj dosiaj transdonaĵoj de `hio_epoll` kaj `hio_mac` estas generitaj per baznivelaj makroj, tenante nur eventcirklojn, publikajn pozojn kaj platformajn sistemajn alvokojn.
5. Ordena tavolo: `hio_exec` (ununuklea eventa buklajo kaj malfru-ekigata blokeca poŝo), `hio_sync` (staka enlinia sinkroniga primumo kun nula kruta dividado), `hio_mesh` (laŭ-bezono malfrue dividata inter-nuklea kanala reto), `hio_chan` (blokaj kaj asinkaj senŝpantaj kanaloj).
6. Kampoj kaj protokoltavoloj: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` kaj `hio_req`, kaj la inter kliento kaj servilo komuna `hio_http_base` (kuna gramatiko de kampoj por HTTP/1.1, HTTP/2 kaj HTTP/3, Huffman-kodado kaj prefiksaj entjeroj), `hio_h2` (HPACK, kodado kaj malkodado de kadroj laŭ RFC 9113, kaj unukerna generacia disiĝa pordo) kaj `hio_http1` (SIMD-kontrola bajta skanado, tokena tabelo laŭ RFC 9110, divido de kampaj linioj, antaŭlegada fenestro kaj chunked-malkodado).
7. Aplika nivelo: `hio_srv` (HTTP/1.1-, HTTP/2- kaj HTTP/3-serviloj), `hio_srv_mw` (ĝenerala HTTP-mezstrato: fidindaj klientaj IP-adresoj, CORS, limigo de la grandeco de la petkorpo kaj daŭro de petoj), `hio_restart` (seninterrupta transdono de aŭskultado kaj eBPF-aldirekto), `hio_quic` (QUIC-transporto), `hio_quic_dcid` (aranĝo de la celo-konekta ID de QUIC, komuna por uzantstataj stakoj kaj eBPF-restartigaj itinaroj), `hio_h3` (HTTP/3 kaj QPACK), `hio_api_core` (unukerna icode-RPC-kerno), `hio_api_cookie` (mezstrato kaj eltirilo por kuketoj de la aparato), `hio_api_captcha` (eltirilo por rekuperilaj atestiloj de kontrolkodoj), `hio_api_gen` (makro-mila API-skanado kaj kodgenerado), `hio_cert` (unukerna dinama atestila kachejo) kaj `hio_cert_trait` (kontrakto por ŝarĝado de atestiloj).
8. Fasada nivelo: `hio_macro` (procesa makro nur kun la norma biblioteko, sen dependoj) kaj la supranivela statika kunmetita fasado `hio` (paka nomo kaj biblioteka nomo ambaŭ `hio`; internaj agordoj kaj konektaj simboloj estas kaŝitaj per `#[doc(hidden)]`).
9. Evala kunservico: `hio_bench` (trans-ekzekutmedia funkcikapaca bazo) kaj `hio_bench_mem` (izolita proceza senokupa-konekta memora pruvo).

## Uzado kaj interfacoj

Taska divido kaj arkitektura evoluo: vidu [issue](https://atomgit.com/net3/hio/tree/main/issue). La paka nomo de la fasado-pako estas `hio`, la biblioteka nomo estas `hio`.

La fasado defaŭlte aktivigas `macro`, `epoll` kaj `uring`; la sekvaj unukernaj ekzemploj postulas aktivi la trajton `req` (kiu implice alportas `tcp`, `dns`, `tls`, `fs`), dum la plurkernaj ekzemploj postulas aktivi `tcp`.

La fasado ankaŭ publikigas la ĝeneralan slota tabelon `hio::slab`, la linian formata gramatikon kaj kodadon/malkodadon `hio::http`, kaj la determinisman testan backendon `hio::mock`; protokola efektivigo kaj testado povas rekte repreni ilin, sen rektaj konektoj al la subaj pakoj.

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

### Facilaj interfaĉoj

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
- `connect_host` (postulas la trajton `dns`): rekta konekto per IP-literalo; domajnoj estas rezolvataj en interkalkulo de A/AAAA, kaj la konkurado por ĉiu adreso estas tempodislokigita. Malbona familio aŭ morta adreso kostas nur frakcion de unu RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: akiras la enfaden rezolvilon de la nuna kerno.

Facilaj interfaĉoj por la bufera kaj dosiera flankoj:

- `hio::buf::ReadRentExt::append(buf)`: legis rekte en la restan kapaciton de `Vec` kaj etendas ĝian longecon; revenas `Ok(0)` kiam la libera kapacito estas nula, sen meza aloko.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: lokigitaj skriboj nun uzas komunan ricevanton; la malantaŭo transdonas per eksplicita deklivo, kaj skriboj al pluraj disaj intervaloŝo povas samtempe esti daŭre.

Ekzemplo de multnukla simetria aŭskultado (nula transnukla vica kosto):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Ligi kaj reuzi la aŭskultan adreson
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Akceptu per administrata fenestro, poste reskribu ĝin senŝanĝe (`write` adaptas al nulkopio laŭ la grandeco de la ŝarĝo)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
