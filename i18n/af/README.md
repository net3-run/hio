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

Sinchronisasieprimitiewe (×6.6), domeinnaamontleding (×4.4), tydstelers (×3.8), signale (×3) en taakafleiding (×2.6) lei; kanale, netwerke en versoe-kliënte het die referensie bereik (×1), maar slegs die slotetafel (×0.7) bly agter; verbeterings word opgeteken in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Gekategoriseerde opsomming, per-geval-vergelyking en per-toestandepte verskyn in [toetsingsverslag](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kernkenmerke

- Enkelkern-skedulering: 56-greep bevooroordeelde-telling-taakkop, 2 KB vaste gereedheidsring met indringende oorloop-gekoppelde lys, 4 KB biskaart-hiërargiese tydwiel, enkelkern-residentgeheue onder 64 KB, en die warm pad het geen atomiese instruksies nie.
- Elastiese fisiese bladherwinning: die 4 KB mikroblad-dubbellaaibitkaart-slotetabel saam met die nul-diskriminant `PagedGenSlab` en 'n monotoon generasie-ondergrens wat vals tref voorkom; die vyftrappings blad-uitgelikte bufferspoel gee fisiese geheue outomaties terug volgens skuifwaterstand; saam met die onafhanklike crate `hio_idle` neem 20 000 idle TCP-verbindings op Linux slegs 15 byte stoelopname per verbinding in beslag (311,2 KiB totaale stoelgeheue, sien [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) en [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Ingebore volplatform-stuurprogramme: Linux gebruik `io_uring` as verstek in moderne kerne (5.1+) en behou kernontlaading; val outomaties terug na `epoll` op ouer kerne of beperkte konteneers; kan gespesifiseer word met `RuntimeBuilder::backend` / `Backend` of `HIO_LINUX_BACKEND`; die daadwerklike backend kan nagegaan word via `Runtime::backend()`; macOS pas aan vir groot- en klein-kernbedieningsvlakke en gebeurtenis-bytwenke; Windows integreer nul-bytlewensproef en draadlose in/out-ringe. Elke platform word onafhanklik in geïsoleerde pakkies gekompileer.
- Platform-aangepaste afstemming: by bou-tyd word lae krag, cgroup CPU-kwotas en NUMA plaaslike nusse opgespoor; outomaties skakel na onderbreking-wag, vermy die kernpolstraad en toeken ringvormige reekse op die plaaslike nus; blokkerende draade word per platform afgegradeer (macOS agtergrondbedieningsvlak, Windows EcoQoS, Linux beperk tot die energie-effektiewe kernversameling), kan oorskryf word met `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale vermoë-snyt: netwerk-basis, stroom-transport, datagram, plaaslike-domein-sokkels, lêer-in/uit, domeinnaam-oplossing, versleutelde transport en hiperteks-aanvrae is van mekaar ontkoppel; aktiveer funksies op aanvraag, ongeaktiveerde module het nul kompiliering-oorhead.
- Pui eienaarskap-uitleen: die volle stapel is gebaseer op 'n eienaarskap-uitleen- en bestuurde-venster-nul-kopie-model; versleutelde strome gebruik dubbel-buffer-vry in-plaats-versleuteling en -ontsleuteling met kernet-ontlaa-ondersteuning; die aanvraag-enjin gebruik ingeboude webwerf-sleutels en woord-breedte-vektor-kenmerk.

## Gelaagde pakketstruktuur

Die projek bevat 33 werkruimte-lede: 30 kerncrates wat oor sewe groepe versprei is—kontrakte, fundasie, POSIX-basis, backend, skedulering, domein en fasaade—en daarbenewen die kruis-runtime-evaluasietoestel `hio_bench`, die onafhanklike idle-geheue-vergelykingsbenchmark `hio_bench_mem` en die Ctrl+C-adapterpakket `hio_ctrl_c`.

1. Kontrakvlak: `hio_trait` (buffer-ontbindingprotokol, hardeware-topologie, kruiskern-wekker en ortogonale stuurprogrammekenmerke).
2. Fondamentvlak: `hio_slab` (invassiewe kettings en mikroblyk-slotetabel), `hio_buf` (raw-wysers-ontbinding, nie-atoom sny-buffer, vyf-vlak geheuepoole en universele stroom-kombinasies), `hio_queue` (kruiproces sonder-sper gedeelde-geheurringe, reeks-sper-slotetabel en adres-wag sinkronisasie).
3. POSIX-basislaag: `hio_posix` (POSIX-omsluiting wat deur Linux- en macOS-agterkante gedeel word), `hio_linux_sys` (stelselprimate wat deur die twee Linux-gebeurtenislusse gedeel word), `hio_fsblock` (blokkerende lêer-enjin wat lêerdrywer-oormidde `fs_driver_impl!` genereer), `hio_reactor` (regmaak-enjin wat deur die twee POSIX-gebeurtenislusse gedeel word, wat sokkeldrywer-oormidde `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` en `uds_driver_impl!` genereer).
4. Agterkantlaag: `hio_uring` (nul-omsluiting direk na `io_uring`-ringe, multisky-wagters deel die `multishot`-statemasien), `hio_linux` (outomatiese aanpassing van `io_uring` en `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, suiwer geheue-deterministiese chaos-toets-agterkant `hio_mock` en skootlig-agterkant `hio_bare`. Sokkel- en lêerdrywers vir `hio_epoll` en `hio_mac` word deur basislaag-makro's gegenereer; slegs gebeurtenislusse, openbare handvatsels en platform-stelselaanroepe word behou.
5. Skeduleringslaag: `hio_exec` (enkelkern-gebeurtenislus en lui-geaktiveerde blokkerende pool), `hio_sync` (stapel-gesitueerde, nul-stapel-toewysingsinkronisasieprimitiewe), `hio_mesh` (aanvraag lui-toegeweese kruiskern-kanaalrooster), `hio_chan` (blokkerende en asinkrone sonder-sper kanale).
6. Die domeinlaag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` en `hio_req`.
7. Die fasaadelaag: `hio_macro` (suiwer standerdbiblioteek, nul afhanklikhede, prosedurele makros) en die bo-top stasiese samestellingsfasaade `hio` (pakketnaam en lynnaam is beide `hio`; interne stuur- en aansluitsimbole word met `#[doc(hidden)]` afgesluit, en die `idle-poll`-kenmerk word slegs in hierdie fasaadelaag behou).
8. Aanpassingslaag：`hio_ctrl_c`（die `Ctrl+C`-pollinggrendel bo die fasade, afhanklik van `hio` se `signal`-kenmerk）。
9. Evaluasietoestelle: `hio_bench` (kruis-runtime-prestasie-benchmark) en `hio_bench_mem` (geheue-bewys van idle-verbindings in 'n geïsoleerde prosesk).

## Gebruik en koppelvlakke

Taakverdeling en argitektuurontwikkeling, sien [issue](https://atomgit.com/net3/hio/tree/main/issue). Die pakketnaam van die fasade-pakket is `hio`, en die biblioteknaam is `hio`.

Die fasade aktiveer standaard slegs `macro`; die onderstaande enkelkern-voorbeeld vereis die `req`-kenmerk (wat implisiet `tcp`, `dns`, `tls`, `fs` insluit); die meervoudige-kern-voorbeeld vereis `tcp`.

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

### Nuwe koppelvlak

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
- `connect_host`: IP-literal direk verbind; domeinname word wisselwys met A/AAAA opgelos en elke adres word met 'n verskuiwende-ras benader; 'n slegte adresfamilie of dooie adres kos slegs 'n frakty van een RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: verkry die binne-draad-oploser van die huidige kern.

Twee nuwe interfaces word aan die buffer- en lêerkant bygevoeg:

- `hio::buf::ReadRentExt::append(buf)`: lees direk in die oorblywende kapasiteit van `Vec` en vergroot die lengte; as die oorblywende kapasiteit nul is, word `Ok(0)` teruggegee sonder tussentydse toewysing.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: geposisioneerde skryf word na 'n gedeelde ontvanger verander; die agterkant stel skrywings per eksplisite verskuiwing in, en skrywings na nie-oorvleuelende interwals kan gelyktydig in vlug wees.

Vir `Ctrl+C` / `SIGTERM`-opsomming, sien die onafhanklike crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Multi-kern-simmetries-luister-voorbeeld (nul-kruiskern-ry-oorhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind en hergebruik die luisteradres
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Bestuurde vensterontvangs, daarna nul-kopie ongewysig terugskryf
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
