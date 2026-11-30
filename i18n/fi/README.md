# hio

Alustariippumaton, ydintä kohti yksisäikeinen ja vähän muistia käyttävä asynkroninen ajonaikainen ympäristö, joka on suunniteltu tallennusmoottoreita ja monireittistä verkkosiirtoa varten.

Jokainen suoritusydin ajaa itsenäisesti omaa tapahtumasilmukkaansa ja käyttää omaa muistivarantoaan; kuumilta poluilta on poistettu atomiset operaatiot ja lukkokilpailu, ja suuren rinnakkaisuuden ruuhkan laannuttua käyttämätön fyysinen muisti palautetaan automaattisesti käyttöjärjestelmälle.

## Keskeiset ominaisuudet

- Yksiydinvuorottelu: 56 tavun siirretty laskuri-tehtävän otsake, 2 KB:n kiinteä valmiusrengas invasiivisen ylivuoto-linkitetyn listan kera, 4 KB:n bittikartan tasoitettu aikaratas. Yksiydinen pysyvästi varattu muisti on alle 64 KB, ja kuumapolussa ei atomisia komentoja.
- Fyysisten sivujen joustava kierrätys: 4 KB:n mikrosivujen kaksitasoinen bittikarttapohjainen paikkataulukko ja monotoninen sukupolvien alaraja estävät virheosumat, ja viiden kokoluokan sivutasatut puskurivarat palauttavat fyysistä muistia automaattisesti liukuvan vesirajan perusteella; 100 000 tyhjäkäynnillä olevaa yhteyttä vievät käyttäjätilassa alle 13 MB muistia.
- Natiivit kaikkien alustojen backendit: Linux käyttää modernissa ydinohjelmassa (5.1+) oletuksena `io_uring`-backendiä ydinoffloadilla ja palautuu automaattisesti `epoll`-backendiin vanhemmilla ydinohjelmilla tai rajoitetuissa konteissa. Backendia voi määrittää kohtalla `RuntimeBuilder::backend` / `Backend` tai ympäristömuuttujalla `HIO_LINUX_BACKEND`, ja käytössä olevan backendin voi tarkistaa komennolla `Runtime::backend()`. macOS:lle mukautetaan big/little-ydinten palvelutasot ja tapahtumien byteviitteet; Windowsissa yhdistetään nollabytinen elvytystarkistus ja lankattomat I/O-renkaat. Jokainen alusta paketoituu ja käännetään erikseen eristettynä.
- Alustan mukautuva optimointi: Käännöksen aikana tunnistetaan alhainen teho, cgroup-CPU-kvootat ja NUMA-paikkaiset solmut; ohjelma siirtyy automaattisesti keskeytysodotukseen, välttää ydinohjelman pyöräytyslankat ja allokoi renkaajonoja paikalliselle solmulle. Blokaavat lankat alennetaan alustakohtaisesti (macOS: taustapalvelutaso, Windows: EcoQoS, Linux: rajoitus energiatehokkaiden ydinten joukkoon), ja niitä voi ohittaa muuttujilla `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ja `HIO_NO_NUMA_LOCAL`.
- Kyvykkyyksien ortogonaalinen viipalointi: verkkoperusta, virtasiirto, datagrammit, paikallisen toimialueen pistokkeet, tiedostojen luku ja kirjoitus, verkkotunnusten selvitys, salattu siirto ja hypertekstipyynnöt on eriytetty toisistaan; ominaisuudet otetaan käyttöön tarpeen mukaan, eikä käyttöön ottamattomista moduuleista aiheudu lainkaan käännöskustannuksia.
- Puhdas omistusoikeuksien lainaus: koko pino perustuu omistusoikeuksien lainaukseen ja hallittujen ikkunoiden nollakopiointimalliin; salatut virrat käyttävät ilman kaksoispuskurointia paikallaan tapahtuvaa salausta ja salauksen purkua sekä tukevat ytimen offloadia, ja pyyntömoottori käyttää upotettuja sivustoavaimia ja sanan levyistä vektoriskannausta.

## Suorituskyvyn arviointi

Vertailtu `tokio`n, `smol`in, `compio`n, `monoio`n sekä useiden kanava-, jono- ja tavukuskituotemerkkien kanssa 11 todellisella laitteella samalla alustalla. Kattaa Linuxin (x86_64, aarch64), macOS:n ja Windowsin, yhteensä 100 vertailtavaa skenaariota.

Geometrinen keskiarvo nopeutussuhde parhaimpaan kilpailijaan verrattuna (> 1 tarkoittaa, että hio on nopeampi):

| Alusta | Laitteiden määrä | Nopeutussuhde |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synkronointi-primiivit, domainin ratkaisu, signaalit, ajastimet ja tehtävien luominen johtavat selvästi; verkon pienien pakettien echo ja slot-taulukot ovat edelleen perästä jääneitä. Erojen ja parannusehdotusten tiedot on kirjattu [issueen](https://atomgit.com/net3/hio/tree/main/issue/todo). Luokiteltu yhteenveto, skenaarioittaiset vertailut ja laitteittaiset tiedot löytyvät [testaussaannosta](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kerroksittainen pakettirakenne

Työalue sisältää 31 jäsentä: kuudesta kerroksesta ja POSIX-peruskerroksesta yhteensä 30 ydin-cratea sekä cross-runtime-benchmark-sarja `hio_bench`.

1. Sopimuskerros: `hio_trait` (puskurin hajottamisprotokolla, laitetopologia, ydinten välinen herättäminen ja ortogonaaliset backend-ominaisuudet).
2. Peruskerros: `hio_slab` (invasiiviset linkitetyt listat ja mikrosivujen slotitaulukot), `hio_buf` (raakojen osoittimien hajottaminen, ei-atomiset leikkauspuskurit, viisitasoiset muistipoolit ja yleiset virtauskombinaattorit), `hio_queue` (prosessien välisten lukuvapaat jaetut muistirenkaat, sekvenssiliten slotitaulukot ja osoitteen odotussynkronointi).
3. POSIX-peruskerros: `hio_posix` (Linuxin ja macOSin backendkien yhteinen POSIX-kääre), `hio_linux_sys` (kaksen Linuxin tapahtuskierroksen yhteiset järjestelmäalkeet), `hio_fsblock` (blokaava tiedostomoottori), `hio_reactor` (kaksen POSIX-tapahtuskierroksen yhteinen valmiusmoottori).
4. Backend-kerros: `hio_uring` (kääreetön suora `io_uring`-rengas), `hio_linux` (`io_uring`in ja `epoll`in automaattinen mukautus), `hio_epoll`, `hio_mac`, `hio_win`, puhtaan muistin deterministinen kaaos-testibackend `hio_mock` ja paljasrunkobackend `hio_bare`.
5. Ajastuskerros: `hio_exec` (ydinkohtainen tapahtuskierros ja hitaasti käynnistyvä blokaava pooli), `hio_sync` (pinossa inloitut nollajako-synkronointialkeet), `hio_mesh` (tarvittaessa hitaasti allokoitu ydinten välinen kanavaverkko), `hio_chan` (blokaavat ja asynkroniset lukuvapaat kanavat).
6. Aluekerros: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ja `hio_req`.
7. Facade-kerros: `hio_macro` (puhtaan standardikirjaston nollariippuvuudella toteutettu proseduraalimakro) ja ylempimmän tason staattinen asennusfacade `hio`.
8. Benchmark-sarja: `hio_bench` (cross-runtime-benchmarki).

## Käyttö ja rajapinnat

Tehtävien jakaminen ja arkkitehtuurin kehitys näkyvät [issueen](https://atomgit.com/net3/hio/tree/main/issue) kautta. Facade-paketin pakettinimi on `hio_runtime` ja kirjaston nimi on `hio`.

Etupinnan oletuksena on vain `macro`-ominaisuus; alla olevat yhteen ytimeen perustuvat esimerkit vaativat `req`-ominaisuuden (joka implisiittisesti sisältää `tcp`, `dns`, `tls` ja `fs`), ja usean ytimen esimerkit vaativat `tcp`-ominaisuuden.

Minimaalinen yksiytiminen suoritusesimerkki:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Luo asiakas ja lähetä HTTPS-pyyntö, lue koko vastausruuma
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Esimerkki moniytimisestä symmetrisestä kuuntelusta (ei ydinten välisten jonojen aiheuttamaa lisäkuormaa):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Sidota ja uudelleenkäytä kuunteluosoitetta
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Hallittu ikkunavastaanotto, sitten nollakopiointi ja takaisin kirjoittaminen alkuperäisessä muodossa
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
