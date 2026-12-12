# hio

Rénit asionach trasphláta, íseal-imheánach, le léaránt amháin in aghaidh an nuaicéil, a dearadh go sonrach don inneall stórála agus do iompar iolraisteach ar an líonra.

Gníomhaíonn gach núicéal rith go neamhspleách a lúib ghéartha phríobháideach agus a phull íon; scriostar oibríochtaí adamhacha agus comhphlé glais ar na cosáin te, agus máirítear cuimhne fhísiciúil saor don chóras oibriúcháin go huathoibríoch nuair a fhágann creig na comhghabhála airde.

## Measúnú feidhmíochta

Tiomsaíodh go dúchais ar 11 meaisín fisiceach é, agus rinneadh é a chur i gcomparáid ar na meaisíní céanna le `tokio`, `smol`, `compio`, `monoio` agus le leabharlanna éagsúla do chainéil, do scuaine agus do mhaoláin beart, ag clúdach Linux (x86_64, aarch64), macOS agus Windows, le 103 cás inchomparáide san iomlán. Is é ×1.4 meán geoiméadrach an chéatacháin luasghéaraithe thar na cásanna uile (ciallaíonn luach níos mó ná 1 go bhfuil hio níos tapúla):

| Pláta | Líon na mbréagán | Meán géimeadaireach na luasuithe |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Tá bearta síncronaithe (×6.6), réamhghníomhú ainmneacha críoch (×4.4), timéar (×3.8), comharthaí (×3) agus síceadh tasc (×2.6) ar thulra; tá canálacha, nascanna agus glacthaire ceisteanna cothromaithe leis an bhpointe tagartha (×1); níl ach an tábla slatán (×0.7) fós ar darrach. Tá pointí feabhsaithe ar an gcuntar i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Féach ar [taiscint arbháilteachta](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) do chomhiomlánú catagóire, comparáid de réir gháisí agus mionsonraí de réir phléite.

## Príomhghnéithe

