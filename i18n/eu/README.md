# hio

Plataforma arteko, nukleo bakoitzean hiri bakarreko, memoria baxuko exekuzio-ingurune asinkronoa, biltegiratze-motorrentzat eta bide anitzeko sare-transmisiorako bereziki diseinatua.

Exekuzio-nukleo bakoitzak berezko gertaera-zikloa eta memoria-pila modu independentean exekutatzen ditu; bide-beroan operazio atomikoak eta blokeo-lehiaketa ezabatzen dira, eta paralelo handiko gorakada handiak joan ondoren memoria fisiko librea automatikoki eragile-sistemari itzultzen da.

## Prestazio-ebaluazioa

11 tresna errealen gainean konpilazio natiboa, `tokio`, `smol`, `compio`, `monoio` eta kanal, ilara, byte-buffer liburu desberdinak makinaren parean konparatuta, Linux (x86_64, aarch64), macOS eta Windows estaltzen dituen 103 konparagarriko eszena. Eszena guztien erdibide geometrikoaren azelerazio-koefizientea ×1.4 da (1 baino handiagoak hio azkarragoa dela adierazten du):

| Platafoma | Makina-kopurua | Azelerazio geroiko batura |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinkronizazio-primariak (×6.6), domain-izen-bideratzea (×4.4), denboreta (×3.8), seinaleak (×3) eta zeregin-deribazioa (×2.6) aurreratuak dira; kanalak, sareak eta eskaera-klientea oinarrizko mailearekin berdindu dira (×1); soilik slot-taulak (×0.7) oraindik atzerakoan daude. Hobekuntza-eremuak [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) erreportan erregistratuta daude. Kategoria-birbilketak, eszenatoki-bikoitzak eta mailegu-xehetasunak [balorazio-erreportan](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) agertzen dira.

## Ezaugarri nagusiak

