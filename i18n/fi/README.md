# hio

Alustariippumaton, ydintä kohti yksisäikeinen ja vähän muistia käyttävä asynkroninen ajonaikainen ympäristö, joka on suunniteltu tallennusmoottoreita ja monireittistä verkkosiirtoa varten.

Jokainen suoritusydin ajaa itsenäisesti omaa tapahtumasilmukkaansa ja käyttää omaa muistivarantoaan; kuumilta poluilta on poistettu atomiset operaatiot ja lukkokilpailu, ja suuren rinnakkaisuuden ruuhkan laannuttua käyttämätön fyysinen muisti palautetaan automaattisesti käyttöjärjestelmälle.

## Suorituskyvyn arviointi

11 todellisella laitteella tehty natiivikompilointi, vertailtu samalla laitteella `tokio`:n, `smol`:n, `compio`:n, `monoio`:n sekä erilaisten kanavakirjastojen, jonokirjastojen ja tavukuskenttakirjastojen kanssa, kattava Linuxin (x86_64, aarch64), macOSin ja Windowsin, yhteensä 103 vertailtavaa skenaariota. Kaikkien skenaarioiden geometrinen keskiarvo on ×1.4 (yli 1 tarkoittaa, että hio on nopeampi):

| Alusta | Laitteiden määrä | Geometrinen keskimääräinen kiihtyvyys |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synchronisaatioalkiot (×6,6), allevainennus (×4,4), ajastimet (×3,8), signaalit (×3) ja tehtävän johtaminen (×2,6) ovat etuasemassa, kanavat, verkko ja pyyntöasiakasohjelma ovat saavuttaneet viitta-arvot (×1), ainoana jäljessä on slot-taulukko (×0,7). Parannusaiheet on dokumentoitu kohdassa [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Luokittu yhteenveto, skenaarioittainen vertailu ja yksikkökohtainen erittely on esitetty osoitteessa [Arviointiraportti](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Keskeiset ominaisuudet

- Yksiydinvuorottelu: 56 tavun siirretty laskuri-tehtävän otsake, 2 KB:n kiinteä valmiusrengas invasiivisen ylivuoto-linkitetyn listan kera, 4 KB:n bittikartan tasoitettu aikaratas. Yksiydinen pysyvästi varattu muisti on alle 64 KB, ja kuumapolussa ei atomisia komentoja.
- Joustava fyysisen muistinpalstan palautus: 4 KB:n mikrosivujen kaksitasoinen bittikarttaslot-taulukko yhdessä diskriminanttivapaan `PagedGenSlab`in kanssa; monotoninen sukupolvien alaraja estää virheelliset osumat. Viisitasoinen sivualisteinen puskuroiden pooli palauttaa fyysistä muistia automaattisesti liukuvan kynnystason perusteella. Yhdessä itsenäisen krateen `hio_idle` kanssa: Linuxissa 20 000 vapaana olevaa TCP-yhteyttä käyttävät vain 15 tavua heap-muistia per yhteys (311,2 KiB:n kokonaismuistinkäyttö, lisätiedot: [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) ja [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Natiivit kaikkien alustojen backendit: Linux käyttää modernissa ydinohjelmassa (5.1+) oletuksena `io_uring`-backendiä ydinoffloadilla ja palautuu automaattisesti `epoll`-backendiin vanhemmilla ydinohjelmilla tai rajoitetuissa konteissa. Backendia voi määrittää kohtalla `RuntimeBuilder::backend` / `Backend` tai ympäristömuuttujalla `HIO_LINUX_BACKEND`, ja käytössä olevan backendin voi tarkistaa komennolla `Runtime::backend()`. macOS:lle mukautetaan big/little-ydinten palvelutasot ja tapahtumien byteviitteet; Windowsissa yhdistetään nollabytinen elvytystarkistus ja lankattomat I/O-renkaat. Jokainen alusta paketoituu ja käännetään erikseen eristettynä.
- Alustan mukautuva optimointi: Käännöksen aikana tunnistetaan alhainen teho, cgroup-CPU-kvootat ja NUMA-paikkaiset solmut; ohjelma siirtyy automaattisesti keskeytysodotukseen, välttää ydinohjelman pyöräytyslankat ja allokoi renkaajonoja paikalliselle solmulle. Blokaavat lankat alennetaan alustakohtaisesti (macOS: taustapalvelutaso, Windows: EcoQoS, Linux: rajoitus energiatehokkaiden ydinten joukkoon), ja niitä voi ohittaa muuttujilla `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ja `HIO_NO_NUMA_LOCAL`.
- Kyvykkyyksien ortogonaalinen viipalointi: verkkoperusta, virtasiirto, datagrammit, paikallisen toimialueen pistokkeet, tiedostojen luku ja kirjoitus, verkkotunnusten selvitys, salattu siirto ja hypertekstipyynnöt on eriytetty toisistaan; ominaisuudet otetaan käyttöön tarpeen mukaan, eikä käyttöön ottamattomista moduuleista aiheudu lainkaan käännöskustannuksia.
- Puhdas omistusoikeuksien lainaus: koko pino perustuu omistusoikeuksien lainaukseen ja hallittujen ikkunoiden nollakopiointimalliin; salatut virrat käyttävät ilman kaksoispuskurointia paikallaan tapahtuvaa salausta ja salauksen purkua sekä tukevat ytimen offloadia, ja pyyntömoottori käyttää upotettuja sivustoavaimia ja sanan levyistä vektoriskannausta.

## Kerroksittainen pakettirakenne

Projektin työalueessa on 33 jäsentä: 30 ydinkratea on jaettu seitsemään ryhmään – sopimus, pohja, POSIX-pohja, backend, aikataulutus, ala ja fasadi – sekä runtimeen yli ulottuva benchmark-arkku `hio_bench`, itsenäinen vapaana olevan muistin vertailubenchmark `hio_bench_mem` ja Ctrl+C-mukautuspaketti `hio_ctrl_c`.

1. Sopimuskerros: `hio_trait` (puskurin hajottamisprotokolla, laitetopologia, ydinten välinen herättäminen ja ortogonaaliset backend-ominaisuudet).
2. Peruskerros: `hio_slab` (invasiiviset linkitetyt listat ja mikrosivujen slotitaulukot), `hio_buf` (raakojen osoittimien hajottaminen, ei-atomiset leikkauspuskurit, viisitasoiset muistipoolit ja yleiset virtauskombinaattorit), `hio_queue` (prosessien välisten lukuvapaat jaetut muistirenkaat, sekvenssiliten slotitaulukot ja osoitteen odotussynkronointi).
3. POSIX-pohjakerros: `hio_posix` (POSIX-käyttöliittymä, jota Linux- ja macOS-takaajat jakavat), `hio_linux_sys` (järjestelmäprimitiivit, joita molemmat Linux-tapahtelukierrokset jakavat), `hio_fsblock` (lokaava tiedostomoottori, tiedostokuljettimen siirto generoidaan `fs_driver_impl!`:llä), `hio_reactor` (valmiusmoottori, jota molemmat POSIX-tapahtelukierrokset jakavat; sokitkuljettimen siirto generoidaan `tcp_driver_impl!`:llä, `udp_driver_impl!`:llä, `net_driver_impl!`:llä ja `uds_driver_impl!`:llä).
4. Takakerros: `hio_uring` (nollakäyttöliittymä suoraan `io_uring`-renkoon, monikuula odottimet jakavat `multishot`-tilakoneen), `hio_linux` (`io_uring` ja `epoll` automaattinen sopeutuminen), `hio_epoll`, `hio_mac`, `hio_win`, puhtaasti muistinen deterministinen kaostestaus-takana `hio_mock` ja paljaslaite-takana `hio_bare`. `hio_epoll`:n ja `hio_mac`:n sokit- ja tiedostokuljetin generoidaan pohjakerroksen makroilla; vain tapahtelukierros, julkiset kädensijat ja alustan järjestelmäkuulutetut säilytetään.
5. Ajastuskerros: `hio_exec` (ydinkohtainen tapahtuskierros ja hitaasti käynnistyvä blokaava pooli), `hio_sync` (pinossa inloitut nollajako-synkronointialkeet), `hio_mesh` (tarvittaessa hitaasti allokoitu ydinten välinen kanavaverkko), `hio_chan` (blokaavat ja asynkroniset lukuvapaat kanavat).
6. Alakerros: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ja `hio_req`.
7. Fasadierros: `hio_macro` (puhtaan std-kirjaston riippumaton proseduraalimacro) ja yläkerroksen staattinen kokoonpanofasadi `hio` (paketin ja kirjaston nimi molemmat `hio`; sisäiset säätö- ja kytkentäsymbolit on suljettu `#[doc(hidden)]`-attribuutilla, ja `idle-poll`-ominaisuus on tarkoitettu käytettäväksi vain tässä fasadierroksessa).
8. Adapterskerros: `hio_ctrl_c` (julkisivun yläpuolella oleva `Ctrl+C`-pollaussalpa, riippuu `hio`:n `signal`-ominaisuudesta).
9. Arviointiarkku: `hio_bench` (runtimeen yli ulottuva suorituskykybenchmark) ja `hio_bench_mem` (eristetyssä prosessissa vapaana olevien yhteyksien muistinkäyttöä osoittava benchmark).

## Käyttö ja rajapinnat

Tehtävien jakamisesta ja arkiitehtuurin kehityksestä voit lukea [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasadi-paketin pakettinimi on `hio` ja kirjaston nimi on `hio`.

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

### Uudet rajapinnat

`hio::tcp`-fasadiin on lisätty nykyistä ydintä hyödyntäviä apufunktioita, joten `NetCore`-instanssia ei tarvitse luoda manuaalisesti:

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

- `listen` / `listen_reused`: sitovat kuunteluosoitteen nykyisen suoritusympäristön ytimeen; jälkimmäinen ottaa käyttöön osoitteen uudelleenkäytön.
- `connect`: yhdistää numeeriseen osoitteeseen.
- `connect_host`: muodostaa suoran yhteyden IP-osoiteliteraalin avulla; verkkotunnusten A/AAAA-ratkaisut vuorotellaan, ja kunkin osoitteen yhteysyritykset käynnistetään porrastetusti kilpailemaan keskenään. Toimimaton osoiteperhe tai osoite aiheuttaa vain murto-osan yhden RTT:n viiveen.
- `hio::dns::current_resolver` / `try_current_resolver`: hakevat nykyisen ytimen säiekohtaisen ratkaisijan.

Puskureihin ja tiedostoihin liittyen on lisätty kaksi rajapintaa:

- `hio::buf::ReadRentExt::append(buf)`: lukee suoraan `Vec`:n jäljellä olevaan kapasiteettiin ja kasvattaa sen pituutta. Jos vapaata kapasiteettia ei ole, palauttaa `Ok(0)` tekemättä väliaikaisia muistivarauksia.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: sijaintiin kohdistuva kirjoitus on muutettu käyttämään jaettua vastaanotinta, taustajärjestelmä lähettää sen eksplisiittisen siirtymän mukaisesti, ja useat toisistaan erillisille väleille kohdistuvat kirjoitukset voivat olla samanaikaisesti vireillä.

Katso `Ctrl+C`- ja `SIGTERM`-signaalien kyselyä koskevat tiedot erillisestä crate-pakkauksesta [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
