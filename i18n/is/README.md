# hio

Þversjórnkerfa, ásynkron rúntíma með einum þráð á hvern kjarna og lítilum minnaskammti, hannað sérstaklega fyrir geymsluhvel og margleiðanetflutning.

Hver keyrskjarni keyrir sjálfstæðan eigin atburðahring og minnipóll. Á heitu slóðunum eru atómaaðgerðir og láskapphlaup fjarlægðar, og þegar háþýtt samstillingarþrep þægir er laus eðlisminni sjálfkrafa endurgreidd til stjórnkerfis.

## Framleiðslutest

Smíðað innfætt á 11 raunverulegum tækjum og borið saman við `tokio`, `smol`, `compio`, `monoio` og ýmsar rása-, biðröð- og bætabúferbiblíótök á sömu tækjum; nær yfir Linux (x86_64, aarch64), macOS og Windows, samtals 103 samanburðarsvið. Geometrískt meðaltal hraðvöxtar yfir öll sviðin er ×1.4 (stærri en 1 þýðir að hio er hraðvirkari):

| Vettvangur | Fjöldi hýsivéla | Geómetrískt meðalhraðamargfeldi |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Samstillingareimnir (×6,6), heitiðskipting (×4,4), tímarammar (×3,8), tákn (×3) og verkefnaskipting (×2,6) liggja fremst, rann, net og beiðjandir hafa náð grundgildanum (×1), en aðeins staðsetningartaflan (×0,7) liggur aftan, og bætur eru skráðar í [vansögnum](https://atomgit.com/net3/hio/tree/main/issue/todo). Samantekt eftir flokkum, samsanir eftir forsendum og smáatriði eftir hluta eru í [matskynmingu](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kerneiginleikar

- Skipulagning fyrir einn kjaran: 56-bygga skýrður teljandi verkefnahaus, 2 KB fastur klárhringur í samspili við invasíska yfirkoma rennulið, 4 KB bitamyndarþættar tímarúnur, fastur minni fyrir einn kjaran undir 64 KB, engar atómískar skipanir á heita ferlinu.
- Sveigjanleg endurvinning eiginraða: 4 KB örsmáeiginraða tveggja laga bitamynstruslóðatöluborð og núllgreiningartækni `PagedGenSlab` í samvinnu við einróttan kynþátt neðri mörk til að koma í veg fyrir rangvinsl; fimmstafta raðjöfnuð hliðarbirgð skila líkamsminni sjálfvirkt með skreiðandi viðurvati; í samvinnu við sjálfstæðan crate `hio_idle`, eru 20.000 laus TCP-tengingar á Linux aðeins 15 bæt hver (311,2 KiB heildarstaðbundnar birgðir, sjá [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) og [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Innfæðir heilvökvulegir tæknibreytir: Linux notar `io_uring` sjálfgefið í nútímakjörnum (5.1+) og varðveitir kjarnaafhendingu, fellur sjálfkrafa til `epoll` í eldri kjörnum eða takmörkuðum ígildum; bakendann má tilgreina með `RuntimeBuilder::backend` / `Backend` eða `HIO_LINUX_BACKEND`, og raunverulegan bakenda má skoða með `Runtime::backend()`; macOS aðlagast þjónustustigum stóra- og litlirra kjarna og atvinnubita-forboðum; Windows sameinar núllbitalífsgreiningu og I/O hringi án þræða. Hver vökvur er aðskildur í eigin pakka og einangrað þýddur.
- Vökvaaðlagaðar stillingar: Við byggingu greinir kerfið lágorkukerfi, cgroup CPU-kvóta og NUMA staðbundna hnúta; skiptir sjálfkrafa um í rofavið, forðar kjarnapollingarþráða og úthlutar hringaöskur á staðbundnum hólmi; biðþræðir minnka stigu eftir vökva (macOS bakgrunnsþjónustustig, Windows EcoQoS, Linux takmarkað á orkuafköst kjarnasafn), má ofanna með `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Hornrétt getnaðarsnið: nettökunarfundament, straumsending, dataprófa, staðbundnar svæðissokkar, skjalaskrif og lestur, svæðaskiptingu, dulkóðuð sending og HTTPL-beiðlar eru lausnar frá hvor annarri, eiginleikar virkjadir eftir þörf, óvirkar einingar hafa núll þýðingarkostnað.
- Hrein eignarútilega: Heildarstackur byggður á eignarútilegu og stjórnuðum glugga núllskrefsmódeli, dulkóðuð straumar nota dulkóðun/afkóðun án tvíbúferðunar á staðnum með kjarnaafhleðslu, beiðjakerfi notar innfelldir staðarklyflir og orðbreidda vektoraskana.

## Lagsett pakkalag

Verkið inniheldur 33 vinnusvæðismenn: 30 kjarnacrate í sjö hópum (samsvarandi, grunnur, POSIX-grunnur, bakendar, skipulagning, svið og gátt), auk mælinga í gegnum keyrslutíma `hio_bench`, sjálfstæðrar lausminnis samanburðarmælingar `hio_bench_mem` og Ctrl+C samhæfispakka `hio_ctrl_c`.

1. Samningursslagið: `hio_trait` (búfaskiptingarsamningur, hagnýtarhönnun, milli-kjarna vekja og sjálfstæðir tæknibreytjueiginleikar).
2. Grunnlagslagið: `hio_slab` (innfeldar ketjur og smásíðuslóðatalburður), `hio_buf` (rauðslóðarskipting, atómlausar skurðarbúfar, fimm stanga minnisgarður og almennir straumsamsetningar), `hio_queue` (milli-vinna lókalaus sameiginlegur minningaringur, röðunarsperra slóðatalburður og slóðbiðsamsömunur).
3. POSIX-grunnlagið: `hio_posix` (POSIX-umbúðir sem Linux- og macOS-bakendarnir deila), `hio_linux_sys` (kerfisfrumeiningar sem tvær Linux-atburðalykkjur deila), `hio_fsblock` (blokkandi skráarvél sem býr til áframsendingar skráarekils með `fs_driver_impl!`), `hio_reactor` (tilbúnaðarvél sem tvær POSIX-atburðalykkjur deila og sem býr til áframsendingar sokkarekla með `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` og `uds_driver_impl!`).
4. Bakendalagið: `hio_uring` (tengist beint `io_uring`-hringnum án umbúðalaga og multi-shot-biðarar deila `multishot`-ástandsvél), `hio_linux` (aðlagar sig sjálfkrafa að `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, `hio_mock` (bakendi fyrir ákvarðanlegar ringulreiðarprófanir eingöngu í minni) og `hio_bare` (bakendi fyrir beran vélbúnað). Sokka- og skráareklar `hio_epoll` og `hio_mac` eru búnir til með makróum grunnlagsins og einungis atburðalykkjur, opinber handföng og kerfisköll vettvangsins eru eftir.
5. Skiptslugið: `hio_exec` (einn-kjarna atvinnuhringur og seinni-vin klemmupollur), `hio_sync` (stack-innlægðir án hlaugsúthlutunar samstillingarprýmir), `hio_mesh` (seinni-vin úthlutun eftir þörf milli-kjarna rásanet), `hio_chan` (klemmandi og ósamstilltar lókalausar rásir).
6. Sviðslóð: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Gáttslóð: `hio_macro` (háþýttur hrein staðallib, núll útgripa, ferlis-makróm) og efri stöðug samsetning gátt `hio` (pakkanafn og bibóðanafn bæði `hio`, innri stillingar og tengiselur hulin með `#[doc(hidden)]`, `idle-poll` eiginleiki aðeins varðveittur í þessari gáttslóð).
8. Aðlögunarlag: `hio_ctrl_c` (pöllunarlás fyrir `Ctrl+C` ofan á framhliðinni, reiðir sig á `signal`-eiginleika `hio`).
9. Mælingaklúbbi: `hio_bench` (mælingar í gegnum keyrslutíma) og `hio_bench_mem` (skilts ferli laussambönds minnissönnun).

## Notkun og tengimót

Verkefnaskipting og arkitektúrþróun má sjá í [issue](https://atomgit.com/net3/hio/tree/main/issue). Pakkanafn framhliðarpakkans er `hio`, bókasafnsnafnið er `hio`.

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

### Bæta við viðmóti

Í `hio::tcp` yfirborði eru bætt við þægindafalla sem byggjast á núverandi kjarna, þannig að ekki þarf að mynda `NetCore` handvirkt:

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

- `listen` / `listen_reused`: Bindur hlustunarnetfang á núverandi kjarna, sú síðari virkar uppreysingu netfanga.
- `connect`: Tengist tölulegu netfanga.
- `connect_host`: Beint tengi fyrir IP-netfang; vaðnanöfn eru leið með skiptri A/AAAA leit og hvert netfang keppist með ofanáleiddri tíma, þannig að ógildur fjöldi eða dautt netfang kostar aðeins hluta af einum RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: Fá þráðbundinn leiðara fyrir núverandi kjarna.

Tveir nýir grensskil á búffu- og skrársíðunni:

- `hio::buf::ReadRentExt::append(buf)`: Les beint í lausan rúmmáta `Vec` og stækkar lengdina; skilar `Ok(0)` þegar lausur rúmmáti er núll, án miðlungsefni.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Skilgreind skrif notu nú sameiginlegan móttakanda, bakendur skila með skýrri hliðrun, og skrif á mörg óskipt bil geta verið í gangi samstundis.

Fyrir `Ctrl+C` / `SIGTERM` eftirfylgni sjá einnig crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
