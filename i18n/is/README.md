# hio

Þversjórnkerfa, ásynkron rúntíma með einum þráð á hvern kjarna og lítilum minnaskammti, hannað sérstaklega fyrir geymsluhvel og margleiðanetflutning.

Hver keyrskjarni keyrir sjálfstæðan eigin atburðahring og minnipóll. Á heitu slóðunum eru atómaaðgerðir og láskapphlaup fjarlægðar, og þegar háþýtt samstillingarþrep þægir er laus eðlisminni sjálfkrafa endurgreidd til stjórnkerfis.

## Kerneiginleikar

- Skipulagning fyrir einn kjaran: 56-bygga skýrður teljandi verkefnahaus, 2 KB fastur klárhringur í samspili við invasíska yfirkoma rennulið, 4 KB bitamyndarþættar tímarúnur, fastur minni fyrir einn kjaran undir 64 KB, engar atómískar skipanir á heita ferlinu.
- Snyrti af eðlisþáttum: 4 KB smáþætt tvílags bítamynd stæðatöluborð með einbeinu kynslóðar neðri mörk til að koma í veg fyrir rangmark, fimmtíustig þáttasamstilltur búferðarpóll með færandi mörk sjálfvirkri endurgreiðslu eðlisminni, notendaástandsminni fyrir 100.000 lausir tengingar undir 13 MB.
- Innfæðir heilvökvulegir tæknibreytir: Linux notar `io_uring` sjálfgefið í nútímakjörnum (5.1+) og varðveitir kjarnaafhendingu, fellur sjálfkrafa til `epoll` í eldri kjörnum eða takmörkuðum ígildum; bakendann má tilgreina með `RuntimeBuilder::backend` / `Backend` eða `HIO_LINUX_BACKEND`, og raunverulegan bakenda má skoða með `Runtime::backend()`; macOS aðlagast þjónustustigum stóra- og litlirra kjarna og atvinnubita-forboðum; Windows sameinar núllbitalífsgreiningu og I/O hringi án þræða. Hver vökvur er aðskildur í eigin pakka og einangrað þýddur.
- Vökvaaðlagaðar stillingar: Við byggingu greinir kerfið lágorkukerfi, cgroup CPU-kvóta og NUMA staðbundna hnúta; skiptir sjálfkrafa um í rofavið, forðar kjarnapollingarþráða og úthlutar hringaöskur á staðbundnum hólmi; biðþræðir minnka stigu eftir vökva (macOS bakgrunnsþjónustustig, Windows EcoQoS, Linux takmarkað á orkuafköst kjarnasafn), má ofanna með `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Hornrétt getnaðarsnið: nettökunarfundament, straumsending, dataprófa, staðbundnar svæðissokkar, skjalaskrif og lestur, svæðaskiptingu, dulkóðuð sending og HTTPL-beiðlar eru lausnar frá hvor annarri, eiginleikar virkjadir eftir þörf, óvirkar einingar hafa núll þýðingarkostnað.
- Hrein eignarútilega: Heildarstackur byggður á eignarútilegu og stjórnuðum glugga núllskrefsmódeli, dulkóðuð straumar nota dulkóðun/afkóðun án tvíbúferðunar á staðnum með kjarnaafhleðslu, beiðjakerfi notar innfelldir staðarklyflir og orðbreidda vektoraskana.

## Framleiðslutest

Sambering á 11 raunvélum með `tokio`, `smol`, `compio`, `monoio` og ýmsum leiðum, biðlistum og bútbúrum, með tilliti til Linux (x86_64, aarch64), macOS og Windows, samtals 100 samanburðarscenaríó.

Giðtætti hraðabætur miðað við besta keppina (fyrir ofan 1 = hio er hraðari):

| Vettvangur | Fjöldi véla | Hraðabætur |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Samstillingareiningar, dómenameining, merki, tímafræðslur og verkefnasköpun eru á leiðandi stöðu; netbúta endurgerð (smáir) og slótaborð eru á eftir – munur og beturkunna staðsett í [vandræðum](https://atomgit.com/net3/hio/tree/main/issue/todo). Flokkunarskrá, samanburður fyrir hvert scenario og upplýsingar um hverja vél staðsett í [testskýrslu](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Lagsett pakkalag

Verkefnið inniheldur 31 vinnusviðsluþætti: sex lög og POSIX grunnlagslagið, samtals 30 kjarna-crate, auk milli-runtime matsetups `hio_bench`.

1. Samningursslagið: `hio_trait` (búfaskiptingarsamningur, hagnýtarhönnun, milli-kjarna vekja og sjálfstæðir tæknibreytjueiginleikar).
2. Grunnlagslagið: `hio_slab` (innfeldar ketjur og smásíðuslóðatalburður), `hio_buf` (rauðslóðarskipting, atómlausar skurðarbúfar, fimm stanga minnisgarður og almennir straumsamsetningar), `hio_queue` (milli-vinna lókalaus sameiginlegur minningaringur, röðunarsperra slóðatalburður og slóðbiðsamsömunur).
3. POSIX grunnlagslagið: `hio_posix` (sameiginlegur POSIX umbúningur sem Linux og macOS bakendur deila), `hio_linux_sys` (kerfisprýmir sem báðir Linux atvinnuhringar deila), `hio_fsblock` (biðandi skráaafleiðsluvél), `hio_reactor` (tilbúnaðsvél sem báðir POSIX atvinnuhringar deila).
4. Bakendaslagið: `hio_uring` (beint `io_uring` hringur án umbúninga), `hio_linux` (sjálfvirk aðlaga `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, bakendi með afreins minnis ákveðin óvissuprófun `hio_mock` og hreinfarsbakendi `hio_bare`.
5. Skiptslugið: `hio_exec` (einn-kjarna atvinnuhringur og seinni-vin klemmupollur), `hio_sync` (stack-innlægðir án hlaugsúthlutunar samstillingarprýmir), `hio_mesh` (seinni-vin úthlutun eftir þörf milli-kjarna rásanet), `hio_chan` (klemmandi og ósamstilltar lókalausar rásir).
6. Sviðslag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Forystuslagið: `hio_macro` (hreint stöðlunarbók án háðskipta ferlismakró) og efsta stöðugur uppbyggingarforysta `hio`.
8. Matsetups: `hio_bench` (milli-runtime grunnmálsmat).

## Notkun og tengimót

Verkefnaskipting og arkitektúrþróun staðsett í [vandræðum](https://atomgit.com/net3/hio/tree/main/issue). Inngangspakki: pakkafn er `hio_runtime`, búnafn er `hio`.

Gáttin virkjar sjálfgefið aðeins `macro`; einhjarndæmið hér að neðan krefst þess að `req` eiginleiki sé virkjaður (tjálfur með `tcp`, `dns`, `tls`, `fs`), fjölhjarndæmi krefst `tcp`.

Múnímalegt dæmi um einra kjarna keyrslu:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Búa til viðmót og senda HTTPS-beiðni, lesa heildar svarið
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Margfjöldi kjarna samhverf hlýsdæmi (núll kjarna-ás raðkostnaður):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Fest og endurnýta hlustunarvist
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Tekja við með stýrðum glugga og skrá aftur án afritunar
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
