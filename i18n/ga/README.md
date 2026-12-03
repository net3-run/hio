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

Tá na príomhghnéithe sioncronaíochta (×6.6), an réiteach ainm críoch (×4.4), na taiméirí (×3.8), na comharthaí (×3) agus gintíocht tasc (×2.6) ar thost, tá cainéil, an líon agus an cleáitheoir iarratais sroicthe ag an bhungha (×1), níl ach táblaí suíomh (×0.7) fós ar chúl, agus tá na nithe feabhsaithe ar a n-aschur sa [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Achomraí catagóireacha, comparáidí scéine-ag-scéin agus mionsonraí aon-nóid le feiceáil sa [tuairisc mheastacháin](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Príomhghnéithe

- Sceidealú aonchroí: ceanntásc tasc 56 beart le comhaireamh claonta, fáinne réidh sheasta 2 KB in éineacht le liosta nasctha ionrach do róshreabhadh, agus roth ama ordlathach 4 KB bunaithe ar mhapa giotán; cuimhne chónaitheach in aghaidh an chroí faoi 64 KB, gan aon treoracha adamhacha ar an chonair the.
- Athghabháil leanaíoch léaráidí fhisiceacha: tábla sloinnte bitmap dé-shraithe do léaráidí beaga 4 KB in éineacht le `PagedGenSlab` gineál nialasach, i gcomhar le teorainn íochtarach gineála aon-ghlúinsteach chun buár míchruinn a sheachaint; aisghabháil uathoibríoch cuimhne fhisiceacha ó phoill bhfráite ailín leathair cúig-thréimhsiúil de réir leibhéil scleifithe; in éineacht le crate neamhspleách `hio_idle`, ar Linux tá úsáid stoipa de 15 bheart in aghaidh an cheangail do 20,000 ceangal TCP fiúsa (311.2 KiB cuimhe stoipa iomlána; féach ar [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) agus ar [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) le do thoigh).
- Tuarthóirí réamhshocraithe trasplatfoirm: úsáideann Linux `io_uring` go réamhshocraithe i gcarnáin nua-aimseartha (5.1+) agus coinníonn sé dí-uchtaíocht chearnach; téann sé ar ais go huathoibríoch go `epoll` i gcarnáin shanna nó i gcomhriainneacha teoranta; is féidir an cúlra a shainiú le `RuntimeBuilder::backend` / `Backend` nó `HIO_LINUX_BACKEND`, agus é a cheistiú le `Runtime::backend()` chun an cúlra fíor a aithint; oiriúnaíonn macOS do leibhéil sheirbhíse na nGCA mhóra/bheaga agus do leideanna bít tharlóide; cuimsíonn Windows tástáil bheo nialas-bít agus fáinní I/O gan snáithíní. Déanann gach platfoirm comhpháirteacht neamhspleách agus comhéagar aonair.
- Uathoiriúint de réir platfoirm: ag an gcineáil, aithníonn sé deargaíocht íseal, cuótaí CPU cgroup, agus nódanna NUMA áitiúla; athraíonn sé go huathoibríoch chun fanacht ar ghearrtha a úsáid, seachnaíonn sé snáithíní cearnach a throid agus aluaíonn sé fáinní cuimhne ar an nód áitiúil; aluaíonn sé na snáithíní gafa de réir platfoirm (leibhéal seirbhíse cúl ar macOS, EcoQoS ar Windows, srianta ar an ngrúpa éifeachtaí fuinnimh ar Linux); is féidir iad a dhéanamh de le `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sliogání inbhéartaithe cumaisce: bunbhonn an líonra, iompar sruthach, pacáistí, soicéid an fhorais áitiúil, léamh/scribhadh comhad, réiteach ainmneacha, iompar criptiúcháin agus iarraidh hiperteacs scartha óna chéile; gnóthú gnéithe de réir éigeandála, nialas costais tógála do mhódúla neamhghnóthaithe.
- Iasachd úinéireachta glan: bunaithe ar an stuic iomlán ar mhodhaill iasachta úinéireachta agus seandach díobháilte gan cóipeáil; úsáideann an sruth criptiúcháin chriptiú/dí-chriptiú in-áit gan dáthull agus tacaíonn le dí-uchtú núicéil; úsáideann an innéall iarraidh eochracha áite inniu agus scanadh veictear fancháith.

## Struchtúr scagtha phacáiste

Tá 33 ball spáis-oibre sa tionscadal: 30 crate lárnear a bhaineann le seith ghrúpa — conradh, bonn, bonn-chaighdeán POSIX, cúl-ghin, sceidealú, réimse agus sléibhe — chomh maith le suiteach tomhaiste idir-rithiúil `hio_bench`, bonn-gháinne neamhspleách comhair cuimhe fiúsa `hio_bench_mem` agus pacáiste oiriúnaithe Ctrl+C `hio_ctrl_c`.

1. Sraith chonradh: `hio_trait` (prótacal mionaithe bunachraí, toipeolaíocht an bhuidnéir, éirí as codladh idirghaird agus tréithe tuarthóirí dronadhach).
2. Sraith bhonn: `hio_slab` (slisíní isteachtacha agus táblaí cluaisíní mearbhéin), `hio_buf` (mionú comhadán gáire, bunachraí sliseadh neamhathraitheacha, cúig leibhéal pobail chuimhne agus comhéifeachtaí sreabh coitianta), `hio_queue` (fáinní cuimhne roinnte gan chlúin idirphróiseach, táblaí cluaisíní seicheamhchlúin agus sioncronú fanada ar theagaird).
3. Siar bun POSIX: `hio_posix` (cuimsiú POSIX a roinneann cúlaí Linux agus macOS), `hio_linux_sys` (bunphríomhphróisis chórais a roinneann dhá thimthriall guthán Linux), `hio_fsblock` (innal comhad bhacaithe, a ghineann treallach comhad a fhorghraoiú le `fs_driver_impl!`), `hio_reactor` (innal aschuing a roinneann dhá thimthriall guthán POSIX, a ghineann treallach sogáiste a fhorghraoiú le `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` agus `uds_driver_impl!`).
4. Siar cúlaí: `hio_uring` (cuang dhíreach gan cuimsiú le lúth `io_uring`, roinneann iarratasóirí iolrach-shot an mheicníc stáit `multishot`), `hio_linux` (oibrithe uathoibríoch `io_uring` agus `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cúlaí tástála chaoin chunnaímh shéimh chosán i gcosán amháin `hio_mock` agus cúlaí mianaibí `hio_bare`. Níoin na treallach sogáiste agus comhaid ar `hio_epoll` agus `hio_mac` le macraí an tsiár bhoinne, ní fhanann ach timthriall guthán, lámhacha oscailte agus glaocha córais platfoirm.
5. Sraith shcaideála: `hio_exec` (lúib tharlóide amháin ghaire agus pobal gafa le tosú mall), `hio_sync` (príomhghnéithe sioncronaithe isteachtacha gan aon alúchán cú), `hio_mesh` (gréasán cainéal idirghaird le halúchán ar an ábhar), `hio_chan` (cainéil gafa agus asionnach gan chlúin).
6. Sraith na réimse: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` agus `hio_req`.
7. Sraith na sléibhe: `hio_macro` (macra phróiseasa gan aon spleáchas, iomlán laistigh den leabhar cairthe) agus sléibhe cruích staiticiúil uachtair `hio` (is é `hio` ainm an phacáiste agus ainm na leabhair araon; tá comharthaí calibrála agus teileatain inmheánacha dúnta le `#[doc(hidden)]`; agus ní shábháiltear an ghné `idle-poll` ach ar an sraith sléibhe seo amháin).
8. Ciseal oiriúnaithe: `hio_ctrl_c` (latsa vótála `Ctrl+C` os cionn na facáide, ag brath ar ghné `signal` de chuid `hio`).
9. Suiteach tomhaiste: `hio_bench` (bonn-gháinne feidhmíochta idir-rithiúil) agus `hio_bench_mem` (cruthúnas cuimhe ceangaltacha fiúsa i npróiseas aonaithe).

## Úsáid agus eangair

Féach [issue](https://atomgit.com/net3/hio/tree/main/issue) chun miondealú na dtascanna agus éabhlóid na hailtireachta a fheiceáil. Is é `hio` ainm an phacáiste façade, agus is é `hio` ainm na leabharlainne.

Ní chumasaíonn an façád ach `macro` de réir réamhshocraithe; teastaíonn gné `req` ón sampla aonchroí thíos (tagann `tcp`, `dns`, `tls` agus `fs` isteach go hintuigthe léi), agus teastaíonn `tcp` ón sampla ilchroí.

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

### Eangach nua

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
- `connect_host`: Ceangal díreach le hIP líteartha; déantar réamhphlé dháinsloinn ar bhealach A/AAAA idirmhalartach agus faraíonn gach seoladh le hamaí i mbéal a chéile; ní chailltear ach codarn RTT amháin ar dhídreach mhachnamh nó ar sheoladh marbh.
- `hio::dns::current_resolver` / `try_current_resolver`: Faigh réamhphléadóir incheannach an croí reatha.

Tá dhá chomhéagoirp nua ar thaobh buafair agus comhad:

- `hio::buf::ReadRentExt::append(buf)`: Léamh díreach isteach i gcomhsuim fholamh an `Vec` agus leathnú na faide; nuair atá an comhsuim fholamh nialas, fillear `Ok(0)`, gan aon ainmniú idirmheánach.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Athraíonn an scríobh shuíomhaithe an ghlacadh a bheith roinnte; cuireann an cúlra isteach de réir shiombail shonraithe, agus is féidir le scríbhinní i n-eangail neamh-chomhshuite in aer ag an am céanna.

Féach ar an crate neamhspleách [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) do sheiceáil `Ctrl+C` / `SIGTERM`.

Sampla éisteachta shibléadaigh iol-chnúicéil (nialas costais cuairt trasnúicéil):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ceangail an seoladh éisteachta agus athúsáid é
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Glac isteach i bhfuinneog bhainistithe é, ansin scríobh ar ais é mar atá sé gan aon chóipeáil
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