- Nukleo bakarreko eskedatzea: 56 byte-ko kontadore-hestetako lanburu-burua, 2 KB-ko finko prest-zirklua gainaztur-zerrenda intrusiboarekin konbinatuta, 4 KB-ko bit-mapen denbora-zerra mailakatua; nukleo bakoitzeko memorian bizi dena 64 KB-ren azpitik, bide beroan atomo-instrukziorik ez.
- Orri fisikoen berreskurketa malgua: 4 KB-ko mikro-orrietarako bit-mapa bikoitiko hutsune-taulak, `PagedGenSlab` diskriminatzaile nulukoa eta mende monotonikoaren muga behea konbinatuta, parteketa okerrak eragozten ditu; orri-lerrokatutako bost mailako buffer-pilek ur-maila mugikorraren arabera memoria fisikoak automatikoki itzultzen dute; `hio_idle` crate independentearekin konbinatuta, Linux-en 20,000 TCP konexio inaktiborentzat heap-erabilera konexio bakoitzeko 15 byte-koa besterik ez da (311.2 KiB-ko heap-osoa; xehetasunak [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) eta [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ikusi).
- Jatorrizko plataforma-osoko gidatzaileak: Linux-ek kernel modernoetan (5.1+) `io_uring` erabiltzen du lehenetsita, kernel-deskarga mantenduz; kernel zaharretan edo konteyner mugatuetan `epoll`-ra itzulera automatikoa egiten du; `RuntimeBuilder::backend` / `Backend` edo `HIO_LINUX_BACKEND` zehaztu daitezke, eta `Runtime::backend()` bidez benetako backend kontsulta daiteke; macOS zentro handi/txikien zerbitzu-mailak eta gertaera-byte iragarkiak egokitzen ditu; Windows zero-byte bizitza-egiaztapena eta thread-gabeko sarrera-irteera eraztunak batzen ditu. Plataformen bakoitza pakete independenteetan bereizita konpilatzen da.
- Plataforma-ordezkako doikuntza adaptiboa: eraikitzean potentzia baxua, cgroup CPU kotak eta NUMA nodo lokalak detektatzen dira; automatikoki interrupt-itxarona erabiltzen da, kernel-en polling thread-a saihesten da eta nodo lokalean eraztun-ilarak esleitzen dira; blokeatutako thread-ak platformaren arabera jaitsi egiten dira (macOS atzeko zerbitzu-maila, Windows EcoQoS, Linux energia-efizientziako zentro multzora mugatuta); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` gainiruzteko erabil daitezke.
- Ahalmenen zatiketa ortogonala: sare-oinarrizkoa, fluxu-transmisioa, datagramak, sarbide-lokaleko socketak, fitxategi irakurketa-idazketa, domeinu-izenen ebazpena, transmisioa enkriptatua eta htx-eskariak elkarrekiko desegin daitezke; ahalmenak beharrazoera arabera gaitu; erabil ez den modulua zero konpilazio-kostua.
- Jabetzaren mailegu purua: stack guztia jabetzaren mailegu eta kudeatutako bideko zero-kopia modeloan oinarritua; fluxu enkriptatuak buffer bikoitzik gabe in-situ enkriptatze/deskriptatzean eta kernel-deskarga eusten; eskari-motorra gune-zenbaketa inline eta hitz-zabalbeheko bektore-scan erabiltzen ditu.

## Paketeen egitura gerakakoa

Proiektuak 33 workspace-kide ditu: 30 crate nukleoiak zazpi taldeetan banatuta daude (kontratuak, oinarria, POSIX oinarria, backend-a, ordenezketa, arloa eta fatxada), eta horiez gainera, `hio_bench` runtime arteko baliozketa-multzoa, `hio_bench_mem` memoria inaktiboaren benchmark independentea eta `hio_ctrl_c` Ctrl+C egokitzapen-paketa.

1. Kontratu maila: `hio_trait` (buffer-desegite protokoloa, hardware topologia, zentro arteko esnakerik eta gidatzaile ortogonal ezaugarriak).
2. Oinarrizko maila: `hio_slab` (lotura intrusiboak eta mikro-orri slot-taulak), `hio_buf` (pointer zuzen desegitea, atomo-berik buffer zatikiak, 5 mailako memoria-pilaketa eta fluxu orokor konbinatzaileak), `hio_queue` (prozesu arteko lokoz partekatutako memoria eraztuna, sekuentzia-loko slot-taulak eta helbide-itxaron sinkronizazioa).
3. POSIX oinarri-maila: `hio_posix` (Linux eta macOS atzealdien artean partekatutako POSIX zabalkundea), `hio_linux_sys` (Linux bi gertaera-zikloek partekatutako sistemaren primitiboak), `hio_fsblock` (blokeatzen duen fitxategi-eragilea, `fs_driver_impl!` bidez fitxategi-eragile-enbidea sortzen duena), `hio_reactor` (POSIX bi gertaera-zikloek partekatutako prest-eragilea, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` eta `uds_driver_impl!` bidez socket-eragile-enbidea sortzen duena).
4. Atzealde-maila: `hio_uring` (zero-enbalatze `io_uring` eremuko konektura zuzena, multi-shot itxarailuek `multishot` estatuen makina partekatzen duten), `hio_linux` (`io_uring` eta `epoll` arteko auto-egokitura), `hio_epoll`, `hio_mac`, `hio_win`, memoria puruko determinismo kaotiko test atzealdea `hio_mock` eta bare-metal atzealdea `hio_bare`. `hio_epoll` eta `hio_mac`-ren socket eta fitxategi-eragileak oinarri-mailako makroek sortzen ditu, gertaera-zikloa, eskumen orrialdeak eta plataformeraren sistemaren deiak bakarrik mantenduz.
5. Doikuntza maila: `hio_exec` (zentro bakarreko gertaera-bira eta pixka-pixka abiarazten den blokeatutako pilotua), `hio_sync` (pila-orri zeru-pila-esleipen sinkronizazio primitiboak), `hio_mesh` (beharrezkoa denean pixka-pixka esleitzen den zentro-arte kanalen sare), `hio_chan` (blokeatu eta asinkrono lokoz kanala).
6. Arlo maila: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` eta `hio_req`.
7. Fatxada maila: `hio_macro` (estandar liburutegi puruan oinarritutako zero-gehiegikeria prozesu-makroa) eta goiko mailako estatiko fatxada `hio` (paketa-izena eta liburutegi-izena `hio` dira, barruko doiketa eta konexio-sintakia `#[doc(hidden)]` bidez itxita, eta `idle-poll` ezaugarria fatxada maila honetan besterik ez mantentzen).
8. Adaptazio-geruza: `hio_ctrl_c` (fatxadaren gaineko `Ctrl+C` polling latch-a, `hio`-ren `signal` ezaugarriaren mende).
9. Baliozketa-multzoa: `hio_bench` (runtime arteko errendimendu-benchmarka) eta `hio_bench_mem` (prozesu isolatuko konexio inaktiboen memoria-frogatza).

## Erabilera eta interfazeak

Zereginen zatiketa eta arkitektura eboluzioa [issue](https://atomgit.com/net3/hio/tree/main/issue) ikusi. Fachada-paketaren izena `hio` da, liburutegiaren izena `hio` da.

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

### Interfaze berria

`hio::tcp` aurrealdeak nukleo uneko funtzio errazi berriak ematen ditu, `NetCore` eskuz sortzea saihestuz:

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

- `listen` / `listen_reused`: runtime nukleo unean entzute-helbidea lotzen du; bigarrenak helbide-bererabilera gaitzen du.
- `connect`: helbide numerikoarekin konektatzen du.
- `connect_host`: IP literalen konekzio zuzena; domeinu-izenak A/AAAA moduan tartekatu daude eta helbide bakoitzarentzat lehia atzerapen desberdinekin; familiia akatsdunak edo helbide hilak RTT-ko zatika galtzen dute besterik ez.
- `hio::dns::current_resolver` / `try_current_resolver`: nukleo uneko hiletako izlaria lortzeko.

Bufe- eta fitxategi-aldean bi interfaze berri:

- `hio::buf::ReadRentExt::append(buf)`: `Vec`-aren gainerako kapasitatean zuzenean irakurri eta luzera hedatzen du; gainerako kapacitatea zero denean `Ok(0)` itzultzen du, ez du tarterako esleipenik sortzen.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: kokapen-idazketak jasoile partekatua erabiltzen du orain; atzealdeak dezitzio esplizitzarekin ematen du, eta tarte gurutzatu ez guztiei idazketak aldi berean ari izan daitezke.

`Ctrl+C` / `SIGTERM` poltsaketaz, ikus crate bakarlaria [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
