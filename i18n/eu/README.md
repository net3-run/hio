# hio

Plataforma arteko, nukleo bakoitzean hiri bakarreko, memoria baxuko exekuzio-ingurune asinkronoa, biltegiratze-motorrentzat eta bide anitzeko sare-transmisiorako bereziki diseinatua.

Exekuzio-nukleo bakoitzak berezko gertaera-zikloa eta memoria-pila modu independentean exekutatzen ditu; bide-beroan operazio atomikoak eta blokeo-lehiaketa ezabatzen dira, eta paralelo handiko gorakada handiak joan ondoren memoria fisiko librea automatikoki eragile-sistemari itzultzen da.

## Ezaugarri nagusiak

- Nukleo bakarreko eskedatzea: 56 byte-ko kontadore-hestetako lanburu-burua, 2 KB-ko finko prest-zirklua gainaztur-zerrenda intrusiboarekin konbinatuta, 4 KB-ko bit-mapen denbora-zerra mailakatua; nukleo bakoitzeko memorian bizi dena 64 KB-ren azpitik, bide beroan atomo-instrukziorik ez.
- Orri fisikoen berreskuramendu malgua: 4 KB-ko mikro-orrien bit-mapa bikoitzeko slot-taula, belaunaldi monotonoaren muga beherakoa akats-tantorriak saihesteko; orri-linia bost mailako buffer-pila urrats-urritsuarekin memoria fisikoa automatikoki itzultzen du; ehun milaka konekta libre erabiltzaile-egoerako memoria 13 MB baino gutxiago.
- Jatorrizko plataforma-osoko gidatzaileak: Linux-ek kernel modernoetan (5.1+) `io_uring` erabiltzen du lehenetsita, kernel-deskarga mantenduz; kernel zaharretan edo konteyner mugatuetan `epoll`-ra itzulera automatikoa egiten du; `RuntimeBuilder::backend` / `Backend` edo `HIO_LINUX_BACKEND` zehaztu daitezke, eta `Runtime::backend()` bidez benetako backend kontsulta daiteke; macOS zentro handi/txikien zerbitzu-mailak eta gertaera-byte iragarkiak egokitzen ditu; Windows zero-byte bizitza-egiaztapena eta thread-gabeko sarrera-irteera eraztunak batzen ditu. Plataformen bakoitza pakete independenteetan bereizita konpilatzen da.
- Plataforma-ordezkako doikuntza adaptiboa: eraikitzean potentzia baxua, cgroup CPU kotak eta NUMA nodo lokalak detektatzen dira; automatikoki interrupt-itxarona erabiltzen da, kernel-en polling thread-a saihesten da eta nodo lokalean eraztun-ilarak esleitzen dira; blokeatutako thread-ak platformaren arabera jaitsi egiten dira (macOS atzeko zerbitzu-maila, Windows EcoQoS, Linux energia-efizientziako zentro multzora mugatuta); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` gainiruzteko erabil daitezke.
- Ahalmenen zatiketa ortogonala: sare-oinarrizkoa, fluxu-transmisioa, datagramak, sarbide-lokaleko socketak, fitxategi irakurketa-idazketa, domeinu-izenen ebazpena, transmisioa enkriptatua eta htx-eskariak elkarrekiko desegin daitezke; ahalmenak beharrazoera arabera gaitu; erabil ez den modulua zero konpilazio-kostua.
- Jabetzaren mailegu purua: stack guztia jabetzaren mailegu eta kudeatutako bideko zero-kopia modeloan oinarritua; fluxu enkriptatuak buffer bikoitzik gabe in-situ enkriptatze/deskriptatzean eta kernel-deskarga eusten; eskari-motorra gune-zenbaketa inline eta hitz-zabalbeheko bektore-scan erabiltzen ditu.

## Prestazio-ebaluazioa

11 benetako maquinatan, `tokio`, `smol`, `compio`, `monoio` eta hamaika kanal-, ilara- eta byte-bufereko liburutegiekin berdintsu konparatuta, Linux (x86_64, aarch64), macOS eta Windows barne hartuta; guztira 100 konparagarriko eszenatoki.

Hobetsi onenarekiko geometriazko batez besteko azelerazio-erlazioa (1 baino handiagoa bada, hio azkarragoa da):

| Plataforma | Makina-kopurua | Azelerazio-erlazioa |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkronizazio-printzioak, domain-izenen ebazpena, seinaleak, denbora-pizgarriak eta lanen jaiotzea nabarmen aurreratuak dira; sare-pakete txikien ekoia eta slot-taulak oraindik atzeran daude, aldea eta hobetpenak [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)-n erregistratuta daude. Sailkapen-txostenak, eszena bakoitzeko konparaketa eta makina bakoitzeko xehetasunak [Ebaluazio-txostena](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)-n aurkitzen dira.

## Paketeen egitura gerakakoa

Proiektuak 31 lane-gune kide ditu: sei mailak eta POSIX oinarrizko maila guztira 30 crate nuklear, eta gainera runtime arteko baloratu suitea `hio_bench`.

1. Kontratu maila: `hio_trait` (buffer-desegite protokoloa, hardware topologia, zentro arteko esnakerik eta gidatzaile ortogonal ezaugarriak).
2. Oinarrizko maila: `hio_slab` (lotura intrusiboak eta mikro-orri slot-taulak), `hio_buf` (pointer zuzen desegitea, atomo-berik buffer zatikiak, 5 mailako memoria-pilaketa eta fluxu orokor konbinatzaileak), `hio_queue` (prozesu arteko lokoz partekatutako memoria eraztuna, sekuentzia-loko slot-taulak eta helbide-itxaron sinkronizazioa).
3. POSIX oinarrizko maila: `hio_posix` (Linux eta macOS backendek partekatzen duten POSIX bultzkada), `hio_linux_sys` (Linux gertaera-bira biak partekatzen duten sistema primitiboak), `hio_fsblock` (blokeatutako fitxategi motorra), `hio_reactor` (POSIX gertaera-bira biak partekatzen duten prest-egoera motorea).
4. Backend maila: `hio_uring` (bultzkada gabe zuzenean `io_uring` eraztunari konektatuta), `hio_linux` (`io_uring` eta `epoll` egokipen automatikoa), `hio_epoll`, `hio_mac`, `hio_win`, memoria-puruko determinismo kaos-probetarako backend `hio_mock` eta bare-metal backend `hio_bare`.
5. Doikuntza maila: `hio_exec` (zentro bakarreko gertaera-bira eta pixka-pixka abiarazten den blokeatutako pilotua), `hio_sync` (pila-orri zeru-pila-esleipen sinkronizazio primitiboak), `hio_mesh` (beharrezkoa denean pixka-pixka esleitzen den zentro-arte kanalen sare), `hio_chan` (blokeatu eta asinkrono lokoz kanala).
6. Arlo maila: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` eta `hio_req`.
7. Ate maila: `hio_macro` (liburutegi-estandar puruko zero-menpekotasun makro prozeduraleak) eta goiko mailako estatiko lotura-fatxada `hio`.
8. Baloratu suitea: `hio_bench` (runtime arteko oinarrizko baloraketa).

## Erabilera eta interfazeak

Lanen zatiketa eta arkitektura-eboluzioa [issue](https://atomgit.com/net3/hio/tree/main/issue)-n ikus daiteke. Ate-paketearen izena `hio_runtime` da, eta liburutegiaren izena `hio`.

Aurrealdea lehenetsitako moduan `macro` besterik ez pizten du; beheragoko nukleo bakarreko adibideak `req` ezaugarria piztea behar du (implizituki `tcp`, `dns`, `tls`, `fs` sartzen ditu), eta nukleo anitzeko adibideak `tcp` piztea behar du.

Nukle bakarreko sinpleena exekuzio-adibidea:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bezeroa sortu eta HTTPS eskaera aurkezi, erantzun osoko gorputza irakurri
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Nukle anitzeko simetrikoa entzun-adibidea (nukle-arte zero ilara kostua):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Entzule-helbidea lotu eta berrerabiltzen du
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Ostalariren leihoa jaso, eta zero-copy moduan jatorrizkoan itzul
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
