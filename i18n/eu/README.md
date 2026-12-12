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

Sinkronizazio-jatorrizkiak (×6.6), domenu-izenen deskodetza (×4.4), tenposaltzak (×3.8), seinaleak (×3) eta zeregin-deribazioa (×2.6) aurreratuak dira; kanalak, sareak eta eskaera-behetoia erreferentziaren mailera berreskuratu dute (×1); soilik slot-taulak (×0.7) atzerakoa da; hobekuntza-elementuak [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) dokumentuetan erregistratuta daude. Sailkapen-elkartuak, eszenaka eszena konparazioak eta makina-bakarrik xehetasunak [balorazio-txostenean](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) ikus.

## Ezaugarri nagusiak

- Nukleo bakarreko eskedatzea: 56 byte-ko kontadore-hestetako lanburu-burua, 2 KB-ko finko prest-zirklua gainaztur-zerrenda intrusiboarekin konbinatuta, 4 KB-ko bit-mapen denbora-zerra mailakatua; nukleo bakoitzeko memorian bizi dena 64 KB-ren azpitik, bide beroan atomo-instrukziorik ez.
- Orrialde fisikoak elastikoki berreskuratzea: 4 KB mikro-orrialdeen bi mailako bit-mapak slot-taula osatzen du, eta diskriminatzaile zeruko `PagedGenSlab`-ek gerra-monotonoaren muga behekoa erabiltzen du akats-ekintzak saihesteko; orrialde-bilketara alineatutako buffer bost mailakoek ur-maila korritzen duen arabera memoria fisikoa automatikoki itzultzen dute; `hio_tcp`-ren `idle` modulua lagunduta, Linux-en 20.000 TCP konexio atzean dauden konexio bakoitzeko heap erabilerak 15 byte baino ez du (311,2 KiB total heap memoria; xehetasunak [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) eta [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ikus).
- Jatorrizko plataforma-osoko gidatzaileak: Linux-ek kernel modernoetan (5.1+) `io_uring` erabiltzen du lehenetsita, kernel-deskarga mantenduz; kernel zaharretan edo konteyner mugatuetan `epoll`-ra itzulera automatikoa egiten du; `RuntimeBuilder::backend` / `Backend` edo `HIO_LINUX_BACKEND` zehaztu daitezke, eta `Runtime::backend()` bidez benetako backend kontsulta daiteke; macOS zentro handi/txikien zerbitzu-mailak eta gertaera-byte iragarkiak egokitzen ditu; Windows zero-byte bizitza-egiaztapena eta thread-gabeko sarrera-irteera eraztunak batzen ditu. Plataformen bakoitza pakete independenteetan bereizita konpilatzen da.
- Plataforma-ordezkako doikuntza adaptiboa: eraikitzean potentzia baxua, cgroup CPU kotak eta NUMA nodo lokalak detektatzen dira; automatikoki interrupt-itxarona erabiltzen da, kernel-en polling thread-a saihesten da eta nodo lokalean eraztun-ilarak esleitzen dira; blokeatutako thread-ak platformaren arabera jaitsi egiten dira (macOS atzeko zerbitzu-maila, Windows EcoQoS, Linux energia-efizientziako zentro multzora mugatuta); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` gainiruzteko erabil daitezke.
- Ahalmenen zatiketa ortogonala: sare-oinarrizkoa, fluxu-transmisioa, datagramak, sarbide-lokaleko socketak, fitxategi irakurketa-idazketa, domeinu-izenen ebazpena, transmisioa enkriptatua eta htx-eskariak elkarrekiko desegin daitezke; ahalmenak beharrazoera arabera gaitu; erabil ez den modulua zero konpilazio-kostua.
- Jabetzaren mailegu purua: stack guztia jabetzaren mailegu eta kudeatutako bideko zero-kopia modeloan oinarritua; fluxu enkriptatuak buffer bikoitzik gabe in-situ enkriptatze/deskriptatzean eta kernel-deskarga eusten; eskari-motorra gune-zenbaketa inline eta hitz-zabalbeheko bektore-scan erabiltzen ditu.

## Paketeen egitura gerakakoa

Lan-eremua menpekotasun-norabidean mailakatuta dago: kontratuak, oinarria, POSIX oinarria, backend-a, programazioa, eremua eta protokoloa, aplikazioak, facade-a, eta gainera, runtime-transko balorazio-suitea. Maila bakoitzak maila beheagokoak soilik menperatzen ditu, kideak independenteki argitara emaiten dira.

1. Kontratu maila: `hio_trait` (buffer-desegite protokoloa, hardware topologia, zentro arteko esnakerik eta gidatzaile ortogonal ezaugarriak).
2. Oinarrizko maila: `hio_slab` (lotura intrusiboak eta mikro-orri slot-taulak), `hio_buf` (pointer zuzen desegitea, atomo-berik buffer zatikiak, 5 mailako memoria-pilaketa eta fluxu orokor konbinatzaileak), `hio_queue` (prozesu arteko lokoz partekatutako memoria eraztuna, sekuentzia-loko slot-taulak eta helbide-itxaron sinkronizazioa).
3. POSIX oinarri-maila: `hio_posix` (Linux eta macOS atzealdien artean partekatutako POSIX zabalkundea), `hio_linux_sys` (Linux bi gertaera-zikloek partekatutako sistemaren primitiboak), `hio_fsblock` (blokeatzen duen fitxategi-eragilea, `fs_driver_impl!` bidez fitxategi-eragile-enbidea sortzen duena), `hio_reactor` (POSIX bi gertaera-zikloek partekatutako prest-eragilea, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` eta `uds_driver_impl!` bidez socket-eragile-enbidea sortzen duena).
4. Atzealde-maila: `hio_uring` (zero-enbalatze `io_uring` eremuko konektura zuzena, multi-shot itxarailuek `multishot` estatuen makina partekatzen duten), `hio_linux` (`io_uring` eta `epoll` arteko auto-egokitura), `hio_epoll`, `hio_mac`, `hio_win`, memoria puruko determinismo kaotiko test atzealdea `hio_mock` eta bare-metal atzealdea `hio_bare`. `hio_epoll` eta `hio_mac`-ren socket eta fitxategi-eragileak oinarri-mailako makroek sortzen ditu, gertaera-zikloa, eskumen orrialdeak eta plataformeraren sistemaren deiak bakarrik mantenduz.
5. Doikuntza maila: `hio_exec` (zentro bakarreko gertaera-bira eta pixka-pixka abiarazten den blokeatutako pilotua), `hio_sync` (pila-orri zeru-pila-esleipen sinkronizazio primitiboak), `hio_mesh` (beharrezkoa denean pixka-pixka esleitzen den zentro-arte kanalen sare), `hio_chan` (blokeatu eta asinkrono lokoz kanala).
6. Eremu- eta protokolo-geruzak: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` eta `hio_req`, baita bezeroaren eta zerbitzariaren artean partekatutako `hio_http_base` ere (HTTP/1.1, HTTP/2 eta HTTP/3 protokoloetan partekatutako eremuen gramatika, Huffman kodeak eta prefizio osakorrak), `hio_h2` (HPACK, RFC 9113 fotogramen kodetzea eta deskodetzea, eta nukleo bakarreko belaunaldien zabalpen-gatea) eta `hio_http1` (SIMD kontrol-byteen eskaneatzea, RFC 9110 token-taula, eremu-lerroen zatiketa, aurre-irakurketa-leihotegia eta chunked deskodetzea).
7. Aplikazio maila: `hio_srv` (HTTP/1.1, HTTP/2 eta HTTP/3 zerbitzaria), `hio_srv_mw` (HTTP bitartekari unibertsalak: fidagarriko bezero IP-a, CORS, eskaera-gorputzaren tamura-muga eta eskaera-denbora), `hio_restart` (zero-etsipen entzun-errendiziora pasatzea eta eBPF abiapenak), `hio_quic` (QUIC transferentzia), `hio_quic_dcid` (QUIC helburu konexio ID-aren maketa, erabiltzaile-moduko stack-ak eta eBPF berrabiarazte-ibilbideak partekatzen dutena), `hio_h3` (HTTP/3 eta QPACK), `hio_api_core` (nukleo bakarreko icode RPC nukleoa), `hio_api_cookie` (gailu-cookie bitartekariak eta eskuraketa), `hio_api_captcha` (captcha berriz-egiaztapen-credentzialak eskuratzea), `hio_api_gen` (macro gabe API eskaneatzea eta kode-eraketa) eta `hio_cert` (nukleo bakarreko zertifikatu dinamikoen cache-a) eta `hio_cert_trait` (zertifikatu kargatze-akordioa).
8. Facade maila: `hio_macro` (liburutegi estandarraren macro prozesuak zero menpekotasunekin) eta goi-mailako assemble statiko facade-a `hio` (pakete-izena eta liburutegi-izena biak `hio` dira; barne-tuning-ak eta kable-zinakiak `#[doc(hidden)]`-rekin ixten dira).
9. Baliozketa-multzoa: `hio_bench` (runtime arteko errendimendu-benchmarka) eta `hio_bench_mem` (prozesu isolatuko konexio inaktiboen memoria-frogatza).

