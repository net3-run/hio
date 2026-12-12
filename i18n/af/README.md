# hio

Kruisplatform, per-kern-enkeldraad, laaggeheue-asinkronetiese runtime, spesifiek ontwerp vir stoor-ense en multi-pad-netwerk-transport.

Elke uitvoerkern loop onafhanklik 'n privaat gebeurtenisloop en geheuepoel; die hot-pad elimineer atoombewerkings en sluitmededing, en skuie fisiese geheue word outomaties aan die bedryfstelsel teruggedra nadat hoogkoppel-ope pieke gekru het.

## Prestasie-evaluering

11 regte toestelle, inheems gekompilleer, en op dieselfde masjien teen `tokio`, `smol`, `compio`, `monoio` en verskeie kanale-, kolm- en baitsbuffer-biblioteke vergeleke, wat Linux (x86_64, aarch64), macOS en Windows dek; in totaal 103 vergelykbare scenario's. Die meetkundige gemiddelde versnellingsverhouding oor alle scenario's bedra ×1.4 (groter as 1 dui aan dat hio vinniger is):

| Platform | Aantal masjiene | Geometriese gem. versnelling |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinkronisasieprimitiewe (×6.6), domeinnaamoplossing (×4.4), stellysters (×3.8), signale (×3) en taakontwikkeling (×2.6) is vooruit; kanale, netwerk en versoekkliënte het die basis bereik (×1), slegs die slotbord (×0.7) bly agter. Verbeteringsitems word opgeteken in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Gekategoriseerde opsommings, per-geval-vergelikings en per-koppel-onbreekstalle is in die [toetsverslag](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) opgeneem.

## Kernkenmerke

