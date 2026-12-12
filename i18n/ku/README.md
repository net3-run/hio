# hio

Rûniştineke asînkron a bînavxanê kêm, li ser her çekerekê tenê-yeke, ji bo pir-platforman; bi taybetî ji bo motorên depokirinê û veguhastina tora gelek-rêyan ve hatî sêwirandin.

Her çekerek ji bo çalakiyê bi serê xwe çerxa bûyeran a xweş û koma bînavxanê dimeşîne; li ser rêyên germ operasyonên atomî û pêşengiya qûflan jê dike, û piştî wê demê ku lêdana zûra hevparîyê bilind kêm bibe, bînavxana fîzîkî ya vala bi serxweyî bide pergalê xebatê.

## Nirxandina Lezgînî

Bi 11 amûrên rast ên derxistina bingehîn, li heman pergalan wek `tokio`, `smol`, `compio`, `monoio` û pîgehanên kanal, rêz û bufferî bayan hatiye berhevkirin; li Linux (x86_64, aarch64), macOS û Windows ve e, bi tevahî 103 senaryoyên berhevdarî hene. Rêjeya bilezîna navînî geometîkî ya hemû senaryo ×1.4 e (ji 1 mezin tê wateya ku hio zûtir e):

| Platform | Hejmarê amûran | Rêjeya lezbûna navînê geometrîk |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Prensîbên senkronîzasyonê (×6.6), çareserkirina navên domainê (×4.4), demker (×3.8), sînyal (×3) û mezkirinê kar (×2.6) pêşeng in; kanal, tor û xerîkarê daxwazê gihîştine astê referansê (×1), tenê tabloya slotê (×0.7) hîn paş de mayî ye. Xalên baştirkirinê di [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) de tên tomarkirin. Berhevoka kategorîk, berawirdkirina her senaryoyê û hûrguliyên her cîhazê di [rapora nirxandinê](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) de ne.

## Taybetmendiyên sereke