## Erabilera eta interfazeak

Zereginen zatiketa eta arkitektura eboluzioa [issue](https://atomgit.com/net3/hio/tree/main/issue) ikusi. Fachada-paketaren izena `hio` da, liburutegiaren izena `hio` da.

Facade-ak lehenentzuka gaituta ditu `macro`, `epoll`, `uring`; beheko nukleo-bakarrik adibideak `req` ezaugarria gaitu behar du (modu ez-zuzenean `tcp`, `dns`, `tls`, `fs` sartzen ditu), nukleo anitzeko adibideak `tcp` gaitu behar du.

Interfazeak, gainera, `hio::slab` slot orokorren taula, `hio::http` lerro-formatuaren gramatika eta kodetze/deskodetzea, eta `hio::mock` probaketa deterministikoaren atzealdea eskaintzen ditu; protokoloen inplementazioak eta probak zuzenean berrabil daitezke, beheko paketeetara zuzenean konektatu beharrik gabe.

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

### Interfaze egokiak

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
- `connect_host` (`dns` ezaugarria behar du): IP literal-zuzenak; domenu-izenak A/AAAA txandaka deskodetzen dira eta helbide bakoitzak desfasatu lasterketa egiten du; familia gaiztoak edo helbide hilezak RTT baten zatia baino ez dute galtzen.
- `hio::current_resolver` / `hio::try_current_resolver`: nukleoa oraineko thread barneko deskodetzailea lortzen du.

Buffer eta fitxategi aldeko interfaze egokiak:

- `hio::buf::ReadRentExt::append(buf)`: `Vec`-aren gainerako kapasitatean zuzenean irakurri eta luzera hedatzen du; gainerako kapacitatea zero denean `Ok(0)` itzultzen du, ez du tarterako esleipenik sortzen.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: kokapen-idazketak jasoile partekatua erabiltzen du orain; atzealdeak dezitzio esplizitzarekin ematen du, eta tarte gurutzatu ez guztiei idazketak aldi berean ari izan daitezke.

Nukle anitzeko simetrikoa entzun-adibidea (nukle-arte zero ilara kostua):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Entzule-helbidea lotu eta berrerabiltzen du
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Leiho kudeatuak jaso, ondoren jatorrizko moduan idatzi berriro (`write` kargaren tamarekin egokitu zero-copy)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