- Enkelkern-skedulering: 56-greep bevooroordeelde-telling-taakkop, 2 KB vaste gereedheidsring met indringende oorloop-gekoppelde lys, 4 KB biskaart-hiërargiese tydwiel, enkelkern-residentgeheue onder 64 KB, en die warm pad het geen atomiese instruksies nie.
- Fisiese blads elastiese herwinning: die 4 KB mikrobeblads dubbellaag-kaart slotbord saam met die nul-diskriminant `PagedGenSlab` en monoton generasie-ondergrens om valse tref te voorkom; vyf-vlak blads-gealigneerde bufferpoel gee fisiese geheuer outomaties terug volgens glyde-watermerk; saam met `hio_tcp` se `idle`-moduul, op Linux beslaan 20 000 onaktiewe TCP-verbindinge slegs 15 bayte per verbinding op stapel (311,2 KiB totaal staphoeheueer, sien [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) en [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Ingebore volplatform-stuurprogramme: Linux gebruik `io_uring` as verstek in moderne kerne (5.1+) en behou kernontlaading; val outomaties terug na `epoll` op ouer kerne of beperkte konteneers; kan gespesifiseer word met `RuntimeBuilder::backend` / `Backend` of `HIO_LINUX_BACKEND`; die daadwerklike backend kan nagegaan word via `Runtime::backend()`; macOS pas aan vir groot- en klein-kernbedieningsvlakke en gebeurtenis-bytwenke; Windows integreer nul-bytlewensproef en draadlose in/out-ringe. Elke platform word onafhanklik in geïsoleerde pakkies gekompileer.
- Platform-aangepaste afstemming: by bou-tyd word lae krag, cgroup CPU-kwotas en NUMA plaaslike nusse opgespoor; outomaties skakel na onderbreking-wag, vermy die kernpolstraad en toeken ringvormige reekse op die plaaslike nus; blokkerende draade word per platform afgegradeer (macOS agtergrondbedieningsvlak, Windows EcoQoS, Linux beperk tot die energie-effektiewe kernversameling), kan oorskryf word met `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale vermoë-snyt: netwerk-basis, stroom-transport, datagram, plaaslike-domein-sokkels, lêer-in/uit, domeinnaam-oplossing, versleutelde transport en hiperteks-aanvrae is van mekaar ontkoppel; aktiveer funksies op aanvraag, ongeaktiveerde module het nul kompiliering-oorhead.
- Pui eienaarskap-uitleen: die volle stapel is gebaseer op 'n eienaarskap-uitleen- en bestuurde-venster-nul-kopie-model; versleutelde strome gebruik dubbel-buffer-vry in-plaats-versleuteling en -ontsleuteling met kernet-ontlaa-ondersteuning; die aanvraag-enjin gebruik ingeboude webwerf-sleutels en woord-breedte-vektor-kenmerk.

## Gelaagde pakketstruktuur

Die werkruimte is na afhanklikheidsrigting gelaag: kontrak, fondament, POSIX-basis, agterkant, skedulering, domein en protokol, toepassing, vooraand, en 'n oor-runtime-toetssuitema. Elke laag hang slegs van die onderliggende laag af, en lede kan onafhanklik vrygestel word.

1. Kontrakvlak: `hio_trait` (buffer-ontbindingprotokol, hardeware-topologie, kruiskern-wekker en ortogonale stuurprogrammekenmerke).
2. Fondamentvlak: `hio_slab` (invassiewe kettings en mikroblyk-slotetabel), `hio_buf` (raw-wysers-ontbinding, nie-atoom sny-buffer, vyf-vlak geheuepoole en universele stroom-kombinasies), `hio_queue` (kruiproces sonder-sper gedeelde-geheurringe, reeks-sper-slotetabel en adres-wag sinkronisasie).
3. POSIX-basislaag: `hio_posix` (POSIX-omsluiting wat deur Linux- en macOS-agterkante gedeel word), `hio_linux_sys` (stelselprimate wat deur die twee Linux-gebeurtenislusse gedeel word), `hio_fsblock` (blokkerende lêer-enjin wat lêerdrywer-oormidde `fs_driver_impl!` genereer), `hio_reactor` (regmaak-enjin wat deur die twee POSIX-gebeurtenislusse gedeel word, wat sokkeldrywer-oormidde `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` en `uds_driver_impl!` genereer).
4. Agterkantlaag: `hio_uring` (nul-omsluiting direk na `io_uring`-ringe, multisky-wagters deel die `multishot`-statemasien), `hio_linux` (outomatiese aanpassing van `io_uring` en `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, suiwer geheue-deterministiese chaos-toets-agterkant `hio_mock` en skootlig-agterkant `hio_bare`. Sokkel- en lêerdrywers vir `hio_epoll` en `hio_mac` word deur basislaag-makro's gegenereer; slegs gebeurtenislusse, openbare handvatsels en platform-stelselaanroepe word behou.
5. Skeduleringslaag: `hio_exec` (enkelkern-gebeurtenislus en lui-geaktiveerde blokkerende pool), `hio_sync` (stapel-gesitueerde, nul-stapel-toewysingsinkronisasieprimitiewe), `hio_mesh` (aanvraag lui-toegeweese kruiskern-kanaalrooster), `hio_chan` (blokkerende en asinkrone sonder-sper kanale).
6. Domein- en protokolvlak: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` en `hio_req`, asook die kliënt- en bediener-gedeelde `hio_http_base` (veldgrammatika wat deur HTTP/1.1, HTTP/2 en HTTP/3 gedeel word, Huffman- en voorvoeg-heelgetalle), `hio_h2` (HPACK, RFC 9113-raamkodeer- en -dekodeer en enkern-tydstap-omroeipoort) en `hio_http1` (SIMD-beheerbyte-skandering, RFC 9110-token-tabel, veldreëlsplitsing, voorafleesvenster en chunked-dekodeer).
7. Toepassing-laag: `hio_srv` (HTTP/1.1, HTTP/2 en HTTP/3 bediener), `hio_srv_mw` (algemene HTTP-midware: betroubare kliënt IP, CORS, versoekliggaam-groottebeperking en versoekduur), `hio_restart` (nul-onderbreking luister-oorgeewing en eBPF-opdeling), `hio_quic` (QUIC-oordrag), `hio_quic_dcid` (QUIC-doel-verbinding-ID-uitleg, gedeel tussen gebruikersmodulus-stapel en eBPF-herstart-routering), `hio_h3` (HTTP/3 en QPACK), `hio_api_core` (enkelpool icode RPC-kern), `hio_api_cookie` (toerusting-Cookie-midware en uitrekkers), `hio_api_captcha` (bekendingskode-hersing-bewys-uitrekkers), `hio_api_gen` (nul-makro API-ontleed en kode-ontwikkeling), `hio_cert` (enkelpool dinamiese sertifikaat-kas) en `hio_cert_trait` (sertifikaat-laai-kontrak).
8. Vooraand-laag: `hio_macro` (puur standaardbiblioteek nul-afhanklikheids-prosesmakro) en die boontste statiese samestellings-vooraand `hio` (paknaam en biblioteeknaam is albei `hio`, interne ontploffing en aansteking-simbole word met `#[doc(hidden)]` opgesluit).
9. Evaluasietoestelle: `hio_bench` (kruis-runtime-prestasie-benchmark) en `hio_bench_mem` (geheue-bewys van idle-verbindings in 'n geïsoleerde prosesk).

## Gebruik en koppelvlakke

Taakverdeling en argitektuurontwikkeling, sien [issue](https://atomgit.com/net3/hio/tree/main/issue). Die pakketnaam van die fasade-pakket is `hio`, en die biblioteknaam is `hio`.

Die vooraand aktiveer standaard `macro`, `epoll`, `uring`; die hieronder enkele-pool-voorbeeld vereis die `req`-kenmerk (implisiet bring in `tcp`, `dns`, `tls`, `fs`), die multi-pool-voorbeeld vereis `tcp`.

Die voorgevel maak ook `hio::slab` se algemene sleuwtabel, `hio::http` se lynformaatgrammatika en kodeer-/dekodeer, en `hio::mock` se deterministiese toets-agterkant openbaar; protokolimplementasies en -toetse kan direk hergebruik word sonder om regstreeks aan die onderste pakketlaag te koppel.

Enkeldraad-minimalistiese-uitvoeringsvoorbeeld:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Skep 'n kliënt en begin 'n HTTPS-aanvraag, lees die volledige antwoording
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Gemaklike koppelvlakke

Die `hio::tcp`-fasade voeg gemaklike funksies op die huidige kern toe, wat handmatige skepping van `NetCore` oorhoops:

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

- `listen` / `listen_reused`: bind 'n luisteradres aan die huidige tuuroomkern; laasgenoemde aktiveer adreshergebruik.
- `connect`: verbind met 'n numeriese adres.
- `connect_host` (vereis `dns`-kenmerk): IP-literals verbind direk; domeinnamies word A/AAAA afwisselend opgelos en elke adres se loop-ryswedloop word verstrooi, 'n slegte familie of dooie adres verloor slegs 'n fraksie van een RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: Verkry die huidige pool se draadbinne-oplosser.

Gemaklike koppelvlakke aan die buffer- en lêerkant:

- `hio::buf::ReadRentExt::append(buf)`: lees direk in die oorblywende kapasiteit van `Vec` en vergroot die lengte; as die oorblywende kapasiteit nul is, word `Ok(0)` teruggegee sonder tussentydse toewysing.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: geposisioneerde skryf word na 'n gedeelde ontvanger verander; die agterkant stel skrywings per eksplisite verskuiwing in, en skrywings na nie-oorvleuelende interwals kan gelyktydig in vlug wees.

Multi-kern-simmetries-luister-voorbeeld (nul-kruiskern-ry-oorhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Bind en hergebruik die luisteradres
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Beheerde venster-ontvanging, daarna soos-is skryf terug (`write` pas outo-adaptief nul-kopieering aan volgens laadgrootte)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