- Rêxistina kok-yekî: serê karê hejmartina veqetandî 56 bayt, xeleka amadebûna sabît 2 KB bi lîsteya zêdeyî ya derbasîner, çerxa dema perçe-perçeyî ya bit-mapa 4 KB, bîrara nîşimandî ya kok-yekî jêr 64 KB, di rêya germ de sifir emirên atomî.
- Vegerandina elastîk a rûpelên fîzîkî: tabloya slotê ya bitmapa duqat a rûpelên biçûk ên 4 KB û `PagedGenSlab` ya bê-dîskrîmîn, bi sînorê jêrîn ê monoton ê nifşan re ji lêdanên xelet pêşî lê digire; depoya tamponê ya pênc-pileyî ya li gorî rûpelan li gorî asta avê ya herikbar bîranîna fîzîkî xweber vedigerîne; bi modula `idle` ya `hio_tcp` re, li ser Linuxê 20,000 girêdanên TCP yên vala ji bo her girêdanê tenê 15 bayte bîranîna heapê digire (311.2 KiB bi tevahî bîranîna heapê, ji bo hûrguliyan binêre [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) û [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Ajokarên xwerû yên hemî platforman: Linux li ser kernelên nûjen (5.1+) bi awayê xweser `io_uring` bikar tîne û offloada kernelê diparêze, li ser kernelên kevn an konteynerên sînorkirî bi awayê otomatîk vedigere `epoll`; dikare bi `RuntimeBuilder::backend` / `Backend` an `HIO_LINUX_BACKEND` were diyarkirin û backend-a rastîn bi `Runtime::backend()` were lêpirsîn; macOS xwe bi astên karûbarê yên korên mezin û biçûk û tebîrên baytan ên bûyeran re adapte dike; Windows probên zindîbûnê yên sifir-bayt û ringên I/O yên bê-thread digel hev dike. Ji bo her platformê pakêtên serbixwe tên çêkirin û berhevkirin bi awayê veqetandî tê pêkanîn.
- Optimîzasyona xwe-adaptîf a platformê: Di dema avakirinê de moda hêza kêm, kotaya CPU ya cgroup û node-a herêmî ya NUMA tên tespîtkirin, bi awayê otomatîk diguheze bo bendewariya interrupt, ji threadên polling ên kernelê dûr dike û queueyên ring li node-a herêmî dabeş dike; asta threadên astengker li gor platformê tê nizmkirin (li macOS asta karûbarê ya paşxane, li Windows EcoQoS, li Linux tên sînorkirin bo kompleksa korên karîgeriyê); van sazkarî dikarin bi `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` werin guhertin.
- Qelandina qadên serbixwe: bingeha tor, veguhastina herikîn, danagram, soksitên qada cihê, xwendin-şûniya pelan, çareserkirina navê dîmenê, veguhastina şifredar û daxwazên hîper-teksî hevûdu veqetandî ne; taybetmendiyên li gorî hewcedariyê dest pêkin, modûlên ne-destpêkirî bêtirîna kompîlasyonê sifir e.
- Kirya xwedîbûnê ya saf: hemû-stêrk li ser modela kirya xwedîbûnê û pencereya qebareyî ya bê-kopyayê ye; herikên şifredar şifredan-şifrevedan li cihê xwe ya bê-du-bufer bikar tînin û piştgiriyê barkirina ji navgînê didin, motorê daxwazan mîlakên navînî yên cihê û skana vektorê bi firehiya peyv bikar tînin.

## Avahiya baskên qatî

Qada kar li gorî arasteya girêdayîbûnê tê qatkirin: peyman, bingeh, bingeha POSIX, paşperde, xebitandin, qad û protokol, sepandin, rûber; herwiha kîteya nirxandinê ya di navbera demavahiyan de heye. Her qat tenê bi qatê jêrîn ve girêdayî ye, endam dikarin bi serbixwe bên weşandin.

1. Qata peymanê: `hio_trait` (protokola veqetandina bufferê, topolojiya hardware, hişyarkirina di navbera koran de û traitên ajokar ên ortogonal).
2. Qata bingehê: `hio_slab` (lîsteyên zincîrî yên intruzîf û tabloyên slot ên rûpelên mîkro), `hio_buf` (vekîşandina pointerên xav, bufferên slice yên ne-atomîk, hewzên bîra pênc-ast û kombînatorên stream ên gelemperî), `hio_queue` (ringên bîra hevpar a bê-kilît a di navbera procesan de, tabloyên slot ên seqlock û senkronîzasyona bendewariya li ser navnîşanê).
3. Bingeha POSIX: `hio_posix` (pêçana POSIX a ku paşxanên Linux û macOS tevgir dike), `hio_linux_sys` (prînsîbên sîstemê ku du lingavên bûyerên Linux tevgir dike), `hio_fsblock` (motorê dosyayên astengker, bi `fs_driver_impl!` veguherîna driverê dosyayê çêdike), `hio_reactor` (motorê amadebûnê ku du lingavên bûyerên POSIX tevgir dike, bi `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` û `uds_driver_impl!` veguherîna driverên soketê çêdike).
4. Paşxan: `hio_uring` (bê pêçan, rasterast bi xvega `io_uring` ve girêdayî, çavdêrên pir-shot `multishot` makîneya rewşê tevgir dike), `hio_linux` (xişkbûna xwerû ya `io_uring` û `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, paşxana testê koseyê ya diyarker û tenê-bîr `hio_mock` û paşxana bare-metal `hio_bare`. Driverên soket û dosyayên `hio_epoll` û `hio_mac` bi makroyên bingehê tên çêkirin, tenê lingava bûyeran, desteka vekirî û bîranînên sîstema platformê dimînin.
5. Qata plankirinê: `hio_exec` (çeva bûyeran a yek-kor û hewza astengker a bi destpêkirina lazy), `hio_sync` (primitîvên senkronîzasyonê yên inline di stackê de û bê dabeşkirina heap), `hio_mesh` (tora kanalên di navbera koran de bi dabeşkirina lazy li gor hewcedariyê), `hio_chan` (kanalên astengker û async ên bê-kilît).
6. Qada û qatên protokolan: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` û `hio_req`, herwiha `hio_http_base` ku ji bo xerîdar û serverê hevpar e (gramera qadên hevpar ên HTTP/1.1, HTTP/2 û HTTP/3, Huffman û hejmarên pêşgir), `hio_h2` (HPACK, kodkirin û vekodkirina çarçoveyên RFC 9113 û dergehên belavkirina nifşê yek-hêz) û `hio_http1` (skana byte-ên kontrolê bi SIMD, tabloya tokenên RFC 9110, parçekirina rêzên qadan, pencereya xwendina pêşîn û vekodkirina chunked).
7. Qata sepandinê: `hio_srv` (serbiriya HTTP/1.1, HTTP/2 û HTTP/3), `hio_srv_mw` (middlewarea giştî ya HTTP: IP-ya xerîkarê pêbawer, CORS, sînorê mezinahiya laşê daxwazê û dema daxwazê), `hio_restart` (radestkirina bêqutkirin a guhdarîkirinê û veqetandina eBPF), `hio_quic` (veguhastina QUIC), `hio_quic_dcid` (avahiya naskirina girêdana armancê ya QUIC, ji bo parvekirina di navbera stacka rewşa bikarhêner û rêçêvekirina ji nû ve ya eBPF de), `hio_h3` (HTTP/3 û QPACK), `hio_api_core` (navoka RPC ya icode ya yek-çekir), `hio_api_cookie` (middleware û derxînerê Cookie-ya amûrê), `hio_api_captcha` (derxînerê belgeyên dubarekirina CAPTCHA), `hio_api_gen` (xwendina API-ya bê-makro û çêkirina kodê), `hio_cert` (depoya sîhriyê ya dinamîk a yek-çekir) û `hio_cert_trait` (peymana barkirina sîhriyê).
8. Qata rûberê: `hio_macro` (makroyên pêvajoyî yên bê-girêdayîbûn û tenê bi pirtûkxaneya standardê) û rûbera sazkirina statîk a qata herî jorîn `hio` (navê pakêtê û navê pirtûkxaneyê her du jî `hio` ne; nîşanên hundirîn ên baştirkirinê û girêdanê bi `#[doc(hidden)]` tên veqetandin).
9. Komkerên nirxandinê: `hio_bench` (benchmark a performansa nav-rûniştinan) û `hio_bench_mem` (îsbaata bînderê girêdanên bêkar di pêvajoya veqetandî de).

## Bikaranîn û Rûyên Dervayî

Li ser dabeşkirina karan û pêşveçûna arşîtecture, li [issue](https://atomgit.com/net3/hio/tree/main/issue) binêrin. Navê paka deriyê `hio` ye, navê kûrtexneyê jî `hio` ye.

Rûber bi awayê standard `macro`, `epoll` û `uring` çalak dike; nimûneya yek-çekir a jêrîn pêdivî bi çalakkirina taybetmendiya `req` heye (ku bi awayê veşartî `tcp`, `dns`, `tls` û `fs` tîne), nimûneya pir-çekir jî pêdivî bi çalakkirina `tcp` heye.

Herwiha dergeh wekî `hio::slab` tabloya giştî ya şûnan, `hio::http` gramera formata xêzî û kodkirin/vekodkirinê, û `hio::mock` paşxaneya ceribandina diyarkirî nîşan dide; pêkanîn û ceribandinên protokolan dikarin rasterast bên ji nû ve bikaranîn, bêyî girêdana rasterast bi pakêtên qata jêrîn.

Mînak a herî hêsan a çalakiyê bi çekerekê:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Klîentê çêbike û daxwaza HTTPS bike, gorûna bersivê bi tevahî bixwîne
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Navgînên hêsan

Fasadê `hio::tcp` fonksiyonên hêsanî yên li ser bingeha navendê ya niha zêde dike, ji afirandina destî ya `NetCore` derbas dibe:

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

- `listen` / `listen_reused`: navê guhdarîkarê li ser navendê runtîma niha girêdide, ya duyemîn rewîstûna navê çalak dike.
- `connect`: girêdana navê hejmarî.
- `connect_host` (pêdivî bi taybetmendiya `dns` heye): rasterast bi navê IP-ê ve girêdide; navên domainê li gorî A/AAAA bi awayê guherbar tên çareserkirin û ji bo her navnîşanê pêşbaziya demkirî tê kirin; malbatê xirab an navnîşanê mirî tenê beşeke biçûk ji RTT-yekê winda dike.
- `hio::current_resolver` / `hio::try_current_resolver`: çareserkerê di hundirê têlê de yê çekirka niha distîne.

Navgînên hêsan ên aliyê tampon û pelê:

- `hio::buf::ReadRentExt::append(buf)`: rasterast li qebareya mayî ya `Vec` dixwîne û dirêjahiyê fireh dike, dema qebareya vala sifir be `Ok(0)` vedigere, qewandina navberîn çênake.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: nivîsina li cihê diyarkirî wekî wergirê hevpar guherand, paşxane bi veguhastina diyarkirî nû dike, nivîsina navberên ji hev cuda dikarin bi hev re li ser rêyê bin.

Mînak a guharkirina simetrîk a pir-çekerekî (bêtirîna rêzika çekerekên din sifir):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Adresa guhdarê veqetîne û dîsa bikar bîne
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Wergirtina pencereyê ya bi rêveberî, paşê bi heman awayî vegerandin (`write` li gorî mezinahiya barê xwe xweber kopîkirina sifir pêk tîne)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
