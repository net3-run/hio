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

Synkronisointiprimitiivit (×6,6), verkkotunnusten nimitulkinta (×4,4), ajastimet (×3,8), signaalit (×3) ja tehtävien haaroittaminen (×2,6) ovat kärjessä; kanavat, verkko ja pyyntöasiakkaat ovat saavuttaneet vertailuarvon (×1), ainoastaan paikkataulukko (×0,7) jää edelleen jälkeen. Parannusehdotukset on kirjattu kohteeseen [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Luokittelu, kohtauskohtainen vertailu ja yksittäisten komponenttien tiedot löytyvät [arviointiraportista](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Keskeiset ominaisuudet

- Yksiydinvuorottelu: 56 tavun siirretty laskuri-tehtävän otsake, 2 KB:n kiinteä valmiusrengas invasiivisen ylivuoto-linkitetyn listan kera, 4 KB:n bittikartan tasoitettu aikaratas. Yksiydinen pysyvästi varattu muisti on alle 64 KB, ja kuumapolussa ei atomisia komentoja.
- Fysisten sivujen joustava kierrätys: 4 kt:n mikrosivujen kaksitasoinen bittikuvapohjainen paikkataulukko yhdessä nolladiskriminaattorisen `PagedGenSlab`-rakenneen ja monotonisen sukupolvirajan kanssa estää virheelliset osumat. Viiden tason sivuun kohdistetut puskurialueet palauttavat fyysistä muistia automaattisesti liukuvan vesitason mukaan. Kun tämä yhdistetään `hio_tcp`-moduulin `idle`-osaan, 20 000 tyhjän TCP-yhteyden kertymäinen kesto Linuxissa on vain 15 tavua yhteyttä kohti (311,2 kt kokonaiskesto; ks. tarkemmin [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) ja [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Natiivit kaikkien alustojen backendit: Linux käyttää modernissa ydinohjelmassa (5.1+) oletuksena `io_uring`-backendiä ydinoffloadilla ja palautuu automaattisesti `epoll`-backendiin vanhemmilla ydinohjelmilla tai rajoitetuissa konteissa. Backendia voi määrittää kohtalla `RuntimeBuilder::backend` / `Backend` tai ympäristömuuttujalla `HIO_LINUX_BACKEND`, ja käytössä olevan backendin voi tarkistaa komennolla `Runtime::backend()`. macOS:lle mukautetaan big/little-ydinten palvelutasot ja tapahtumien byteviitteet; Windowsissa yhdistetään nollabytinen elvytystarkistus ja lankattomat I/O-renkaat. Jokainen alusta paketoituu ja käännetään erikseen eristettynä.
- Alustan mukautuva optimointi: Käännöksen aikana tunnistetaan alhainen teho, cgroup-CPU-kvootat ja NUMA-paikkaiset solmut; ohjelma siirtyy automaattisesti keskeytysodotukseen, välttää ydinohjelman pyöräytyslankat ja allokoi renkaajonoja paikalliselle solmulle. Blokaavat lankat alennetaan alustakohtaisesti (macOS: taustapalvelutaso, Windows: EcoQoS, Linux: rajoitus energiatehokkaiden ydinten joukkoon), ja niitä voi ohittaa muuttujilla `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ja `HIO_NO_NUMA_LOCAL`.
- Kyvykkyyksien ortogonaalinen viipalointi: verkkoperusta, virtasiirto, datagrammit, paikallisen toimialueen pistokkeet, tiedostojen luku ja kirjoitus, verkkotunnusten selvitys, salattu siirto ja hypertekstipyynnöt on eriytetty toisistaan; ominaisuudet otetaan käyttöön tarpeen mukaan, eikä käyttöön ottamattomista moduuleista aiheudu lainkaan käännöskustannuksia.
- Puhdas omistusoikeuksien lainaus: koko pino perustuu omistusoikeuksien lainaukseen ja hallittujen ikkunoiden nollakopiointimalliin; salatut virrat käyttävät ilman kaksoispuskurointia paikallaan tapahtuvaa salausta ja salauksen purkua sekä tukevat ytimen offloadia, ja pyyntömoottori käyttää upotettuja sivustoavaimia ja sanan levyistä vektoriskannausta.

## Kerroksittainen pakettirakenne

Työtila on tasoteltu riippuvuuksien suunnan mukaisesti: sopimukset, alusta, POSIX-perusteet, taustapalvelut, ajoitus, toimialueet ja protokollat, sovellukset sekä rajapinnat. Lisäksi on ajonaikojen yli kulkeneva arviointipaketti. Jokainen taso riippuu vain sitä alemmista tasoista, ja jäsenet voidaan julkaista itsenäisesti.

1. Sopimuskerros: `hio_trait` (puskurin hajottamisprotokolla, laitetopologia, ydinten välinen herättäminen ja ortogonaaliset backend-ominaisuudet).
2. Peruskerros: `hio_slab` (invasiiviset linkitetyt listat ja mikrosivujen slotitaulukot), `hio_buf` (raakojen osoittimien hajottaminen, ei-atomiset leikkauspuskurit, viisitasoiset muistipoolit ja yleiset virtauskombinaattorit), `hio_queue` (prosessien välisten lukuvapaat jaetut muistirenkaat, sekvenssiliten slotitaulukot ja osoitteen odotussynkronointi).
3. POSIX-pohjakerros: `hio_posix` (POSIX-käyttöliittymä, jota Linux- ja macOS-takaajat jakavat), `hio_linux_sys` (järjestelmäprimitiivit, joita molemmat Linux-tapahtelukierrokset jakavat), `hio_fsblock` (lokaava tiedostomoottori, tiedostokuljettimen siirto generoidaan `fs_driver_impl!`:llä), `hio_reactor` (valmiusmoottori, jota molemmat POSIX-tapahtelukierrokset jakavat; sokitkuljettimen siirto generoidaan `tcp_driver_impl!`:llä, `udp_driver_impl!`:llä, `net_driver_impl!`:llä ja `uds_driver_impl!`:llä).
4. Takakerros: `hio_uring` (nollakäyttöliittymä suoraan `io_uring`-renkoon, monikuula odottimet jakavat `multishot`-tilakoneen), `hio_linux` (`io_uring` ja `epoll` automaattinen sopeutuminen), `hio_epoll`, `hio_mac`, `hio_win`, puhtaasti muistinen deterministinen kaostestaus-takana `hio_mock` ja paljaslaite-takana `hio_bare`. `hio_epoll`:n ja `hio_mac`:n sokit- ja tiedostokuljetin generoidaan pohjakerroksen makroilla; vain tapahtelukierros, julkiset kädensijat ja alustan järjestelmäkuulutetut säilytetään.
5. Ajastuskerros: `hio_exec` (ydinkohtainen tapahtuskierros ja hitaasti käynnistyvä blokaava pooli), `hio_sync` (pinossa inloitut nollajako-synkronointialkeet), `hio_mesh` (tarvittaessa hitaasti allokoitu ydinten välinen kanavaverkko), `hio_chan` (blokaavat ja asynkroniset lukuvapaat kanavat).
6. Alueet ja protokollakerrokset: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ja `hio_req` sekä asiakkaan ja palvelimen yhteinen `hio_http_base` (HTTP/1.1:n, HTTP/2:n ja HTTP/3:n yhteiset kenttägrammatik, Huffman-koodaus ja etuliiteluvut), `hio_h2` (HPACK, RFC 9113-kehysten koodaus ja dekoodaus sekä yksiytimen sukupolvien lähetysportti) ja `hio_http1` (SIMD-ohjausbittien skannaus, RFC 9110:n token-taulukko, kenttä- ja rivijaottelu, ennakolukuintegroali ja chunked-dekoodaus).
7. Sovellustaso: `hio_srv` (HTTP/1.1-, HTTP/2- ja HTTP/3-palvelin), `hio_srv_mw` (yleinen HTTP-välitys: luotettavat asiakas-IP-osoitteet, CORS, pyyntöruumiin kokorajoitus ja pyynnön käsittelyaika), `hio_restart` (katkokseton kuuntelun luovutus ja eBPF-pohjainen liikenneohjaus), `hio_quic` (QUIC-siirto), `hio_quic_dcid` (QUIC:n kohdeyhteyden tunnisteen rakenne, jota käyttäjätilan pinot ja eBPF-pohjainen uudelleenkäynnistysreititys voivat jakaa), `hio_h3` (HTTP/3 ja QPACK), `hio_api_core` (yhden ytimen icode-RPC-ydin), `hio_api_cookie` (laitteen cookie-välitys ja cookieiden poiminta), `hio_api_captcha` (varmennuskoodin uudelleenyrittöjen tunnusten poiminta), `hio_api_gen` (makrotonneton API-skannaus ja koodin generointi), `hio_cert` (yhden ytimen dynaaminen varmenteen välimuisti) ja `hio_cert_trait` (varmenteen lataus-sopimus).
8. Rajapintataso: `hio_macro` (puhtaasti standardikirjastoon perustuvat riippumattomat proseduraaliset makrot) sekä ylimmän tason staattisesti koottu rajapinta `hio` (sekä paketin että kirjaston nimi on `hio`; sisäiset optimoinnit ja kytkentäsymbolit on piilotettu merkinnällä `#[doc(hidden)]`).
9. Arviointiarkku: `hio_bench` (runtimeen yli ulottuva suorituskykybenchmark) ja `hio_bench_mem` (eristetyssä prosessissa vapaana olevien yhteyksien muistinkäyttöä osoittava benchmark).

## Käyttö ja rajapinnat

Tehtävien jakamisesta ja arkiitehtuurin kehityksestä voit lukea [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasadi-paketin pakettinimi on `hio` ja kirjaston nimi on `hio`.

Rajapinnassa `macro`, `epoll` ja `uring` ovat oletusarvoisesti käytössä. Seuraavissa yhden ytimen esimerkeissä on otettava käyttöön `req`-ominaisuus (joka tuo implisiittisesti mukaan `tcp`, `dns`, `tls` ja `fs`), ja moniydinisissä esimerkeissä `tcp`-ominaisuus.

Rajapinta julkaisee lisäksi `hio::slab`-yleiskäyttöisen lokeroitaulukon, `hio::http`-linjamuodon grammatikan sekä koodaus- ja dekoodauslogiikan ja `hio::mock`-deterministisen testausbackendin; protokollatoteutukset ja testit voidaan ottaa suoraan uudelleenkäyttöön ilman suoria yhteyksiä alemman tason paketteihin.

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

### Kätevät rajapinnat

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
- `connect_host` (edellyttää `dns`-ominaisuuden): muodostaa yhteyden suoraan IP-osoitteesta kirjallisena merkkijonona. Verkkotunnuksesta haetaan vuorottelevasti A- ja AAAA-tietueita, ja kaikille osoitteille käynnistetään ajoitetut kilpailuyhteydet. Epäonnistuneet tai toimimattomat osoitteet aiheuttavat vain pienen osan yhdestä RTT:stä.
- `hio::current_resolver` / `hio::try_current_resolver`: palauttaa nykyisen ytimen säiekohtaisen nimitulkitsijan.

Kätevät rajapinnat puskureille ja tiedostoille:

- `hio::buf::ReadRentExt::append(buf)`: lukee suoraan `Vec`:n jäljellä olevaan kapasiteettiin ja kasvattaa sen pituutta. Jos vapaata kapasiteettia ei ole, palauttaa `Ok(0)` tekemättä väliaikaisia muistivarauksia.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: sijaintiin kohdistuva kirjoitus on muutettu käyttämään jaettua vastaanotinta, taustajärjestelmä lähettää sen eksplisiittisen siirtymän mukaisesti, ja useat toisistaan erillisille väleille kohdistuvat kirjoitukset voivat olla samanaikaisesti vireillä.

Esimerkki moniytimisestä symmetrisestä kuuntelusta (ei ydinten välisten jonojen aiheuttamaa lisäkuormaa):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Sidota ja uudelleenkäytä kuunteluosoitetta
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Isännöity ikkuna vastaanottaa tiedot ja kirjoittaa ne alkuperäisessä muodossa takaisin (`write` mukautuu automaattisesti nollakopiointiin kuorman koon mukaan)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
