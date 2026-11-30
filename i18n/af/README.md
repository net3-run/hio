# hio

Kruisplatform, per-kern-enkeldraad, laaggeheue-asinkronetiese runtime, spesifiek ontwerp vir stoor-ense en multi-pad-netwerk-transport.

Elke uitvoerkern loop onafhanklik 'n privaat gebeurtenisloop en geheuepoel; die hot-pad elimineer atoombewerkings en sluitmededing, en skuie fisiese geheue word outomaties aan die bedryfstelsel teruggedra nadat hoogkoppel-ope pieke gekru het.

## Kernkenmerke

- Ultieme enkeldraad-scheduling: 56-byte-verskuiwings-tel-taakkop, 2 KB vaste gereed-ring saam met intrusiewe oorpont-koppellys, 4 KB bitkaart-hiërargiese tydsrad; enkeldraad-bestaan-geheue onder 64 KB, nul atoom-instruksies op die hot-pad.
- Elastiese fisiese bladsy-herwinning: 4 KB mikro-bladsy-dubbel-vlak-bitkaart-sleuteltabel met monotone geslag-ondergrens om vals tref te voorkom; vyf-vlak bladsy-gealignment-buffer-poel gee fisiese geheue outomaties terug volgens skyw watermerke; gebruikersmodus-geheue vir honderd duisend skuie verbindings onder 13 MB.
- Ingebore volplatform-stuurprogramme: Linux gebruik `io_uring` as verstek in moderne kerne (5.1+) en behou kernontlaading; val outomaties terug na `epoll` op ouer kerne of beperkte konteneers; kan gespesifiseer word met `RuntimeBuilder::backend` / `Backend` of `HIO_LINUX_BACKEND`; die daadwerklike backend kan nagegaan word via `Runtime::backend()`; macOS pas aan vir groot- en klein-kernbedieningsvlakke en gebeurtenis-bytwenke; Windows integreer nul-bytlewensproef en draadlose in/out-ringe. Elke platform word onafhanklik in geïsoleerde pakkies gekompileer.
- Platform-aangepaste afstemming: by bou-tyd word lae krag, cgroup CPU-kwotas en NUMA plaaslike nusse opgespoor; outomaties skakel na onderbreking-wag, vermy die kernpolstraad en toeken ringvormige reekse op die plaaslike nus; blokkerende draade word per platform afgegradeer (macOS agtergrondbedieningsvlak, Windows EcoQoS, Linux beperk tot die energie-effektiewe kernversameling), kan oorskryf word met `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale vermoë-snyt: netwerk-basis, stroom-transport, datagram, plaaslike-domein-sokkels, lêer-in/uit, domeinnaam-oplossing, versleutelde transport en hiperteks-aanvrae is van mekaar ontkoppel; aktiveer funksies op aanvraag, ongeaktiveerde module het nul kompiliering-oorhead.
- Pui eienaarskap-uitleen: die volle stapel is gebaseer op 'n eienaarskap-uitleen- en bestuurde-venster-nul-kopie-model; versleutelde strome gebruik dubbel-buffer-vry in-plaats-versleuteling en -ontsleuteling met kernet-ontlaa-ondersteuning; die aanvraag-enjin gebruik ingeboude webwerf-sleutels en woord-breedte-vektor-kenmerk.

## Gelaagde pakketstruktuur

Die projek bevat 31 werkruimte-lede: 30 kern-krate oor ses vlakke en die POSIX-basislaag, plus die kruu-uitvoertyd-evaluasietol `hio_bench`.

1. Kontrakvlak: `hio_trait` (buffer-ontbindingprotokol, hardeware-topologie, kruiskern-wekker en ortogonale stuurprogrammekenmerke).
2. Fondamentvlak: `hio_slab` (invassiewe kettings en mikroblyk-slotetabel), `hio_buf` (raw-wysers-ontbinding, nie-atoom sny-buffer, vyf-vlak geheuepoole en universele stroom-kombinasies), `hio_queue` (kruiproces sonder-sper gedeelde-geheurringe, reeks-sper-slotetabel en adres-wag sinkronisasie).
3. POSIX-basislaag: `hio_posix` (POSIX-omsluitings gedeel deur die Linux- en macOS-backends), `hio_linux_sys` (stelselprimitiewe gedeel deur die twee Linux-gebeurtenislusse), `hio_fsblock` (blokkerende lêer-enjin), `hio_reactor` (klaarskik-enjin gedeel deur die twee POSIX-gebeurtenislusse).
4. Backendlak: `hio_uring` (nul-omsluiting, direkte `io_uring`-ring), `hio_linux` (outomatiese aanpassing tussen `io_uring` en `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, suiwer-geheur deterministiese chaos-toetsbackend `hio_mock` en naakmetaal-backend `hio_bare`.
5. Skeduleringslaag: `hio_exec` (enkelkern-gebeurtenislus en lui-geaktiveerde blokkerende pool), `hio_sync` (stapel-gesitueerde, nul-stapel-toewysingsinkronisasieprimitiewe), `hio_mesh` (aanvraag lui-toegeweese kruiskern-kanaalrooster), `hio_chan` (blokkerende en asinkrone sonder-sper kanale).
6. Domeselaag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` en `hio_req`.
7. Voorkantlaag: `hio_macro` (suiwer standaardbibliotheek, nul-afhanklikheids prosedure-makros) en bo-vlak statiese versamelvoorkant `hio`.
8. Evaluasietol: `hio_bench` (kruu-uitvoertyd-benchmerkevaluasie).

## Gebruik en koppelvlakke

Vir gedetailleerde taakopbreek en argitektuurevolusie, sien [issue/index.md](https://atomgit.com/net3/hio/blob/main/issue/index.md); vir kruu-uitvoertyd-benchmerkevaluasie en verslae, sien [hio_bench](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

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