- Sceidealú aonchroí: ceanntásc tasc 56 beart le comhaireamh claonta, fáinne réidh sheasta 2 KB in éineacht le liosta nasctha ionrach do róshreabhadh, agus roth ama ordlathach 4 KB bunaithe ar mhapa giotán; cuimhne chónaitheach in aghaidh an chroí faoi 64 KB, gan aon treoracha adamhacha ar an chonair the.
- Aisghabháil shreabhach leathanna fisiciúla: tá tábla slatán bitimhipeil dhá-icsim micreach 4 KB comhtháite le `PagedGenSlab` gan aon chomharthaí, le teorainn íochtarach ghéineála monatónaigh chun bualadh bréagach a sheachaint, agus pool bhufrála cúig-léabhair aonraithe le leathanna a chuireann cuimhne fhisiciúil ar ais go huathoibríneach de réir leibhéal sreafa; i gcomhtháthú le módúl `idle` in `hio_tcp`, ná 15 bhiyt ar an bhfoinse in aghaidh an nasc ar 20,000 nasc TCP in-úsáid ar Linux (311.2 KiB cuimhne fhoinsí iomlán, mionsonraí i [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) agus [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Tuarthóirí réamhshocraithe trasplatfoirm: úsáideann Linux `io_uring` go réamhshocraithe i gcarnáin nua-aimseartha (5.1+) agus coinníonn sé dí-uchtaíocht chearnach; téann sé ar ais go huathoibríoch go `epoll` i gcarnáin shanna nó i gcomhriainneacha teoranta; is féidir an cúlra a shainiú le `RuntimeBuilder::backend` / `Backend` nó `HIO_LINUX_BACKEND`, agus é a cheistiú le `Runtime::backend()` chun an cúlra fíor a aithint; oiriúnaíonn macOS do leibhéil sheirbhíse na nGCA mhóra/bheaga agus do leideanna bít tharlóide; cuimsíonn Windows tástáil bheo nialas-bít agus fáinní I/O gan snáithíní. Déanann gach platfoirm comhpháirteacht neamhspleách agus comhéagar aonair.
- Uathoiriúint de réir platfoirm: ag an gcineáil, aithníonn sé deargaíocht íseal, cuótaí CPU cgroup, agus nódanna NUMA áitiúla; athraíonn sé go huathoibríoch chun fanacht ar ghearrtha a úsáid, seachnaíonn sé snáithíní cearnach a throid agus aluaíonn sé fáinní cuimhne ar an nód áitiúil; aluaíonn sé na snáithíní gafa de réir platfoirm (leibhéal seirbhíse cúl ar macOS, EcoQoS ar Windows, srianta ar an ngrúpa éifeachtaí fuinnimh ar Linux); is féidir iad a dhéanamh de le `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sliogání inbhéartaithe cumaisce: bunbhonn an líonra, iompar sruthach, pacáistí, soicéid an fhorais áitiúil, léamh/scribhadh comhad, réiteach ainmneacha, iompar criptiúcháin agus iarraidh hiperteacs scartha óna chéile; gnóthú gnéithe de réir éigeandála, nialas costais tógála do mhódúla neamhghnóthaithe.
- Iasachd úinéireachta glan: bunaithe ar an stuic iomlán ar mhodhaill iasachta úinéireachta agus seandach díobháilte gan cóipeáil; úsáideann an sruth criptiúcháin chriptiú/dí-chriptiú in-áit gan dáthull agus tacaíonn le dí-uchtú núicéil; úsáideann an innéall iarraidh eochracha áite inniu agus scanadh veictear fancháith.

## Struchtúr scagtha phacáiste

Tá an spás oibre scipeáilte de réir threo mhoillíochta: contráchtanna, bunús, bunús POSIX, cúl, sceidealú, réimsí agus proicilli, feidhmíochtaí, aghaidh, agus suíomh tástála tras-náimhne. Ní bhraitheann aon scipe ach ar an scipe thíos, agus is féidir le baill a bhfoilsiú go neamhspleách.

1. Sraith chonradh: `hio_trait` (prótacal mionaithe bunachraí, toipeolaíocht an bhuidnéir, éirí as codladh idirghaird agus tréithe tuarthóirí dronadhach).
2. Sraith bhonn: `hio_slab` (slisíní isteachtacha agus táblaí cluaisíní mearbhéin), `hio_buf` (mionú comhadán gáire, bunachraí sliseadh neamhathraitheacha, cúig leibhéal pobail chuimhne agus comhéifeachtaí sreabh coitianta), `hio_queue` (fáinní cuimhne roinnte gan chlúin idirphróiseach, táblaí cluaisíní seicheamhchlúin agus sioncronú fanada ar theagaird).
3. Siar bun POSIX: `hio_posix` (cuimsiú POSIX a roinneann cúlaí Linux agus macOS), `hio_linux_sys` (bunphríomhphróisis chórais a roinneann dhá thimthriall guthán Linux), `hio_fsblock` (innal comhad bhacaithe, a ghineann treallach comhad a fhorghraoiú le `fs_driver_impl!`), `hio_reactor` (innal aschuing a roinneann dhá thimthriall guthán POSIX, a ghineann treallach sogáiste a fhorghraoiú le `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` agus `uds_driver_impl!`).
4. Siar cúlaí: `hio_uring` (cuang dhíreach gan cuimsiú le lúth `io_uring`, roinneann iarratasóirí iolrach-shot an mheicníc stáit `multishot`), `hio_linux` (oibrithe uathoibríoch `io_uring` agus `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cúlaí tástála chaoin chunnaímh shéimh chosán i gcosán amháin `hio_mock` agus cúlaí mianaibí `hio_bare`. Níoin na treallach sogáiste agus comhaid ar `hio_epoll` agus `hio_mac` le macraí an tsiár bhoinne, ní fhanann ach timthriall guthán, lámhacha oscailte agus glaocha córais platfoirm.
5. Sraith shcaideála: `hio_exec` (lúib tharlóide amháin ghaire agus pobal gafa le tosú mall), `hio_sync` (príomhghnéithe sioncronaithe isteachtacha gan aon alúchán cú), `hio_mesh` (gréasán cainéal idirghaird le halúchán ar an ábhar), `hio_chan` (cainéil gafa agus asionnach gan chlúin).
6. Raon agus sraithe comhchumhaí: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` agus `hio_req`, chomh maith le `hio_http_base` atá coiteann do chliánt agus seirbhiseoir (gramadaic réimse, Huffman agus slánuimhreacha réamhfhuinneamh atá coiteann do HTTP/1.1, HTTP/2 agus HTTP/3), `hio_h2` (HPACK, códú agus dhíchódú cruithe RFC 9113 agus gát scipeála ginearálaithe aon chuisle) agus `hio_http1` (scanaíodh baitéad rialaithe SIMD, tábla token RFC 9110, roinnt línte réimse, fhuinneog réamhléim agus dhíchódú ciontach).
7. Scipe feidhmíochta: `hio_srv` (seirbhísí HTTP/1.1, HTTP/2 agus HTTP/3), `hio_srv_mw` (meánmhallra HTTP ghinearálta: IP glacthaire iniontas, CORS, srianta méid choirp cheist agus ama ceist), `hio_restart` (trasdheimh éisteachta gan ghearradh agus dréachta eBPF), `hio_quic` (aistear QUIC), `hio_quic_dcid` (leagan ID nasc sprioc QUIC, roinnte le stáca staid úsáideora agus dréachta aththoshaithe eBPF), `hio_h3` (HTTP/3 agus QPACK), `hio_api_core` (croí RPC icode mona-chroí), `hio_api_cookie` (meánmhallra agus tarrachtaí Cookie gléise), `hio_api_captcha` (tarrachtaí creidiúnacht athiarrtha captcha), `hio_api_gen` (scanáil API gan mháca agus giniúint chód), `hio_cert` (tacar deimhne dinimiciúil mona-chroí) in éinne le `hio_cert_trait` (contrácht lódáil deimhne).
8. Scipe aghaidhe: `hio_macro` (máca próiseasa gan mhór, díon an leabharlainne chaighdaineach amháin) agus aghaidh chumhachtaithe statach uachtarach `hio` (an t-ainm pacáiste agus an t-ainm leabharlanna araon `hio`, agus comharthaí díobhainne agus teagmhathe inmheánacha curtha i gcaoi le `#[doc(hidden)]`).
9. Suiteach tomhaiste: `hio_bench` (bonn-gháinne feidhmíochta idir-rithiúil) agus `hio_bench_mem` (cruthúnas cuimhe ceangaltacha fiúsa i npróiseas aonaithe).

## Úsáid agus eangair

Féach [issue](https://atomgit.com/net3/hio/tree/main/issue) chun miondealú na dtascanna agus éabhlóid na hailtireachta a fheiceáil. Is é `hio` ainm an phacáiste façade, agus is é `hio` ainm na leabharlainne.

Agus `macro`, `epoll` agus `uring` cinnithe ag an aghaidh go huathoibríneach; le haghaidh sampla mona-chroí thíos, caithfear an gné `req` a chumasc (a theann go huathoibríneach `tcp`, `dns`, `tls`, `fs`), agus le haghaidh sampla ilchroí, caithfear `tcp` a chumasc.

Cuirtear in iúl leis an aghaidh freisin `hio::slab` tábla slot ginearálta, `hio::http` gramadaic formáid sreinge agus códú/díchódú, agus `hio::mock` cúl-bhealach tástála deimhneach; is féidir cur chuige comhchumhaí agus tástálacha a athúsáid go díreach gan gá le nasc díreach le baileagí íochtaraí.

Sampla rith íonchúnta aon-chnúicéil:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Cruthaigh cliant agus cuir iarratas HTTPS ar siúl, agus léigh corp iomlán na freagartha
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Inneacháin ábhartha

Chuir an t-eanga `hio::tcp` feidhmeanna éacha nua, bunaithe ar an gcroí reatha, chun cruthú láimhsiúil ar `NetCore` a sheachaint:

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

- `listen` / `listen_reused`: Nascaíonn an croí reatha seoladh éisteachta; osclaíonn an dara ceann athúsáid seolta.
- `connect`: Ceanglaíonn seoladh uimhríochta.
- `connect_host` (teastaíonn an gné `dns`): nasc díreach IP fíriciúil; réamhghníomhú ainmneacha críoch de réir aghaidhe A/AAAA agus comórtas caolmheánaithe do gach seoladh, ní mhíothraíonn ach codán RTT amháin nuair a bhíonn teaghlach briste nó seoladh marbh ann.
- `hio::current_resolver` / `hio::try_current_resolver`: faigh an réamhghníomhaí laistigh den henn a bhaineann leis an gcroí reatha.

Inneacháin ábhartha ar thaobh an bhufair agus ar thaobh an chomhaid:

- `hio::buf::ReadRentExt::append(buf)`: Léamh díreach isteach i gcomhsuim fholamh an `Vec` agus leathnú na faide; nuair atá an comhsuim fholamh nialas, fillear `Ok(0)`, gan aon ainmniú idirmheánach.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Athraíonn an scríobh shuíomhaithe an ghlacadh a bheith roinnte; cuireann an cúlra isteach de réir shiombail shonraithe, agus is féidir le scríbhinní i n-eangail neamh-chomhshuite in aer ag an am céanna.

Sampla éisteachta shibléadaigh iol-chnúicéil (nialas costais cuairt trasnúicéil):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Ceangail an seoladh éisteachta agus athúsáid é
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Glac fuinneog ábhair, ansin scríobh ar ais mar atá (gan aon chóipeáil do `write` de réir méid an luch)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
